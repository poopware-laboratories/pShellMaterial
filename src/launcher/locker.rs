// SPDX-License-Identifier: AGPL-3.0-or-later
//! The lock screen, the menu of the power button, and when the screen goes off.

use super::*;
use crate::users::lock::{Method, Vault};
use std::sync::mpsc::{Receiver, channel};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Press {
    Digit(char),
    Back,
    Enter,
    /// Between PIN and password.
    Other,
    /// The next person, on the login screen.
    Who,
    Field,
    /// A shortcut in a corner: 0 left, 1 right.
    Corner(u8),
}

/// What the power button's menu offers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leave {
    Lock,
    Sleep,
    /// Back to the login screen, where others can come in.
    Out,
    Restart,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum MenuChoice {
    Leave(Leave),
    Screenshot,
}

/// Seconds from turning the screen off by the button to sleeping.
const NAP: f64 = 6.0;

pub(super) struct Locker {
    pub(super) on: bool,
    pub(super) vault: Vault,
    asking: bool,
    /// Typing the account's password.
    account: bool,
    typed: String,
    pub(super) hint: String,
    pub(super) busy: Option<Receiver<(Vault, bool, String)>>,
    pub(super) hits: Vec<(Rect, Press)>,
    /// How far it is pushed up.
    up: Spring,
    from: Option<(f32, f32)>,
    lit: Option<Press>,
    /// When the finger came down, to hold a shortcut rather than brush it.
    down_at: f64,
    /// The reader waits for a finger, and the earliest time to ask it again.
    scan: bool,
    again: f64,
    misses: u8,
    /// On the login screen: everybody, and who it is for.
    people: Vec<crate::users::people::Person>,
    who: usize,
    /// The last second that was counted down.
    waited: i64,

    // --- the screen
    pub(super) dark: bool,
    seen: f64,
    since: f64,
    nap: Option<f64>,
    held: Option<f64>,
    was_on: bool,
    woke: f64,
    /// When the device was last back from sleeping.
    back: f64,
    /// An app wants the screen to stay on.
    pub(super) awake: bool,

    // --- the menu
    pub(super) menu: bool,
    sure: Option<Leave>,
    pub(super) choices: Vec<(Rect, MenuChoice)>,
}

impl Locker {
    pub(super) fn new(vault: Vault) -> Locker {
        Locker {
            on: false,
            vault,
            asking: false,
            account: false,
            typed: String::new(),
            hint: String::new(),
            busy: None,
            hits: vec![],
            up: Spring::new(0.0, 16.0, 0.5),
            from: None,
            lit: None,
            down_at: 0.0,
            scan: false,
            again: 0.0,
            misses: 0,
            people: vec![],
            who: 0,
            waited: 0,
            dark: false,
            seen: 0.0,
            since: 0.0,
            nap: None,
            held: None,
            was_on: true,
            woke: -9.0,
            back: -9.0,
            awake: false,
            menu: false,
            sure: None,
            choices: vec![],
        }
    }
}

impl Launcher {
    /// The call screen is the only thing that shows over the lock, and nothing is seen behind it as it comes and goes.
    pub(super) fn locked(&self) -> bool {
        self.lock.on && !(self.front() == Some("@call") && self.settled())
    }
    /// At the start of the session.
    pub fn lock_at_start(&mut self) {
        if self.cfg.on("lockOnStart") && self.lock.vault.secure() {
            self.lock_now();
        }
    }
    pub fn lock_now(&mut self) {
        self.lock.vault = Vault::load(self.cfg.dir());
        if self.greeting() {
            return;
        }
        if !self.lock.on {
            self.shade.open.jump(0.0);
            if self.front() != Some("@call") {
                self.hide_keys(true);
            }
            self.close_over();
            self.close_recents();
            self.owners.clear();
        }
        self.lock.on = true;
        (self.lock.again, self.lock.misses) = (0.0, 0);
        self.lock.up.jump(0.0);
        self.lock_reset();
    }
    /// Makes this the login screen. It stays until somebody is logged in.
    pub fn greet(&mut self, people: Vec<crate::users::people::Person>) {
        self.lock.people = people;
        (self.lock.on, self.lock.asking) = (true, true);
        self.draw_lock();
    }
    fn greeting(&self) -> bool {
        !self.lock.people.is_empty()
    }

