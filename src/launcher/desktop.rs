// SPDX-License-Identifier: AGPL-3.0-or-later
//! Desktop mode: several windows at once, each in a frame, with a taskbar and a mouse.
//!
//! The Wayland server keeps where each window is. This file draws the frames and the taskbar around them,
//! finds out what the mouse is on, and says what to do about it.

use super::*;

/// One window, as the server has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub task: u32,
    pub app: String,
    pub title: String,
    /// Where the app's own picture is, below its title bar.
    pub rect: Rect,
    pub max: bool,
    pub min: bool,
    pub front: bool,
}

/// What the mouse is on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Part {
    #[default]
    Nothing,
    Content(u32),
    Title(u32),
    Close(u32),
    Max(u32),
    Min(u32),
    /// A border or corner: 1 left, 2 right, 4 top, 8 bottom, added together.
    Edge(u32, u8),
    Task(u32),
    Start,
    Menu(usize),
}

/// What the server or the display should do.
#[derive(Clone, Debug, PartialEq)]
pub enum Mouse {
    Raise(u32),
    Min(u32),
    Max(u32),
    Close(u32),
    Place(u32, Rect),
    /// The pointer is over an app at this place on the screen.
    Point(f32, f32),
    /// The pointer is over the shell's own parts.
    Away,
    /// A button of the mouse, by its kernel code, to the app under it.
    Button(u32, bool),
    /// The wheel, in steps down and to the right.
    Wheel(f32, f32),
}

pub const LEFT: u32 = 0x110;

#[derive(Clone, Copy, Debug)]
enum Drag {
    /// How far from the window's corner the mouse took hold.
    Move(u32, i32, i32),
    Size(u32, u8, Rect, (i32, i32)),
}

#[derive(Default)]
pub(super) struct Desk {
    pub on: bool,
    pub cursor: (f32, f32),
    pub wins: Vec<Win>,
    hover: Part,
    pressed: Part,
    drag: Option<Drag>,
    pub menu: bool,
    scroll: usize,
    /// The button that is down went to an app.
    forward: bool,
    pub dirty: Vec<Rect>,
    /// Each window's frame, drawn once: what it was drawn for, and the picture.
    chrome: std::collections::HashMap<u32, (String, Surface)>,
    /// Everything is drawn again at the next chance.
    pub(super) all: bool,
}

impl Launcher {
    fn bar(&self) -> i32 {
        self.px(36.0)
    }
    pub(super) fn taskbar(&self) -> i32 {
        self.px(48.0)
    }
    /// Where windows go: the screen above the taskbar.
    pub fn desk_area(&self) -> Rect {
        Rect::new(0, 0, self.w, self.h - self.taskbar())
    }
    pub fn desk_bar(&self) -> i32 {
        self.bar()
    }
    pub fn desktop(&self) -> bool {
        self.desk.on
    }
    /// One of the shell's own apps is open over the desktop. They are not windows yet: the mouse acts as a finger.
    pub fn desk_native(&self) -> bool {
        self.desk.on && (self.window.is_some() || self.lock.menu || self.locked())
    }
    pub fn desk_cursor(&self) -> (f32, f32) {
        self.desk.cursor
    }
    /// The mouse moves by this much without anything under it being looked at.
    pub fn desk_step(&mut self, dx: f32, dy: f32) -> (f32, f32) {
        let (x, y) = self.desk.cursor;
        self.desk.cursor = (
            (x + dx).clamp(0.0, self.w as f32 - 1.0),
            (y + dy).clamp(0.0, self.h as f32 - 1.0),
        );
        self.desk.cursor
    }

    pub fn set_desktop(&mut self, on: bool) {
        if self.desk.on == on {
            return;
        }
        self.desk.on = on;
        self.desk.all = true;
        self.desk.menu = false;
        self.desk.cursor = (self.w as f32 / 2.0, self.h as f32 / 2.0);
        let all = Rect::new(0, 0, self.w, self.h);
        for l in &mut self.layers {
            l.touch(all);
        }
        if on {
            self.layers[Id::App as usize].opaque = true;
        }
    }

    fn frame_of(&self, w: &Win) -> Rect {
        Rect::new(w.rect.x, w.rect.y - self.bar(), w.rect.w, w.rect.h + self.bar())
    }
    fn button_rect(&self, f: Rect, from_right: i32) -> Rect {
        let w = self.px(44.0);
        Rect::new(f.x + f.w - w * (from_right + 1), f.y, w, self.bar())
    }

