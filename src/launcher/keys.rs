// SPDX-License-Identifier: AGPL-3.0-or-later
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
    /// To the page of emoji.
    Emoji,
    /// One kind of emoji.
    Kind(u8),
}

/// The kernel's codes of the keys that write something, on an American keyboard.
const ROWS: [(u16, &str, &str); 4] = [
    (2, "1234567890-=", "!@#$%^&*()_+"),
    (16, "qwertyuiop[]", "QWERTYUIOP{}"),
    (30, "asdfghjkl;'`", "ASDFGHJKL:\"~"),
    (43, "\\zxcvbnm,./", "|ZXCVBNM<>?"),
];
/// The key for a letter, and whether it needs Shift.
pub fn key_for(c: char) -> Option<(u32, bool)> {
    let find = |(from, plain, shifted): (u16, &str, &str)| {
        [(plain, false), (shifted, true)]
            .into_iter()
            .find_map(|(row, shift)| Some(((from as usize + row.find(c)?) as u32, shift)))
    };
    if c == ' ' {
        Some((57, false))
    } else {
        ROWS.into_iter().find_map(find)
    }
}
fn char_for(code: u16, shift: bool) -> Option<char> {
    let find = |(from, plain, shifted): (u16, &str, &str)| {
        if shift { shifted } else { plain }
            .chars()
            .nth(code.checked_sub(from)? as usize)
    };
    if code == 57 {
        Some(' ')
    } else {
        ROWS.into_iter().find_map(find)
    }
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
    /// Shift and Caps Lock of a real keyboard.
    hard: (bool, bool),
    down: Vec<(i32, usize, f64)>, // finger, key, when it does its thing again
    /// A number pad instead of letters, for a PIN.
    pub digits: bool,
    /// Which kind of emoji the emoji page shows.
    kind: usize,
    /// A letter held down that has others behind it: finger, key, and when they show.
    pub(super) held: Option<(i32, usize, f64)>,
    /// Those others, showing: which key, the letters, where each is, and the one chosen.
    pub(super) alts: Option<(usize, Vec<char>, Vec<Rect>, usize)>,
}

impl Keys {
    pub fn new() -> Keys {
        Keys {
            up: Spring::new(0.0, 22.0, 0.5),
            to: Typing::Nobody,
            list: vec![],
            shift: 0,
            shift_at: -1.0,
            page: 0,
            hard: (false, false),
            down: vec![],
            digits: false,
            kind: 0,
            held: None,
            alts: None,
        }
    }
}

/// The accented letters behind a letter that is held. Keys of the top row also have their number.
fn others(c: char) -> &'static str {
    match c {
        'e' => "éèêëē",
        'y' => "ýÿ",
        'u' => "úùûüū",
        'i' => "íìîïī",
        'o' => "óòôöõøœ",
        'a' => "áàâäãåæā",
        's' => "ßśš",
        'd' => "ð",
        'g' => "ğ",
        'l' => "ł",
        'z' => "žźż",
        'c' => "çćč",
        'n' => "ñń",
        _ => "",
    }
}

/// The emoji page: faces, hands, hearts and a few things, as the keyboards of phones start with.
/// Kinds of emoji, three rows each: faces, hands and people, animals and plants, food, things to do and have,
/// and hearts and signs. The bottom row chooses between them by their first.
const EMOJI: [[&str; 3]; 6] = [
    ["😀😃😄😁😆😅😂🤣", "😊😇🙂😉😌😍🥰😘", "😎🤔🤨😐😴😢😭😡"],
    ["👍👎👌🤞🤟🤘👏🙌", "👋🤚🖐🙏💪🤝👀🧠", "👶🧒👦👧🧑👨👩🧓"],
    ["🐶🐱🐭🐹🐰🦊🐻🐼", "🐨🐯🦁🐮🐷🐸🐵🐔", "🌸🌹🌻🌲🍀🍁🌈🌙"],
    ["🍏🍎🍐🍊🍋🍌🍉🍇", "🍓🍒🍑🥭🍍🥥🥝🍅", "🍕🍔🍟🌭🍿🍩🍪🎂"],
    ["🏀🏈🎾🏐🎱🏓🎮🎲", "🎉🎁🎈🎄🎃🎵🎸📷", "💡📱💻📚🔑🚗🚲🏠"],
    ["💙💚💛🧡💜🖤🤍💔", "💯🔥💥💫💤💢💬💭", "🆗🆒🆕🆙🔴🟢🔵🟣"],
];

