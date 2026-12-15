// SPDX-License-Identifier: AGPL-3.0-or-later
//! Camera holes and notches: where they are, and where the status bar has room beside them.
//!
//! Saved sizes are for a screen 412 wide and grow with the real one. So one set of numbers fits a phone at
//! any resolution and any scale.


/// Screen cutouts by phone: name, shape, middle (part of the width), distance from the top, width, height.
///
/// The Galaxy S10 ones follow the areas LineageOS keeps free on these phones (`config_mainBuiltInDisplayCutout`
/// in `android_device_samsung_beyond{0,1,2}lte`): 149x116 of 1080, 203x149 and 326x142 of 1440 pixels, from the
/// right edge. The holes themselves sit in the middle of those. The others are estimates.
pub const PHONES: [(&str, &str, [f32; 4]); 10] = [
    ("None", "none", [0.5, 8.0, 24.0, 24.0]),
    ("Galaxy S10+", "hole", [0.871, 6.3, 68.0, 28.0]),
    ("Galaxy S10", "hole", [0.910, 6.3, 30.0, 30.0]),
    ("Galaxy S10e", "hole", [0.915, 6.6, 31.0, 31.0]),
    ("Punch hole, centre", "hole", [0.5, 9.0, 24.0, 24.0]),
    ("Punch hole, left", "hole", [0.09, 9.0, 26.0, 26.0]),
    ("Teardrop", "drop", [0.5, 0.0, 34.0, 28.0]),
    ("iPhone notch", "notch", [0.5, 0.0, 222.0, 32.0]),
    ("iPhone notch, small", "notch", [0.5, 0.0, 170.0, 34.0]),
    ("iPhone island", "hole", [0.5, 11.0, 126.0, 37.0]),
];
/// For moving it by hand: setting, name, smallest, largest.
pub const SLIDES: [(&str, &str, f32, f32); 4] = [
    ("cutX", "Position across", 0.0, 1.0),
    ("cutY", "Distance from the top", 0.0, 60.0),
    ("cutW", "Width", 8.0, 300.0),
    ("cutH", "Height", 8.0, 80.0),
];
const KEYS: [&str; 4] = ["cutX", "cutY", "cutW", "cutH"];
/// What the first version saved for the S10 phones.
const OLD: [([f64; 4], usize); 2] = [([0.865, 9.0, 62.0, 28.0], 1), ([0.915, 9.0, 28.0, 28.0], 2)];

/// The name of this device, from its device tree.
fn device() -> Option<usize> {
    let name = std::fs::read("/proc/device-tree/compatible")
        .or_else(|_| std::fs::read("/proc/device-tree/model"))
        .ok()?;
    by_name(&String::from_utf8_lossy(&name).to_lowercase())
}
fn by_name(name: &str) -> Option<usize> {
    [
        ("beyond2", 1),
        ("sm-g975", 1),
        ("beyond1", 2),
        ("sm-g973", 2),
        ("beyond0", 3),
        ("sm-g970", 3),
    ]
    .iter()
    .find(|(n, _)| name.contains(n))
    .map(|n| n.1)
}

pub fn choose(cfg: &mut crate::config::Settings, i: usize) {
    let (_, shape, size) = PHONES[i];
    cfg.all.insert("cutout".into(), shape.into());
    for (k, v) in KEYS.iter().zip(size) {
        cfg.all
            .insert((*k).into(), ((v as f64 * 1000.0).round() / 1000.0).into());
    }
}
pub fn chosen(cfg: &crate::config::Settings) -> Option<usize> {
    let shape = cfg.str("cutout");
    PHONES.iter().position(|(_, s, v)| {
        *s == shape
            && (shape == "none"
                || KEYS
                    .iter()
                    .zip(v)
                    .all(|(k, v)| (cfg.num(k) - v).abs() < 0.001))
    })
}
/// After reading the settings: `saved` is whether they say anything about a cutout.
pub fn settle(cfg: &mut crate::config::Settings, saved: bool) {
    if !saved {
        if let Some(i) = device() {
            choose(cfg, i);
        }
    } else if cfg.str("cutout") == "hole"
        && let Some((_, i)) = OLD.iter().find(|(v, _)| {
            KEYS.iter()
                .zip(v)
                .all(|(k, v)| (cfg.num(k) as f64 - v).abs() < 0.001)
        })
    {
        choose(cfg, *i);
    }
}

