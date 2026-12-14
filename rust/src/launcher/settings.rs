//! Tablet overview. The existing Settings client owns the detailed pages.
use super::*;

pub(super) const PANEL: &str = "@settings";
const PAGES: [(&str, &str, &str, &str); 16] = [
    (
        "Network",
        "wifi",
        "Network",
        "Wi-Fi, Bluetooth and mobile data",
    ),
    (
        "Display",
        "light_mode",
        "Display",
        "Brightness, text size and sleep",
    ),
    (
        "Notifications",
        "notifications",
        "Sound and notifications",
        "Sounds, alerts and Do not disturb",
    ),
    (
        "Colour",
        "palette",
        "Wallpaper and colour",
        "Background, accent and style",
    ),
    ("Home", "home", "Home screen", "Grid, dock and search bar"),
    ("Icons", "star", "Icons", "Size, shape and icon packs"),
    (
        "StatusBar",
        "smartphone",
        "Status bar",
        "Clock, battery and signal",
    ),
    (
        "QuickSettings",
        "apps",
        "Quick settings",
        "Choose tiles for the shade",
    ),
    (
        "Security",
        "fingerprint",
        "Lock screen",
        "PIN, password and fingerprint",
    ),
    ("Users", "group", "Users", "Accounts on this device"),
    ("Keys", "keyboard", "Keyboard", "Appearance and key size"),
    (
        "Gestures",
        "smartphone",
        "Gestures",
        "Back edges and navigation pill",
    ),
    ("Language", "language", "Language", "Apps and dates"),
    (
        "Terminal",
        "terminal",
        "Terminal",
        "Text size, extra keys and updates",
    ),
    ("Android", "android", "Android apps", "Waydroid"),
    (
        "About",
        "info",
        "About this device",
        "Hardware, software and battery",
    ),
];
const SWITCHES: [(&str, &str); 4] = [
    ("dark", "Dark theme"),
    ("themedIcons", "Themed icons"),
    ("labels", "App labels"),
    ("clock24", "24-hour clock"),
];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Control {
    Page(&'static str),
    Toggle(&'static str),
    Brightness,
    Volume,
}
use Control::*;

#[derive(Default)]
pub(super) struct Panel {
    pub(super) hits: Vec<(Rect, Control)>,
    pub(super) held: Option<(i32, Rect, Control)>,
}

impl Launcher {
    pub fn open_settings(&mut self) -> bool {
        self.launch("settings");
        self.front() == Some(PANEL)
    }

    pub(super) fn tablet_settings(&self) -> bool {
        self.w >= self.px(960.)
            && self.h - self.d.status - self.nav() >= self.px(660.)
            && self
                .cfg
                .all
                .get("fontScale")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.)
                <= 1.2
    }

    pub(super) fn details(&mut self, page: &'static str) {
        // Both a running client and a newly started one consume this one-shot request.
        self.cfg.all.insert("settingsPage".into(), page.into());
        self.actions.push(Action::Save(vec!["settingsPage"]));
        self.open_window("settings", Rect::new(self.w / 2, self.h / 2, 1, 1), false);
    }

    pub(super) fn draw_settings(&mut self) {
        if self.front() != Some(PANEL) {
            return;
        }
        let area = self.app_area();
        let k = self.k;
        let dp = |x: f32| (x * k).round() as i32;
        let fs = k * self
            .cfg
            .all
            .get("fontScale")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.)
            .clamp(0.8, 1.2) as f32;
        let solid = |v| 0xff000000 | v;
        let t = &self.theme;
        let s = &mut self.layers[Id::App as usize].s;
        if (s.w, s.h) != (self.w, self.h) {
            *s = Surface::new(self.w, self.h)
        }
        s.clear(area, solid(t.surface));
        let hits = &mut self.panel.hits;
        hits.clear();
        let pad = dp(32.);
        let width = area.w - 2 * pad;
        let top = area.y;
        let mut label =
            |s: &mut Surface, x: i32, y: i32, w: i32, size: f32, word: &str, ink: u32, weight| {
                let line = self.text.line(word, size * fs, weight, w as f32);
                self.text.draw(s, &line, x as f32, y as f32, solid(ink));
            };
        label(
            s,
            pad,
            top + dp(45.),
            width / 2,
            30.,
            "Settings",
            t.text,
            Weight::Medium,
        );
        let search = Rect::new(area.w - pad - dp(300.), top + dp(10.), dp(300.), dp(48.));
        s.round(search, dp(24.) as f32, solid(t.container_high));
        let glyph = icons::glyph("search", dp(22.), t.text_dim);
        s.draw(
            &glyph,
            glyph.bounds(),
            search.x + dp(18.),
            search.y + dp(13.),
            1.,
        );
        label(
            s,
            search.x + dp(54.),
            search.y + dp(30.),
            dp(230.),
            16.,
            "Search all settings",
            t.text_dim,
            Weight::Regular,
        );
        hits.push((search, Page("Search")));
        let gap = dp(16.);
        let col = (width - gap) / 2;
        for (i, c) in [Brightness, Volume].into_iter().enumerate() {
            let r = Rect::new(pad + i as i32 * (col + gap), top + dp(76.), col, dp(48.));
            hits.push((r, c));
        }
        let chip = (width - 3 * dp(8.)) / 4;
        for (i, (key, name)) in SWITCHES.iter().enumerate() {
            let r = Rect::new(
                pad + i as i32 * (chip + dp(8.)),
                top + dp(138.),
                chip,
                dp(48.),
            );
            let on = self.cfg.on(key);
            let (bg, fg) = if on {
                (t.primary_container, t.on_primary_container)
            } else {
                (t.container_high, t.text_dim)
            };
            s.round(r, dp(24.) as f32, solid(bg));
            let g = icons::glyph(if on { "check" } else { "add" }, dp(20.), fg);
            s.draw(&g, g.bounds(), r.x + dp(16.), r.y + dp(14.), 1.);
            label(
                s,
                r.x + dp(46.),
                r.y + dp(30.),
                chip - dp(56.),
                15.,
                name,
                fg,
                Weight::Medium,
            );
            hits.push((r, Toggle(key)));
        }
        let row = (area.h - dp(224.)) / 8;
        for (i, &(page, icon, title, sub)) in PAGES.iter().enumerate() {
            let x = pad + (i / 8) as i32 * (col + gap);
            let y = top + dp(208.) + (i % 8) as i32 * row;
            let r = Rect::new(x, y, col, row - dp(2.));
            let a = if i % 8 == 0 { 20. } else { 4. };
            let b = if i % 8 == 7 { 20. } else { 4. };
            s.round_corners(r, [a * k, a * k, b * k, b * k], solid(t.container));
            let mid = y + r.h / 2;
            let g = icons::glyph(icon, dp(24.), t.primary);
            s.draw(&g, g.bounds(), x + dp(20.), mid - g.h / 2, 1.);
            let arrow = icons::glyph("chevron_right", dp(18.), t.text_dim);
            s.draw(
                &arrow,
                arrow.bounds(),
                x + col - dp(36.),
                mid - arrow.h / 2,
                1.,
            );
            label(
                s,
                x + dp(62.),
                mid - dp(2.),
                col - dp(110.),
                17.,
                title,
                t.text,
                Weight::Medium,
            );
            label(
                s,
                x + dp(62.),
                mid + dp(18.),
                col - dp(110.),
                13.,
                sub,
                t.text_dim,
                Weight::Regular,
            );
            hits.push((r, Page(page)));
        }
        self.drew(Id::App, area);
        self.draw_frame();
        self.settings_slider(Brightness);
        self.settings_slider(Volume);
    }

    pub(super) fn settings_slider(&mut self, c: Control) {
        if self.front() != Some(PANEL) {
            return;
        }
        let Some(&(r, _)) = self.panel.hits.iter().find(|h| h.1 == c) else {
            return;
        };
        let (v, g) = if c == Volume {
            (self.system.volume, "volume_up")
        } else {
            (self.system.brightness, "light_mode")
        };
        let s = &mut self.layers[Id::App as usize].s;
        s.clear(r, 0xff000000 | self.theme.surface);
        if let Some(v) = v {
            shade::slider(
                s,
                r,
                v,
                g,
                &self.theme,
                self.theme.container_highest,
                self.k,
            );
        } else {
            let msg = if c == Volume {
                "Volume unavailable"
            } else {
                "Brightness unavailable"
            };
            let line = self
                .text
                .line(msg, 16. * self.k, Weight::Regular, r.w as f32);
            self.text.draw(
                s,
                &line,
                r.x as f32,
                (r.y + r.h * 2 / 3) as f32,
                0xff000000 | self.theme.text_dim,
            );
        }
        self.drew(Id::App, r);
    }

    pub(super) fn settings_touch(&mut self, what: Touch, id: i32, x: f32, y: f32) {
        if what == Touch::Down && self.panel.held.is_none() {
            self.panel.held = self
                .panel
                .hits
                .iter()
                .find(|(r, _)| r.has(x, y))
                .map(|&(r, c)| (id, r, c));
        }
        let Some((finger, r, c)) = self.panel.held else {
            return;
        };
        if id != finger {
            return;
        }
        if matches!(what, Touch::Up | Touch::Cancel) {
            self.panel.held = None
        }
        if what == Touch::Cancel {
            return;
        }
        if matches!(c, Brightness | Volume) {
            let v = ((x - r.x as f32 - r.h as f32 / 2.) / (r.w - r.h) as f32).clamp(0., 1.);
            let (slot, change) = if c == Volume {
                (&mut self.system.volume, Change::Volume(v))
            } else {
                (&mut self.system.brightness, Change::Brightness(v))
            };
            if slot.is_some_and(|old| (old - v).abs() > 0.001) {
                *slot = Some(v);
                self.actions.push(Action::Change(change));
                self.settings_slider(c);
            }
        } else if what == Touch::Up && r.has(x, y) {
            match c {
                Toggle(key) => {
                    self.cfg.all.insert(key.into(), (!self.cfg.on(key)).into());
                    self.actions.push(Action::Save(vec![key]));
                    self.reload();
                }
                Page(page) => self.details(page),
                _ => {}
            }
        }
    }
}
