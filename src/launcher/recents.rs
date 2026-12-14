//! The apps that were in front lately: swipe up from the bottom and hold.

use super::*;

#[derive(Default)]
pub(super) struct Recents {
    pub(super) on: bool,
    /// The latest is last.
    pub(super) list: Vec<(String, Surface)>,
    pub(super) roll: Roll,
    drag: Option<(usize, f32)>,
    sideways: bool,
    from: Option<(f32, f32)>,
    last: f32,
    pub(super) clear: Rect,
    /// Where the finger that pulls an app up last moved, and when.
    pub(super) rest: (f32, f32, f64),
}

impl Launcher {
    fn card_size(&self) -> (i32, i32) {
        let w = self.w * if self.w > self.h { 50 } else { 58 } / 100;
        (w, w * self.h / self.w)
    }
    fn card_step(&self) -> i32 {
        self.card_size().0 + self.px(20.0)
    }
    /// Keeps a picture of the app in front, before something else takes its place.
    pub(super) fn remember(&mut self) {
        let Some(w) = self.window.as_ref().filter(|w| w.ready) else { return };
        let id = match w.id.as_str() {
            "@call" | "@setup" => return,
            "@prefs" => settings::PANEL.to_owned(),
            id => id.to_owned(),
        };
        let a = &self.layers[Id::App as usize].s;
        if (a.w, a.h) != (self.w, self.h) {
            return;
        }
        let (cw, ch) = self.card_size();
        let pic = a.resized(cw, ch);
        let r = &mut self.recents;
        r.list.retain(|(i, _)| *i != id);
        r.list.push((id, pic));
        // As many as fit on one layer.
        let most = 1 + (MAX_SIDE - self.w).max(0) / self.card_step();
        let r = &mut self.recents;
        let extra = r.list.len().saturating_sub(most as usize);
        r.list.drain(..extra);
    }
    pub(super) fn forget(&mut self, id: &str) {
        let n = self.recents.list.len();
        self.recents.list.retain(|(i, _)| i != id);
        if self.recents.on && n != self.recents.list.len() {
            self.draw_recents();
        }
    }

    pub(super) fn recents_watch(&mut self, x: f32, y: f32) {
        let r = &mut self.recents.rest;
        if (x - r.0).hypot(y - r.1) > 4.0 * self.k {
            *r = (x, y, self.clock);
        }
    }
    /// A finger came up from the bottom and rests there.
    fn recents_wanted(&mut self) -> bool {
        let from_below = self.down.1 >= (self.h - self.nav()) as f32 - 4.0 * self.k && self.owners.iter().any(|o| o.1 == Owner::Shell);
        let up = match (&self.window, self.mode) {
            (Some(_), Mode::Window) => self.lifted(),
            (None, Mode::Home) if self.grip == Grip::Sheet => self.sheet.x,
            (None, Mode::Home) if self.grip == Grip::Away => self.down.1 - self.recents.rest.1,
            _ => 0.0,
        };
        let held = from_below && up > 60.0 * self.k;
        if held && self.clock - self.recents.rest.2 > 0.25 {
            self.grip = Grip::None;
            self.open_recents();
        }
        held
    }

    pub fn open_recents(&mut self) {
        if self.recents.on {
            return;
        }
        self.stamp_list();
        self.stamp_host();
        self.remember();
        if self.window.is_some() {
            self.host_left();
            self.window = None;
            self.actions.push(Action::Home);
        }
        self.hide_keys(true);
        self.close_over();
        self.sheet.jump(0.0);
        self.shade.open.jump(0.0);
        self.owners.clear();
        self.recents.on = true;
        self.draw_recents();
        self.recents.roll = Roll { x: self.recents.roll.max, max: self.recents.roll.max, ..Default::default() };
    }
    pub(super) fn close_recents(&mut self) {
        if std::mem::take(&mut self.recents.on) {
            self.layers[Id::Cover as usize].set(Surface::new(1, 1));
        }
    }