/// A cutout in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Hangs from the edge instead of floating below it.
    pub hangs: bool,
}

pub fn of(cfg: &crate::config::Settings, w: i32, h: i32) -> Option<Cut> {
    if cfg.str("cutout") == "none" {
        return None;
    }
    let u = w.min(h) as f32 / 412.0;
    let [x, y, cw, ch] = KEYS.map(|k| cfg.num(k));
    let (cw, ch) = (cw.clamp(8.0, 300.0) * u, ch.clamp(8.0, 80.0) * u);
    Some(Cut {
        x: (x.clamp(0.0, 1.0) * w as f32 - cw / 2.0).round(),
        y: (y.clamp(0.0, 60.0) * u).round(),
        w: cw.round(),
        h: ch.round(),
        hangs: cfg.str("cutout") != "hole",
    })
}

/// How much of the side a notch takes when the device lies on its side. A hole takes nothing: only the status
/// bar makes room for it.
pub fn depth(cfg: &crate::config::Settings, w: i32, h: i32) -> i32 {
    of(cfg, w, h).filter(|c| c.hangs).map_or(0, |c| {
        (c.y + c.h + 6.0 * w.min(h) as f32 / 412.0).ceil() as i32
    })
}

/// The status bar of a device on its side, `w` x `h` then, after `turn` quarter turns clockwise.
pub fn side_bar(cfg: &crate::config::Settings, w: i32, h: i32, turn: u8, pad: i32, k: f32) -> Bar {
    let mut b = bar(None, w, pad, k);
    let Some(c) = of(cfg, h, w).filter(|c| !c.hangs) else {
        return b;
    };
    // Where it is now: its left and right edge, and its top.
    let (x0, y0) = if turn == 1 {
        (c.y, h as f32 - c.x - c.w)
    } else {
        (w as f32 - c.y - c.h, c.x)
    };
    if y0 < b.height as f32 {
        let gap = 6.0 * k;
        if x0 < w as f32 / 2.0 {
            let x = pad.max((x0 + c.h + gap) as i32);
            (b.left.0, b.right.0) = (x, x);
        } else {
            let x = (w - pad).min((x0 - gap) as i32);
            (b.left.1, b.right.1) = (x, x);
        }
    }
    b
}

/// Where the status bar can draw. The clock starts at the left of `left`, the icons end at the right of `right`;
/// when both are the same, they share it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub height: i32,
    /// The middle line of what is drawn.
    pub middle: i32,
    pub left: (i32, i32),
    pub right: (i32, i32),
}

