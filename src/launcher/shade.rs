// SPDX-License-Identifier: AGPL-3.0-or-later
//! What comes down from the top: switches, brightness, volume and notifications.

use super::*;

/// What the device says about itself. Something it doesn't have is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct System {
    pub wifi: Option<bool>,
    pub network: String,
    pub bluetooth: Option<bool>,
    pub airplane: Option<bool>,
    pub brightness: Option<f32>,
    pub volume: Option<f32>,
    pub can_sleep: bool,
    pub torch: Option<bool>,
}

/// Something to change about the device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Refresh,
    Wifi(bool),
    Bluetooth(bool),
    Airplane(bool),
    Torch(bool),
    Brightness(f32),
    Volume(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    /// The id of the app it came from, where it says so.
    pub from: String,
    pub title: String,
    pub body: String,
    pub opens: bool,
    /// It may disturb.
    pub urgent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Item {
    Wifi,
    Bluetooth,
    Airplane,
    Dark,
    Themed,
    Dnd,
    Torch,
    Rotate,
    Media(&'static str),
    Light,
    Sound,
    Settings,
    Clear,
    Note(u32),
}

#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Nothing,
    Press,
    Pull,
    Slide(Item),
    Away(u32),
}

pub(super) const SCREENSHOT_NOTE: u32 = u32::MAX - 1;

pub struct Shade {
    screenshot: Option<std::path::PathBuf>,
    pub open: Spring,
    pub notes: Vec<Note>,
    pub(super) hits: Vec<(Rect, Item)>,
    card: Rect, // in its layer
    hold: Hold,
    from: f32,
    /// The volume is shown until then, after a button was pressed.
    pub level_until: f64,
    held: i32,
    again: f64,
}

impl Shade {
    pub fn new() -> Shade {
        Shade {
            open: Spring::new(0.0, 16.0, 0.002),
            notes: vec![],
            screenshot: None,
            hits: vec![],
            card: Rect::default(),
            hold: Hold::Nothing,
            from: 0.0,
            level_until: 0.0,
            held: 0,
            again: 0.0,
        }
    }
}

impl Launcher {
    pub(super) fn shade_wide(&self) -> bool {
        self.w > self.px(700.0)
    }
    /// Where its layer is when it is open.
    pub(super) fn shade_at(&self) -> Rect {
        let (w, st) = (self.px(400.0), self.d.status);
        if self.shade_wide() {
            Rect::new(
                self.w - w - self.px(10.0),
                st + self.px(4.0),
                w,
                self.h - st - self.px(40.0),
            )
        } else {
            Rect::new(0, 0, self.w, self.h - self.px(60.0))
        }
    }

    pub(super) fn draw_shade(&mut self) {
        let at = self.shade_at();
        let wide = self.shade_wide();
        let mut s = std::mem::take(&mut self.layers[Id::Shade as usize].s);
        if (s.w, s.h) != (at.w, at.h) {
            s = Surface::new(at.w, at.h);
        }
        s.clear(s.bounds(), 0);
        let k = self.k;
        let px = |v: f32| (v * k).round() as i32;
        let battery = if wide {
            None
        } else {
            self.battery
                .map(|(n, c)| self.battery_icon(n, c, self.theme.text))
        };
        let t = &self.theme;
        let solid = |c: u32| 0xff00_0000 | c;
        let (ink, dim) = (solid(t.text), solid(t.text_dim));
        let (pad, gap) = (px(16.0), px(8.0));
        let top = if wide {
            px(10.0)
        } else {
            self.d.status + px(8.0)
        };
        let w = at.w - 2 * pad;
        // First how high it gets, then the card, then what is on it.
        let tiles: Vec<(Item, &str, &str, Option<bool>, String)> = {
            let y = &self.system;
            let listed = self
                .cfg
                .all
                .get("tiles")
                .and_then(|v| v.as_array())
                .cloned();
            let wanted = |k: &str| {
                listed
                    .as_ref()
                    .is_none_or(|l| l.iter().any(|v| v.as_str() == Some(k)))
            };
            [
                (
                    "wifi",
                    Item::Wifi,
                    "Wi-Fi",
                    "wifi",
                    y.wifi,
                    y.network.clone(),
                ),
                (
                    "bluetooth",
                    Item::Bluetooth,
                    "Bluetooth",
                    "bluetooth",
                    y.bluetooth,
                    String::new(),
                ),
                (
                    "airplane",
                    Item::Airplane,
                    "Airplane mode",
                    "flight",
                    y.airplane,
                    String::new(),
                ),
                (
                    "dnd",
                    Item::Dnd,
                    "Do not disturb",
                    "do_not_disturb_on",
                    Some(self.cfg.on("dnd")),
                    String::new(),
                ),
                (
                    "torch",
                    Item::Torch,
                    "Torch",
                    "bolt",
                    y.torch,
                    String::new(),
                ),
                (
                    "rotate",
                    Item::Rotate,
                    "Auto-rotate",
                    "screen_rotation",
                    self.rotates.then(|| self.cfg.on("autoRotate")),
                    String::new(),
                ),
                (
                    "dark",
                    Item::Dark,
                    "Dark theme",
                    "dark_mode",
                    Some(t.dark),
                    String::new(),
                ),
                (
                    "themed",
                    Item::Themed,
                    "Themed icons",
                    "palette",
                    Some(self.cfg.on("themedIcons")),
                    String::new(),
                ),
            ]
            .into_iter()
            .filter(|t| wanted(t.0) && (!matches!(t.0, "torch" | "rotate") || t.4.is_some()))
            .map(|(_, i, n, g, on, d)| (i, n, g, on, d))
            .collect()
        };
        let sliders: Vec<(Item, &str, f32)> = [
            (Item::Light, "light_mode", self.system.brightness),
            (Item::Sound, "volume_up", self.system.volume),
        ]
        .into_iter()
        .filter_map(|(i, g, v)| Some((i, g, v?)))
        .collect();
        let rows = tiles.len().div_ceil(2) as i32;
        let fixed = top
            + px(60.0)
            + gap
            + rows * (px(64.0) + gap)
            + sliders.len() as i32 * (px(48.0) + gap)
            + px(34.0)
            + gap
            + px(24.0);
        let fixed = fixed
            + if self.pop.media.is_some() {
                px(72.0) + gap
            } else {
                0
            };
        let note = px(68.0);
        let room = ((at.h - fixed) / (note + px(2.0))).max(0) as usize;
        let shown = self.shade.notes.len().min(room);
        let h = (fixed + shown as i32 * (note + px(2.0))).min(at.h);
        let r = px(28.0) as f32;
        self.shade.card = Rect::new(0, 0, at.w, h);
        s.round_corners(
            self.shade.card,
            [if wide { r } else { 0.0 }, if wide { r } else { 0.0 }, r, r],
            solid(t.container),
        );
        if let Some(g) = battery {
            s.draw(
                &g,
                g.bounds(),
                self.d.bar.right.1 - g.w,
                self.d.bar.middle - g.h / 2,
                1.0,
            );
        }
        let mut hits = vec![];
        let mut y = top;

        let l = self.text.line(
            &self.now,
            if self.now.len() > 5 {
                24.0 * k
            } else {
                32.0 * k
            },
            Weight::Regular,
            w as f32 * 0.48,
        );
        self.text.draw(
            &mut s,
            &l,
            (pad + px(6.0)) as f32,
            (y + px(42.0)) as f32,
            ink,
        );
        let l = self.text.line(
            &self.short_date(),
            13.5 * k,
            Weight::Medium,
            (w - px(68.)) as f32 - l.width,
        );
        self.text.draw(
            &mut s,
            &l,
            (pad + w - px(52.0)) as f32 - l.width,
            (y + px(38.0)) as f32,
            dim,
        );
        let gear = Rect::new(pad + w - px(44.0), y + px(10.0), px(44.0), px(44.0));
        let g = icons::glyph("settings", px(22.0), t.text_dim);
        s.draw(
            &g,
            g.bounds(),
            gear.x + (gear.w - g.w) / 2,
            gear.y + (gear.h - g.h) / 2,
            1.0,
        );
        hits.push((gear, Item::Settings));
        y += px(60.0) + gap;

        let plain = if t.dark {
            t.container_highest
        } else {
            t.surface
        };
        for (i, (item, name, glyph, on, detail)) in tiles.iter().enumerate() {
            let cw = (w - gap) / 2;
            let r = Rect::new(
                pad + i as i32 % 2 * (cw + gap),
                y + i as i32 / 2 * (px(64.0) + gap),
                cw,
                px(64.0),
            );
            let lit = *on == Some(true);
            let (back, ic) = if lit {
                (t.primary, t.on_primary)
            } else {
                (plain, t.text)
            };
            let fade = if on.is_none() { 0.45 } else { 1.0 };
            s.round(
                r,
                if lit { 20.0 * k } else { r.h as f32 / 2.0 },
                solid(back),
            );
            let g = icons::glyph(glyph, px(22.0), ic);
            s.draw(&g, g.bounds(), r.x + px(18.0), r.y + (r.h - g.h) / 2, fade);
            let max = (r.w - px(64.0)) as f32;
            let state = match on {
                None => "Unavailable",
                Some(false) => "Off",
                Some(true) if detail.is_empty() => "On",
                Some(true) => detail,
            };
            let (a, b) = (
                self.text.line(name, 14.0 * k, Weight::Medium, max),
                self.text.line(state, 12.0 * k, Weight::Regular, max),
            );
            self.text.draw(
                &mut s,
                &a,
                (r.x + px(54.0)) as f32,
                (r.y + px(28.0)) as f32,
                color(ic, fade),
            );
            self.text.draw(
                &mut s,
                &b,
                (r.x + px(54.0)) as f32,
                (r.y + px(45.0)) as f32,
                color(ic, 0.8 * fade),
            );
            hits.push((r, *item));
        }
        y += rows * (px(64.0) + gap);
        for (item, glyph, v) in sliders {
            let r = Rect::new(pad, y, w, px(48.0));
            slider(&mut s, r, v, glyph, t, plain, k);
            hits.push((r, item));
            y += px(48.0) + gap;
        }
        if let Some(m) = &self.pop.media {
            let r = Rect::new(pad, y, w, px(72.0));
            s.round(r, 20.0 * k, solid(plain));
            let mut x = r.x + px(16.0);
            if let Some(a) = &m.art {
                let a = a.0.resized(px(52.0), px(52.0));
                s.draw(&a, a.bounds(), r.x + px(10.0), r.y + px(10.0), 1.0);
                x = r.x + px(74.0);
            }
            let max = (r.x + r.w - px(150.0) - x) as f32;
            let (a, b) = (
                self.text.line(&m.title, 14.5 * k, Weight::Medium, max),
                self.text.line(&m.artist, 13.0 * k, Weight::Regular, max),
            );
            self.text.draw(
                &mut s,
                &a,
                x as f32,
                (y + px(if m.artist.is_empty() { 41.0 } else { 32.0 })) as f32,
                ink,
            );
            self.text
                .draw(&mut s, &b, x as f32, (y + px(51.0)) as f32, dim);
            for (i, (glyph, what)) in [
                ("skip_previous", "Previous"),
                (if m.playing { "pause" } else { "play_arrow" }, "PlayPause"),
                ("skip_next", "Next"),
            ]
            .into_iter()
            .enumerate()
            {
                let b = Rect::new(
                    r.x + r.w - px(144.0) + i as i32 * px(46.0),
                    y + px(13.0),
                    px(46.0),
                    px(46.0),
                );
                let g = icons::glyph(glyph, px(if i == 1 { 30.0 } else { 24.0 }), t.text);
                s.draw(
                    &g,
                    g.bounds(),
                    b.x + (b.w - g.w) / 2,
                    b.y + (b.h - g.h) / 2,
                    1.0,
                );
                hits.push((b, Item::Media(what)));
            }
            y += px(72.0) + gap;
        }
        let n = self.shade.notes.len();
        let title = if n == 0 {
            "No notifications".into()
        } else if n > shown {
            format!("Notifications ({shown} of {n})")
        } else {
            "Notifications".into()
        };
        let l = self.text.line(&title, 13.5 * k, Weight::Medium, w as f32);
        self.text.draw(
            &mut s,
            &l,
            (pad + px(6.0)) as f32,
            (y + px(22.0)) as f32,
            dim,
        );
        if n > 0 {
            let l = self
                .text
                .line("Clear all", 13.5 * k, Weight::Medium, w as f32);
            let r = Rect::new(
                pad + w - l.width as i32 - px(20.0),
                y,
                l.width as i32 + px(20.0),
                px(34.0),
            );
            self.text.draw(
                &mut s,
                &l,
                (r.x + px(10.0)) as f32,
                (y + px(22.0)) as f32,
                solid(t.primary),
            );
            hits.push((r, Item::Clear));
        }
        y += px(34.0) + gap;
        for (i, n) in self.shade.notes.iter().take(shown).enumerate() {
            let r = Rect::new(pad, y, w, note);
            let (big, small) = (20.0 * k, 5.0 * k);
            let (a, b) = (
                if i == 0 { big } else { small },
                if i + 1 == shown { big } else { small },
            );
            s.round_corners(r, [a, a, b, b], solid(plain));
            let max = (w - px(32.0)) as f32;
            let one = |t: &str| t.replace('\n', " ");
            let who = self.text.line(&n.app, 11.5 * k, Weight::Medium, max);
            let what = self
                .text
                .line(&one(&n.title), 14.0 * k, Weight::Medium, max);
            let more = self
                .text
                .line(&one(&n.body), 13.0 * k, Weight::Regular, max);
            let x = (r.x + px(16.0)) as f32;
            self.text
                .draw(&mut s, &who, x, (y + px(19.0)) as f32, solid(t.primary));
            self.text.draw(&mut s, &what, x, (y + px(37.0)) as f32, ink);
            self.text.draw(&mut s, &more, x, (y + px(55.0)) as f32, dim);
            hits.push((r, Item::Note(n.id)));
            y += note + px(2.0);
        }
        let bar = Rect::new((at.w - px(36.0)) / 2, h - px(14.0), px(36.0), px(4.0));
        s.round(bar, 2.0 * k, color(t.text_dim, 0.6));
        self.shade.hits = hits;
        self.layers[Id::Shade as usize].s = s;
        self.drew(Id::Shade, Rect::new(0, 0, at.w, at.h));
    }

    /// Draws it again if somebody can see it. Otherwise that waits until it is pulled down.
    pub(super) fn shade_changed(&mut self) {
        if self.shade.open.x > 0.0 {
            self.draw_shade();
        }
    }

    pub fn set_system(&mut self, mut s: System) {
        s.can_sleep |= self.system.can_sleep; // said once, by another service
        if s != self.system {
            // The finger knows better than a report that is already old.
            let held = self.shade.hold;
            let old = std::mem::replace(&mut self.system, s);
            match held {
                Hold::Slide(Item::Light) => self.system.brightness = old.brightness,
                Hold::Slide(_) => self.system.volume = old.volume,
                _ => {}
            }
            if self.front() == Some(settings::PANEL) {
                match self.panel.held {
                    Some((_, _, settings::Control::Brightness)) => {
                        self.system.brightness = old.brightness
                    }
                    Some((_, _, settings::Control::Volume)) => self.system.volume = old.volume,
                    _ => {}
                }
            }
            self.settings_slider(settings::Control::Brightness);
            self.settings_slider(settings::Control::Volume);
            self.shade_changed();
            self.draw_host();
        }
    }

    /// A new notification, or a new text for one that is there.
    pub fn note(&mut self, n: Note) {
        // Other programs' names are kept, so that Settings can offer to silence them.
        if !n.app.is_empty()
            && !matches!(n.from.as_str(), "prefs" | "clock" | "call" | "screenshot")
        {
            let mut known = self.cfg.list("notifiers");
            if !known.contains(&n.app) && known.len() < 100 {
                known.push(n.app.clone());
                known.sort();
                self.cfg.all.insert("notifiers".into(), known.into());
                self.actions.push(Action::Save(vec!["notifiers"]));
            }
            if self.cfg.list("muted").contains(&n.app) {
                return self.actions.push(Action::NoteGone(n.id));
            }
        }
        let new = !self
            .shade
            .notes
            .iter()
            .any(|o| (o.id, &o.title, &o.body) == (n.id, &n.title, &n.body));
        self.shade.notes.retain(|o| o.id != n.id);
        if new {
            self.announce(&n);
        }
        self.shade.notes.insert(0, n);
        self.shade.notes.truncate(50);
        self.notes_changed();
    }
    /// From one of our own apps.
    pub(super) fn local_note(&mut self, app: &str, from: &str, title: &str, body: &str) {
        // Counts down from the top, clear of the ids other programs get.
        let id = self
            .shade
            .notes
            .iter()
            .map(|n| n.id)
            .filter(|i| *i > u32::MAX / 2 && *i < SCREENSHOT_NOTE)
            .min()
            .unwrap_or(u32::MAX - 1)
            - 1;
        self.note(Note {
            id,
            app: app.into(),
            from: from.into(),
            title: title.into(),
            body: body.into(),
            opens: !from.is_empty(),
            urgent: from == "phone",
        });
    }
    #[cfg(any(target_os = "linux", test))]
    pub fn dismiss_screenshot_popup(&mut self) {
        self.pop_gone(SCREENSHOT_NOTE);
    }

    #[cfg(any(target_os = "linux", test))]
    pub fn screenshot_finished(&mut self, result: std::io::Result<std::path::PathBuf>) {
        use std::io::ErrorKind;
        let (title, body) = match result {
            Ok(path) => {
                let body = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                self.shade.screenshot = Some(path);
                ("Screenshot saved", body)
            }
            Err(e) => {
                eprintln!("screenshot: {e}");
                self.shade.screenshot = None;
                let reason = match e.kind() {
                    ErrorKind::PermissionDenied => "The Screenshots folder can't be written to.",
                    ErrorKind::StorageFull => "There is no space left.",
                    _ => "Check that the Pictures folder is writable.",
                };
                ("Couldn't save screenshot", reason.into())
            }
        };
        self.note(Note {
            id: SCREENSHOT_NOTE,
            app: "Screenshots".into(),
            from: "screenshot".into(),
            title: title.into(),
            body,
            opens: self.shade.screenshot.is_some(),
            urgent: false,
        });
    }

    pub fn note_gone(&mut self, id: u32) {
        if id == SCREENSHOT_NOTE {
            self.shade.screenshot = None;
        }
        self.pop_gone(id);
        self.shade.notes.retain(|o| o.id != id);
        self.notes_changed();
    }
    fn notes_changed(&mut self) {
        self.shade_changed();
        self.status_changed();
    }

    /// A finger starts to pull it down.
    pub(super) fn pull_shade(&mut self, y: f32) {
        self.close_over();
        self.hide_keys(true);
        self.page.jump(self.page_now() as f32 * self.w as f32);
        if self.sheet.moving() {
            self.sheet.jump(self.sheet.to);
        }
        self.mode = Mode::Shade;
        self.grip = Grip::None;
        self.shade.hold = Hold::Pull;
        self.draw_shade(); // first: it says how high it is
        self.shade.from = self.shade.open.x - y / self.shade_travel();
        self.actions.push(Action::Change(Change::Refresh));
    }
    fn shade_travel(&self) -> f32 {
        (self.shade.card.h.max(1) + self.shade_at().y) as f32
    }

    pub(super) fn shade_touch(&mut self, what: Touch, x: f32, y: f32, t: f64) {
        let at = self.shade_at();
        let (lx, ly) = (x - at.x as f32, y - at.y as f32);
        match what {
            Touch::Down => {
                (self.down, self.last) = ((x, y), (x, y));
                self.speed.start(t, x, y);
                self.shade.hold = Hold::Press;
                if self.shade.open.moving() {
                    self.shade.open.jump(self.shade.open.x);
                    self.shade.hold = Hold::Pull;
                    self.shade.from = self.shade.open.x - y / self.shade_travel();
                } else if let Some(i @ (Item::Light | Item::Sound)) = self.shade_hit(lx, ly) {
                    self.shade.hold = Hold::Slide(i);
                    self.slide(i, lx);
                }
            }
            Touch::Move => {
                self.speed.add(t, x, y);
                let (dx, dy) = (x - self.down.0, y - self.down.1);
                if self.shade.hold == Hold::Press && dx.hypot(dy) > 12.0 * self.k {
                    let hit = self.shade_hit(self.down.0 - at.x as f32, self.down.1 - at.y as f32);
                    self.shade.hold = match hit {
                        Some(Item::Note(id)) if dx.abs() > dy.abs() => Hold::Away(id),
                        _ => {
                            self.shade.from = self.shade.open.x - y / self.shade_travel();
                            Hold::Pull
                        }
                    };
                }
                match self.shade.hold {
                    Hold::Pull => {
                        let p = (self.shade.from + y / self.shade_travel()).clamp(0.0, 1.0);
                        self.shade.open.jump(p);
                    }
                    Hold::Slide(i) => self.slide(i, lx),
                    _ => {}
                }
            }
            Touch::Up | Touch::Cancel => {
                match std::mem::replace(&mut self.shade.hold, Hold::Nothing) {
                    Hold::Pull => {
                        let (_, vy) = if what == Touch::Cancel {
                            (0.0, 0.0)
                        } else {
                            self.speed.get(t)
                        };
                        let open = if vy.abs() > 450.0 * self.k {
                            vy > 0.0
                        } else {
                            self.shade.open.x > 0.5
                        };
                        self.shade
                            .open
                            .go(open as u8 as f32, vy / self.shade_travel());
                    }
                    Hold::Away(id) if (x - self.down.0).abs() > 80.0 * self.k => {
                        self.actions.push(Action::NoteGone(id));
                        self.note_gone(id);
                    }
                    Hold::Press if what == Touch::Up => match self.shade_hit(lx, ly) {
                        Some(i) => self.press(i),
                        None if !self.shade.card.has(lx, ly) => self.shade.open.go(0.0, 0.0),
                        None => {}
                    },
                    _ => {}
                }
            }
        }
    }

    /// `by` is -1 or 1 when a volume button goes down, and 0 when it is let go.
    pub fn volume_button(&mut self, by: i32, t: f64) {
        self.clock = t;
        self.shade.held = by;
        if by != 0 {
            self.louder(by);
            self.shade.again = t + 0.45;
        }
    }

    fn louder(&mut self, by: i32) {
        let Some(old) = self.system.volume else {
            return;
        };
        // Fifteen steps, as on Android.
        let v = (((old * 15.0).round() + by as f32) / 15.0).clamp(0.0, 1.0);
        self.system.volume = Some(v);
        self.settings_slider(settings::Control::Volume);
        self.actions.push(Action::Change(Change::Volume(v)));
        self.shade.level_until = self.clock + 1.6;
        self.pop.until = 0.0;
        self.sound("audio-volume-change");
        let (w, h, m) = (self.px(300.0), self.px(48.0), self.px(8.0));
        let mut s = Surface::new(w + 2 * m, h + 2 * m);
        s.round(
            s.bounds(),
            self.px(32.0) as f32,
            0xff00_0000 | self.theme.container,
        );
        let plain = if self.theme.dark {
            self.theme.container_highest
        } else {
            self.theme.surface
        };
        slider(
            &mut s,
            Rect::new(m, m, w, h),
            v,
            if v > 0.0 { "volume_up" } else { "volume_off" },
            &self.theme,
            plain,
            self.k,
        );
        self.layers[Id::Level as usize].set(s);
        self.shade_changed();
    }

    /// True while a volume button is held or its bar is still shown.
    pub(super) fn level_tick(&mut self) -> bool {
        if self.shade.held != 0 && self.clock >= self.shade.again {
            self.shade.again = self.clock + 0.09;
            self.louder(self.shade.held);
        }
        self.shade.level_until > self.clock || self.pop.until > self.clock
    }

    pub(super) fn level_put(&self) -> Option<Put> {
        let b = self.layers[Id::Level as usize].s.bounds();
        if let Some(to) = self.popped() {
            return Some(Put {
                id: Id::Level,
                from: b,
                to,
            });
        }
        (self.shade.level_until > self.clock).then(|| Put {
            id: Id::Level,
            from: b,
            to: Rect::new((self.w - b.w) / 2, self.d.status + self.px(8.0), b.w, b.h),
        })
    }

    fn shade_hit(&self, x: f32, y: f32) -> Option<Item> {
        self.shade.hits.iter().find(|h| h.0.has(x, y)).map(|h| h.1)
    }

    fn slide(&mut self, i: Item, x: f32) {
        let Some(&(r, _)) = self.shade.hits.iter().find(|h| h.1 == i) else {
            return;
        };
        let v = ((x - r.x as f32 - r.h as f32 / 2.0) / (r.w - r.h) as f32).clamp(0.0, 1.0);
        let (old, change, glyph) = match i {
            Item::Light => (
                &mut self.system.brightness,
                Change::Brightness(v),
                "light_mode",
            ),
            _ => (&mut self.system.volume, Change::Volume(v), "volume_up"),
        };
        if old.is_some_and(|o| (o - v).abs() < 0.005) {
            return;
        }
        *old = Some(v);
        self.settings_slider(if i == Item::Light {
            settings::Control::Brightness
        } else {
            settings::Control::Volume
        });
        self.actions.push(Action::Change(change));
        let plain = if self.theme.dark {
            self.theme.container_highest
        } else {
            self.theme.surface
        };
        let s = &mut self.layers[Id::Shade as usize].s;
        s.clear(r, 0xff00_0000 | self.theme.container);
        slider(s, r, v, glyph, &self.theme, plain, self.k);
        self.drew(Id::Shade, r);
    }

    fn press(&mut self, i: Item) {
        let mut flip = |v: fn(&mut System) -> &mut Option<bool>, c: fn(bool) -> Change| {
            let s = v(&mut self.system);
            if let Some(on) = *s {
                *s = Some(!on);
                self.actions.push(Action::Change(c(!on)));
            }
        };
        match i {
            Item::Wifi => flip(|s| &mut s.wifi, Change::Wifi),
            Item::Bluetooth => flip(|s| &mut s.bluetooth, Change::Bluetooth),
            Item::Airplane => flip(|s| &mut s.airplane, Change::Airplane),
            Item::Torch => flip(|s| &mut s.torch, Change::Torch),
            Item::Media(what) => self.actions.push(Action::Play(what)),
            Item::Dnd => {
                let on = self.cfg.on("dnd");
                self.cfg.all.insert("dnd".into(), (!on).into());
                self.actions.push(Action::Save(vec!["dnd"]));
            }
            Item::Rotate => {
                let on = self.cfg.on("autoRotate");
                self.cfg.all.insert("autoRotate".into(), (!on).into());
                self.actions
                    .push(Action::Save(vec!["autoRotate", "turned"]));
            }
            Item::Dark | Item::Themed => {
                let k = if i == Item::Dark {
                    "dark"
                } else {
                    "themedIcons"
                };
                let on = self.cfg.on(k);
                self.cfg.all.insert(k.into(), (!on).into());
                self.actions.push(Action::Save(vec![k]));
                self.reload();
            }
            Item::Settings => {
                let at = self.shade_at();
                return self.launch_from("settings", Rect::new(at.x + at.w - 40, at.y + 30, 1, 1));
            }
            Item::Clear => {
                self.shade.screenshot = None;
                for n in std::mem::take(&mut self.shade.notes) {
                    self.actions.push(Action::NoteGone(n.id));
                }
                return self.notes_changed();
            }
            Item::Note(id) => return self.open_note(id),
            Item::Light | Item::Sound => {}
        }
        self.shade_changed();
    }

    pub(super) fn open_note(&mut self, id: u32) {
        let Some(n) = self.shade.notes.iter().find(|n| n.id == id).cloned() else {
            return;
        };
        if id == SCREENSHOT_NOTE {
            let path = self.shade.screenshot.take();
            self.note_gone(id);
            if let Some(path) = path {
                self.shade.open.go(0.0, 0.0);
                self.show("gallery", &path.to_string_lossy());
            }
            return;
        }
        self.note_gone(id);
        if n.opens {
            self.actions.push(Action::NoteOpen(id));
        }
        self.actions.push(Action::NoteGone(id));
        let app = self.apps.iter().find(|a| {
            a.id == n.from || Some(a.id.as_str()) == n.from.strip_prefix("pshellmaterial.")
        });
        match app {
            Some(a) if self.front() != Some(&a.id) => {
                self.launch_from(&a.id.clone(), self.shade_at());
            }
            _ => {
                self.shade.open.go(0.0, 0.0);
                self.shade_changed();
            }
        }
    }

    pub(super) fn shade_put(&self) -> Option<Put> {
        let (at, c) = (self.shade_at(), self.shade.card);
        let y = (at.y as f32 - (1.0 - self.shade.open.x.clamp(0.0, 1.0)) * self.shade_travel())
            .round() as i32;
        let to = Rect::new(at.x, y, at.w, c.h).clip(&Rect::new(0, 0, self.w, self.h));
        (self.shade.open.x > 0.0 && !to.empty()).then_some(Put {
            id: Id::Shade,
            from: Rect::new(0, to.y - y, to.w, to.h),
            to,
        })
    }
}

pub(super) use pshell_kit::pen::slider;