/// The letters of each layout, by the name Settings stores.
fn letters(layout: &str) -> [&'static str; 3] {
    match layout {
        "qwertz" => ["qwertzuiop", "asdfghjkl", "yxcvbnm"],
        "azerty" => ["azertyuiop", "qsdfghjklm", "wxcvbn'"],
        _ => ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
    }
}

const PAGES: [[&str; 3]; 3] = [
    ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
    ["1234567890", "@#$%&-+()", "*\"':;!?"],
    ["~`|<>[]{}^", "€£¥°§_=/\\", "«»¿¡…–•"],
];

impl Launcher {
    fn key_row(&self) -> i32 {
        let factor = self.cfg.all["kbdHeight"]
            .as_f64()
            .unwrap_or(1.)
            .clamp(0.8, 1.3) as f32;
        self.px(56. * factor)
            .min(((self.h - self.d.status - self.nav() - self.px(132.)) / 4).max(self.px(30.)))
    }

    pub(super) fn keys_height(&self) -> i32 {
        4 * self.key_row() + self.px(8.0) + self.nav()
    }

    /// Draws all keys: when it comes up and when they change.
    fn draw_keys(&mut self) {
        let (w, h, row) = (self.w, self.keys_height(), self.key_row());
        let digits = self.keys.digits;
        // A number pad is no wider than a phone.
        let side = if digits {
            (w - self.px(420.0)).max(0) / 2 + self.px(4.0)
        } else {
            self.px(4.0)
        };
        let unit = (w - 2 * side) as f32 / 10.0;
        self.keys.list.clear();
        let mut put = |line: i32, at: &mut f32, wide: f32, k: Key| {
            let x = side + (*at * unit) as i32;
            *at += wide;
            self.keys.list.push((
                Rect::new(
                    x,
                    self.k.round() as i32 * 6 + line * row,
                    side + (*at * unit) as i32 - x,
                    row,
                ),
                k,
            ));
        };
        if digits {
            for (i, l) in ["123", "456", "789"].iter().enumerate() {
                let mut at = 0.0;
                for c in l.chars() {
                    put(i as i32, &mut at, 2.5, Key::Char(c));
                }
                if i == 0 {
                    put(0, &mut at, 2.5, Key::Back);
                }
            }
            put(3, &mut 0.0, 2.5, Key::Hide);
            put(3, &mut 2.5, 2.5, Key::Char('0'));
            put(3, &mut 7.5, 2.5, Key::Enter);
        }
        let emoji = !digits && self.keys.page == 3;
        let kind = self.keys.kind.min(EMOJI.len() - 1);
        let abc = letters(&self.cfg.str("kbdLayout"));
        if emoji {
            for (i, l) in EMOJI[kind].iter().enumerate() {
                let mut at = 0.0;
                for c in l.chars() {
                    put(i as i32, &mut at, 1.25, Key::Char(c));
                }
            }
            let mut at = 0.0;
            put(3, &mut at, 1.5, Key::Symbols);
            for k in 0..EMOJI.len() {
                put(3, &mut at, 1.0, Key::Kind(k as u8));
            }
            put(3, &mut at, 2.5, Key::Back);
        }
        let faces = self.text.has_emoji();
        let rows = if self.keys.page == 0 {
            abc
        } else {
            PAGES[self.keys.page.min(2)]
        };
        for (i, l) in rows.iter().enumerate().filter(|_| !digits && !emoji) {
            // Rows of ten fill the width; shorter ones sit in the middle, the last between Shift and Back.
            let n = l.chars().count() as f32;
            let mut at = if i == 2 {
                1.5 + (7.0 - n) / 2.0
            } else {
                (10.0 - n) / 2.0
            };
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
        for (wide, k) in if digits || emoji {
            vec![]
        } else if faces {
            // Room for the emoji key: a shorter space bar.
            vec![
                (1.5, Key::Symbols),
                (1.0, Key::Emoji),
                (1.0, Key::Hide),
                (1.0, Key::Char(',')),
                (3.0, Key::Char(' ')),
                (1.0, Key::Char('.')),
                (1.5, Key::Enter),
            ]
        } else {
            vec![
                (1.5, Key::Symbols),
                (1.0, Key::Hide),
                (1.0, Key::Char(',')),
                (4.0, Key::Char(' ')),
                (1.0, Key::Char('.')),
                (1.5, Key::Enter),
            ]
        } {
            put(3, &mut at, wide, k);
        }
        let back = 0xff00_0000 | self.theme.container;
        if !self.blurs() {
            self.keys_back = None;
        } else if self.keys_back.as_ref().is_none_or(|f| (f.w, f.h) != (w, h)) {
            self.keys_back = Some(self.frost(h));
        }
        let l = &mut self.layers[Id::Keys as usize];
        if (l.s.w, l.s.h) != (w, h) {
            l.s = Surface::new(w, h);
        }
        let all = Rect::new(0, 0, w, h);
        match &self.keys_back {
            Some(f) => l.s.draw(f, all, 0, 0, 1.0),
            None => l.s.clear(all, back),
        }
        for i in 0..self.keys.list.len() {
            self.draw_key(i, false);
        }
        self.draw_pill(Id::Keys, h - self.nav(), 0xff00_0000 | self.theme.text);
        self.drew(Id::Keys, Rect::new(0, 0, w, h));
    }

    fn draw_key(&mut self, i: usize, pressed: bool) {
        let Some(&(all, key)) = self.keys.list.get(i) else {
            return;
        };
        let (gx, gy) = (self.px(3.0), self.px(4.0));
        let r = Rect::new(all.x + gx, all.y + gy, all.w - 2 * gx, all.h - 2 * gy);
        let t = &self.theme;
        let plain = matches!(key, Key::Char(_));
        let lit = key == Key::Shift && self.keys.shift > 0 && self.keys.page == 0;
        let (mut back, ink) = match key {
            Key::Enter => (t.primary, t.on_primary),
            _ if lit => (t.primary_container, t.text),
            _ if plain => (
                if t.dark {
                    t.container_highest
                } else {
                    t.surface
                },
                t.text,
            ),
            _ => (
                if t.dark {
                    t.container_high
                } else {
                    t.secondary_container
                },
                t.text,
            ),
        };
        if pressed {
            back = mix(back, ink, 0.25);
        }
        if plain && !pressed && !self.cfg.on("kbdBorders") {
            back = t.container;
        }
        let under = 0xff00_0000 | t.container;
        let (word, glyph) = match key {
            Key::Char(' ') => (String::new(), ""),
            Key::Char(c) => (self.cased(c).to_string(), ""),
            Key::Symbols => (if self.keys.page == 0 { "?123" } else { "ABC" }.into(), ""),
            Key::Shift if self.keys.page == 0 => (
                String::new(),
                if self.keys.shift == 2 {
                    "keyboard_capslock"
                } else {
                    "shift"
                },
            ),
            Key::Shift => (if self.keys.page == 1 { "=\\<" } else { "?123" }.into(), ""),
            Key::Back => (String::new(), "backspace"),
            Key::Hide => (String::new(), "keyboard_hide"),
            Key::Emoji => (String::new(), "insert_emoticon"),
            Key::Kind(k) => (
                EMOJI[k as usize][0]
                    .chars()
                    .next()
                    .unwrap_or(' ')
                    .to_string(),
                "",
            ),
            Key::Enter => (
                String::new(),
                if self.keys.to == Typing::Search {
                    "search"
                } else {
                    "keyboard_return"
                },
            ),
        };
        let number = match key {
            Key::Char(c) => self.number(c),
            _ => None,
        };
        let s = &mut self.layers[Id::Keys as usize].s;
        s.clear(all, under);
        match &self.keys_back {
            Some(f) => {
                s.draw(f, all, all.x, all.y, 1.0);
                // Keys without borders are only their letter on the frost.
                if back != t.container {
                    s.round(r, 8.0 * self.k, color(back, 0.9));
                }
            }
            None => s.round(r, 8.0 * self.k, 0xff00_0000 | back),
        }
        if !word.is_empty() {
            // Pressed, the letter grows, so that it shows past the thumb.
            let picture = word.chars().next().is_some_and(|c| c as u32 >= 0x1F000);
            let size = if plain && (pressed || picture) {
                27.0
            } else if plain {
                21.0
            } else {
                15.0
            } * self.k;
            if let Key::Char(_) = key
                && self.keys.page == 0
                && !self.keys.digits
                && let Some(n) = number
            {
                let small = 10.0 * self.k;
                let l = self
                    .text
                    .line(&n.to_string(), small, Weight::Regular, r.w as f32);
                self.text.draw(
                    s,
                    &l,
                    (r.x + r.w) as f32 - l.width - 5.0 * self.k,
                    r.y as f32 + small + 3.0 * self.k,
                    0xff00_0000 | self.theme.text_dim,
                );
            }
            let l = self.text.line(&word, size, Weight::Regular, r.w as f32);
            self.text.draw(
                s,
                &l,
                r.x as f32 + (r.w as f32 - l.width) / 2.0,
                r.y as f32 + r.h as f32 / 2.0 + size * 0.35,
                0xff00_0000 | ink,
            );
        } else if !glyph.is_empty() {
            let g = icons::glyph(glyph, (22.0 * self.k) as i32, ink);
            s.draw(
                &g,
                g.bounds(),
                r.x + (r.w - g.w) / 2,
                r.y + (r.h - g.h) / 2,
                1.0,
            );
        }
        self.drew(Id::Keys, all);
    }

    /// The bottom `h` rows of what is behind the keyboard, blurred under a veil of its colour. During the setup
    /// and on the lock screen that is the wallpaper: a plain page gives no frost, and nothing behind the lock may show.
    fn frost(&mut self, h: i32) -> Surface {
        let w = self.w;
        self.frosting = true;
        self.frost_at = self.clock;
        let mut all = Surface::new(w, self.h);
        if self.lock_put().is_some() || !self.cfg.on("setupDone") || self.wall.w != w {
            if self.wall.w == w && self.wall.h == self.h {
                all = self.wall.clone();
            } else {
                all.clear(all.bounds(), 0xff00_0000 | self.theme.container);
            }
        } else {
            let scene = self.scene_below(None);
            self.compose_scene(&mut all, &scene);
        }
        let mut s = Surface::new(w, h);
        s.draw(&all, Rect::new(0, self.h - h, w, h), 0, 0, 1.0);
        let mut s = s.blurred();
        let veil = if self.theme.dark { 0.6 } else { 0.45 };
        s.fill(s.bounds(), color(self.theme.container, veil));
        self.redraws += (w * h) as u64;
        self.frosting = false;
        s
    }

    fn cased(&self, c: char) -> char {
        if self.keys.shift > 0 && self.keys.page == 0 {
            c.to_uppercase().next().unwrap_or(c)
        } else {
            c
        }
    }

    /// Letters or a number pad; drawn again at once if it is showing.
    pub(super) fn set_digits(&mut self, digits: bool) {
        if self.keys.digits != digits {
            self.keys.digits = digits;
            self.keys.page = 0;
            if self.keys.up.to > 0.0 {
                self.draw_keys();
            }
        }
    }

    pub fn show_keys(&mut self, to: Typing) {
        if to != Typing::Native {
            // Only our own apps' fields ask for numbers.
            self.keys.digits = false;
        }
        let was = std::mem::replace(&mut self.keys.to, to);
        if was != to || self.keys.up.to == 0.0 {
            (self.keys.page, self.keys.shift) = (0, 0);
            if self.keys.up.x < 1.0 {
                // Coming up: what is behind it now.
                self.keys_back = None;
            }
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
                let Some(i) = self.keys.list.iter().position(|k| k.0.has(x, y)) else {
                    return;
                };
                let again = if self.keys.list[i].1 == Key::Back {
                    self.clock + 0.4
                } else {
                    f64::MAX
                };
                // Two thumbs: the first key counts as soon as the second goes down; letters behind it go.
                if self.keys.alts.take().is_some() {
                    self.keys.down.clear();
                    self.draw_keys();
                }
                for (_, k, _) in std::mem::take(&mut self.keys.down) {
                    self.let_go(k);
                }
                self.keys.down.push((id, i, again));
                self.keys.held = match self.keys.list[i].1 {
                    Key::Char(c)
                        if self.keys.page == 0
                            && (!others(c).is_empty() || self.number(c).is_some()) =>
                    {
                        Some((id, i, self.clock + 0.4))
                    }
                    _ => None,
                };
                self.draw_key(i, true);
                if again < f64::MAX {
                    self.typed(Key::Back);
                }
            }
            Touch::Move => {
                if let Some((key, _, boxes, pick)) = &self.keys.alts
                    && self.keys.down.iter().any(|d| d.0 == id && d.1 == *key)
                {
                    let near = (0..boxes.len())
                        .min_by_key(|&j| ((boxes[j].x + boxes[j].w / 2) as f32 - x).abs() as i32)
                        .unwrap_or(0);
                    if near != *pick {
                        self.keys.alts.as_mut().unwrap().3 = near;
                        self.draw_alts();
                    }
                }
            }
            Touch::Up => {
                if self.keys.held.is_some_and(|h| h.0 == id) {
                    self.keys.held = None;
                }
                let mine = self
                    .keys
                    .alts
                    .as_ref()
                    .is_some_and(|al| self.keys.down.iter().any(|d| d.0 == id && d.1 == al.0));
                if let Some((key, list, _, pick)) = self.keys.alts.take_if(|_| mine) {
                    // The letter chosen instead of the one held.
                    self.keys.down.retain(|d| d.1 != key);
                    let c = self.cased(list[pick]);
                    self.draw_keys();
                    self.typed(Key::Char(c));
                    if self.keys.shift == 1 {
                        self.keys.shift = 0;
                        self.draw_keys();
                    }
                    return;
                }
                if let Some(n) = self.keys.down.iter().position(|k| k.0 == id) {
                    let k = self.keys.down.remove(n).1;
                    self.let_go(k);
                }
            }
            Touch::Cancel => {
                self.keys.held = None;
                if self.keys.alts.take().is_some() {
                    self.draw_keys();
                }
                for (_, k, _) in std::mem::take(&mut self.keys.down) {
                    self.draw_key(k, false);
                }
            }
        }
    }