    fn task_buttons(&self) -> Vec<(u32, Rect)> {
        let mut ids: Vec<u32> = self.desk.wins.iter().map(|w| w.task).collect();
        ids.sort_unstable();
        if ids.is_empty() {
            return vec![];
        }
        let (bar, gap) = (self.taskbar(), self.px(4.0));
        let start = self.px(48.0) + gap;
        let clock = self.px(132.0);
        let n = ids.len() as i32;
        let each = ((self.w - start - clock - gap * (n + 1)) / n).clamp(self.px(48.0), self.px(190.0));
        ids.into_iter()
            .enumerate()
            .map(|(i, t)| {
                (
                    t,
                    Rect::new(
                        start + gap + i as i32 * (each + gap),
                        self.h - bar + self.px(4.0),
                        each,
                        bar - self.px(8.0),
                    ),
                )
            })
            .collect()
    }

    fn start_rect(&self) -> Rect {
        Rect::new(0, self.h - self.taskbar(), self.px(48.0), self.taskbar())
    }

    fn menu_rows(&self) -> usize {
        let fit = ((self.h - self.taskbar() - self.px(24.0)) / self.px(48.0)).max(1) as usize;
        fit.min(self.apps.len())
    }
    fn menu_rect(&self) -> Rect {
        let h = self.menu_rows() as i32 * self.px(48.0) + self.px(16.0);
        Rect::new(
            self.px(8.0),
            self.h - self.taskbar() - h - self.px(8.0),
            self.px(320.0),
            h,
        )
    }
    /// The menu and the shadow round it.
    fn menu_pad(&self) -> Rect {
        let (m, g) = (self.menu_rect(), self.px(44.0));
        Rect::new(m.x - g, m.y - g, m.w + 2 * g, m.h + 2 * g)
    }
    fn menu_row(&self, v: usize) -> Rect {
        let m = self.menu_rect();
        Rect::new(
            m.x + self.px(8.0),
            m.y + self.px(8.0) + v as i32 * self.px(48.0),
            m.w - self.px(16.0),
            self.px(48.0),
        )
    }

    /// What is at this place, the top window first.
    pub fn desk_part(&self, x: f32, y: f32) -> Part {
        if self.desk.menu && self.menu_rect().has(x, y) {
            return (0..self.menu_rows())
                .find(|v| self.menu_row(*v).has(x, y))
                .map_or(Part::Nothing, |v| Part::Menu(self.desk.scroll + v));
        }
        if self.start_rect().has(x, y) {
            return Part::Start;
        }
        if y >= (self.h - self.taskbar()) as f32 {
            return self
                .task_buttons()
                .into_iter()
                .find(|(_, r)| r.has(x, y))
                .map_or(Part::Nothing, |(t, _)| Part::Task(t));
        }
        let grip = self.px(6.0);
        for w in self.desk.wins.iter().rev().filter(|w| !w.min) {
            let f = self.frame_of(w);
            let wide = Rect::new(f.x - grip, f.y - grip, f.w + 2 * grip, f.h + 2 * grip);
            if !wide.has(x, y) {
                continue;
            }
            if f.has(x, y) {
                for (i, part) in [Part::Close(w.task), Part::Max(w.task), Part::Min(w.task)]
                    .into_iter()
                    .enumerate()
                {
                    if self.button_rect(f, i as i32).has(x, y) {
                        return part;
                    }
                }
            }
            if !w.max {
                let (xi, yi) = (x as i32, y as i32);
                let edges = (xi < f.x + grip) as u8
                    | ((xi >= f.x + f.w - grip) as u8) << 1
                    | ((yi < f.y + grip) as u8) << 2
                    | ((yi >= f.y + f.h - grip) as u8) << 3;
                if edges != 0 {
                    return Part::Edge(w.task, edges);
                }
            }
            return if y < w.rect.y as f32 {
                Part::Title(w.task)
            } else {
                Part::Content(w.task)
            };
        }
        Part::Nothing
    }

    fn part_rect(&self, p: Part) -> Rect {
        let win = |t: u32| {
            self.desk
                .wins
                .iter()
                .find(|w| w.task == t)
                .map(|w| self.frame_of(w))
        };
        let grip = self.px(44.0);
        match p {
            Part::Nothing => Rect::new(0, 0, 0, 0),
            Part::Content(t) | Part::Title(t) | Part::Close(t) | Part::Max(t) | Part::Min(t)
            | Part::Edge(t, _) => win(t).map_or(Rect::new(0, 0, 0, 0), |f| {
                Rect::new(f.x - grip, f.y - grip, f.w + 2 * grip, f.h + 2 * grip)
            }),
            Part::Task(_) | Part::Start => Rect::new(0, self.h - self.taskbar(), self.w, self.taskbar()),
            Part::Menu(_) => self.menu_pad(),
        }
    }

    fn dirty(&mut self, r: Rect) {
        let r = r.clip(&Rect::new(0, 0, self.w, self.h));
        if !r.empty() {
            self.desk.dirty.push(r);
        }
    }
    fn dirty_cursor(&mut self) {
        let (x, y) = self.desk.cursor;
        let s = self.px(26.0);
        self.dirty(Rect::new(x as i32 - 2, y as i32 - 2, s, s));
    }