    fn lock_reset(&mut self) {
        if self.greeting() {
            return;
        }
        let l = &mut self.lock;
        l.typed.clear();
        l.hint.clear();
        (l.asking, l.from, l.lit) = (false, None, None);
        l.account = l.vault.method() == Method::Password;
        if self.keys.to == Typing::Lock {
            self.hide_keys(true);
        }
        self.draw_lock();
    }
    fn unlock(&mut self) {
        self.lock_reset();
        self.lock.up.go(self.h as f32, self.lock.up.v.max(0.0));
    }

    /// Time, notifications or the battery changed.
    pub(super) fn lock_changed(&mut self) {
        if self.lock.on {
            self.draw_lock();
        }
    }

    fn lock_pad(&self) -> Rect {
        // Beside the clock where the screen is wide, below it elsewhere.
        let (w, h) = (self.w, self.h);
        if w > h {
            Rect::new(w / 2, self.d.status, w / 2, h - self.d.status)
        } else {
            Rect::new(0, h * 36 / 100, w, h - h * 36 / 100)
        }
    }

    pub(super) fn draw_lock(&mut self) {
        let (w, h, k) = (self.w, self.h, self.k);
        let px = |v: f32| (v * k).round() as i32;
        let mut s = match &self.wall_under {
            Some(u) if (u.w, u.h) == (w, h) => u.clone(),
            _ => Surface::new(w, h),
        };
        let (ink, shade) = self.ink();
        let asking = self.lock.asking;
        if asking {
            // Calm behind the digits, and readable on any picture.
            s.fill(s.bounds(), color(self.theme.surface, 0.82));
        }
        let (ink, shade) = if asking {
            (0xff00_0000 | self.theme.text, false)
        } else {
            (ink, shade)
        };
        let dim = if asking {
            0xff00_0000 | self.theme.text_dim
        } else {
            ink
        };
        let layer = &mut self.layers[Id::Lock as usize];
        layer.opaque = true;
        layer.set(s);
        self.status_on(Id::Lock, 0, ink, shade);
        let mut s = std::mem::take(&mut self.layers[Id::Lock as usize].s);
        let wide = w > h;
        let room = if wide { w / 2 } else { w };
        let mut y = self.d.status
            + if wide {
                px(96.0)
            } else {
                (h as f32 * if asking { 0.1 } else { 0.14 }) as i32
            };
        let big = if asking && !wide { 52.0 } else { 76.0 }
            * if asking {
                1.0
            } else {
                self.cfg.num("lockClockSize").clamp(0.6, 1.5)
            };
        // In the middle, or on the left as some lock screens have it.
        let left = self.cfg.str("lockClockPos") == "left" && !asking;
        let place = |width: f32| {
            if left {
                24.0 * k
            } else {
                (room as f32 - width) / 2.0
            }
        };
        let l = self.text.line(
            &self.now,
            big * k * if self.now.len() > 5 { 0.7 } else { 1.0 },
            Weight::Regular,
            room as f32,
        );
        // A bigger clock pushes what is below it down.
        y += px((big - 76.0).max(0.0) * 0.7);
        self.text
            .draw_shaded(&mut s, &l, place(l.width), y as f32, ink, shade);
        y += px(34.0);
        let l = self.text.line(
            &format!("{}, {}", self.date.0, self.date.1),
            17.0 * k,
            Weight::Regular,
            room as f32,
        );
        self.text
            .draw_shaded(&mut s, &l, place(l.width), y as f32, dim, shade);
        y += px(34.0);

        let shown = self.cfg.str("lockNotesShow").to_owned();
        if (!asking || wide) && shown == "count" && !self.shade.notes.is_empty() {
            // Only how many, for a lock screen others may see.
            let n = self.shade.notes.len();
            let l = self.text.line(
                &format!("{n} notification{}", if n == 1 { "" } else { "s" }),
                14.0 * k,
                Weight::Medium,
                room as f32,
            );
            let (pw, ph) = (l.width.ceil() as i32 + px(32.0), px(32.0));
            let r = Rect::new(place(pw as f32) as i32, y, pw, ph);
            s.round(r, ph as f32 / 2.0, color(self.theme.container, 0.85));
            self.text.draw(
                &mut s,
                &l,
                (r.x + px(16.0)) as f32,
                (y + px(21.0)) as f32,
                0xff00_0000 | self.theme.text,
            );
        }
        if (!asking || wide) && !matches!(shown.as_str(), "count" | "none") {
            let hide = self.lock.vault.secure() && !self.cfg.on("lockNotes");
            let cw = (room - px(32.0)).min(px(420.0));
            let (high, t) = (px(64.0), &self.theme);
            let fits = ((h - px(76.0) - y) / (high + px(6.0))).clamp(0, 5) as usize;
            for n in self.shade.notes.iter().take(fits) {
                let r = Rect::new((room - cw) / 2, y, cw, high);
                s.round(r, 20.0 * k, color(t.container, 0.92));
                let inner = (cw - px(36.0)) as f32;
                let (a, b) = if hide {
                    (n.app.as_str(), "Unlock to read")
                } else {
                    (
                        if n.title.is_empty() {
                            n.app.as_str()
                        } else {
                            n.title.as_str()
                        },
                        n.body.as_str(),
                    )
                };
                let l = self.text.line(a, 14.5 * k, Weight::Medium, inner);
                self.text.draw(
                    &mut s,
                    &l,
                    (r.x + px(18.0)) as f32,
                    (y + px(27.0)) as f32,
                    0xff00_0000 | t.text,
                );
                let l = self.text.line(
                    b.lines().next().unwrap_or(""),
                    13.5 * k,
                    Weight::Regular,
                    inner,
                );
                self.text.draw(
                    &mut s,
                    &l,
                    (r.x + px(18.0)) as f32,
                    (y + px(47.0)) as f32,
                    0xff00_0000 | t.text_dim,
                );
                y += high + px(6.0);
            }
        }
        self.lock.hits.clear();
        if asking {
            self.draw_pad(&mut s);
        } else {
            let l = self.text.line(
                if self.lock.hint.is_empty() {
                    "Swipe up to open"
                } else {
                    &self.lock.hint
                },
                14.0 * k,
                Weight::Regular,
                w as f32,
            );
            self.draw_corners(&mut s);
            let y = (h - px(34.0)) as f32;
            let g = icons::glyph("lock", px(16.0), ink & 0xff_ffff);
            let x = (w as f32 - l.width) / 2.0;
            self.text.draw_shaded(&mut s, &l, x, y, ink, shade);
            if self.lock.vault.secure() {
                s.draw(
                    &g,
                    g.bounds(),
                    x as i32 - g.w - px(8.0),
                    y as i32 - g.h + px(3.0),
                    1.0,
                );
            }
        }
        self.layers[Id::Lock as usize].set(s);
    }