    fn let_go(&mut self, i: usize) {
        self.draw_key(i, false);
        let Some(&(_, key)) = self.keys.list.get(i) else {
            return;
        };
        match key {
            Key::Back => {} // already did it
            Key::Shift if self.keys.page > 0 => {
                self.keys.page = 3 - self.keys.page;
                self.draw_keys();
            }
            Key::Shift => {
                let twice = self.clock - self.keys.shift_at < 0.35;
                self.keys.shift = if self.keys.shift == 0 {
                    1
                } else if twice && self.keys.shift == 1 {
                    2
                } else {
                    0
                };
                self.keys.shift_at = self.clock;
                self.draw_keys();
            }
            Key::Symbols => {
                self.keys.page = (self.keys.page == 0) as usize;
                self.draw_keys();
            }
            Key::Hide => self.hide_keys(false),
            Key::Emoji => {
                self.keys.page = 3;
                self.draw_keys();
            }
            Key::Kind(k) => {
                self.keys.kind = k as usize;
                self.draw_keys();
            }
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
                self.launch_first_result();
            }
            _ => {}
        }
    }

    fn launch_first_result(&mut self) {
        if let Some(&i) = self.listed.first().filter(|_| !self.query.is_empty()) {
            let id = self.apps[i].id.clone();
            self.launch_from(&id, self.slot(0));
        } else {
            self.hide_keys(false);
        }
    }

    fn written(&self, code: u16) -> Option<char> {
        let (shift, caps) = self.keys.hard;
        let c = char_for(code, shift)?;
        Some(if caps && c.is_ascii_alphabetic() {
            (c as u8 ^ 32) as char
        } else {
            c
        })
    }
    /// A key of a real keyboard, which is taken for an American one.
    pub fn hard_key(&mut self, code: u16, v: i32) {
        // Linux sends either KEY_SYSRQ or KEY_PRINT for Print Screen.
        if matches!(code, 99 | 210) {
            if v == 1 {
                self.request_screenshot();
            }
            return;
        }
        const ESC: u16 = 1;
        const META: u16 = 125;
        let down = v > 0;
        match code {
            42 | 54 => self.keys.hard.0 = down,
            58 if v == 1 => self.keys.hard.1 ^= true,
            _ => {}
        }
        if v == 1 {
            self.set_screen(true);
        }
        if self.desk.on && self.window.is_none() && !self.locked() {
            // Windows keep their keys, and the key with the logo opens the start menu.
            if code == META {
                if v == 1 {
                    self.desk_menu_key();
                }
                return;
            }
            return self.actions.push(Action::Key(code, v));
        }
        if code == META && v == 1 && !self.locked() {
            return if self.window.is_some() {
                self.leave_window()
            } else {
                self.home()
            };
        }
        let app = self.window.as_ref().is_some_and(|w| !w.id.starts_with('@'))
            && !self.locked()
            && self.shade.open.x == 0.0
            && !self.recents.on;
        if app {
            if v == 1 {
                self.hide_app_keys(); // no need for two
            }
            return self.actions.push(Action::Key(code, v));
        }
        if !down {
            return;
        }
        if self.locked() {
            let k = match code {
                14 => Key::Back,
                28 | 96 => Key::Enter,
                _ => match self.written(code) {
                    Some(c) => Key::Char(c),
                    None => return,
                },
            };
            return self.lock_hard(k);
        }
        if self.opened()
            && self.window.is_none()
            && !self.recents.on
            && self.shade.open.x == 0.0
            && matches!(self.over, Over::None)
            && (self.keys.to == Typing::Search || self.keys.to == Typing::Nobody)
        {
            match (code, self.written(code)) {
                (ESC, _) if !self.query.is_empty() => return self.clear_query(),
                (14, _) if !self.query.is_empty() => {
                    self.query.pop();
                    return self.search();
                }
                (28 | 96, _) if !self.query.is_empty() => return self.launch_first_result(),
                (_, Some(c)) if !c.is_control() => {
                    self.query.push(c);
                    return self.search();
                }
                _ => {}
            }
        }
        match (code, self.keys.to) {
            (ESC, _) if self.shade.open.to > 0.0 => self.shade.open.go(0.0, 0.0),
            (ESC, _) => match self.window.as_ref().map(|w| w.id.as_str()) {
                Some(super::settings::PANEL) => self.settings_back(),
                Some(id) if id.starts_with('@') => self.host_back(),
                _ => self.home(),
            },
            (14, _) => self.typed(Key::Back),
            (28 | 96, _) => self.typed(Key::Enter),
            _ => {
                if let Some(c) = self.written(code) {
                    self.typed(Key::Char(c));
                }
            }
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
        // Twice a second at most, and not while a key is held.
        if self.frost_stale && self.clock - self.frost_at > 0.5 && self.keys.down.is_empty() {
            self.frost_stale = false;
            self.keys_back = None;
            self.draw_keys();
        }
        if let Some((_, i, when)) = self.keys.held
            && self.clock >= when
        {
            self.keys.held = None;
            self.open_alts(i);
        }
        self.keys.up.moving()
            || self.frost_stale
            || self.keys.held.is_some()
            || self.keys.down.iter().any(|k| k.2 < f64::MAX)
    }

    /// The letters behind a held one, in a strip over the row next to it.
    /// The number a letter of the top row has behind it, in the layout chosen.
    fn number(&self, c: char) -> Option<char> {
        let at = letters(&self.cfg.str("kbdLayout"))[0].find(c)?;
        "1234567890".chars().nth(at)
    }

    fn open_alts(&mut self, i: usize) {
        let Some(&(r, Key::Char(c))) = self.keys.list.get(i) else {
            return;
        };
        let list: Vec<char> = self
            .number(c)
            .into_iter()
            .chain(others(c).chars())
            .collect();
        let row = self.key_row();
        let y = if r.y >= row { r.y - row } else { r.y + row };
        let n = list.len() as i32;
        let (left, right) = (self.px(4.0), self.w - self.px(4.0));
        let x = (r.x - (n - 1) * r.w / 2).clamp(left, (right - n * r.w).max(left));
        let boxes = (0..n)
            .map(|j| Rect::new(x + j * r.w, y, r.w, row))
            .collect();
        // The accented letters first, where there are any: the number is already on the key.
        // As on phones, letting go without sliding gives the number, or else the first accent.
        let pick = 0;
        self.keys.alts = Some((i, list, boxes, pick));
        self.draw_alts();
    }

    fn draw_alts(&mut self) {
        let Some((_, list, boxes, pick)) = self.keys.alts.clone() else {
            return;
        };
        let t = self.theme.clone();
        let (a, z) = (boxes[0], boxes[boxes.len() - 1]);
        let all = Rect::new(a.x, a.y, z.x + z.w - a.x, a.h);
        let words: Vec<String> = list.iter().map(|c| self.cased(*c).to_string()).collect();
        let pad = self.px(2.0);
        let s = &mut self.layers[Id::Keys as usize].s;
        let back = Rect::new(all.x - pad, all.y - pad, all.w + 2 * pad, all.h + 2 * pad);
        s.round(back, 12.0 * self.k, 0xff00_0000 | t.text_dim);
        s.round(all, 10.0 * self.k, 0xff00_0000 | t.surface);
        for (j, (b, c)) in boxes.iter().zip(&words).enumerate() {
            let (fill, ink) = if j == pick {
                (t.primary, t.on_primary)
            } else {
                (t.surface, t.text)
            };
            let r = Rect::new(b.x + pad, b.y + pad, b.w - 2 * pad, b.h - 2 * pad);
            s.round(r, 8.0 * self.k, 0xff00_0000 | fill);
            let size = 22.0 * self.k;
            let l = self.text.line(c, size, Weight::Regular, r.w as f32);
            self.text.draw(
                s,
                &l,
                r.x as f32 + (r.w as f32 - l.width) / 2.0,
                r.y as f32 + r.h as f32 / 2.0 + size * 0.35,
                0xff00_0000 | ink,
            );
        }
        self.drew(
            Id::Keys,
            back.clip(&self.layers[Id::Keys as usize].s.bounds()),
        );
    }

    // --- searching -------------------------------------------------------

    /// Which apps the list shows for what was typed: names that start with it first, then words that do, then any part.
    pub(super) fn search(&mut self) {
        let q = self.query.trim().to_lowercase();
        let words: Vec<_> = q.split_whitespace().collect();
        let mut found: Vec<(u8, usize)> = self
            .apps
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let n = a.name.to_lowercase();
                let rank = if n.starts_with(&q) {
                    0
                } else if n.split_whitespace().any(|w| w.starts_with(&q)) {
                    1
                } else if n.contains(&q) {
                    2
                } else if words
                    .iter()
                    .all(|q| n.split_whitespace().any(|w| w.starts_with(q)))
                {
                    3
                } else if words.iter().all(|q| a.id.to_lowercase().contains(q)) {
                    4
                } else {
                    return None;
                };
                Some((rank, i))
            })
            .collect();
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