    /// The mouse moved by this much (a real mouse), or went to this place (a finger or a virtual machine's).
    pub fn desk_moved_by(&mut self, dx: f32, dy: f32) -> Vec<Mouse> {
        let (x, y) = self.desk.cursor;
        self.desk_move(
            (x + dx).clamp(0.0, self.w as f32 - 1.0),
            (y + dy).clamp(0.0, self.h as f32 - 1.0),
        )
    }

    pub fn desk_move(&mut self, x: f32, y: f32) -> Vec<Mouse> {
        self.dirty_cursor();
        self.desk.cursor = (x, y);
        self.dirty_cursor();
        let mut out = vec![];
        if let Some(d) = self.desk.drag {
            let min = (self.px(260.0), self.px(160.0));
            let area = self.desk_area();
            match d {
                Drag::Move(t, ox, oy) => {
                    let Some(w) = self.desk.wins.iter().find(|w| w.task == t) else {
                        return out;
                    };
                    let nx = (x as i32 - ox).clamp(-w.rect.w + self.px(80.0), area.w - self.px(80.0));
                    let ny = (y as i32 - oy).clamp(self.bar(), area.h - self.bar());
                    out.push(Mouse::Place(t, Rect::new(nx, ny, w.rect.w, w.rect.h)));
                }
                Drag::Size(t, edges, from, at) => {
                    let (dx, dy) = (x as i32 - at.0, y as i32 - at.1);
                    let (mut l, mut r) = (from.x, from.x + from.w);
                    let (mut top, mut b) = (from.y, from.y + from.h);
                    if edges & 1 != 0 {
                        l = (from.x + dx).min(r - min.0);
                    }
                    if edges & 2 != 0 {
                        r = (r + dx).max(l + min.0);
                    }
                    if edges & 4 != 0 {
                        top = (from.y + dy).clamp(0, b - min.1);
                    }
                    if edges & 8 != 0 {
                        b = (b + dy).max(top + min.1).min(area.h);
                    }
                    // What the server wants is the app's own place, below the title bar.
                    out.push(Mouse::Place(t, Rect::new(l, top + self.bar(), r - l, b - top - self.bar())));
                }
            }
            self.desk.all = true;
            return out;
        }
        let p = self.desk_part(x, y);
        if p != self.desk.hover {
            let (a, b) = (self.part_rect(self.desk.hover), self.part_rect(p));
            self.dirty(a);
            self.dirty(b);
            self.desk.hover = p;
        }
        out.push(match p {
            // Over nothing of the shell's: a menu may reach out of its window.
            Part::Content(_) | Part::Nothing => Mouse::Point(x, y),
            _ => Mouse::Away,
        });
        out
    }

    pub fn desk_button(&mut self, code: u32, down: bool) -> Vec<Mouse> {
        let (x, y) = self.desk.cursor;
        if code == LEFT
            && (if down {
                self.popped().is_some_and(|r| r.has(x, y))
            } else {
                self.pop.from.is_some()
            })
        {
            self.pop_touch(if down { Touch::Down } else { Touch::Up }, x, y);
            return vec![];
        }
        let p = self.desk_part(x, y);
        let mut out = vec![];
        if !down {
            self.desk.drag = None;
            if std::mem::take(&mut self.desk.forward) {
                out.push(Mouse::Button(code, false));
            }
            let was = std::mem::take(&mut self.desk.pressed);
            if code == LEFT && was == p {
                match p {
                    Part::Close(t) => out.push(Mouse::Close(t)),
                    Part::Max(t) => out.push(Mouse::Max(t)),
                    Part::Min(t) => out.push(Mouse::Min(t)),
                    _ => {}
                }
            }
            self.dirty(self.part_rect(p));
            return out;
        }
        if self.desk.menu && !matches!(p, Part::Menu(_) | Part::Start) {
            self.desk.menu = false;
            let m = self.menu_pad();
            self.dirty(m);
        }
        if code != LEFT {
            if let Part::Content(_) | Part::Nothing = p {
                self.desk.forward = true;
                out.push(Mouse::Button(code, true));
            }
            return out;
        }
        self.desk.pressed = p;
        match p {
            Part::Content(_) | Part::Nothing => {
                self.desk.forward = true;
                out.push(Mouse::Button(code, true));
            }
            Part::Title(t) => {
                out.push(Mouse::Raise(t));
                if let Some(w) = self.desk.wins.iter().find(|w| w.task == t).filter(|w| !w.max) {
                    self.desk.drag = Some(Drag::Move(t, x as i32 - w.rect.x, y as i32 - w.rect.y));
                }
            }
            Part::Edge(t, e) => {
                out.push(Mouse::Raise(t));
                if let Some(w) = self.desk.wins.iter().find(|w| w.task == t) {
                    // The frame's top is where the title bar starts, so sizing keeps the content's place.
                    let f = self.frame_of(w);
                    self.desk.drag = Some(Drag::Size(t, e, f, (x as i32, y as i32)));
                }
            }
            Part::Task(t) => {
                if let Some(w) = self.desk.wins.iter().find(|w| w.task == t) {
                    out.push(if w.front && !w.min { Mouse::Min(t) } else { Mouse::Raise(t) });
                }
            }
            Part::Start => {
                self.desk.menu = !self.desk.menu;
                self.desk.scroll = 0;
                let m = self.menu_pad();
                self.dirty(m);
            }
            Part::Menu(i) => {
                if let Some(mut a) = self.apps.get(i).cloned() {
                    if crate::native::make(&a.id).is_some() {
                        // One of ours: it fills the screen until the key with the logo is pressed.
                        self.launch_from(&a.id, Rect::new(x as i32, y as i32, 1, 1));
                    } else {
                        // The theme, the terminal's colours and the language, as on a phone.
                        a.env = self.app_env(&a.id);
                        self.actions.push(Action::Launch(a));
                    }
                }
                self.desk.menu = false;
                let m = self.menu_pad();
                self.dirty(m);
            }
            Part::Close(_) | Part::Max(_) | Part::Min(_) => {}
        }
        self.dirty(self.part_rect(p));
        out
    }