    fn draw_pad(&mut self, s: &mut Surface) {
        let k = self.k;
        let px = |v: f32| (v * k).round() as i32;
        let a = self.lock_pad();
        let t = &self.theme;
        let solid = |c: u32| 0xff00_0000 | c;
        let wait = self.lock.vault.wait();
        let say = if self.lock.busy.is_some() {
            "Checking…".into()
        } else if wait > 90 {
            format!("Try again in {} minutes", (wait + 59) / 60)
        } else if wait > 0 {
            format!("Try again in {wait} seconds")
        } else if !self.lock.hint.is_empty() {
            self.lock.hint.clone()
        } else if let Some(p) = self.lock.people.get(self.lock.who) {
            format!("Password of {}", p.full)
        } else if self.lock.account {
            "Your password".into()
        } else {
            "Your PIN".into()
        };
        let mid = a.x + a.w / 2;
        let l = self.text.line(&say, 15.0 * k, Weight::Medium, a.w as f32);
        let mut y = a.y + px(22.0);
        self.text.draw(
            s,
            &l,
            mid as f32 - l.width / 2.0,
            y as f32,
            solid(t.text_dim),
        );
        y += px(18.0);
        let mut hits = vec![];
        let dots = self.lock.typed.chars().count();
        if self.lock.account {
            let r = Rect::new(
                mid - px(150.0).min(a.w / 2 - px(16.0)),
                y,
                px(300.0).min(a.w - px(32.0)),
                px(54.0),
            );
            s.round(r, r.h as f32 / 2.0, solid(t.container_highest));
            let l = self.text.line(
                &"•".repeat(dots.min(24)),
                18.0 * k,
                Weight::Regular,
                (r.w - px(40.0)) as f32,
            );
            self.text.draw(
                s,
                &l,
                (r.x + px(22.0)) as f32,
                (r.y + px(34.0)) as f32,
                solid(t.text),
            );
            hits.push((r, Press::Field));
            y += r.h + px(14.0);
        } else {
            // As many dots as digits were typed.
            let (d, gap) = (px(12.0), px(10.0));
            let n = dots.min(16) as i32;
            let mut x = mid - (n * d + (n - 1) * gap) / 2;
            for _ in 0..n {
                s.round(Rect::new(x, y, d, d), d as f32 / 2.0, solid(t.text));
                x += d + gap;
            }
            y += px(28.0);
            let gap = px(12.0);
            let foot = px(58.0);
            let size = ((a.y + a.h - foot - y - 3 * gap) / 4)
                .min((a.w - px(48.0) - 2 * gap) / 3)
                .min(px(76.0));
            let keys = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '<', '0', '>'];
            for (i, c) in keys.into_iter().enumerate() {
                let r = Rect::new(
                    mid - (3 * size + 2 * gap) / 2 + i as i32 % 3 * (size + gap),
                    y + i as i32 / 3 * (size + gap),
                    size,
                    size,
                );
                let press = match c {
                    '<' => Press::Back,
                    '>' => Press::Enter,
                    c => Press::Digit(c),
                };
                let lit = self.lock.lit == Some(press);
                let (back, ink) = match press {
                    Press::Enter => (Some(t.primary), t.on_primary),
                    Press::Back => (None, t.text),
                    _ => (Some(t.secondary_container), t.on_secondary_container),
                };
                if let Some(b) = back {
                    s.round(
                        r,
                        if lit {
                            size as f32 * 0.28
                        } else {
                            size as f32 / 2.0
                        },
                        solid(b),
                    );
                }
                if let Press::Digit(c) = press {
                    let l = self
                        .text
                        .line(&c.to_string(), 26.0 * k, Weight::Regular, size as f32);
                    self.text.draw(
                        s,
                        &l,
                        r.x as f32 + (size as f32 - l.width) / 2.0,
                        r.y as f32 + size as f32 / 2.0 + 9.4 * k,
                        solid(ink),
                    );
                } else {
                    let g = icons::glyph(
                        if press == Press::Back {
                            "backspace"
                        } else {
                            "arrow_forward"
                        },
                        px(26.0),
                        ink,
                    );
                    s.draw(
                        &g,
                        g.bounds(),
                        r.x + (size - g.w) / 2,
                        r.y + (size - g.h) / 2,
                        1.0,
                    );
                }
                hits.push((r, press));
            }
            y += 4 * (size + gap);
        }
        let more = if self.greeting() {
            if self.lock.account {
                "Number keys"
            } else {
                "Letters"
            }
        } else if self.lock.account {
            "Use PIN"
        } else {
            "Use password"
        };
        if self.lock.vault.method() == Method::Pin || self.greeting() {
            let l = self.text.line(more, 14.5 * k, Weight::Medium, a.w as f32);
            let r = Rect::new(
                mid - l.width as i32 / 2 - px(20.0),
                y,
                l.width as i32 + px(40.0),
                px(44.0),
            );
            self.text.draw(
                s,
                &l,
                (r.x + px(20.0)) as f32,
                (r.y + px(27.0)) as f32,
                solid(t.primary),
            );
            hits.push((r, Press::Other));
            if self.lock.people.len() > 1 {
                // Above, beside the name of who it is for.
                let r = Rect::new(a.x + a.w - px(76.0), a.y - px(6.0), px(48.0), px(48.0));
                let g = icons::glyph("group", px(24.0), t.primary);
                s.draw(
                    &g,
                    g.bounds(),
                    r.x + (r.w - g.w) / 2,
                    r.y + (r.h - g.h) / 2,
                    1.0,
                );
                hits.push((r, Press::Who));
            }
        }
        self.lock.hits = hits;
    }

    pub(super) fn lock_touch(&mut self, what: Touch, x: f32, y: f32) {
        let k = self.k;
        match what {
            Touch::Down => {
                self.speed.start(self.clock, x, y);
                self.lock.from = Some((x, y));
                self.lock.down_at = self.clock;
                let press = self.lock.hits.iter().find(|h| h.0.has(x, y)).map(|h| h.1);
                if press.is_some() {
                    self.lock.lit = press;
                    self.draw_lock();
                }
            }
            Touch::Move => {
                self.speed.add(self.clock, x, y);
                let Some((_, y0)) = self.lock.from else {
                    return;
                };
                if !self.lock.vault.secure() && !self.greeting() {
                    self.lock.up.jump((y0 - y).clamp(0.0, self.h as f32));
                } else if y0 - y > 60.0 * k && !self.lock.asking {
                    self.lock.asking = true;
                    self.lock.from = None;
                    if self.lock.account {
                        self.show_keys(Typing::Lock);
                    }
                    self.draw_lock();
                } else if y - y0 > 90.0 * k && self.lock.asking && !self.greeting() {
                    self.lock_reset();
                }
            }
            Touch::Up | Touch::Cancel => {
                let from = self.lock.from.take();
                let press = self.lock.lit.take();
                if press.is_some() {
                    self.draw_lock();
                }
                if !self.lock.vault.secure() && !self.greeting() {
                    let up = -self.speed.get(self.clock).1;
                    if self.lock.up.x > self.h as f32 / 4.0
                        || up > 600.0 * k && self.lock.up.x > 0.0
                    {
                        self.lock.up.v = up;
                        self.unlock();
                    } else {
                        self.lock.up.go(0.0, up);
                    }
                }
                let Some((x0, y0)) =
                    from.filter(|f| what == Touch::Up && (f.0 - x).hypot(f.1 - y) < 24.0 * k)
                else {
                    return;
                };
                if let Some(p) =
                    press.filter(|p| self.lock.hits.iter().any(|h| h.1 == *p && h.0.has(x0, y0)))
                {
                    self.lock_press(p);
                }
            }
        }
    }

    /// What a corner of the lock screen does: nothing, the torch or Do not disturb.
    fn corner(&self, n: u8) -> &str {
        self.cfg.str(if n == 0 { "lockLeft" } else { "lockRight" })
    }

    fn draw_corners(&mut self, s: &mut Surface) {
        let k = self.k;
        let px = |v: f32| (v * k).round() as i32;
        let size = px(52.0);
        for n in 0..2u8 {
            let (glyph, on) = match self.corner(n) {
                "torch" => ("bolt", self.system.torch == Some(true)),
                "dnd" => ("do_not_disturb_on", self.cfg.on("dnd")),
                _ => continue,
            };
            let x = if n == 0 {
                px(28.0)
            } else {
                self.w - px(28.0) - size
            };
            let r = Rect::new(x, self.h - px(52.0) - size, size, size);
            let lit = self.lock.lit == Some(Press::Corner(n));
            let t = &self.theme;
            let (back, ink) = if on {
                (0xff00_0000 | t.primary, t.on_primary)
            } else {
                (color(t.container, if lit { 1.0 } else { 0.7 }), t.text)
            };
            // Held, it grows a little, to say it heard.
            let r = if lit {
                Rect::new(r.x - px(4.0), r.y - px(4.0), r.w + px(8.0), r.h + px(8.0))
            } else {
                r
            };
            s.round(r, r.w as f32 / 2.0, back);
            let g = icons::glyph(glyph, px(24.0), ink);
            s.draw(
                &g,
                g.bounds(),
                r.x + (r.w - g.w) / 2,
                r.y + (r.h - g.h) / 2,
                1.0,
            );
            self.lock.hits.push((r, Press::Corner(n)));
        }
    }

    fn lock_press(&mut self, p: Press) {
        if let Press::Corner(n) = p {
            // Held, not brushed: a pocket should not light the torch.
            if self.clock - self.lock.down_at < 0.35 {
                self.lock.hint = "Hold to use".into();
                return self.draw_lock();
            }
            match self.corner(n) {
                "torch" => {
                    if let Some(on) = self.system.torch {
                        self.system.torch = Some(!on);
                        self.actions.push(Action::Change(Change::Torch(!on)));
                    }
                }
                "dnd" => {
                    let on = self.cfg.on("dnd");
                    self.cfg.all.insert("dnd".into(), (!on).into());
                    self.actions.push(Action::Save(vec!["dnd"]));
                }
                _ => {}
            }
            self.lock.hint.clear();
            return self.draw_lock();
        }
        match p {
            Press::Who => {
                self.lock.who = (self.lock.who + 1) % self.lock.people.len();
                self.lock.typed.clear();
                self.lock.hint.clear();
            }
            Press::Field => return self.show_keys(Typing::Lock),
            Press::Other => {
                self.lock.account = !self.lock.account;
                self.lock.typed.clear();
                self.lock.hint.clear();
                if self.lock.account {
                    self.show_keys(Typing::Lock)
                } else {
                    self.hide_keys(false)
                }
            }
            _ if self.lock.busy.is_some() || self.lock.vault.wait() > 0 => {}
            Press::Digit(c) if self.lock.typed.len() < 32 => {
                self.lock.hint.clear();
                self.lock.typed.push(c);
            }
            Press::Back => drop(self.lock.typed.pop()),
            Press::Enter => self.lock_check(),
            _ => {}
        }
        self.draw_lock();
    }
    pub(super) fn lock_key(&mut self, k: Key) {
        if self.lock.busy.is_some() || self.lock.vault.wait() > 0 {
            return;
        }
        match k {
            Key::Enter => self.lock_check(),
            Key::Back => drop(self.lock.typed.pop()),
            Key::Char(c) if self.lock.typed.len() < 200 => self.lock.typed.push(c),
            _ => return,
        }
        self.draw_lock();
    }
    /// From a real keyboard: no need to swipe first.
    pub(super) fn lock_hard(&mut self, k: Key) {
        if self.lock.menu {
            return;
        }
        if !self.lock.asking && !self.greeting() {
            if !self.lock.vault.secure() {
                return self.unlock();
            }
            self.lock.asking = true;
        }
        self.lock_key(k);
    }
    fn lock_check(&mut self) {
        if self.lock.typed.is_empty() {
            return;
        }
        let (secret, account) = (std::mem::take(&mut self.lock.typed), self.lock.account);
        let mut vault = Vault::load(self.cfg.dir());
        let (send, got) = channel();
        self.lock.busy = Some(got);
        let person = self.lock.people.get(self.lock.who).map(|p| p.name.clone());
        std::thread::spawn(move || {
            let r = match person {
                Some(p) => crate::users::greetd::login(&p, &secret, &["pshellmaterial-session"]),
                None if vault.verify(&secret, account) => Ok(()),
                None => Err(if !account && vault.method() == Method::Pin {
                    "Wrong PIN. Try again."
                } else {
                    "Wrong password. Try again."
                }
                .into()),
            };
            let _ = send.send((vault, r.is_ok(), r.err().unwrap_or_default()));
        });
    }

    /// The fingerprint reader has news.
    pub fn finger_said(&mut self, v: crate::services::finger::Verdict) {
        use crate::services::finger::Verdict;
        if !self.lock.scan {
            return;
        }
        let hint = match v {
            Verdict::Match => {
                self.lock.scan = false;
                self.actions.push(Action::Scan(false));
                return self.unlock();
            }
            Verdict::No => {
                // Starts again in a moment; a few wrong ones and it takes the PIN.
                (self.lock.scan, self.lock.misses) = (false, self.lock.misses + 1);
                self.lock.again = self.clock + if self.lock.misses < 5 { 0.8 } else { f64::MAX };
                "Finger not recognised".into()
            }
            Verdict::Retry(h) => h,
            Verdict::Off => {
                (self.lock.scan, self.lock.again) = (false, f64::MAX);
                return;
            }
        };
        self.lock.hint = hint;
        self.draw_lock();
    }

    // --- the screen and its button

    /// The user did something. False when it only woke the screen.
    fn touched(&mut self) -> bool {
        self.lock.seen = self.clock;
        !self.lock.dark
    }
    pub(super) fn wakes(&mut self, what: Touch) -> bool {
        if self.lock.dark && what == Touch::Down && self.cfg.on("tapToWake") {
            self.set_screen(true);
            return true; // that touch must not press anything
        }
        !self.touched()
    }
    pub(super) fn set_screen(&mut self, on: bool) {
        self.lock.seen = self.clock;
        if on != self.lock.dark {
            return;
        }
        (self.lock.dark, self.lock.since, self.lock.nap) = (!on, self.clock, None);
        self.actions.push(Action::Screen(on));
        if !on {
            self.lock.menu = false;
            self.lock_now();
        }
    }
    pub fn is_dark(&self) -> bool {
        self.lock.dark
    }
    pub fn power_button(&mut self, down: bool, t: f64) {
        self.clock = t;
        if down {
            // Not the press that just woke it: that one can arrive late.
            // Several presses while it was still waking up all mean the same.
            self.lock.was_on =
                !self.lock.dark && t - self.lock.woke > 5.0 && t - self.lock.back > 1.5;
            self.lock.woke = -9.0;
            self.set_screen(true);
            self.lock.held = Some(t);
        } else if self.lock.held.take().is_some() && self.lock.was_on {
            self.set_screen(false);
            if self.system.can_sleep && self.cfg.on("powerSleeps") {
                // Falling asleep takes seconds in which no button works: only once nobody seems to want it back.
                self.lock.nap = Some(t + NAP);
                // What isn't on the disk yet would keep it from sleeping for seconds more.
                // SAFETY: sync takes nothing and can't fail.
                std::thread::spawn(|| unsafe { libc::sync() });
            }
        }
    }
    /// The whole device is about to sleep, or woke up, perhaps by a button.
    pub fn sleeps(&mut self, going: bool, button: bool) {
        if going {
            self.lock_now();
            return;
        }
        (self.lock.since, self.lock.back) = (self.clock, self.clock);
        if button && self.lock.dark {
            self.set_screen(true);
            self.lock.woke = self.clock;
        }
    }
    pub fn set_can_sleep(&mut self, can: bool) {
        self.system.can_sleep = can;
    }
    pub fn keep_awake(&mut self, on: bool) {
        if self.lock.awake != on {
            (self.lock.awake, self.lock.seen) = (on, self.clock);
        }
    }

    pub(super) fn lock_tick(&mut self, dt: f32) -> bool {
        let t = self.clock;
        if self.lock.seen == 0.0 {
            self.lock.seen = t;
        }
        if self.lock.held.is_some_and(|h| t - h > 0.55) {
            self.lock.held = None;
            self.open_menu();
        }
        // Sleep would cut these off.
        let busy =
            self.line.call.is_some() || self.watch.start.is_some() || self.watch.end.is_some();
        let limit = self.cfg.num("screenTimeout") as f64;
        if !self.lock.dark
            && limit > 0.0
            && !self.lock.awake
            && self.line.call.is_none()
            && t - self.lock.seen > limit
        {
            self.set_screen(false);
        }
        let rest = self.cfg.num("sleepAfter") as f64;
        if self.lock.dark
            && self.system.can_sleep
            && !busy
            && (self.lock.nap.is_some_and(|n| t > n) || rest > 0.0 && t - self.lock.since > rest)
        {
            (self.lock.nap, self.lock.since) = (None, t);
            self.actions.push(Action::Leave(Leave::Sleep));
        }
        if let Some(Ok((vault, good, why))) = self.lock.busy.as_ref().map(|b| b.try_recv()) {
            self.lock.busy = None;
            self.lock.vault = vault;
            if good && self.greeting() {
                self.actions.push(Action::Leave(Leave::Out));
            } else if good {
                self.unlock();
            } else {
                self.lock.hint = why;
                self.draw_lock();
            }
        }
        let scan = self.lock.on
            && !self.lock.dark
            && self.lock.vault.secure()
            && self.lock.busy.is_none()
            && self.lock.up.to == 0.0
            && t >= self.lock.again
            && self.lock.vault.wait() == 0;
        if scan != self.lock.scan {
            self.lock.scan = scan;
            self.actions.push(Action::Scan(scan));
        }
        if !self.lock.on {
            return false;
        }
        let wait = self.lock.vault.wait();
        if wait != self.lock.waited {
            self.lock.waited = wait;
            if self.lock.asking {
                self.draw_lock();
            }
        }
        if self.lock.from.is_none() {
            self.lock.up.step(dt);
        }
        if self.lock.up.to > 0.0 && !self.lock.up.moving() && self.lock.from.is_none() {
            self.lock.on = false;
            self.lock.up.jump(0.0);
            // It is as large as the screen: give the memory back.
            self.layers[Id::Lock as usize].set(Surface::new(1, 1));
        }
        self.lock.up.moving()
    }
    /// How long nothing can happen by itself.
    pub(super) fn lock_wait(&self) -> f64 {
        if self.lock.busy.is_some() || self.lock.held.is_some() {
            0.04
        } else if self.lock.nap.is_some() {
            0.2
        } else {
            1.0
        }
    }

    pub(super) fn lock_put(&self) -> Option<Put> {
        let up = self.lock.up.x.round().clamp(0.0, self.h as f32) as i32;
        (self.locked() && up < self.h).then(|| Put {
            id: Id::Lock,
            from: Rect::new(0, up, self.w, self.h - up),
            to: Rect::new(0, 0, self.w, self.h - up),
        })
    }

    pub fn can_screenshot(&self) -> bool {
        !self.lock.on && !self.lock.dark && !self.greeting() && self.front() != Some("@setup")
    }

    pub(super) fn request_screenshot(&mut self) {
        if self.can_screenshot() && !self.lock.menu {
            self.actions.push(Action::Screenshot);
        }
    }

    // --- the menu

    /// Over a picture of what is there, which stands still meanwhile: one layer is all it takes.
    fn open_menu(&mut self) {
        if self.lock.menu {
            return;
        }
        self.set_screen(true);
        let mut s = Surface::new(self.w, self.h);
        self.compose(&mut s);
        s.fill(s.bounds(), 0x8c00_0000);
        let l = &mut self.layers[Id::Cover as usize];
        l.opaque = true;
        l.set(s);
        (self.lock.menu, self.lock.sure) = (true, None);
        self.owners.clear();
        self.draw_menu();
    }
    fn draw_menu(&mut self) {
        let k = self.k;
        let px = |v: f32| (v * k).round() as i32;
        let mut list = vec![(Leave::Lock, "Lock", "lock")];
        if self.system.can_sleep {
            list.push((Leave::Sleep, "Sleep", "bedtime"));
        }
        if self.greeting() {
            list.remove(0);
        } else if crate::users::people::everyone().len() > 1 {
            list.push((Leave::Out, "Switch user", "group"));
        }
        list.extend([
            (Leave::Restart, "Restart", "restart_alt"),
            (Leave::Off, "Power off", "power_settings_new"),
        ]);
        let mut list: Vec<_> = list
            .into_iter()
            .map(|(what, name, glyph)| (MenuChoice::Leave(what), name, glyph))
            .collect();
        if self.can_screenshot() {
            list.insert(1, (MenuChoice::Screenshot, "Screenshot", "screenshot"));
        }
        let rows = list.len().div_ceil(2) as i32;
        let gap = px(14.0);
        let cw = px(120.0).min((self.w - gap - px(48.0)) / 2);
        let ch = px(76.0).min(((self.h - px(54.0)) / rows - px(34.0)).max(px(34.0)));
        let step = ch + px(34.0);
        let (w, h) = (2 * cw + gap + px(48.0), rows * step + px(38.0));
        let card = Rect::new((self.w - w) / 2, (self.h - h) / 2, w, h);
        let t = &self.theme;
        let s = &mut self.layers[Id::Cover as usize].s;
        s.round(card, 32.0 * k, 0xff00_0000 | t.container);
        self.lock.choices.clear();
        for (i, (what, name, glyph)) in list.into_iter().enumerate() {
            let r = Rect::new(
                card.x + px(24.0) + i as i32 % 2 * (cw + gap),
                card.y + px(24.0) + i as i32 / 2 * step,
                cw,
                ch,
            );
            let sure = self.lock.sure.map(MenuChoice::Leave) == Some(what);
            let (back, ink) = if sure {
                (0xba1a1a, 0xffffff)
            } else {
                (t.secondary_container, t.on_secondary_container)
            };
            s.round(
                r,
                if sure { 22.0 * k } else { ch as f32 / 2.0 },
                0xff00_0000 | back,
            );
            let g = icons::glyph(glyph, px(28.0), ink);
            s.draw(
                &g,
                g.bounds(),
                r.x + (cw - g.w) / 2,
                r.y + (ch - g.h) / 2,
                1.0,
            );
            let l = self.text.line(
                if sure { "Tap again" } else { name },
                13.5 * k,
                Weight::Medium,
                cw as f32,
            );
            self.text.draw(
                s,
                &l,
                r.x as f32 + (cw as f32 - l.width) / 2.0,
                (r.y + ch + px(20.0)) as f32,
                0xff00_0000 | t.text,
            );
            self.lock.choices.push((r, what));
        }
        self.layers[Id::Cover as usize].touch(card);
    }
    pub(super) fn menu_touch(&mut self, what: Touch, x: f32, y: f32) {
        if what != Touch::Up {
            return;
        }
        let hit = self
            .lock
            .choices
            .iter()
            .find(|c| c.0.has(x, y))
            .map(|c| c.1);
        if let Some(MenuChoice::Leave(c @ (Leave::Out | Leave::Restart | Leave::Off))) = hit
            && self.lock.sure != Some(c)
        {
            self.lock.sure = Some(c);
            return self.draw_menu();
        }
        self.lock.menu = false;
        self.layers[Id::Cover as usize].set(Surface::new(1, 1));
        match hit {
            Some(MenuChoice::Screenshot) => self.request_screenshot(),
            Some(MenuChoice::Leave(Leave::Lock)) => self.lock_now(),
            Some(MenuChoice::Leave(c)) => {
                if c == Leave::Sleep {
                    self.set_screen(false);
                }
                self.actions.push(Action::Leave(c));
            }
            None => {}
        }
    }
}
