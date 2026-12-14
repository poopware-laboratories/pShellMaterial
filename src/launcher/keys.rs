//! The on-screen keyboard.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Char(char),
    Back,
    Enter,
    Shift,
    Symbols,
    Hide,
}

/// Who gets what is typed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Typing {
    Nobody,
    Settings,
    Search,
    App,
    /// One of the shell's own apps.
    Native,
    /// The password on the lock screen.
    Lock,
}

pub struct Keys {
    /// How many pixels of it are on the screen.
    pub up: Spring,
    pub to: Typing,
    pub(super) list: Vec<(Rect, Key)>,
    shift: u8, // 1: for one letter, 2: until pressed again
    shift_at: f64,
    page: usize,
    down: Vec<(i32, usize, f64)>, // finger, key, when it does its thing again
}

impl Keys {
    pub fn new() -> Keys {
        Keys { up: Spring::new(0.0, 22.0, 0.5), to: Typing::Nobody, list: vec![], shift: 0, shift_at: -1.0, page: 0, down: vec![] }
    }
}

const PAGES: [[&str; 3]; 3] = [["qwertyuiop", "asdfghjkl", "zxcvbnm"], ["1234567890", "@#$%&-+()", "*\"':;!?"], ["~`|<>[]{}^", "€£¥°§_=/\\", "«»¿¡…–•"]];

impl Launcher {
    fn key_row(&self) -> i32 {
        let factor=self.cfg.all["kbdHeight"].as_f64().unwrap_or(1.).clamp(0.8,1.3) as f32;
        self.px(56.*factor).min(((self.h-self.d.status-self.nav()-self.px(132.))/4).max(self.px(30.)))
    }

    pub(super) fn keys_height(&self) -> i32 {
        4 * self.key_row() + self.px(8.0) + self.nav()
    }

    /// Draws all keys: when it comes up and when they change.
    fn draw_keys(&mut self) {
        let (w, h, row, side) = (self.w, self.keys_height(), self.key_row(), self.px(4.0));
        let unit = (w - 2 * side) as f32 / 10.0;
        self.keys.list.clear();
        let mut put = |line: i32, at: &mut f32, wide: f32, k: Key| {
            let x = side + (*at * unit) as i32;
            *at += wide;
            self.keys.list.push((Rect::new(x, self.k.round() as i32 * 6 + line * row, side + (*at * unit) as i32 - x, row), k));
        };
        for (i, l) in PAGES[self.keys.page].iter().enumerate() {
            let mut at = [0.0, 0.5, 1.5][i];
            if i == 2 {
                put(2, &mut 0.0, 1.5, Key::Shift);
            }
            for c in l.chars() {
                put(i as i32, &mut at, 1.0, Key::Char(c));
            }
            if i == 2 {
                put(2, &mut at, 1.5, Key::Back);
            }
        }
        let mut at = 0.0;
        for (wide, k) in [(1.5, Key::Symbols), (1.0, Key::Hide), (1.0, Key::Char(',')), (4.0, Key::Char(' ')), (1.0, Key::Char('.')), (1.5, Key::Enter)] {
            put(3, &mut at, wide, k);
        }
        let back = 0xff00_0000 | self.theme.container;
        let l = &mut self.layers[Id::Keys as usize];
        if (l.s.w, l.s.h) != (w, h) {
            l.s = Surface::new(w, h);
        }
        l.s.clear(Rect::new(0, 0, w, h), back);
        for i in 0..self.keys.list.len() {
            self.draw_key(i, false);
        }
        self.draw_pill(Id::Keys, h - self.nav(), 0xff00_0000 | self.theme.text);
        self.drew(Id::Keys, Rect::new(0, 0, w, h));
    }

