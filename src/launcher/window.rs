// SPDX-License-Identifier: AGPL-3.0-or-later
//! The app in front of the home screen: how it comes, how it goes, and the strips above and below it.

use super::*;
use crate::draw::surface::{over, scale};

pub struct Window {
    pub id: String,
    /// It has drawn something itself. Until then the shell shows its icon.
    pub ready: bool,
    /// The middle of it on the screen.
    pub(super) x: Spring,
    pub(super) y: Spring,
    /// 0: as small as an icon, 1: the whole screen.
    pub(super) z: Spring,
    /// On its way out.
    leaving: bool,
    zone: Zone,
    since: f64,
    /// The icon it comes from or goes to, if there is one.
    face: Option<Surface>,
}

#[derive(Clone, Copy, PartialEq)]
enum Zone {
    Nothing,
    Bottom,
    Edge,
}

/// While an app is a card, its corners are cut off the layer. This is what was there.
#[derive(Default)]
pub(super) struct Card {
    cut: Option<Surface>,
    /// A quarter of its size, for when it is smaller than the display can make it.
    pub(super) quarter: Option<Surface>,
    /// Which half of the small layer is on the screen, and how much of it.
    side: usize,
    used: [Rect; 2],
}

/// Below this the processor draws the card. Displays read the whole picture for a small one too, and the Xoom's
/// memory is too slow for that from here on.
const SMALL: f32 = 0.42;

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
        if self.desk.on {
            return self.desk_area();
        }
        let keys = if self.keys.to == Typing::App {
            self.keys_height()
        } else {
            0
        };
        Rect::new(
            0,
            self.d.status,
            self.w,
            self.h - self.d.status - keys.max(self.nav()),
        )
    }

    /// The app that is drawn in front, when it is there at all.
    pub fn front(&self) -> Option<&str> {
        self.window.as_ref().map(|w| w.id.as_str())
    }
    /// How far a finger has pulled it up.
    pub(super) fn lifted(&self) -> f32 {
        self.window.as_ref().map_or(0.0, |w| {
            if w.zone == Zone::Bottom && w.z.x < 1.0 {
                self.down.1 - self.last.1
            } else {
                0.0
            }
        })
    }
    /// It fills the screen and nothing moves it.
    pub(super) fn settled(&self) -> bool {
        self.window
            .as_ref()
            .is_some_and(|w| w.z.x == 1.0 && !w.z.moving() && !w.x.moving() && !w.y.moving())
    }
    /// The app is a picture that moves, so nothing new is drawn on it.
    pub fn moves(&self) -> bool {
        self.card.cut.is_some()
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
        // On a tablet, Settings is its list beside a page.
        let (id, what) = if id == "settings" && self.two_panes() {
            ("prefs", if what.is_empty() { "Network" } else { what })
        } else {
            (id, what)
        };
        let native = self.w >= self.px(280.) && self.h >= self.px(310.);
        self.open_window(
            id,
            from,
            native && matches!(id, "settings" | "calculator" | "clock"),
        );
        if native && self.window.is_some() && !self.native_front() {
            self.own_window(id, what);
        }
    }

    /// Turns a window that was just opened into one of our own apps, if there is one for it.
    fn own_window(&mut self, id: &str, what: &str) {
        let Some(own) = self.host_open(id, what) else {
            return;
        };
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
        let part = |name: &str, glyph: &str| {
            Some(App {
                id: id.into(),
                name: name.into(),
                glyph: glyph.into(),
                ..Default::default()
            })
        };
        let made = || match id {
            "call" => part("Call", "call"),
            "prefs" => part("Settings", "settings"),
            "setup" => part("Welcome", "smartphone"),
            _ => None,
        };
        let Some(mut a) = self.app(id).cloned().or_else(made) else {
            return;
        };
        self.hide_keys(true);
        if self.settled() {
            self.remember();
        }
        // From the list of recent apps it grows out of its picture there.
        let card = self
            .recents
            .on
            .then(|| {
                self.recents
                    .list
                    .iter()
                    .find(|r| r.0.trim_start_matches('@') == id || r.0 == id)
                    .map(|r| r.1.clone())
            })
            .flatten();
        let from0 = from;
        self.close_recents();
        self.host_left();
        self.shade.open.jump(0.0);
        let (cx, cy) = from.middle();
        let i = self.d.icon;
        let from = Rect::new(cx as i32 - i / 2, (cy as i32 - i / 2).max(0), i, i)
            .clip(&Rect::new(0, 0, self.w, self.h));
        // From one app to the next there is no home screen in between.
        let (z, at) = if self.settled() {
            (1.0, (self.w as f32 / 2.0, self.h as f32 / 2.0))
        } else if card.is_some() {
            (self.card_z(from0), from0.middle())
        } else {
            (0.0, from.middle())
        };
        self.uncut();
        self.card.quarter = None;
        let (mut x, mut y, mut open) = (
            Spring::new(at.0, 17.0, 0.5),
            Spring::new(at.1, 17.0, 0.5),
            Spring::new(z, 14.0, 0.002),
        );
        x.go(self.w as f32 / 2.0, 0.0);
        y.go(self.h as f32 / 2.0, 0.0);
        open.go(1.0, 0.0);
        let face = (card.is_none() && from0.w > 1).then(|| self.face(id));
        self.window = Some(Window {
            id: id.into(),
            ready: false,
            x,
            y,
            z: open,
            leaving: false,
            zone: Zone::Nothing,
            since: 0.0,
            face,
        });
        if native {
            let win = self.window.as_mut().unwrap();
            win.id = if id == "clock" {
                timepiece::ID
            } else if id == "calculator" {
                calculator::ID
            } else {
                settings::PANEL
            }
            .into();
            win.ready = true;
            let at = std::mem::take(&mut self.panel.saved);
            self.panel = settings::Panel::default();
            self.panel.roll.x = at;
            self.actions.push(Action::Home);
            if id == "clock" {
                self.draw_clock();
                return;
            }
            if id == "calculator" {
                self.draw_calculator();
                return;
            }
            self.actions.push(Action::Change(Change::Refresh));
            self.draw_settings();
            return;
        }
        self.splash(id, card);
        a.env = self.app_env(id);
        self.actions.push(Action::Launch(a));
    }

    /// What a program should know about the settings here.
    pub(super) fn app_env(&self, id: &str) -> Vec<(&'static str, String)> {
        let mut out = vec![];
        let lang = self.cfg.str("language");
        if self.cfg.on("themeApps") {
            out.extend(crate::apps::theming::env());
        }
        if !lang.is_empty() {
            out.push(("LANG", lang.to_owned()));
        }
        if id == "poopterm" {
            out.push((
                "POOPTERM_CONFIG",
                crate::apps::terminal::config(self.cfg.dir())
                    .to_string_lossy()
                    .into_owned(),
            ));
        }
        out
    }

    /// What is shown while an app starts: its icon on its background.
    fn splash(&mut self, id: &str, card: Option<Surface>) {
        let (w, h) = (self.w, self.h);
        let back = 0xff00_0000 | self.theme.surface;
        if (
            self.layers[Id::App as usize].s.w,
            self.layers[Id::App as usize].s.h,
        ) != (w, h)
        {
            self.layers[Id::App as usize].s = Surface::new(w, h);
        }
        if let Some(c) = card {
            let s = &mut self.layers[Id::App as usize].s;
            s.stretch(&c, c.bounds(), Rect::new(0, 0, w, h));
            self.draw_frame();
            return self.drew(Id::App, Rect::new(0, 0, w, h));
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
        // The desktop fills the whole screen itself.
        if self.desk.on && self.window.is_none() {
            return;
        }
        if (
            self.layers[Id::App as usize].s.w,
            self.layers[Id::App as usize].s.h,
        ) != (self.w, self.h)
            || self.moves()
        {
            return;
        }
        let (w, h, nav, st) = (self.w, self.h, self.nav(), self.d.status);
        let (back, ink) = (
            0xff00_0000 | self.theme.surface,
            0xff00_0000 | self.theme.text,
        );
        let g = icons::glyph("keyboard", self.px(18.0), self.theme.text_dim);
        let native = self.native_front();
        let s = &mut self.layers[Id::App as usize].s;
        s.clear(Rect::new(0, 0, w, st), back);
        s.clear(Rect::new(0, h - nav, w, nav), back);
        if !native {
            s.draw(
                &g,
                g.bounds(),
                w - (40.0 * self.k) as i32,
                h - nav + (nav - g.h) / 2,
                0.8,
            );
        }
        self.draw_pill(Id::App, h - nav, ink);
        self.status_on(Id::App, 0, ink, false);
        self.drew(Id::App, Rect::new(0, 0, w, st));
        self.drew(Id::App, Rect::new(0, h - nav, w, nav));
    }

    pub(super) fn draw_pill(&mut self, on: Id, top: i32, ink: u32) {
        if !self.cfg.on("pill") {
            return;
        }
        let (w, h) = (self.px(108.0), self.px(4.0));
        let r = Rect::new((self.w - w) / 2, top + (self.nav() - h) / 2, w, h);
        self.layers[on as usize]
            .s
            .round(r, h as f32 / 2.0, color(ink, 0.8));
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
            self.leave_window();
        }
    }

    /// Where an app's icon is on the home screen that will be seen when it is gone.
    fn icon_place(&self, id: &str) -> Option<Rect> {
        let id = id.trim_start_matches('@');
        let i = self.d.icon;
        if let Some(n) = self.dock().iter().position(|d| d == id) {
            let r = self.dock_cell(n);
            return Some(Rect::new(r.x + (r.w - i) / 2, r.y + self.px(8.0), i, i));
        }
        let page = self.page_now();
        let holds = |p: &str| {
            p == id
                || self
                    .cfg
                    .folder(p)
                    .is_some_and(|f| f.1.iter().any(|a| a == id))
        };
        let (_, p) = self
            .placed
            .iter()
            .find(|(p, at)| at.page == page && holds(p))?;
        let c = self.cell(*p);
        Some(Rect::new(
            c.x + (c.w - i) / 2,
            self.d.pages.y + self.icon_top(c),
            i,
            i,
        ))
    }

    /// The size that shows as a picture this wide.
    pub(super) fn card_z(&self, r: Rect) -> f32 {
        let i = self.d.icon as f32;
        ((r.w as f32 - i) / (self.w as f32 - i)).clamp(0.0, 1.0)
    }
    /// Where the app is on the screen, with parts of pixels.
    fn card_rect(&self, x: f32, y: f32, z: f32) -> [f32; 4] {
        let i = self.d.icon as f32;
        let w = i + (self.w as f32 - i) * z;
        // The shape of the screen, until it gets close to the icon.
        let like = w * self.h as f32 / self.w as f32;
        let h = if z >= SMALL {
            like
        } else {
            i + (like - i) * z / SMALL
        };
        [x - w / 2.0, y - h / 2.0, w, h]
    }
    /// The part of the app that is seen at this shape: near its icon it is as wide as high.
    fn card_part(&self, w: f32, h: f32) -> [f32; 4] {
        let (sw, sh) = (self.w as f32, self.h as f32);
        let k = (w / sw).max(h / sh);
        let (pw, ph) = ((w / k).min(sw), (h / k).min(sh));
        [(sw - pw) / 2.0, (sh - ph) / 2.0, pw, ph]
    }

    /// Makes a card of the app: round corners, and a small copy for when it gets small.
    pub(super) fn cut(&mut self) {
        if self.card.cut.is_some() {
            return;
        }
        let r = self.px(34.0);
        let a = &mut self.layers[Id::App as usize];
        let (w, h) = (a.s.w, a.s.h);
        if (w, h) != (self.w, self.h) || 2 * r > w.min(h) {
            return;
        }
        let mut kept = Surface::new(2 * r, 2 * r);
        self.card.quarter = Some(a.s.shrunk(w / 4, h / 4));
        for (x, kx) in [(0, 0), (w - r, r)] {
            for (y, ky) in [(0, 0), (h - r, r)] {
                kept.draw(&a.s, Rect::new(x, y, r, r), kx, ky, 1.0);
                a.touch(Rect::new(x, y, r, r));
            }
        }
        a.s.cut_corners(Rect::new(0, 0, w, h), r as f32);
        self.card.cut = Some(kept);
    }
    /// The whole picture again.
    pub(super) fn uncut(&mut self) {
        let Some(kept) = self.card.cut.take() else {
            return;
        };
        let r = kept.w / 2;
        let a = &mut self.layers[Id::App as usize];
        let (w, h) = (a.s.w, a.s.h);
        if 2 * r > w.min(h) {
            return;
        }
        for (x, kx) in [(0, 0), (w - r, r)] {
            for (y, ky) in [(0, 0), (h - r, r)] {
                a.s.draw(&kept, Rect::new(kx, ky, r, r), x, y, 1.0);
                a.touch(Rect::new(x, y, r, r));
            }
        }
    }

    pub(super) fn window_touch(&mut self, what: Touch, x: f32, y: f32, t: f64) {
        let (h, nav, edge) = (self.h as f32, self.nav() as f32, self.edge_width());
        let (w, slop) = (self.w as f32, 10.0 * self.k);
        if what == Touch::Down && y >= h - nav - 4.0 * self.k {
            self.stamp_list();
            self.stamp_host();
        }
        let Some(win) = self.window.as_mut() else {
            return;
        };
        match what {
            Touch::Down => {
                (self.down, self.last) = ((x, y), (x, y));
                self.speed.start(t, x, y);
                win.since = t;
                win.zone = if y >= h - nav - 4.0 * self.k || win.z.x < 1.0 {
                    Zone::Bottom
                } else if x < edge || x >= w - edge {
                    Zone::Edge
                } else {
                    Zone::Nothing
                };
            }
            Touch::Move => {
                self.speed.add(t, x, y);
                self.last = (x, y);
                let (dx, up) = (x - self.down.0, self.down.1 - y);
                if win.zone == Zone::Bottom && (up.max(dx.abs()) > slop || win.z.x < 1.0) {
                    let up = (up - slop).max(0.0);
                    // Smaller the further it goes, and always under the finger.
                    win.z.jump(
                        (1.0 - 0.8 * up / h)
                            .max(0.34)
                            .min(1.0 - 0.1 * (dx.abs() / (0.12 * w)).min(1.0)),
                    );
                    win.x.jump(w / 2.0 + dx * 0.85);
                    win.y.jump(h / 2.0 - up * 0.3);
                    self.hide_keys(true);
                    self.cut();
                }
            }
            Touch::Up | Touch::Cancel => {
                let (vx, vy) = if what == Touch::Cancel {
                    (0.0, 0.0)
                } else {
                    self.speed.get(t)
                };
                let (dx, up) = (x - self.down.0, self.down.1 - y);
                let fast = 450.0 * self.k;
                match std::mem::replace(&mut win.zone, Zone::Nothing) {
                    Zone::Bottom if win.z.x < 1.0 => {
                        let (sx, sy) = (vx * 0.85, vy * 0.45);
                        if what == Touch::Cancel || vy > fast {
                            self.stay(sx, sy);
                        } else if vy < -fast && -vy > vx.abs() {
                            self.leave_with(sx, sy);
                        } else if dx.abs() > up && (dx.abs() > w * 0.2 || vx.abs() > fast) {
                            if !self.other_app(dx > 0.0) {
                                self.stay(sx, sy);
                            }
                        } else if up > 70.0 * self.k {
                            // Slowly, or stopped on the way: the recent apps.
                            self.open_recents();
                        } else {
                            self.stay(sx, sy);
                        }
                    }
                    Zone::Bottom
                        if !win.id.starts_with('@')
                            && what == Touch::Up
                            && x > w - 64.0 * self.k =>
                    {
                        if self.keys.to == Typing::App {
                            self.hide_keys(false)
                        } else {
                            self.show_keys(Typing::App)
                        }
                    }
                    Zone::Bottom if what == Touch::Up && (x - w / 2.0).abs() < 80.0 * self.k => {
                        self.teach()
                    }
                    Zone::Edge if dx.abs() > 40.0 * self.k => {
                        if win.id == settings::PANEL {
                            self.settings_back();
                        } else if win.id == calculator::ID || win.id == timepiece::ID {
                            self.leave_window()
                        } else if win.id.starts_with('@') {
                            self.host_back()
                        } else if self.keys.to == Typing::App {
                            self.hide_keys(false)
                        } else {
                            self.actions.push(Action::Back)
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// A finger rests on the pill.
    pub(super) fn pill_held(&self) -> bool {
        self.window
            .as_ref()
            .is_some_and(|w| w.zone == Zone::Bottom && w.z.x == 1.0 && self.clock - w.since > HOLD)
            && (self.down.0 - self.w as f32 / 2.0).abs() < 80.0 * self.k
    }

    /// The app that was open before this one, or the one before that.
    fn other_app(&mut self, right: bool) -> bool {
        let now = self.front().unwrap_or_default().to_owned();
        let other: Vec<_> = self
            .recents
            .list
            .iter()
            .map(|r| r.0.clone())
            .filter(|r| *r != now)
            .collect();
        let Some(id) = (if right { other.last() } else { other.first() }).cloned() else {
            return false;
        };
        self.uncut();
        self.remember();
        let (w, h) = (self.w * 9 / 10, self.h * 9 / 10);
        let from = Rect::new(if right { -w } else { self.w }, (self.h - h) / 2, w, h);
        self.recents.on = true; // so that it comes as a picture
        self.open_with(id.trim_start_matches('@'), from, "");
        true
    }

    /// The screen has another shape.
    pub(super) fn window_moved(&mut self) {
        self.card = Card::default();
        if let Some(a) = self.window.as_mut() {
            a.x.jump(self.w as f32 / 2.0);
            a.y.jump(self.h as f32 / 2.0);
            a.z.jump(1.0);
        }
    }

    /// Back to the whole screen.
    fn stay(&mut self, vx: f32, vy: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        if let Some(a) = self.window.as_mut() {
            a.leaving = false;
            a.x.go(w / 2.0, vx);
            a.y.go(h / 2.0, vy);
            a.z.go(1.0, 0.0);
        }
    }

    pub(super) fn at_edge(&self, x: f32) -> bool {
        let side = self.cfg.str("backEdge");
        (x < self.edge_width() && matches!(side, "both" | "left"))
            || (x >= self.w as f32 - self.edge_width() && matches!(side, "both" | "right"))
    }

    pub(super) fn edge_width(&self) -> f32 {
        14.0 * self.k
    }

    /// An app on its way out is out as soon as the next finger comes: that one is for home.
    pub(super) fn window_leaves(&mut self) {
        if self.window.as_ref().is_some_and(|w| w.leaving) {
            self.window_left();
        }
    }
    fn window_left(&mut self) {
        self.uncut();
        self.remember();
        self.hide_keys(true);
        self.host_left();
        self.window = None;
        self.card.quarter = None;
        self.actions.push(Action::Home);
    }

    /// Up and away, as if a finger had done it.
    pub(super) fn leave_window(&mut self) {
        self.stamp_list();
        self.stamp_host();
        self.leave_with(0.0, 0.0);
    }
    /// Into its icon, going on as fast as the finger was.
    fn leave_with(&mut self, vx: f32, vy: f32) {
        let Some(id) = self.window.as_ref().map(|w| w.id.clone()) else {
            return;
        };
        self.hide_keys(true);
        self.sheet.jump(0.0);
        self.close_over();
        self.cut();
        let place = self.icon_place(if id == settings::PANEL {
            "settings"
        } else {
            &id
        });
        let face = place.map(|_| self.face(id.trim_start_matches('@')));
        let (w, h) = (self.w as f32, self.h as f32);
        let Some(a) = self.window.as_mut() else {
            return;
        };
        // Without an icon it gets smaller in the middle and fades.
        let to = place.map_or((w / 2.0, h * 0.45), |r| r.middle());
        a.leaving = true;
        a.face = face;
        a.x = Spring::new(a.x.x, 12.5, 0.5).bouncy(0.72);
        a.y = Spring::new(a.y.x, 12.5, 0.5).bouncy(0.72);
        a.z = Spring::new(a.z.x, 13.5, 0.004);
        a.x.go(to.0, vx.clamp(-4.0 * w, 4.0 * w));
        a.y.go(to.1, vy.clamp(-4.0 * h, 4.0 * h));
        a.z.go(0.0, 0.0);
    }

    pub(super) fn window_tick(&mut self, dt: f32) -> bool {
        let Some(w) = self.window.as_mut() else {
            return false;
        };
        let was = w.z.x < 1.0 || w.z.moving();
        for s in [&mut w.x, &mut w.y, &mut w.z] {
            s.step(dt);
        }
        let moving = w.x.moving() || w.y.moving() || w.z.moving();
        if w.leaving && !moving {
            self.window_left();
            return true;
        }
        if moving {
            self.cut();
        } else if was && self.settled() {
            self.uncut();
            self.card.quarter = None;
            self.layers[Id::Mini as usize].set(Surface::new(1, 1));
            self.card.used = Default::default();
            self.draw_frame();
            if !self.cfg.on("knowsRecents")
                && !self.taught
                && self.cfg.on("setupDone")
                && self.front() != Some("@setup")
            {
                self.taught = true;
                self.teach();
            }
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
    pub(super) fn window_put(&mut self) -> Option<Put> {
        let w = self.window.as_ref()?;
        let (x, y, z) = (w.x.x, w.y.x, w.z.x.clamp(0.0, 1.0));
        self.card_put(x, y, z)
    }
    pub(super) fn card_put(&mut self, x: f32, y: f32, z: f32) -> Option<Put> {
        let [rx, ry, rw, rh] = self.card_rect(x, y, z);
        if z < SMALL && self.card.quarter.is_some() {
            return self.small_card(rx, ry, rw, rh, z);
        }
        let [px, py, pw, ph] = self.card_part(rw, rh);
        // Only what is on the screen, and of the app only that part.
        let to = Rect::new(
            rx.round() as i32,
            ry.round() as i32,
            rw.round() as i32,
            rh.round() as i32,
        );
        let c = to.clip(&Rect::new(0, 0, self.w, self.h));
        if c.empty() {
            return None;
        }
        let (kx, ky) = (pw / to.w as f32, ph / to.h as f32);
        let from = Rect::new(
            (px + (c.x - to.x) as f32 * kx) as i32,
            (py + (c.y - to.y) as f32 * ky) as i32,
            (c.w as f32 * kx).round() as i32,
            (c.h as f32 * ky).round() as i32,
        );
        let from = from.clip(&self.layers[Id::App as usize].s.bounds());
        (!from.empty()).then_some(Put {
            id: Id::App,
            from,
            to: c,
        })
    }

    /// The card near its icon, turning into it.
    fn small_card(&mut self, rx: f32, ry: f32, rw: f32, rh: f32, z: f32) -> Option<Put> {
        let [_, _, mw, mh] = self.card_rect(0.0, 0.0, SMALL);
        let most = (mw as i32 + 2, (mh as i32).max(self.d.icon) + 2);
        if self.layers[Id::Mini as usize].s.w != 2 * most.0 {
            self.layers[Id::Mini as usize].set(Surface::new(2 * most.0, most.1));
            self.card.used = Default::default();
        }
        let part = self.card_part(rw, rh);
        let q = self.card.quarter.as_ref()?;
        let face = self.window.as_ref().and_then(|w| w.face.as_ref());
        let t = 1.0 - z / SMALL;
        // With an icon it becomes that. Without one it fades.
        let fade = if face.is_some() {
            (t * 1.5 - 0.35).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let alpha = if face.is_some() {
            (1.6 - 1.6 * fade).clamp(0.0, 1.0)
        } else {
            (1.6 - 1.6 * t).clamp(0.0, 1.0)
        };
        let (w, h) = (
            (rw.round() as i32).clamp(1, most.0),
            (rh.round() as i32).clamp(1, most.1),
        );
        let radius = (self.d.icon as f32 / 2.0).min(rw / 2.0) * (0.45 + 0.55 * t);
        // The other half is on the screen right now.
        self.card.side ^= 1;
        let side = self.card.side;
        let at = side as i32 * most.0;
        let old = std::mem::replace(&mut self.card.used[side], Rect::new(at, 0, w, h));
        let (fa, aa) = ((fade * 256.0) as u32, (alpha * 256.0) as u32);
        let s = &mut self.layers[Id::Mini as usize].s;
        s.clear(old, 0);
        let (kx, ky) = (
            (part[2] / w as f32 / 4.0 * 65536.0) as i64,
            (part[3] / h as f32 / 4.0 * 65536.0) as i64,
        );
        let (x0, y0) = (
            (part[0] / 4.0 * 65536.0) as i64 + kx / 2,
            (part[1] / 4.0 * 65536.0) as i64 + ky / 2,
        );
        for j in 0..h {
            let line = &q.px
                [(((y0 + j as i64 * ky) >> 16).clamp(0, q.h as i64 - 1) * q.w as i64) as usize..]
                [..q.w as usize];
            // The icon keeps its shape, in the middle.
            let round = w.min(h);
            let icon = face
                .filter(|_| (0..round).contains(&(j - (h - round) / 2)))
                .map(|f| {
                    (
                        &f.px[((j - (h - round) / 2) * f.h / round * f.w) as usize..]
                            [..f.w as usize],
                        ((f.w as i64) << 16) / round as i64,
                    )
                });
            let side = (w - round) as i64 / 2;
            let row = &mut s.px[((j * 2 * most.0) + at) as usize..][..w as usize];
            for (i, o) in row.iter_mut().enumerate() {
                let i = i as i64;
                let mut p = scale(
                    line[((x0 + i * kx) >> 16).clamp(0, q.w as i64 - 1) as usize],
                    aa,
                );
                if let Some((f, k)) = icon
                    && fa > 0
                    && (side..side + round as i64).contains(&i)
                {
                    p = over(scale(f[(((i - side) * k) >> 16) as usize], fa), p);
                }
                *o = p;
            }
        }
        if fade < 1.0 {
            s.cut_corners(Rect::new(at, 0, w, h), radius);
        }
        self.drew(Id::Mini, Rect::new(at, 0, w, h));
        self.layers[Id::Mini as usize].touch(old);
        let to = Rect::new(rx.round() as i32, ry.round() as i32, w, h);
        let c = to.clip(&Rect::new(0, 0, self.w, self.h));
        (!c.empty()).then_some(Put {
            id: Id::Mini,
            from: Rect::new(at + c.x - to.x, c.y - to.y, c.w, c.h),
            to: c,
        })
    }
}
