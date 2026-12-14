// SPDX-License-Identifier: AGPL-3.0-or-later
//! Turning the picture with the device.
//!
//! Layers are turned once, when they are copied to the display, and then moved as always. So nothing is slower
//! sideways than upright. Only the moment of turning itself is drawn by the processor, frame by frame.

use crate::draw::surface::{Rect, Surface};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// How the shell's picture lies on the panel: quarter turns clockwise, and the part of the panel it uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub n: u8,
    pub on: Rect,
}

impl Turn {
    /// The size of the picture.
    pub fn size(&self) -> (i32, i32) {
        if self.n % 2 == 0 {
            (self.on.w, self.on.h)
        } else {
            (self.on.h, self.on.w)
        }
    }
    /// Where `r` of a picture of `w` x `h` is when that is turned.
    pub fn inside(&self, r: Rect, w: i32, h: i32) -> Rect {
        match self.n {
            1 => Rect::new(h - r.y - r.h, r.x, r.h, r.w),
            2 => Rect::new(w - r.x - r.w, h - r.y - r.h, r.w, r.h),
            3 => Rect::new(r.y, w - r.x - r.w, r.h, r.w),
            _ => r,
        }
    }
    /// The same for the whole screen.
    pub fn place(&self, r: Rect) -> Rect {
        let (w, h) = self.size();
        let p = self.inside(r, w, h);
        Rect::new(p.x + self.on.x, p.y + self.on.y, p.w, p.h)
    }
    /// From a place on the panel to the shell's own.
    pub fn touch(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y) = (x - self.on.x as f32, y - self.on.y as f32);
        let (w, h) = self.size();
        match self.n {
            1 => (y, h as f32 - x),
            2 => (w as f32 - x, h as f32 - y),
            3 => (w as f32 - y, x),
            _ => (x, y),
        }
    }
}

const BLOCK: i32 = 32;

/// Hands out `r` of `s`, turned, in short rows: where each goes, and its pixels. In small blocks, because
/// walking down a whole column of a picture misses the cache at every step.
pub fn turned(s: &Surface, r: Rect, t: Turn, mut put: impl FnMut(i32, i32, &[u32])) {
    let to = t.inside(r, s.w, s.h);
    let mut line = [0u32; BLOCK as usize];
    let mut y = to.y;
    while y < to.y + to.h {
        let low = (y + BLOCK).min(to.y + to.h);
        let mut x = to.x;
        while x < to.x + to.w {
            let n = (to.x + to.w - x).min(BLOCK);
            for j in y..low {
                // The first pixel of this row, and the way to the next one.
                let (sx, sy, step) = match t.n {
                    1 => (j, s.h - 1 - x, -s.w),
                    2 => (s.w - 1 - x, s.h - 1 - j, -1),
                    3 => (s.w - 1 - j, x, s.w),
                    _ => (x, j, 1),
                };
                let mut i = sy * s.w + sx;
                for o in &mut line[..n as usize] {
                    *o = s.px[i as usize];
                    i += step;
                }
                put(x, j, &line[..n as usize]);
            }
            x += n;
        }
        y = low;
    }
}

/// The old picture turns into the new one.
pub struct Spin {
    old: Surface,
    new: Surface,
    from: Turn,
    to: Turn,
    /// 0 to 1.
    pub at: f32,
}

/// Both pictures are kept as squares of this size while they turn.
const SIDE: i32 = 640;
const SECONDS: f32 = 0.42;

impl Spin {
    pub fn new(old: &Surface, new: &Surface, from: Turn, to: Turn) -> Spin {
        Spin {
            old: old.shrunk(SIDE, SIDE),
            new: new.shrunk(SIDE, SIDE),
            from,
            to,
            at: 0.0,
        }
    }
    pub fn step(&mut self, dt: f32, slower: f32) {
        self.at = if slower <= 0.0 {
            1.0
        } else {
            (self.at + dt / SECONDS / slower).min(1.0)
        };
    }
    pub fn done(&self) -> bool {
        self.at >= 1.0
    }