    /// The wheel: over an app it goes to the app, over the start menu it scrolls that.
    pub fn desk_wheel(&mut self, down: f32, right: f32) -> Vec<Mouse> {
        let (x, y) = self.desk.cursor;
        if self.desk.menu && self.menu_rect().has(x, y) {
            let most = self.apps.len().saturating_sub(self.menu_rows());
            let s = (self.desk.scroll as i32 + down.signum() as i32).clamp(0, most as i32) as usize;
            if s != self.desk.scroll {
                self.desk.scroll = s;
                let m = self.menu_pad();
                self.dirty(m);
            }
            return vec![];
        }
        if let Part::Content(_) | Part::Nothing = self.desk_part(x, y) {
            return vec![Mouse::Wheel(down, right)];
        }
        vec![]
    }

    /// The key with the logo.
    pub(super) fn desk_menu_key(&mut self) {
        self.desk.menu ^= true;
        self.desk.scroll = 0;
        let m = self.menu_pad();
        self.dirty(m);
    }

    /// The server's windows have changed.
    pub fn desk_windows(&mut self, wins: Vec<Win>) {
        if wins != self.desk.wins {
            self.desk.wins = wins;
            self.desk.all = true;
        }
    }

    /// Draws what changed, and says where. `windows` draws one app's windows into the part given.
    pub fn desk_paint(
        &mut self,
        damage: &[Rect],
        windows: &mut dyn FnMut(&mut Surface, Rect, u32),
    ) -> Option<Rect> {
        // One of our own apps is on the layer: the desktop is drawn again when it leaves.
        if self.window.is_some() {
            self.desk.all = true;
            self.desk.dirty.clear();
            return None;
        }
        let screen = Rect::new(0, 0, self.w, self.h);
        let mut rects: Vec<Rect> = std::mem::take(&mut self.desk.dirty);
        rects.extend(damage.iter().copied());
        if std::mem::take(&mut self.desk.all) {
            rects = vec![screen];
        }
        let (mut l, mut t, mut r, mut b) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for d in rects.iter().map(|d| d.clip(&screen)).filter(|d| !d.empty()) {
            (l, t, r, b) = (l.min(d.x), t.min(d.y), r.max(d.x + d.w), b.max(d.y + d.h));
        }
        if l >= r {
            return None;
        }
        let d = Rect::new(l, t, r - l, b - t);
        let icons: Vec<(u32, Surface)> = {
            let size = self.px(24.0);
            let apps: Vec<(u32, String)> = self
                .desk
                .wins
                .iter()
                .map(|w| (w.task, w.app.clone()))
                .collect();
            apps.into_iter()
                .map(|(t, a)| (t, self.face(&a).resized(size, size)))
                .collect()
        };
        let menu_icons: Vec<Surface> = if self.desk.menu {
            let size = self.px(32.0);
            let from = self.desk.scroll;
            let ids: Vec<String> = self
                .apps
                .iter()
                .skip(from)
                .take(self.menu_rows())
                .map(|a| a.id.clone())
                .collect();
            ids.iter().map(|a| self.face(a).resized(size, size)).collect()
        } else {
            vec![]
        };
        let mut s = std::mem::take(&mut self.layers[Id::App as usize].s);
        if (s.w, s.h) != (self.w, self.h) {
            s = Surface::new(self.w, self.h);
        }
        self.paint_desk(&mut s, d, &icons, &menu_icons, windows);
        self.layers[Id::App as usize].s = s;
        self.layers[Id::App as usize].opaque = true;
        self.layers[Id::App as usize].touch(d);
        Some(d)
    }