    fn strip(&self) -> Rect {
        Rect::new(0, self.d.status, self.w, self.h - self.d.status - self.px(96.0))
    }
    /// Where a card is on its layer.
    fn card(&self, i: usize) -> Rect {
        let (cw, ch) = self.card_size();
        Rect::new((self.w - cw) / 2 + i as i32 * self.card_step(), (self.strip().h - ch) / 2 + self.px(16.0), cw, ch)
    }
    fn draw_recents(&mut self) {
        let (w, h, k) = (self.w, self.h, self.k);
        let back = 0xff00_0000 | self.theme.container;
        let ink = 0xff00_0000 | self.theme.text;
        let mut s = Surface::new(w, h);
        s.clear(s.bounds(), back);
        let n = self.recents.list.len();
        let l = self.text.line(if n == 0 { "No recent apps" } else { "Clear all" }, 15.0 * k, Weight::Medium, w as f32);
        let lw = l.width as i32;
        self.recents.clear = if n == 0 { Rect::default() } else { Rect::new((w - lw) / 2 - self.px(24.0), h - self.px(78.0), lw + self.px(48.0), self.px(44.0)) };
        if n == 0 {
            self.text.draw(&mut s, &l, ((w - lw) / 2) as f32, h as f32 / 2.0, 0xff00_0000 | self.theme.text_dim);
        } else {
            let r = self.recents.clear;
            s.round(r, r.h as f32 / 2.0, 0xff00_0000 | self.theme.secondary_container);
            self.text.draw(&mut s, &l, ((w - lw) / 2) as f32, (r.y + self.px(27.0)) as f32, 0xff00_0000 | self.theme.on_secondary_container);
        }
        let c = &mut self.layers[Id::Cover as usize];
        c.opaque = true;
        c.set(s);
        self.status_on(Id::Cover, 0, ink, false);
        self.draw_pill(Id::Cover, h - self.nav(), ink);
        let wide = w + (n as i32 - 1).max(0) * self.card_step();
        let mut s = Surface::new(wide.min(MAX_SIDE), self.strip().h);
        s.clear(s.bounds(), back);
        self.layers[Id::List as usize].set(s);
        self.recents.roll.max = (wide.min(MAX_SIDE) - w) as f32;
        self.recents.roll.x = self.recents.roll.x.clamp(0.0, self.recents.roll.max);
        for i in 0..n {
            self.draw_card(i, 0.0);
        }
    }
    pub(super) fn recents_status(&mut self) {
        if self.recents.on {
            let back = 0xff00_0000 | self.theme.container;
            let r = Rect::new(0, 0, self.w, self.d.status);
            self.layers[Id::Cover as usize].s.clear(r, back);
            self.status_on(Id::Cover, 0, 0xff00_0000 | self.theme.text, false);
            self.drew(Id::Cover, r);
        }
    }
    fn draw_card(&mut self, i: usize, up: f32) {
        let back = 0xff00_0000 | self.theme.container;
        let Some((id, pic)) = self.recents.list.get(i) else { return };
        let id = id.trim_start_matches('@').to_owned();
        let c = self.card(i);
        let r = Rect::new(c.x, c.y - up as i32, c.w, c.h);
        let column = Rect::new(c.x, 0, c.w, self.strip().h);
        let s = &mut self.layers[Id::List as usize].s;
        s.clear(column, back);
        s.draw(pic, pic.bounds(), r.x, r.y, 1.0);
        host::corners(s, r, 24.0 * self.k, back);
        let size = self.px(28.0);
        let f = self.face(&id).resized(size, size);
        let name = self.label(&id);
        let l = self.text.line(&name, 14.5 * self.k, Weight::Medium, (c.w - size - self.px(12.0)) as f32);
        let x = c.x + (c.w - size - self.px(8.0) - l.width as i32) / 2;
        let s = &mut self.layers[Id::List as usize].s;
        s.draw(&f, f.bounds(), x, r.y - size - (10.0 * self.k) as i32, 1.0);
        self.text.draw(s, &l, (x + size) as f32 + 8.0 * self.k, r.y as f32 - 19.0 * self.k, 0xff00_0000 | self.theme.text);
        self.drew(Id::List, column);
    }

