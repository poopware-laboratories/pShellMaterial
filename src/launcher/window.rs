//! The app in front of the home screen: how it comes, how it goes, and the strips above and below it.

use super::*;

pub struct Window {
    pub id: String,
    /// It has drawn something itself. Until then the shell shows its icon.
    pub ready: bool,
    from: Rect,
    /// 0: as small as its icon, 1: the whole screen.
    open: Spring,
    /// How far a finger pushed it up, to go home.
    lift: Spring,
    zone: Zone,
}

#[derive(Clone, Copy, PartialEq)]
enum Zone {
    Nothing,
    Bottom,
    Edge,
}

impl Launcher {
    pub fn theme(&self) -> &Theme {
        &self.theme
    }
    /// The strip with the pill, where a swipe up goes home.
    pub(super) fn nav(&self) -> i32 {
        self.px(24.0)
    }

    /// Where apps are, which is less while the keyboard is up.
    pub fn app_area(&self) -> Rect {
        let keys = if self.keys.to == Typing::App { self.keys_height() } else { 0 };
        Rect::new(0, self.d.status, self.w, self.h - self.d.status - keys.max(self.nav()))
    }

    /// The app that is drawn in front, when it is there at all.
    pub fn front(&self) -> Option<&str> {
        self.window.as_ref().map(|w| w.id.as_str())
    }
    pub(super) fn lifted(&self) -> f32 {
        self.window.as_ref().map_or(0.0, |w| if w.zone == Zone::Bottom { w.lift.x } else { 0.0 })
    }
    /// It fills the screen and nothing moves it.
    pub(super) fn settled(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.open.x >= 1.0 && w.open.to >= 1.0 && w.lift.x <= 0.0)
    }

    pub(super) fn launch_from(&mut self, id: &str, from: Rect) {
        self.open_with(id, from, "");
    }

    /// Opens one of our own apps with something to show in it.
    pub fn show(&mut self, id: &str, what: &str) {
        self.open_with(id, Rect::new(self.w / 2, self.h / 2, 1, 1), what);
    }

    /// `what`: something for one of our own apps to show.
    pub(super) fn open_with(&mut self, id: &str, from: Rect, what: &str) {
        let native = self.w >= self.px(280.) && self.h >= self.px(310.);
        self.open_window(id, from, native && matches!(id, "settings" | "calculator" | "clock"));
        if native && self.window.is_some() && !self.native_front() {
            self.own_window(id, what);
        }
    }

    /// Turns a window that was just opened into one of our own apps, if there is one for it.
    fn own_window(&mut self, id: &str, what: &str) {
        let Some(own) = self.host_open(id, what) else { return };
        // It needs no program.
        self.actions.retain(|a| !matches!(a, Action::Launch(_)));
        self.actions.push(Action::Home);
        if let Some(w) = self.window.as_mut() {
            (w.id, w.ready) = (own.into(), true);
        }
        self.host_again();
    }

    pub(super) fn open_window(&mut self, id: &str, from: Rect, native: bool) {
        // These have no icon anywhere.
        let part = |name: &str, glyph: &str| Some(App { id: id.into(), name: name.into(), glyph: glyph.into(), ..Default::default() });
        let made = || match id { "call" => part("Call", "call"), "prefs" => part("Settings", "settings"), "setup" => part("Welcome", "smartphone"), _ => None };
        let Some(mut a) = self.app(id).cloned().or_else(made) else { return };
        self.hide_keys(true);
        if self.settled() {
            self.remember();
        }
        self.close_recents();
        self.host_left();
        self.shade.open.jump(0.0);
        let (cx, cy) = from.middle();
        let i = self.d.icon;
        let from = Rect::new(cx as i32 - i / 2, (cy as i32 - i / 2).max(0), i, i).clip(&Rect::new(0, 0, self.w, self.h));
        // From one app to the next there is no home screen in between.
        let mut open = Spring::new(if self.settled() { 1.0 } else { 0.0 }, 16.0, 0.002);
        open.go(1.0, 0.0);
        self.window = Some(Window { id: id.into(), ready: false, from, open, lift: Spring::new(0.0, 16.0, 0.5), zone: Zone::Nothing });
        if native {
            let win = self.window.as_mut().unwrap();
            win.id = if id=="clock"{timepiece::ID}else if id == "calculator" { calculator::ID } else { settings::PANEL }.into();
            win.ready = true;
            let at = std::mem::take(&mut self.panel.saved);
            self.panel = settings::Panel::default();
            self.panel.roll.x = at;
            self.actions.push(Action::Home);
            if id=="clock"{self.draw_clock();return}
            if id == "calculator" {
                self.draw_calculator();
                return;
            }
            self.actions.push(Action::Change(Change::Refresh));
            self.draw_settings();
            return;
        }
        self.splash(id);
        a.env = self.app_env(id);
        self.actions.push(Action::Launch(a));
    }

    /// What a program should know about the settings here.
    fn app_env(&self, id: &str) -> Vec<(&'static str, String)> {
        let mut out = vec![];
        let lang = self.cfg.str("language");
        if self.cfg.on("themeApps") {
            out.extend(crate::theming::env());
        }
        if !lang.is_empty() {
            out.push(("LANG", lang.to_owned()));
        }
        if id == "poopterm" {
            out.push(("POOPTERM_CONFIG", crate::terminal::config(self.cfg.dir()).to_string_lossy().into_owned()));
        }
        out
    }

    /// What is shown while an app starts: its icon on its background.
    fn splash(&mut self, id: &str) {
        let (w, h) = (self.w, self.h);
        let back = 0xff00_0000 | self.theme.surface;
        if self.layers[Id::App as usize].s.w != w {
            self.layers[Id::App as usize].s = Surface::new(w, h);
        }
        let f = self.face(id);
        let big = f.resized(f.w * 3 / 2, f.h * 3 / 2);
        let s = &mut self.layers[Id::App as usize].s;
        s.clear(Rect::new(0, 0, w, h), back);
        s.draw(&big, big.bounds(), (w - big.w) / 2, (h - big.h) / 2, 1.0);
        self.draw_frame();
        self.drew(Id::App, Rect::new(0, 0, w, h));
    }

    /// The status bar above the app and the strip below it.
    pub(super) fn draw_frame(&mut self) {
        if self.layers[Id::App as usize].s.w != self.w {
            return;
        }
        let (w, h, nav, st) = (self.w, self.h, self.nav(), self.d.status);
        let (back, ink) = (0xff00_0000 | self.theme.surface, 0xff00_0000 | self.theme.text);
        let g = icons::glyph("keyboard", self.px(18.0), self.theme.text_dim);
        let native = self.native_front();
        let s = &mut self.layers[Id::App as usize].s;
        s.clear(Rect::new(0, 0, w, st), back);
        s.clear(Rect::new(0, h - nav, w, nav), back);
        if !native { s.draw(&g, g.bounds(), w - (40.0 * self.k) as i32, h - nav + (nav - g.h) / 2, 0.8); }
        self.draw_pill(Id::App, h - nav, ink);
        self.status_on(Id::App, 0, ink, false);
        self.drew(Id::App, Rect::new(0, 0, w, st));
        self.drew(Id::App, Rect::new(0, h - nav, w, nav));
    }

    pub(super) fn draw_pill(&mut self, on: Id, top: i32, ink: u32) {
        if !self.cfg.on("pill") { return; }
        let (w, h) = (self.px(108.0), self.px(4.0));
        let r = Rect::new((self.w - w) / 2, top + (self.nav() - h) / 2, w, h);
        self.layers[on as usize].s.round(r, h as f32 / 2.0, color(ink, 0.8));
    }

    /// Behind apps that don't fill their place.
    pub fn background(&self) -> u32 {
        0xff00_0000 | self.theme.surface
    }
    /// A text field lost the keyboard. Not our search field.
    pub fn hide_app_keys(&mut self) {
        if self.keys.to == Typing::App {
            self.hide_keys(false);
        }
    }

    pub fn window_ready(&mut self, id: &str) {
        if let Some(w) = self.window.as_mut().filter(|w| w.id == id) {
            w.ready = true;
        }
    }
    /// The app ended by itself.
    pub fn window_gone(&mut self, id: &str) {
        if !id.starts_with('@') {
            self.forget(id);
        }
        if let Some(w) = self.window.as_mut().filter(|w| w.id == id) {
            w.ready = false;
            w.open.go(0.0, 0.0);
            self.hide_keys(true);
        }
    }

    pub(super) fn window_touch(&mut self, what: Touch, x: f32, y: f32, t: f64) {
        let (h, nav, edge) = (self.h as f32, self.nav() as f32, self.edge_width());
        let (w, slop) = (self.w as f32, 12.0 * self.k);
        if what == Touch::Down && y >= h - nav - 4.0 * self.k {
            self.stamp_list();
            self.stamp_host();
        }
        let Some(win) = self.window.as_mut() else { return };
        match what {
            Touch::Down => {
                (self.down, self.last) = ((x, y), (x, y));
                self.speed.start(t, x, y);
                win.zone = if y >= h - nav - 4.0 * self.k || win.lift.x > 0.0 { Zone::Bottom } else if x < edge || x >= w - edge { Zone::Edge } else { Zone::Nothing };
            }
            Touch::Move => {
                self.speed.add(t, x, y);
                let up = self.down.1 - y;
                if win.zone == Zone::Bottom && (up > slop || win.lift.x > 0.0) {
                    win.lift.jump((up - slop).max(0.0));
                    self.hide_keys(true);
                }
            }
            Touch::Up | Touch::Cancel => {
                let (_, vy) = if what == Touch::Cancel { (0.0, 0.0) } else { self.speed.get(t) };
                let dx = x - self.down.0;
                match std::mem::replace(&mut win.zone, Zone::Nothing) {
                    Zone::Bottom if win.lift.x > 0.0 => {
                        let go = if vy.abs() > 450.0 * self.k { vy < 0.0 } else { win.lift.x > h * 0.3 };
                        win.lift.go(if go { h } else { 0.0 }, -vy);
                    }
                    Zone::Bottom if !win.id.starts_with('@') && what == Touch::Up && x > w - 64.0 * self.k => {
                        if self.keys.to == Typing::App { self.hide_keys(false) } else { self.show_keys(Typing::App) }
                    }
                    Zone::Edge if dx.abs() > 40.0 * self.k => {
                        if win.id == settings::PANEL { self.settings_back(); } else if win.id == calculator::ID || win.id == timepiece::ID { win.open.go(0.0,0.0) } else if win.id.starts_with('@') { self.host_back() } else if self.keys.to == Typing::App { self.hide_keys(false) } else { self.actions.push(Action::Back) }
                    }
                    _ => {}
                }
            }
        }
    }

    pub(super) fn at_edge(&self, x:f32) -> bool {
        let side=self.cfg.str("backEdge");
        (x<self.edge_width() && matches!(side,"both"|"left")) ||
            (x>=self.w as f32-self.edge_width() && matches!(side,"both"|"right"))
    }

    pub(super) fn edge_width(&self) -> f32 {
        14.0 * self.k
    }

    /// An app on its way out is out as soon as the next finger comes: that one is for home.
    pub(super) fn window_leaves(&mut self) {
        let h = self.h as f32;
        if self.window.as_ref().is_some_and(|w| w.open.to == 0.0 || w.lift.to == h && w.lift.moving()) {
            self.remember();
            self.hide_keys(true);
            self.host_left();
            self.window = None;
            self.actions.push(Action::Home);
        }
    }

    /// Up and away, as if a finger had done it.
    pub(super) fn leave_window(&mut self) {
        let h = self.h as f32;
        self.stamp_list();
        self.stamp_host();
        self.hide_keys(true);
        if let Some(w) = self.window.as_mut() {
            w.lift.go(h, 0.0);
        }
    }

    pub(super) fn window_tick(&mut self, dt: f32) -> bool {
        let h = self.h as f32;
        let Some(w) = self.window.as_mut() else { return false };
        let was = w.open.x;
        w.open.step(dt);
        w.lift.step(dt);
        let moving = w.open.moving() || w.lift.moving();
        if w.open.to == 0.0 && !w.open.moving() || w.lift.to == h && !w.lift.moving() {
            self.remember();
            self.hide_keys(true);
            self.host_left();
            self.window = None;
            self.actions.push(Action::Home);
        } else if was < 1.0 && w.open.x == 1.0 {
            // Below the app, everything is as home should be when it comes back.
            self.sheet.jump(0.0);
            self.close_over();
            self.clear_query();
            (self.roll.x, self.roll.v, self.roll.to) = (0.0, 0.0, None);
            if self.stamped {
                self.draw_sheet();
            }
        }
        moving
    }

    /// The app on its way in or out, over at most two layers of home.
    pub(super) fn window_put(&self) -> Option<Put> {
        let w = self.window.as_ref()?;
        let up = w.lift.x.round().clamp(0.0, self.h as f32) as i32;
        let p = w.open.x.clamp(0.0, 1.0);
        let mid = |a: i32, b: i32| (a as f32 + (b - a) as f32 * p).round() as i32;
        let r = Rect::new(mid(w.from.x, 0), mid(w.from.y, 0), mid(w.from.w, self.w), mid(w.from.h, self.h - up));
        let r = Rect::new(r.x, r.y, r.w, r.h.min(self.h - up - r.y));
        (!r.empty()).then_some(Put { id: Id::App, from: Rect::new(r.x, r.y + up, r.w, r.h), to: r })
    }
}