    /// A window's frame with its shadow, drawn on its own, with nothing where the app's picture goes.
    fn chrome(&mut self, w: &Win) -> Surface {
        let t = self.theme.clone();
        let rgb = |c: u32| 0xff00_0000 | c;
        let (k, bar) = (self.k, self.bar());
        let m = self.px(40.0);
        let f = self.frame_of(w);
        let mut s = Surface::new(f.w + 2 * m, f.h + 2 * m);
        let local = Rect::new(m, m, f.w, f.h);
        let round = if w.max { 0.0 } else { self.px(10.0) as f32 };
        if !w.max {
            let (blur, alpha) = if w.front { (22.0, 0.42) } else { (12.0, 0.25) };
            s.shadow(local, round, self.px(blur) as f32, self.px(6.0), alpha);
        }
        let title = Rect::new(m, m, f.w, bar);
        let (back, ink) = if w.front {
            (t.container_highest, t.text)
        } else {
            (t.container, t.text_dim)
        };
        s.round_corners(title, [round, round, 0.0, 0.0], rgb(back));
        s.fill(Rect::new(title.x, title.y + bar - 1, title.w, 1), color(t.outline, 0.35));
        let line = self.text.line(
            &w.title,
            13.0 * k,
            Weight::Medium,
            (f.w - self.px(44.0) * 3 - self.px(16.0)) as f32,
        );
        self.text.draw(
            &mut s,
            &line,
            (m + self.px(12.0)) as f32,
            (m + bar / 2) as f32 + 5.0 * k,
            rgb(ink),
        );
        for (i, kind) in ["close", "max", "min"].into_iter().enumerate() {
            let b = self.button_rect(local, i as i32);
            let lit = match self.desk.hover {
                Part::Close(x) => kind == "close" && x == w.task,
                Part::Max(x) => kind == "max" && x == w.task,
                Part::Min(x) => kind == "min" && x == w.task,
                _ => false,
            };
            if lit {
                let (c, r) = if kind == "close" {
                    (0xffc4_302b, [0.0, round, 0.0, 0.0])
                } else {
                    (color(t.on_primary_container, 0.14), [0.0; 4])
                };
                s.round_corners(b, r, c);
            }
            let ink = if lit && kind == "close" { 0xff_ffff } else { ink };
            let (cx, cy) = b.middle();
            let g = self.px(18.0);
            match kind {
                "max" => {
                    let (q, line) = (self.px(10.0), self.px(1.5).max(1));
                    let (x, y) = (cx as i32 - q / 2, cy as i32 - q / 2);
                    for e in [
                        Rect::new(x, y, q, line),
                        Rect::new(x, y + q - line, q, line),
                        Rect::new(x, y, line, q),
                        Rect::new(x + q - line, y, line, q),
                    ] {
                        s.fill(e, 0xff00_0000 | ink);
                    }
                }
                _ => {
                    let ic = icons::glyph(if kind == "close" { "close" } else { "remove" }, g, ink);
                    s.draw(&ic, ic.bounds(), cx as i32 - g / 2, cy as i32 - g / 2, 1.0);
                }
            }
        }
        // Where the app draws: nothing here, so that only what changed has to be put together again.
        s.clear(Rect::new(m, m + bar, f.w, f.h - bar), 0);
        s
    }

    fn paint_desk(
        &mut self,
        s: &mut Surface,
        d: Rect,
        icons: &[(u32, Surface)],
        menu_icons: &[Surface],
        windows: &mut dyn FnMut(&mut Surface, Rect, u32),
    ) {
        let t = self.theme.clone();
        let rgb = |c: u32| 0xff00_0000 | c;
        s.clear(d, 0xff00_0000);
        if self.wall.w > 0 {
            s.draw(&self.wall, d, d.x, d.y, 1.0);
        } else {
            s.clear(d, rgb(t.surface));
        }
        let m = self.px(40.0);
        let wins = self.desk.wins.clone();
        for w in wins.iter().filter(|w| !w.min) {
            let f = self.frame_of(w);
            let near = Rect::new(f.x - m, f.y - m, f.w + 2 * m, f.h + 2 * m);
            let part = near.clip(&d);
            if part.empty() {
                continue;
            }
            // The frame, from its picture, cut to what changed.
            let key = format!(
                "{}x{} {} {} {} {:?} {} {}",
                f.w,
                f.h,
                w.title,
                w.front,
                w.max,
                match self.desk.hover {
                    Part::Close(x) | Part::Max(x) | Part::Min(x) if x == w.task => self.desk.hover,
                    _ => Part::Nothing,
                },
                self.k,
                t.dark
            );
            let cached = match self.desk.chrome.remove(&w.task) {
                Some((k, c)) if k == key => c,
                _ => self.chrome(w),
            };
            s.draw(&cached, Rect::new(part.x - near.x, part.y - near.y, part.w, part.h), part.x, part.y, 1.0);
            self.desk.chrome.insert(w.task, (key, cached));
            // The app's place, in the colour of the surface until it has drawn.
            let inside = w.rect.clip(&d);
            if !inside.empty() {
                s.fill(inside, rgb(t.surface));
                windows(s, inside, w.task);
            }
        }
        self.desk.chrome.retain(|task, _| wins.iter().any(|w| w.task == *task));
        self.paint_taskbar(s, d, icons);
        if self.desk.menu {
            self.paint_menu(s, d, menu_icons);
        }
        self.paint_cursor(s, d);
    }