pub fn bar(cut: Option<Cut>, w: i32, pad: i32, k: f32) -> Bar {
    let plain = (28.0 * k).round() as i32;
    let whole = (pad, w - pad);
    let Some(c) = cut else {
        return Bar {
            height: plain,
            middle: plain / 2,
            left: whole,
            right: whole,
        };
    };
    let bottom = c.y + c.h;
    // As much below a hole as above it, so that it sits in the middle of the bar.
    let height = plain.max(
        (bottom
            + if c.hangs {
                4.0 * k
            } else {
                c.y.clamp(2.0 * k, 10.0 * k)
            })
        .round() as i32,
    );
    let middle = if c.hangs {
        height / 2
    } else {
        (c.y + c.h / 2.0).round() as i32
    }
    .clamp(plain / 2, height - plain / 2);
    let gap = 6.0 * k;
    let (a, b) = ((c.x - gap) as i32, (c.x + c.w + gap).ceil() as i32);
    // Enough for the clock on one side and the battery on the other.
    let least = (52.0 * k) as i32;
    let one = |r| Bar {
        height,
        middle,
        left: r,
        right: r,
    };
    match (a - pad, w - pad - b) {
        (l, r) if l >= least && r >= least => Bar {
            height,
            middle,
            left: (pad, a),
            right: (b, w - pad),
        },
        (l, r) if l >= r && l >= 3 * least => one((pad, a)),
        (_, r) if r >= 3 * least => one((b, w - pad)),
        // Too wide to sit beside: below it.
        _ => Bar {
            height: height + plain,
            middle: height + plain / 2 - (2.0 * k) as i32,
            left: whole,
            right: whole,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn s10_plus_as_lineageos_has_it() {
        let mut c = crate::config::Config::load(Path::new("/nonexistent"));
        for (name, i, w, h, left, height) in [
            ("samsung,beyond2lte", 1, 1440, 3040, 1440 - 326, 142),
            ("SM-G973F", 2, 1440, 3040, 1440 - 203, 149),
            ("beyond0", 3, 1080, 2280, 1080 - 149, 116),
        ] {
            assert_eq!(by_name(&name.to_lowercase()), Some(i));
            choose(&mut c, i);
            assert_eq!(chosen(&c), Some(i));
            let cut = of(&c, w, h).unwrap();
            let k = (w as f32 / 380.0).round();
            let b = bar(Some(cut), w, (20.0 * k) as i32, k);
            // Everything is left of the free area and the bar is as tall as it, give or take 2 dp.
            assert!(b.right.1 <= left + 4, "{name} {b:?} {left}");
            assert!(
                (b.height - height).abs() as f32 <= 2.0 * k,
                "{name} {b:?} {height}"
            );
            assert_eq!(b.left, b.right);
        }
        assert_eq!(by_name("motorola,wingray"), None);
    }

    #[test]
    fn old_settings_are_put_right() {
        let mut c = crate::config::Config::load(Path::new("/nonexistent"));
        c.all.insert("cutout".into(), "hole".into());
        for (k, v) in KEYS.iter().zip(OLD[0].0) {
            c.all.insert((*k).into(), v.into());
        }
        settle(&mut c, true);
        assert_eq!(chosen(&c), Some(1));
        // Moved by hand: stays.
        c.all.insert("cutX".into(), 0.8.into());
        settle(&mut c, true);
        assert_eq!(chosen(&c), None);
    }

    #[test]
    fn nothing_is_drawn_in_a_cutout() {
        for (w, k) in [
            (360, 1.0f32),
            (412, 1.0),
            (720, 2.0),
            (1080, 3.0),
            (1440, 4.0),
            (1280, 1.0),
        ] {
            for x in 0..=20 {
                for (cw, y, h) in [
                    (24.0, 9.0, 24.0),
                    (68.0, 6.0, 28.0),
                    (222.0, 0.0, 32.0),
                    (300.0, 11.0, 37.0),
                ] {
                    let u = w as f32 / 412.0;
                    let c = Cut {
                        x: w as f32 * x as f32 / 20.0 - cw * u / 2.0,
                        y: y * u,
                        w: cw * u,
                        h: h * u,
                        hangs: y == 0.0,
                    };
                    let b = bar(Some(c), w, (20.0 * k) as i32, k);
                    assert!(b.height as f32 >= c.y + c.h);
                    assert!(b.middle + (9.0 * k) as i32 <= b.height);
                    let below = (b.middle as f32 - 9.0 * k) >= c.y + c.h;
                    for (from, to) in [b.left, b.right] {
                        assert!(to - from >= (52.0 * k) as i32, "{b:?}");
                        assert!(
                            below || to as f32 <= c.x || from as f32 >= c.x + c.w,
                            "{c:?} {b:?}"
                        );
                    }
                }
            }
        }
    }
}