    pub(super) fn recents_scene(&self) -> Vec<Put> {
        let all = Rect::new(0, 0, self.w, self.h);
        let mut out = vec![Put { id: Id::Cover, from: all, to: all }];
        if !self.recents.list.is_empty() {
            let x = self.recents.roll.x.round().clamp(0.0, self.recents.roll.max) as i32;
            let to = self.strip();
            out.push(Put { id: Id::List, from: Rect::new(x, 0, to.w, to.h), to });
        }
        out.extend(self.level_put());
        out
    }

    pub(super) fn recents_touch(&mut self, what: Touch, x: f32, y: f32) {
        let k = self.k;
        match what {
            Touch::Down => {
                self.recents.from = Some((x, y));
                (self.recents.last, self.recents.sideways) = (x, false);
                (self.recents.roll.v, self.recents.roll.to) = (0.0, None);
                self.speed.start(self.clock, x, y);
            }
            Touch::Move => {
                let Some((x0, y0)) = self.recents.from else { return };
                self.speed.add(self.clock, x, y);
                let (dx, dy) = (x - x0, y0 - y);
                if !self.recents.sideways && self.recents.drag.is_none() {
                    let i = (0..self.recents.list.len()).find(|i| {
                        let mut c = self.card(*i);
                        c.y += self.d.status;
                        c.has(x0 + self.recents.roll.x, y0)
                    });
                    if dx.abs() > 10.0 * k {
                        self.recents.sideways = true;
                    } else if dy > 14.0 * k && y0 < self.h as f32 - self.nav() as f32 {
                        self.recents.drag = i.map(|i| (i, 0.0));
                    }
                }
                if self.recents.sideways {
                    let by = self.recents.last - x;
                    self.recents.roll.drag(by);
                }
                if let Some((i, _)) = self.recents.drag {
                    self.recents.drag = Some((i, dy.max(0.0)));
                    self.draw_card(i, dy.max(0.0));
                }
                self.recents.last = x;
            }
            Touch::Up | Touch::Cancel => {
                let Some((x0, y0)) = self.recents.from.take() else { return };
                let (vx, vy) = self.speed.get(self.clock);
                if let Some((i, up)) = self.recents.drag.take() {
                    if what == Touch::Up && (up > self.h as f32 * 0.2 || vy < -500.0 * k) { self.end(i) } else { self.draw_card(i, 0.0) }
                } else if self.recents.sideways {
                    // Comes to rest with a card in the middle.
                    let step = self.card_step() as f32;
                    let at = self.recents.roll.x - vx * 0.18;
                    self.recents.roll.to = Some(((at / step).round() * step).clamp(0.0, self.recents.roll.max));
                } else if what == Touch::Up {
                    if y0 - y > 30.0 * k {
                        return self.close_recents(); // up from below: home
                    }
                    if self.recents.clear.has(x, y) {
                        for i in (0..self.recents.list.len()).rev() {
                            self.end(i);
                        }
                        return self.close_recents();
                    }
                    let hit = (0..self.recents.list.len()).find(|i| {
                        let mut c = self.card(*i);
                        c.y += self.d.status;
                        c.has(x0 + self.recents.roll.x, y0)
                    });
                    let Some(i) = hit else { return self.close_recents() };
                    let id = self.recents.list[i].0.trim_start_matches('@').to_owned();
                    let mut c = self.card(i);
                    (c.x, c.y) = (c.x - self.recents.roll.x as i32, c.y + self.d.status);
                    self.close_recents();
                    self.open_with(&id, c, "");
                }
            }
        }
    }
    /// Ends an app.
    fn end(&mut self, i: usize) {
        let (id, _) = self.recents.list.remove(i);
        if id.starts_with('@') { self.host_end(&id) } else { self.actions.push(Action::Close(id)) }
        self.draw_recents();
    }
    pub(super) fn recents_tick(&mut self, dt: f32) -> bool {
        if !self.recents.on {
            return self.recents_wanted();
        }
        if self.recents.from.is_none() {
            self.recents.roll.step(dt);
        }
        self.recents.roll.moving()
    }
}