    fn draw_key(&mut self, i: usize, pressed: bool) {
        let Some(&(all, key)) = self.keys.list.get(i) else { return };
        let (gx, gy) = (self.px(3.0), self.px(4.0));
        let r = Rect::new(all.x + gx, all.y + gy, all.w - 2 * gx, all.h - 2 * gy);
        let t = &self.theme;
        let plain = matches!(key, Key::Char(_));
        let lit = key == Key::Shift && self.keys.shift > 0 && self.keys.page == 0;
        let (mut back, ink) = match key {
            Key::Enter => (t.primary, t.on_primary),
            _ if lit => (t.primary_container, t.text),
            _ if plain => (if t.dark { t.container_highest } else { t.surface }, t.text),
            _ => (if t.dark { t.container_high } else { t.secondary_container }, t.text),
        };
        if pressed {
            back = mix(back, ink, 0.25);
        }
        if plain && !pressed && !self.cfg.on("kbdBorders") {back=t.container;}
        let under = 0xff00_0000 | t.container;
        let (word, glyph) = match key {
            Key::Char(' ') => (String::new(), ""),
            Key::Char(c) => (self.cased(c).to_string(), ""),
            Key::Symbols => (if self.keys.page == 0 { "?123" } else { "ABC" }.into(), ""),
            Key::Shift if self.keys.page == 0 => (String::new(), if self.keys.shift == 2 { "keyboard_capslock" } else { "shift" }),
            Key::Shift => (if self.keys.page == 1 { "=\\<" } else { "?123" }.into(), ""),
            Key::Back => (String::new(), "backspace"),
            Key::Hide => (String::new(), "keyboard_hide"),
            Key::Enter => (String::new(), if self.keys.to == Typing::Search { "search" } else { "keyboard_return" }),
        };
        let s = &mut self.layers[Id::Keys as usize].s;
        s.clear(all, under);
        s.round(r, 8.0 * self.k, 0xff00_0000 | back);
        if !word.is_empty() {
            let size = if plain { 21.0 } else { 15.0 } * self.k;
            let l = self.text.line(&word, size, Weight::Regular, r.w as f32);
            self.text.draw(s, &l, r.x as f32 + (r.w as f32 - l.width) / 2.0, r.y as f32 + r.h as f32 / 2.0 + size * 0.35, 0xff00_0000 | ink);
        } else if !glyph.is_empty() {
            let g = icons::glyph(glyph, (22.0 * self.k) as i32, ink);
            s.draw(&g, g.bounds(), r.x + (r.w - g.w) / 2, r.y + (r.h - g.h) / 2, 1.0);
        }
        self.drew(Id::Keys, all);
    }

    fn cased(&self, c: char) -> char {
        if self.keys.shift > 0 && self.keys.page == 0 { c.to_uppercase().next().unwrap_or(c) } else { c }
    }

    pub fn show_keys(&mut self, to: Typing) {
        let was = std::mem::replace(&mut self.keys.to, to);
        if was != to || self.keys.up.to == 0.0 {
            (self.keys.page, self.keys.shift) = (0, 0);
            self.draw_keys();
        }
        self.keys.up.go(self.keys_height() as f32, self.keys.up.v);
        if to == Typing::Search {
            self.draw_field();
        }
    }

    pub fn hide_keys(&mut self, at_once: bool) {
        if self.keys.to == Typing::Nobody && self.keys.up.x == 0.0 {
            return;
        }
        let was = std::mem::replace(&mut self.keys.to, Typing::Nobody);
        self.keys.down.clear();
        if at_once {
            self.keys.up.jump(0.0);
        } else {
            self.keys.up.go(0.0, 0.0);
        }
        if was == Typing::Search {
            self.draw_field();
        }
        if was == Typing::Native {
            self.host_blur();
        }
    }

    pub(super) fn keys_touch(&mut self, what: Touch, id: i32, x: f32, y: f32) {
        let y = y - (self.h as f32 - self.keys.up.x);
        match what {
            Touch::Down => {
                let Some(i) = self.keys.list.iter().position(|k| k.0.has(x, y)) else { return };
                let again = if self.keys.list[i].1 == Key::Back { self.clock + 0.4 } else { f64::MAX };
                // Two thumbs: the first key counts as soon as the second goes down.
                for (_, k, _) in std::mem::take(&mut self.keys.down) {
                    self.let_go(k);
                }
                self.keys.down.push((id, i, again));
                self.draw_key(i, true);
                if again < f64::MAX {
                    self.typed(Key::Back);
                }
            }
            Touch::Move => {}
            Touch::Up => {
                if let Some(n) = self.keys.down.iter().position(|k| k.0 == id) {
                    let k = self.keys.down.remove(n).1;
                    self.let_go(k);
                }
            }
            Touch::Cancel => {
                for (_, k, _) in std::mem::take(&mut self.keys.down) {
                    self.draw_key(k, false);
                }
            }
        }
    }