    fn paint_taskbar(&mut self, s: &mut Surface, d: Rect, icons: &[(u32, Surface)]) {
        let t = self.theme.clone();
        let rgb = |c: u32| 0xff00_0000 | c;
        let k = self.k;
        let bar = Rect::new(0, self.h - self.taskbar(), self.w, self.taskbar());
        if bar.clip(&d).empty() {
            return;
        }
        s.fill(bar, rgb(t.container));
        s.fill(Rect::new(bar.x, bar.y, bar.w, 1), color(t.outline, 0.5));
        let st = self.start_rect();
        let lit = self.desk.menu || self.desk.hover == Part::Start;
        if lit {
            s.round(Rect::new(st.x + self.px(6.0), st.y + self.px(6.0), st.w - self.px(12.0), st.h - self.px(12.0)), self.px(12.0) as f32, color(t.on_primary_container, 0.16));
        }
        let g = self.px(26.0);
        let ic = icons::glyph("apps", g, t.primary);
        s.draw(&ic, ic.bounds(), st.x + (st.w - g) / 2, st.y + (st.h - g) / 2, 1.0);
        for (task, r) in self.task_buttons() {
            let Some(w) = self.desk.wins.iter().find(|w| w.task == task).cloned() else {
                continue;
            };
            let on = w.front && !w.min;
            let hover = self.desk.hover == Part::Task(task);
            let fill = if on {
                color(t.secondary_container, 1.0)
            } else if hover {
                color(t.on_primary_container, 0.12)
            } else {
                0
            };
            if fill != 0 {
                s.round(r, self.px(12.0) as f32, fill);
            }
            if let Some((_, f)) = icons.iter().find(|(x, _)| *x == task) {
                s.draw(f, f.bounds(), r.x + self.px(10.0), r.y + (r.h - f.h) / 2, if w.min { 0.55 } else { 1.0 });
            }
            if r.w > self.px(100.0) {
                let line = self.text.line(&w.title, 13.0 * k, Weight::Regular, (r.w - self.px(52.0)) as f32);
                self.text.draw(
                    s,
                    &line,
                    (r.x + self.px(42.0)) as f32,
                    (r.y + r.h / 2) as f32 + 5.0 * k,
                    rgb(if on { t.on_secondary_container } else { t.text }),
                );
            }
            if !w.min {
                let (bw, y) = (if on { self.px(18.0) } else { self.px(8.0) }, r.y + r.h - self.px(3.0));
                s.round(Rect::new(r.x + (r.w - bw) / 2, y, bw, self.px(3.0)), 2.0, rgb(t.primary));
            }
        }
        // The time and date at the right.
        let now = self.now.clone();
        let date = self.short_date();
        let a = self.text.line(&now, 14.0 * k, Weight::Medium, self.px(110.0) as f32);
        let b = self.text.line(&date, 11.5 * k, Weight::Regular, self.px(110.0) as f32);
        let right = (self.w - self.px(14.0)) as f32;
        self.text.draw(s, &a, right - a.width, (bar.y + self.px(21.0)) as f32, rgb(t.text));
        self.text.draw(s, &b, right - b.width, (bar.y + self.px(38.0)) as f32, rgb(t.text_dim));
    }

    fn paint_menu(&mut self, s: &mut Surface, d: Rect, icons: &[Surface]) {
        let t = self.theme.clone();
        let rgb = |c: u32| 0xff00_0000 | c;
        let m = self.menu_rect();
        if m.clip(&d).empty() {
            return;
        }
        s.shadow(m, self.px(16.0) as f32, self.px(22.0) as f32, self.px(6.0), 0.4);
        s.round(m, self.px(16.0) as f32, rgb(t.container_high));
        let from = self.desk.scroll;
        let names: Vec<String> = self
            .apps
            .iter()
            .skip(from)
            .take(self.menu_rows())
            .map(|a| a.name.clone())
            .collect();
        for (v, name) in names.iter().enumerate() {
            let r = self.menu_row(v);
            if self.desk.hover == Part::Menu(from + v) {
                s.round(r, self.px(12.0) as f32, color(t.on_primary_container, 0.14));
            }
            if let Some(f) = icons.get(v) {
                s.draw(f, f.bounds(), r.x + self.px(8.0), r.y + (r.h - f.h) / 2, 1.0);
            }
            let line = self.text.line(name, 15.0 * self.k, Weight::Regular, (r.w - self.px(60.0)) as f32);
            self.text.draw(s, &line, (r.x + self.px(52.0)) as f32, (r.y + r.h / 2) as f32 + 5.5 * self.k, rgb(t.text));
        }
    }