    /// Draws this moment for a panel of `panel` size onto a picture that may be smaller.
    pub fn draw(&self, on: &mut Surface, panel: (i32, i32)) {
        // Starts and ends softly.
        let p = self.at.clamp(0.0, 1.0);
        let p = p * p * p * (p * (p * 6.0 - 15.0) + 10.0);
        let quarters = (self.to.n as i32 - self.from.n as i32).rem_euclid(4);
        let quarters = if quarters == 3 { -1 } else { quarters };
        let angle = (self.from.n as f32 + quarters as f32 * p) * std::f32::consts::FRAC_PI_2;
        let mid = |a: f32, b: f32| a + (b - a) * p;
        let ((w0, h0), (w1, h1)) = (self.from.size(), self.to.size());
        // A little smaller halfway, so that the corners don't leave the screen at once.
        let less = 1.0 - 0.12 * (p * std::f32::consts::PI).sin();
        let (w, h) = (
            mid(w0 as f32, w1 as f32) * less,
            mid(h0 as f32, h1 as f32) * less,
        );
        let ((ax, ay), (bx, by)) = (self.from.on.middle(), self.to.on.middle());
        let k = panel.0 as f32 / on.w as f32;
        let (cx, cy) = (mid(ax, bx) / k, mid(ay, by) / k);
        let fade = (((p - 0.25) / 0.5).clamp(0.0, 1.0) * 256.0) as u32;
        let (sin, cos) = angle.sin_cos();
        let one = 65536.0 * SIDE as f32 * k;
        // Along a row and down a column, in both squares at once.
        let (ux, vx) = ((cos / w * one) as i32, (-sin / h * one) as i32);
        let (uy, vy) = ((sin / w * one) as i32, (cos / h * one) as i32);
        let start = |x: f32, y: f32| {
            (
                ((x * cos + y * sin) / w * one) as i32 + (SIDE << 15),
                ((y * cos - x * sin) / h * one) as i32 + (SIDE << 15),
            )
        };
        let width = on.w;
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .clamp(1, 4) as i32;
        let rows = (on.h + threads - 1) / threads;
        let (old, new) = (
            &self.old.px[..(SIDE * SIDE) as usize],
            &self.new.px[..(SIDE * SIDE) as usize],
        );
        let part = |px: &mut [u32], top: i32| {
            let high = px.len() as i32 / width;
            for by in (0..high).step_by(16) {
                for bx in (0..width).step_by(BLOCK as usize) {
                    let n = BLOCK.min(width - bx);
                    let (u0, v0) = start(bx as f32 + 0.5 - cx, (by + top) as f32 + 0.5 - cy);
                    for j in 0..16.min(high - by) {
                        let (mut u, mut v) = (u0 + uy * j, v0 + vy * j);
                        let row = &mut px[((by + j) * width + bx) as usize..][..n as usize];
                        for o in row {
                            *o = if (u as u32) < (SIDE as u32) << 16
                                && (v as u32) < (SIDE as u32) << 16
                            {
                                let i = ((v >> 16) * SIDE + (u >> 16)) as usize;
                                match fade {
                                    0 => old[i],
                                    256 => new[i],
                                    f => {
                                        let (a, b) = (old[i], new[i]);
                                        let rb = ((a & 0xff_00ff) * (256 - f)
                                            + (b & 0xff_00ff) * f)
                                            >> 8
                                            & 0xff_00ff;
                                        let g = ((a & 0xff00) * (256 - f) + (b & 0xff00) * f) >> 8
                                            & 0xff00;
                                        rb | g
                                    }
                                }
                            } else {
                                0
                            };
                            u += ux;
                            v += vx;
                        }
                    }
                }
            }
        };
        if threads == 1 {
            return part(&mut on.px, 0);
        }
        std::thread::scope(|s| {
            for (i, px) in on.px.chunks_mut((rows * width) as usize).enumerate() {
                let part = &part;
                s.spawn(move || part(px, i as i32 * rows));
            }
        });
    }
}

/// The sensor that knows where down is.
struct Sensor {
    dir: PathBuf,
    mount: [[f32; 3]; 3],
}

impl Sensor {
    fn find() -> Option<Sensor> {
        let dir = std::fs::read_dir("/sys/bus/iio/devices")
            .ok()?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.join("in_accel_x_raw").exists())?;
        let mut mount = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        if let Some(m) = ["in_accel_mount_matrix", "in_mount_matrix", "mount_matrix"]
            .iter()
            .find_map(|f| std::fs::read_to_string(dir.join(f)).ok())
        {
            mount = matrix(&m).unwrap_or(mount);
        }
        // The Xoom's device tree has left and right the wrong way round.
        if std::fs::read("/proc/device-tree/compatible")
            .is_ok_and(|c| String::from_utf8_lossy(&c).contains("motorola,xoom"))
        {
            mount[0] = mount[0].map(|v| -v);
        }
        Some(Sensor { dir, mount })
    }
    fn read(&self) -> Option<[f32; 3]> {
        let mut v = [0.0; 3];
        for (o, a) in v.iter_mut().zip(["x", "y", "z"]) {
            *o = std::fs::read_to_string(self.dir.join(format!("in_accel_{a}_raw")))
                .ok()?
                .trim()
                .parse()
                .ok()?;
        }
        Some(
            self.mount
                .map(|r| r.iter().zip(v).map(|(a, b)| a * b).sum()),
        )
    }
}

/// "1, 0, 0; 0, 1, 0; 0, 0, 1"
fn matrix(t: &str) -> Option<[[f32; 3]; 3]> {
    let v: Vec<f32> = t
        .split([',', ';'])
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    (v.len() == 9).then(|| [[v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]]])
}

