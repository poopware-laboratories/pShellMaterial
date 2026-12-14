//! Native settings with a cached scrolling layer and a path to advanced QML controls.
use super::*;

pub(super) const PANEL: &str = "@settings";
const PAGES: [(&str, &str, &str, &str); 16] = [
    ("Network", "wifi", "Network", "Wi-Fi, Bluetooth and mobile data"),
    ("Display", "light_mode", "Display", "Brightness, text size and sleep"),
    ("Notifications", "notifications", "Sound and notifications", "Sounds, alerts and Do not disturb"),
    ("Colour", "palette", "Wallpaper and colour", "Background, accent and style"),
    ("Home", "home", "Home screen", "Grid, dock and search bar"),
    ("Icons", "star", "Icons", "Size, shape and icon packs"),
    ("StatusBar", "smartphone", "Status bar", "Clock, battery and signal"),
    ("QuickSettings", "apps", "Quick settings", "Choose tiles for the shade"),
    ("Security", "fingerprint", "Lock screen", "PIN, password and fingerprint"),
    ("Users", "group", "Users", "Accounts on this device"),
    ("Keys", "keyboard", "Keyboard", "Appearance and key size"),
    ("Gestures", "smartphone", "Gestures", "Back edges and navigation pill"),
    ("Language", "language", "Language", "Apps and dates"),
    ("Terminal", "terminal", "Terminal", "Text size, extra keys and updates"),
    ("Android", "android", "Android apps", "Waydroid"),
    ("About", "info", "About this device", "Hardware, software and battery"),
];
const SWITCHES: [(&str, &str); 4] =
    [("dark", "Dark theme"), ("themedIcons", "Themed icons"), ("labels", "App labels"), ("clock24", "24-hour clock")];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Control {
    Page(&'static str),
    Toggle(&'static str),
    Brightness,
    Volume,
    Back,
    Find,
    More(&'static str),
    Cycle(&'static str),
    Tile(&'static str),
    Radio(&'static str),
    Info,
    Cutout,
}
use Control::*;
#[derive(Default)]
pub(super) struct Panel {
    pub(super) hits: Vec<(Rect, Control)>,
    pub(super) held: Option<(i32, Rect, Control)>,
    page: &'static str,
    query: String,
    search: bool,
    list_at: usize,
    viewport: Rect,
    roll: Roll,
    speed: Speed,
    last: f32,
    start: f32,
    dragging: bool,
    saved: f32,
}

struct Row(&'static str, &'static str, String, Control);
fn choices(key: &str) -> &'static [(&'static str, &'static str)] {
    match key {
        "batteryStyle" => &[("pill", "With number"), ("icon", "Icon only"), ("percent", "Percent")],
        "clockPos" => &[("left", "Left"), ("center", "Centre"), ("right", "Right")],
        "backEdge" => &[("both", "Both edges"), ("left", "Left"), ("right", "Right"), ("off", "Off")],
        "iconShape" => {
            &[("circle", "Circle"), ("squircle", "Squircle"), ("rounded", "Rounded"), ("square", "Square"), ("cookie", "Cookie")]
        }
        "style" => {
            &[("tonal", "Tonal"), ("expressive", "Expressive"), ("vibrant", "Vibrant"), ("neutral", "Neutral"), ("mono", "Monochrome")]
        }
        "seed" => &[
            ("#4285f4", "Blue"),
            ("#00897b", "Teal"),
            ("#8e24aa", "Purple"),
            ("#d81b60", "Rose"),
            ("#e37400", "Orange"),
            ("#3c7d3f", "Green"),
        ],
        "kbdHeight" | "fontScale" => {
            &[("0.8", "80%"), ("0.9", "90%"), ("1.0", "100%"), ("1.1", "110%"), ("1.2", "120%"), ("1.3", "130%")]
        }
        "columns" => &[("3", "3"), ("4", "4"), ("5", "5"), ("6", "6")],
        "rows" | "drawerColumns" => &[("3", "3"), ("4", "4"), ("5", "5"), ("6", "6"), ("7", "7")],
        "iconSize" => &[("40", "40 dp"), ("48", "48 dp"), ("56", "56 dp"), ("64", "64 dp"), ("72", "72 dp"), ("76", "76 dp")],
        "statusPad" => &[("8", "8 dp"), ("12", "12 dp"), ("16", "16 dp"), ("20", "20 dp"), ("24", "24 dp"), ("32", "32 dp")],
        "termSize" => &[("10", "10"), ("12", "12"), ("13", "13"), ("14", "14"), ("16", "16"), ("18", "18"), ("20", "20")],
        _ => &[],
    }
}
fn index(c: &Config, key: &str) -> Option<usize> {
    let v = &c.all[key];
    choices(key).iter().position(|(s, _)| v.as_str() == Some(*s) || (v.is_number() && v.as_f64() == s.parse().ok()))
}
impl Launcher {
    pub fn open_settings(&mut self) -> bool {
        self.launch("settings");
        self.front() == Some(PANEL)
    }
    pub(super) fn settings_shortcut(&mut self, page: &'static str) {
        if self.open_settings() {
            self.visit(page);
        }
    }
    fn rows(&self) -> Vec<Row> {
        let c = &self.cfg;
        let toggle = |k, name| Row("check", name, if c.on(k) { "On" } else { "Off" }.into(), Toggle(k));
        let cycle = |k, name| {
            Row(
                "chevron_right",
                name,
                index(c, k).map(|i| choices(k)[i].1.to_string()).unwrap_or_else(|| c.all[k].to_string()),
                Cycle(k),
            )
        };
        let radio = |key, name, enabled: Option<bool>| {
            Row(
                "wifi",
                name,
                match enabled {
                    Some(true) => "On",
                    Some(false) => "Off",
                    None => "Unavailable",
                }
                .into(),
                if enabled.is_some() { Radio(key) } else { Info },
            )
        };
        let mut rows = match self.panel.page {
            "" => {
                let query = self.panel.query.trim().to_lowercase();
                return PAGES
                    .iter()
                    .filter(|(page, _, name, sub)| {
                        let tags = match *page {
                            "StatusBar" => "battery percent number pill seconds time clock notch camera cutout punch hole s10 island",
                            "Home" => "labels apps rows columns date glance",
                            "Display" => "font scale dark theme sleep",
                            "Colour" => "accent material theme background",
                            "Notifications" => "volume mute dnd",
                            "Network" => "wifi cellular internet airplane",
                            "Keys" => "height borders typing",
                            "Gestures" => "swipe pill edges",
                            "Security" => "security unlock",
                            _ => "",
                        };
                        format!("{page} {name} {sub} {tags}").to_lowercase().contains(&query)
                    })
                    .map(|&(p, i, n, s)| Row(i, n, s.into(), Page(p)))
                    .collect();
            }
            "StatusBar" => vec![
                Row("photo_camera", "Camera cutout", cutout::chosen(c).map_or("Moved by hand", |i| cutout::PHONES[i].0).into(), Cutout),
                toggle("cutOutline", "Outline the cutout"),
                cycle("batteryStyle", "Battery"),
                toggle("clock24", "24-hour clock"),
                cycle("clockPos", "Clock position"),
                toggle("clockSeconds", "Show seconds"),
                toggle("showNotifIcons", "Notification icons"),
                cycle("statusPad", "Corner spacing"),
            ],
            "Home" => {
                let mut rows = vec![
                    toggle("labels", "App labels"),
                    toggle("showGlance", "Day and date"),
                    toggle("showSearch", "Search bar"),
                    cycle("rows", "Rows"),
                ];
                if self.w <= self.px(700.) {
                    rows.extend([cycle("columns", "Columns"), cycle("drawerColumns", "Drawer columns")]);
                }
                rows
            }
            "Icons" => vec![
                toggle("themedIcons", "Themed icons"),
                cycle("iconShape", "Shape"),
                cycle("iconSize", "Size"),
                toggle("cropIcons", "Fit icons to shape"),
            ],
            "Colour" => vec![
                toggle("dark", "Dark theme"),
                cycle("seed", "Accent colour"),
                cycle("style", "Colour style"),
                toggle("themedIcons", "Themed icons"),
            ],
            "Display" => vec![
                toggle("dark", "Dark theme"),
                cycle("fontScale", "Text size"),
                Row("smartphone", "Status bar", "Clock, battery and spacing".into(), Page("StatusBar")),
            ],
            "Keys" => vec![cycle("kbdHeight", "Keyboard height"), toggle("kbdBorders", "Key backgrounds")],
            "Gestures" => vec![cycle("backEdge", "Go back"), toggle("pill", "Navigation pill")],
            "Network" => vec![
                radio("wifi", "Wi-Fi", self.system.wifi),
                radio("bluetooth", "Bluetooth", self.system.bluetooth),
                radio("airplane", "Airplane mode", self.system.airplane),
            ],
            "QuickSettings" => [
                ("wifi", "Wi-Fi"),
                ("bluetooth", "Bluetooth"),
                ("airplane", "Airplane mode"),
                ("dark", "Dark theme"),
                ("themed", "Themed icons"),
            ]
            .into_iter()
            .map(|(k, n)| Row("apps", n, if c.list("tiles").iter().any(|v| v == k) { "Shown" } else { "Hidden" }.into(), Tile(k)))
            .collect(),
            "Notifications" => vec![
                toggle("showNotifIcons", "Notification icons"),
                Row("apps", "Quick settings", "Choose visible tiles".into(), Page("QuickSettings")),
            ],
            "Terminal" => vec![
                cycle("termSize", "Text size"),
                toggle("termKeys", "Extra keys"),
                toggle("termColors", "Use theme colours"),
                toggle("termAuto", "Automatic updates"),
            ],
            "About" => vec![
                Row("smartphone", "Display", format!("{} × {} at {}×", self.w, self.h, self.k), Info),
                Row("info", "Architecture", std::env::consts::ARCH.into(), Info),
                Row(
                    "light_mode",
                    "Battery",
                    self.battery
                        .map(|(n, ch)| format!("{n}%{}", if ch { " · Charging" } else { "" }))
                        .unwrap_or_else(|| "Unavailable".into()),
                    Info,
                ),
            ],
            _ => vec![],
        };
        rows.push(Row("settings", "More settings", "Open the full page".into(), More(self.panel.page)));
        rows
    }
    fn visit(&mut self, page: &'static str) {
        if matches!(page, "Language" | "Security" | "Android" | "Users") {
            self.details(page);
            return;
        }
        self.hide_keys(true);
        if self.panel.page.is_empty() {
            self.panel.saved = self.panel.roll.x
        }
        self.panel.page = page;
        self.panel.roll = Roll::default();
        self.draw_settings();
    }
    pub(super) fn settings_back(&mut self) {
        if self.keys.to == Typing::Settings {
            self.hide_keys(false);
            return;
        }
        if !self.panel.page.is_empty() {
            self.panel.page = "";
            self.panel.roll = Roll { x: self.panel.saved, ..Default::default() };
        } else if self.panel.search {
            self.panel.search = false;
            self.panel.query.clear();
            self.panel.roll = Roll::default();
        } else {
            self.stamp_list();
            return self.window_gone(PANEL);
        }
        self.draw_settings();
    }
    pub(super) fn settings_key(&mut self, k: Key) {
        if self.front() != Some(PANEL) {
            return;
        }
        match k {
            Key::Char(c) if self.panel.query.len() < 64 => self.panel.query.push(c),
            Key::Back => {
                self.panel.query.pop();
            }
            Key::Enter => {
                self.hide_keys(false);
                if let [Row(_, _, _, Page(p))] = self.rows().as_slice() {
                    self.visit(p)
                }
                return;
            }
            _ => return,
        }
        self.panel.roll = Roll::default();
        self.draw_settings();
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
        let page = self.panel.page;
        let search = self.panel.search && page.is_empty();
        let home = page.is_empty() && !search;
        let rows = self.rows();
        let k = self.k;
        let dp = |x: f32| (x * k).round() as i32;
        let fs = k * self.cfg.all["fontScale"].as_f64().unwrap_or(1.).clamp(0.8, 1.5) as f32;
        let wide = self.w >= dp(880.);
        let pad = dp(if wide { 32. } else { 16. });
        let gap = dp(12.);
        let width = area.w - 2 * pad;
        let top = area.y;
        let t = &self.theme;
        let solid = |c| 0xff000000 | c;
        let mut list = std::mem::take(&mut self.layers[Id::List as usize].s);
        let s = &mut self.layers[Id::App as usize].s;
        if (s.w, s.h) != (self.w, self.h) {
            *s = Surface::new(self.w, self.h)
        }
        s.clear(area, solid(t.surface));
        let hits = &mut self.panel.hits;
        hits.clear();
        let mut label = |s: &mut Surface, x: i32, y: i32, w: i32, size: f32, word: &str, ink: u32, weight| {
            let line = self.text.line(word, size * fs, weight, w as f32);
            self.text.draw(s, &line, x as f32, y as f32, solid(ink));
        };
        let title = PAGES.iter().find(|p| p.0 == page).map_or("Settings", |p| p.2);
        let mut left = pad;
        if !home {
            let back = Rect::new(pad, top + dp(8.), dp(48.), dp(48.));
            let g = icons::glyph("arrow_back", dp(24.), t.text);
            s.draw(&g, g.bounds(), back.x + dp(8.), back.y + dp(12.), 1.);
            hits.push((back, Back));
            left += back.w;
        }
        if !search {
            label(
                s,
                left,
                top + dp(42.),
                area.w - pad - left - if home { if wide { dp(320.) } else { dp(56.) } } else { 0 },
                if home { 27. } else { 22. },
                title,
                t.text,
                Weight::Medium,
            );
        }
        if home || search {
            let w = if search {
                area.w - pad - left
            } else if wide {
                dp(300.)
            } else {
                dp(48.)
            };
            let r = Rect::new(area.w - pad - w, top + dp(8.), w, dp(48.));
            s.round(r, 24. * k, solid(t.container_high));
            let g = icons::glyph("search", dp(22.), t.text_dim);
            s.draw(&g, g.bounds(), r.x + dp(13.), r.y + dp(13.), 1.);
            if wide || search {
                label(
                    s,
                    r.x + dp(48.),
                    r.y + dp(30.),
                    w - dp(60.),
                    15.,
                    if self.panel.query.is_empty() { "Search settings" } else { &self.panel.query },
                    t.text_dim,
                    Weight::Regular,
                );
            }
            hits.push((r, Find));
        }
        let mut y = top + dp(68.);
        if home || matches!(page, "Display" | "Notifications") {
            let both = home;
            let w = if both { (width - gap) / 2 } else { width };
            if page != "Notifications" {
                hits.push((Rect::new(pad, y, w, dp(48.)), Brightness))
            }
            if page != "Display" {
                hits.push((Rect::new(area.w - pad - w, y, w, dp(48.)), Volume))
            }
            y += dp(60.);
        }
        if home && area.h >= dp(490.) {
            let cols = if wide { 4 } else { 2 };
            let n = if area.h < dp(600.) || (!wide && width < dp(310.)) { cols } else { 4 };
            let chip = (width - (cols - 1) * dp(8.)) / cols;
            for (i, &(key, name)) in SWITCHES.iter().take(n as usize).enumerate() {
                let i = i as i32;
                let r = Rect::new(pad + i % cols * (chip + dp(8.)), y + i / cols * dp(54.), chip, dp(48.));
                let on = self.cfg.on(key);
                let (bg, fg) = if on { (t.primary_container, t.on_primary_container) } else { (t.container_high, t.text_dim) };
                s.round(r, 24. * k, solid(bg));
                let g = icons::glyph(if on { "check" } else { "add" }, dp(18.), fg);
                s.draw(&g, g.bounds(), r.x + dp(12.), r.y + dp(15.), 1.);
                label(s, r.x + dp(36.), r.y + dp(29.), chip - dp(42.), if wide { 15. } else { 13. }, name, fg, Weight::Medium);
                hits.push((r, Toggle(key)));
            }
            y += n / cols * dp(54.) + dp(8.);
        }
        self.panel.list_at = hits.len();
        let viewport = Rect::new(pad, y, width, (area.y + area.h - y - dp(8.)).max(1));
        self.panel.viewport = viewport;
        let total = rows.len();
        let cols = if wide && rows.len() > 4 { 2 } else { 1 };
        let count = rows.len().div_ceil(cols).max(1) as i32;
        let col = (width - gap * (cols as i32 - 1)) / cols as i32;
        let row = (dp(66.).max((49. * fs) as i32)).max((viewport.h / count).min(dp(76.))).min(MAX_SIDE / count);
        let height = (count * row).max(viewport.h);
        self.panel.roll.max = (height - viewport.h) as f32;
        self.panel.roll.x = self.panel.roll.x.clamp(0., self.panel.roll.max);
        // Short lists can be painted straight into the app. Search needs a
        // movable layer because the rising keyboard reduces the visible area.
        let scroll = height > viewport.h || search;
        let (ox,oy) = if scroll {(0,0)} else {(viewport.x,viewport.y)};
        let canvas = if scroll {
            if (list.w,list.h) != (width,height) {list=Surface::new(width,height)}
            list.clear(list.bounds(),solid(t.surface));
            &mut list
        } else { &mut *s };
        if rows.is_empty() {
            label(canvas, dp(12.), dp(42.), width - dp(24.), 16., "No matching settings", t.text_dim, Weight::Regular)
        }
        let arrow = icons::glyph("chevron_right", dp(20.), t.text_dim);
        for (i, Row(icon, name, sub, control)) in rows.into_iter().enumerate() {
            let (ix, iy) = (i as i32 / count, i as i32 % count);
            let (x, y) = (ox + ix * (col + gap), oy + iy * row);
            let r = Rect::new(x, y, col, row - dp(2.));
            let a = if iy == 0 { 20. } else { 4. } * k;
            let b = if iy == count - 1 || i + 1 == total { 20. } else { 4. } * k;
            canvas.round_corners(r, [a, a, b, b], solid(t.container));
            let mid = y + r.h / 2;
            let g = icons::glyph(icon, dp(22.), t.primary);
            canvas.draw(&g, g.bounds(), x + dp(15.), mid - g.h / 2, 1.);
            let switch = matches!(control, Toggle(_) | Radio(_) | Tile(_));
            if switch {
                let on = matches!(sub.as_str(), "On" | "Shown");
                let track = Rect::new(x + col - dp(58.), mid - dp(13.), dp(44.), dp(26.));
                canvas.round(track, 13. * k, solid(if on { t.primary } else { t.container_highest }));
                canvas.round(
                    Rect::new(track.x + dp(if on { 21. } else { 3. }), track.y + dp(3.), dp(20.), dp(20.)),
                    10. * k,
                    solid(if on { t.on_primary } else { t.text_dim }),
                );
            } else if control != Info {
                canvas.draw(&arrow, arrow.bounds(), x + col - dp(33.), mid - arrow.h / 2, 1.)
            }
            let room = col - dp(if switch { 118. } else { 94. });
            label(canvas, x + dp(50.), mid - (2. * fs) as i32, room, 16., name, t.text, Weight::Medium);
            label(canvas, x + dp(50.), mid + (17. * fs) as i32, room, 13., &sub, t.text_dim, Weight::Regular);
            hits.push((Rect::new(viewport.x + x - ox, viewport.y + y - oy, r.w, r.h), control));
        }
        if scroll {
            // Keep an opening snapshot. During search the list is already on its own plane.
            if !search || self.panel.roll.max==0. {
                let start = self.panel.roll.x.round() as i32;
                for i in 0..viewport.h {
                    let dst = ((viewport.y + i) * s.w + pad) as usize;
                    let src = ((start + i) * width) as usize;
                    s.px[dst..dst + width as usize].copy_from_slice(&list.px[src..src + width as usize]);
                }
            }
            self.layers[Id::List as usize].set(list);
        } else {
            self.layers[Id::List as usize].damage.clear();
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
        let (v, g) = if c == Volume { (self.system.volume, "volume_up") } else { (self.system.brightness, "light_mode") };
        let s = &mut self.layers[Id::App as usize].s;
        s.clear(r, 0xff000000 | self.theme.surface);
        if let Some(v) = v {
            shade::slider(s, r, v, g, &self.theme, self.theme.container_highest, self.k);
        } else {
            let msg = if c == Volume { "Volume unavailable" } else { "Brightness unavailable" };
            let line = self.text.line(msg, 16. * self.k, Weight::Regular, r.w as f32);
            self.text.draw(s, &line, r.x as f32, (r.y + r.h * 2 / 3) as f32, 0xff000000 | self.theme.text_dim);
        }
        self.drew(Id::App, r);
    }

    pub(super) fn refresh_network_page(&mut self) {
        if self.panel.page == "Network" {
            self.draw_settings()
        }
    }
    pub(super) fn stamp_list(&mut self) {
        // Keep the visible slice while the whole app shrinks on the way home.
        let Some(p) = self.settings_list() else { return };
        let (lower, upper) = self.layers.split_at_mut(Id::List as usize);
        let s = &mut lower[Id::App as usize].s;
        let list = &upper[0].s;
        for i in 0..p.to.h {
            let src = ((p.from.y + i) * list.w) as usize;
            let dst = ((p.to.y + i) * s.w + p.to.x) as usize;
            s.px[dst..dst + p.to.w as usize].copy_from_slice(&list.px[src..src + p.to.w as usize]);
        }
        self.drew(Id::App, p.to);
    }
    fn list_height(&self) -> i32 {
        let v = self.panel.viewport;
        let bottom = self.h - self.keys.up.x.round() as i32;
        v.h.min(bottom - v.y).max(0)
    }
    pub(super) fn settings_list(&self) -> Option<Put> {
        if self.front() != Some(PANEL) || self.panel.roll.max == 0. {
            return None;
        }
        let v = self.panel.viewport;
        let height = self.list_height();
        let y = (self.panel.roll.x.round() as i32).min(self.layers[Id::List as usize].s.h - height).max(0);
        (height > 0).then_some(Put { id: Id::List, from: Rect::new(0, y, v.w, height), to: Rect::new(v.x, v.y, v.w, height) })
    }
    pub(super) fn settings_tick(&mut self, dt: f32) -> bool {
        if self.front() != Some(PANEL) {
            return false;
        }
        let h = self.list_height();
        let p = &mut self.panel;
        if p.roll.max > 0. || (p.search && p.page.is_empty()) {
            p.roll.max = (self.layers[Id::List as usize].s.h - h).max(0) as f32;
            if p.held.is_none() {
                p.roll.step(dt)
            }
            if p.roll.x <= 0. || p.roll.x >= p.roll.max {
                p.roll.v = 0.;
                p.roll.x = p.roll.x.clamp(0., p.roll.max)
            }
        }
        p.roll.moving()
    }
    fn apply_setting(&mut self, key: &'static str, value: serde_json::Value) {
        self.cfg.all.insert(key.into(), value);
        self.actions.push(Action::Save(vec![key]));
        match key {
            "dark" | "themedIcons" | "seed" | "style" | "iconShape" | "iconSize" | "cropIcons" | "labels" | "showSearch"
            | "showGlance" | "statusPad" | "columns" | "drawerColumns" | "rows" => self.reload(),
            _ => {
                self.status_changed();
                self.draw_settings();
            }
        }
    }
    pub(super) fn settings_touch(&mut self, what: Touch, id: i32, x: f32, y: f32) {
        let p = &mut self.panel;
        if what == Touch::Down && p.held.is_none() {
            let list = p.viewport.has(x, y);
            let dy = if list { p.roll.x.round() as i32 } else { 0 };
            let hit = p.hits.iter().enumerate().find(|(i, (r, _))| (*i >= p.list_at) == list && r.has(x, y + dy as f32));
            p.held =
                hit.map(|(_, &(r, c))| (id, Rect::new(r.x, r.y - dy, r.w, r.h), c)).or_else(|| list.then_some((id, p.viewport, Info)));
            p.dragging = false;
            p.start = y;
            p.last = y;
            p.speed.start(self.clock, x, y);
            p.roll.v = 0.;
        }
        let Some((finger, r, c)) = p.held else { return };
        if id != finger {
            return;
        }
        if matches!(what, Touch::Up | Touch::Cancel) {
            p.held = None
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
            return;
        }
        if p.start >= p.viewport.y as f32 && what == Touch::Move {
            p.speed.add(self.clock, x, y);
            p.dragging |= (p.start - y).abs() > 7. * self.k;
            if p.dragging {
                p.roll.x = (p.roll.x + p.last - y).clamp(0., p.roll.max);
                p.last = y;
            }
        }
        if what != Touch::Up {
            return;
        }
        if p.dragging {
            p.roll.v = if p.roll.max > 0. { -p.speed.get(self.clock).1 } else { 0. };
            return;
        }
        if !r.has(x, y) {
            return;
        }
        match c {
            Toggle(key) => self.apply_setting(key, (!self.cfg.on(key)).into()),
            Tile(key) => {
                let mut tiles = self.cfg.list("tiles");
                if tiles.iter().any(|v| v == key) {
                    tiles.retain(|v| v != key)
                } else {
                    tiles.push(key.into())
                }
                self.apply_setting("tiles", tiles.into());
            }
            Cycle(key) => {
                let values = choices(key);
                let next = index(&self.cfg, key).map_or(0, |i| (i + 1) % values.len());
                let value = values[next].0;
                self.apply_setting(
                    key,
                    if self.cfg.all[key].is_number() { serde_json::from_str(value).unwrap() } else { value.into() },
                );
            }
            Cutout => {
                let next = cutout::chosen(&self.cfg).map_or(0, |i| (i + 1) % cutout::PHONES.len());
                cutout::choose(&mut self.cfg, next);
                self.actions.push(Action::Save(vec!["cutout", "cutX", "cutY", "cutW", "cutH"]));
                self.reload();
            }
            Radio(key) => {
                let (slot, change): (_, fn(bool) -> Change) = match key {
                    "wifi" => (&mut self.system.wifi, Change::Wifi),
                    "bluetooth" => (&mut self.system.bluetooth, Change::Bluetooth),
                    _ => (&mut self.system.airplane, Change::Airplane),
                };
                if let Some(on) = slot {
                    *on = !*on;
                    self.actions.push(Action::Change(change(*on)));
                    self.draw_settings();
                }
            }
            Find => {
                self.panel.search = true;
                self.panel.roll = Roll::default();
                self.show_keys(Typing::Settings);
                self.draw_settings();
            }
            Back => self.settings_back(),
            More(page) => self.details(page),
            Page(page) => self.visit(page),
            _ => {}
        }
    }
}