    fn paint_cursor(&self, s: &mut Surface, d: Rect) {
        const ARROW: [&str; 18] = [
            "X...........",
            "XX..........",
            "X#X.........",
            "X##X........",
            "X###X.......",
            "X####X......",
            "X#####X.....",
            "X######X....",
            "X#######X...",
            "X########X..",
            "X#########X.",
            "X######XXXXX",
            "X##X##X.....",
            "X#X.X##X....",
            "XX..X##X....",
            "X....X##X...",
            ".....X##X...",
            "......XX....",
        ];
        let (cx, cy) = (self.desk.cursor.0 as i32, self.desk.cursor.1 as i32);
        let cell = self.k.round().max(1.0) as i32;
        let all = Rect::new(cx, cy, 12 * cell, 18 * cell);
        if all.clip(&d).empty() {
            return;
        }
        for (row, line) in ARROW.iter().enumerate() {
            for (col, c) in line.bytes().enumerate() {
                let color = match c {
                    b'X' => 0xff00_0000,
                    b'#' => 0xffff_ffff,
                    _ => continue,
                };
                s.fill(Rect::new(cx + col as i32 * cell, cy + row as i32 * cell, cell, cell), color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(task: u32, x: i32, y: i32, front: bool) -> Win {
        Win {
            task,
            app: "clock".into(),
            title: format!("Window {task}"),
            rect: Rect::new(x, y, 400, 300),
            max: false,
            min: false,
            front,
        }
    }

    fn desk() -> Launcher {
        let mut l = {
            let mut c = Config::load(std::path::Path::new("/nonexistent"));
            c.all.insert("blur".into(), false.into());
            Launcher::new(1280, 800, 1.0, c, crate::apps::all(false)).unwrap()
        };
        l.set_desktop(true);
        l.desk_windows(vec![win(1, 100, 100, false), win(2, 300, 200, true)]);
        l
    }

    #[test]
    fn desktop_repaints_after_rotation_without_window_damage() {
        let mut l = desk();
        let mut draw = |_: &mut Surface, _: Rect, _: u32| {};
        assert!(l.desk_paint(&[], &mut draw).is_some());
        assert!(l.desk_paint(&[], &mut draw).is_none());
        l.resize(800, 1280, 1);
        assert_eq!(
            l.desk_paint(&[], &mut draw),
            Some(Rect::new(0, 0, 800, 1280))
        );
        assert!(l.desk_paint(&[], &mut draw).is_none());
    }

    #[test]
    fn the_top_window_is_found_first() {
        let l = desk();
        // Where both windows are, the one above (task 2) answers.
        assert_eq!(l.desk_part(350.0, 300.0), Part::Content(2));
        // The first, where the second isn't.
        assert_eq!(l.desk_part(150.0, 200.0), Part::Content(1));
        // The title bar sits above the content.
        assert!(matches!(l.desk_part(150.0, 100.0 - 20.0), Part::Title(1)));
        assert_eq!(l.desk_part(5.0, 5.0), Part::Nothing);
    }

    #[test]
    fn frame_buttons_and_edges() {
        let l = desk();
        let f = l.frame_of(&l.desk.wins[1]);
        let c = l.button_rect(f, 0).middle();
        assert_eq!(l.desk_part(c.0, c.1), Part::Close(2));
        let c = l.button_rect(f, 2).middle();
        assert_eq!(l.desk_part(c.0, c.1), Part::Min(2));
        // The right border, and the bottom right corner.
        assert_eq!(l.desk_part((f.x + f.w) as f32, (f.y + 100) as f32), Part::Edge(2, 2));
        assert_eq!(l.desk_part((f.x + f.w) as f32, (f.y + f.h) as f32), Part::Edge(2, 10));
    }

    #[test]
    fn dragging_a_title_moves_the_window() {
        let mut l = desk();
        l.desk_move(350.0, 200.0 - 18.0);
        assert_eq!(l.desk_button(LEFT, true), vec![Mouse::Raise(2)]);
        let out = l.desk_move(450.0, 260.0);
        assert_eq!(out, vec![Mouse::Place(2, Rect::new(400, 260 + 18, 400, 300))]);
        assert!(l.desk_button(LEFT, false).is_empty());
        // Letting go ends it.
        assert_eq!(l.desk_move(10.0, 10.0), vec![Mouse::Point(10.0, 10.0)]);
    }

    #[test]
    fn dragging_a_corner_changes_the_size() {
        let mut l = desk();
        let f = l.frame_of(&l.desk.wins[1]);
        l.desk_move((f.x + f.w) as f32, (f.y + f.h) as f32);
        l.desk_button(LEFT, true);
        let out = l.desk_move((f.x + f.w + 50) as f32, (f.y + f.h + 40) as f32);
        // The app's place grows by as much as the mouse moved, and keeps its corner.
        assert_eq!(out, vec![Mouse::Place(2, Rect::new(300, 200, 450, 340))]);
    }

    #[test]
    fn buttons_act_when_let_go_on_them() {
        let mut l = desk();
        let f = l.frame_of(&l.desk.wins[1]);
        let c = l.button_rect(f, 0).middle();
        l.desk_move(c.0, c.1);
        assert!(l.desk_button(LEFT, true).is_empty());
        assert_eq!(l.desk_button(LEFT, false), vec![Mouse::Close(2)]);
        // Pressed on the button but let go elsewhere: nothing.
        l.desk_button(LEFT, true);
        l.desk_move(c.0 - 200.0, c.1);
        assert!(l.desk_button(LEFT, false).is_empty());
    }

    #[test]
    fn a_click_in_an_app_goes_to_the_app() {
        let mut l = desk();
        assert_eq!(l.desk_move(350.0, 300.0), vec![Mouse::Point(350.0, 300.0)]);
        assert_eq!(l.desk_button(LEFT, true), vec![Mouse::Button(LEFT, true)]);
        assert_eq!(l.desk_button(LEFT, false), vec![Mouse::Button(LEFT, false)]);
        assert_eq!(l.desk_wheel(1.0, 0.0), vec![Mouse::Wheel(1.0, 0.0)]);
    }

    #[test]
    fn the_taskbar_lists_and_switches_windows() {
        let mut l = desk();
        let (_, b) = l.task_buttons()[0];
        let c = b.middle();
        l.desk_move(c.0, c.1);
        // Window 1 is behind: its button brings it up.
        assert_eq!(l.desk_button(LEFT, true), vec![Mouse::Raise(1)]);
        // The one in front is minimised by its own button.
        let (_, b) = l.task_buttons()[1];
        let c = b.middle();
        l.desk_move(c.0, c.1);
        assert_eq!(l.desk_button(LEFT, true), vec![Mouse::Min(2)]);
    }

    #[test]
    fn the_start_menu_opens_and_starts_apps() {
        let mut l = desk();
        let s = l.start_rect().middle();
        l.desk_move(s.0, s.1);
        l.desk_button(LEFT, true);
        l.desk_button(LEFT, false);
        assert!(l.desk.menu);
        let r = l.menu_row(0).middle();
        l.desk_move(r.0, r.1);
        l.desk_button(LEFT, true);
        assert!(!l.desk.menu);
        assert!(matches!(l.actions.last(), Some(Action::Launch(_))));
    }

    #[test]
    fn apps_from_the_menu_get_the_terminals_theme() {
        let mut l = desk();
        l.apps.insert(
            0,
            crate::apps::App {
                id: "poopterm".into(),
                name: "Terminal".into(),
                icon: String::new(),
                glyph: String::new(),
                color: None,
                argv: vec!["poopterm".into()],
                env: vec![],
            },
        );
        let s = l.start_rect().middle();
        l.desk_move(s.0, s.1);
        l.desk_button(LEFT, true);
        l.desk_button(LEFT, false);
        let r = l.menu_row(0).middle();
        l.desk_move(r.0, r.1);
        l.desk_button(LEFT, true);
        let Some(Action::Launch(a)) = l.actions.last() else {
            panic!("nothing was started");
        };
        assert!(a.env.iter().any(|(k, _)| *k == "POOPTERM_CONFIG"));
    }

    #[test]
    fn it_paints_windows_a_taskbar_and_a_cursor() {
        let mut l = desk();
        let mut asked = vec![];
        let d = l.desk_paint(&[], &mut |s, r, t| {
            asked.push(t);
            s.fill(r, 0xff12_3456);
        });
        assert_eq!(d, Some(Rect::new(0, 0, 1280, 800)));
        // Both apps were asked to draw, the lower first.
        assert_eq!(asked, vec![1, 2]);
        let s = &l.layers[Id::App as usize].s;
        assert_eq!(s.at(350, 300), 0xff12_3456);
        // The taskbar's colour, along the bottom.
        assert_eq!(s.at(700, 790), 0xff00_0000 | l.theme.container);
        // Nothing changed: nothing to draw.
        assert_eq!(l.desk_paint(&[], &mut |_, _, _| {}), None);
    }
}