/// Which turn makes the picture upright. None when the device lies flat or is halfway between two.
fn upright([x, y, z]: [f32; 3]) -> Option<u8> {
    let all = (x * x + y * y + z * z).sqrt();
    let (a, b) = (x.abs(), y.abs());
    if a.max(b) < 0.5 * all || (a < b * 1.33 && b < a * 1.33) {
        return None;
    }
    Some(if b > a {
        if y < 0.0 { 0 } else { 2 }
    } else if x > 0.0 {
        1
    } else {
        3
    })
}

/// Tells how the device is held, while the returned switch is on. None without a sensor.
pub fn watch(tell: impl Fn(u8) + Send + 'static) -> Option<Arc<AtomicBool>> {
    // For trying it out without a sensor: a file with the number of quarter turns.
    let file = std::env::var_os("PSHELL_TURN");
    let s = if file.is_some() {
        None
    } else {
        Some(Sensor::find()?)
    };
    if let Some(s) = &s {
        s.read()?;
    }
    let on = Arc::new(AtomicBool::new(true));
    let mine = on.clone();
    std::thread::spawn(move || {
        let (mut last, mut told) = (None, None);
        loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            if !mine.load(Ordering::Relaxed) {
                (last, told) = (None, None);
                continue;
            }
            let now = match (&s, &file) {
                (Some(s), _) => s.read().and_then(upright),
                (_, Some(f)) => std::fs::read_to_string(f)
                    .ok()
                    .and_then(|t| t.trim().parse().ok()),
                _ => None,
            };
            // Twice the same, so that a shake doesn't count.
            if now.is_some() && now == last && now != told {
                told = now;
                tell(now.unwrap_or(0));
            }
            last = now;
        }
    });
    Some(on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_round() {
        for n in 0..4 {
            let t = Turn {
                n,
                on: Rect::new(0, 3, 40, 20),
            };
            let (w, h) = t.size();
            let mut s = Surface::new(w, h);
            for (i, p) in s.px.iter_mut().enumerate() {
                *p = i as u32;
            }
            let mut out = Surface::new(t.on.w, t.on.h);
            // In two parts, as damage comes.
            for r in [Rect::new(0, 0, w, 7), Rect::new(0, 7, w, h - 7)] {
                turned(&s, r, t, |x, y, px| {
                    out.px[(y * out.w + x) as usize..][..px.len()].copy_from_slice(px)
                });
            }
            for (x, y) in [(0, 0), (w - 1, 0), (5, 9), (w - 1, h - 1)] {
                let p = t.place(Rect::new(x, y, 1, 1));
                assert_eq!(out.at(p.x, p.y - 3), s.at(x, y), "{n}");
                let (bx, by) = t.touch(p.x as f32 + 0.5, p.y as f32 + 0.5);
                assert_eq!((bx as i32, by as i32), (x, y), "{n}");
            }
        }
    }

    #[test]
    fn spins_from_one_to_the_other() {
        let (a, b) = (
            Turn {
                n: 0,
                on: Rect::new(0, 0, 320, 200),
            },
            Turn {
                n: 1,
                on: Rect::new(0, 0, 320, 200),
            },
        );
        let (mut old, mut new) = (Surface::new(320, 200), Surface::new(200, 320));
        old.clear(Rect::new(0, 0, 320, 100), 0xffff_0000); // red on top
        new.clear(Rect::new(0, 0, 200, 160), 0xff00_ff00); // green on top
        let mut s = Spin::new(&old, &new, a, b);
        let mut on = Surface::new(160, 100);
        s.draw(&mut on, (320, 200));
        assert_eq!(
            (on.at(80, 10) & 0xff_ffff, on.at(80, 90) & 0xff_ffff),
            (0xff_0000, 0)
        );
        while !s.done() {
            s.step(0.016, 1.0);
            s.draw(&mut on, (320, 200));
        }
        // Up is to the right now.
        assert_eq!(
            (on.at(150, 50) & 0xff_ffff, on.at(10, 50) & 0xff_ffff),
            (0x00_ff00, 0)
        );
    }

    #[test]
    fn where_down_is() {
        assert_eq!(
            matrix("-1, 0, 0; 0, -1, 0; 0, 0, -1").unwrap()[1],
            [0.0, -1.0, 0.0]
        );
        assert_eq!(
            [
                [0.0, -9.8, 0.5],
                [9.8, 0.0, 0.0],
                [0.0, 9.0, 3.0],
                [-9.0, 1.0, 0.0],
                [0.0, 1.0, 9.8],
                [7.0, 7.0, 0.0]
            ]
            .map(upright),
            [Some(0), Some(1), Some(2), Some(3), None, None]
        );
    }
}