    fn let_go(&mut self, i: usize) {
        self.draw_key(i, false);
        let Some(&(_, key)) = self.keys.list.get(i) else { return };
        match key {
            Key::Back => {} // already did it
            Key::Shift if self.keys.page > 0 => {
                self.keys.page = 3 - self.keys.page;
                self.draw_keys();
            }
            Key::Shift => {
                let twice = self.clock - self.keys.shift_at < 0.35;
                self.keys.shift = if self.keys.shift == 0 { 1 } else if twice && self.keys.shift == 1 { 2 } else { 0 };
                self.keys.shift_at = self.clock;
                self.draw_keys();
            }
            Key::Symbols => {
                self.keys.page = (self.keys.page == 0) as usize;
                self.draw_keys();
            }
            Key::Hide => self.hide_keys(false),
            Key::Char(c) => {
                let c = self.cased(c);
                self.typed(Key::Char(c));
                if self.keys.shift == 1 && self.keys.page == 0 {
                    self.keys.shift = 0;
                    self.draw_keys();
                }
            }
            Key::Enter => self.typed(Key::Enter),
        }
    }

    pub fn typed(&mut self, k: Key) {
        match (self.keys.to, k) {
            (Typing::Settings, _) => self.settings_key(k),
            (Typing::Native, _) => self.host_key(k),
            (Typing::Lock, _) => self.lock_key(k),
            (Typing::App, _) => self.actions.push(Action::Type(k)),
            (Typing::Search, Key::Char(c)) => {
                self.query.push(c);
                self.search();
            }
            (Typing::Search, Key::Back) => {
                if self.query.pop().is_some() {
                    self.search();
                }
            }
            (Typing::Search, Key::Enter) => {
                if let Some(&i) = self.listed.first().filter(|_| !self.query.is_empty()) {
                    let id = self.apps[i].id.clone();
                    let r = self.slot(0);
                    self.launch_from(&id, r);
                } else {
                    self.hide_keys(false);
                }
            }
            _ => {}
        }
    }

    /// True while something moves or a key repeats.
    pub(super) fn keys_tick(&mut self, dt: f32) -> bool {
        self.keys.up.step(dt);
        let mut again = false;
        for i in 0..self.keys.down.len() {
            if self.clock >= self.keys.down[i].2 {
                self.keys.down[i].2 = self.clock + 0.05;
                again = true;
            }
        }
        if again {
            self.typed(Key::Back);
        }
        self.keys.up.moving() || self.keys.down.iter().any(|k| k.2 < f64::MAX)
    }

    // --- searching -------------------------------------------------------

    /// Which apps the list shows for what was typed: names that start with it first, then words that do, then any part.
    pub(super) fn search(&mut self) {
        let q = self.query.trim().to_lowercase();
        let mut found: Vec<(u8, usize)> = self.apps.iter().enumerate().filter_map(|(i, a)| {
            let n = a.name.to_lowercase();
            let rank = if n.starts_with(&q) { 0 } else if n.split_whitespace().any(|w| w.starts_with(&q)) { 1 } else if n.contains(&q) { 2 } else { return None };
            Some((rank, i))
        }).collect();
        found.sort();
        self.listed = found.into_iter().map(|f| f.1).collect();
        self.unlight();
        (self.roll.x, self.roll.v, self.roll.to) = (0.0, 0.0, None);
        self.draw_sheet();
    }

    pub(super) fn draw_field(&mut self) {
        if !self.stamped {
            self.draw_head(0);
            self.drew(Id::Sheet, Rect::new(0, 0, self.w, self.d.head));
        }
    }

    pub(super) fn clear_query(&mut self) {
        if !self.query.is_empty() {
            self.query.clear();
            self.search();
        }
    }
}
