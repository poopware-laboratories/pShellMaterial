// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lays out, draws and drives the shell's own apps (`src/native`).
//!
//! The title and everything that stays in place is on the app layer. The body is on the list layer, drawn once
//! and then only moved. After each touch the app describes itself again and only what differs is drawn.

use super::*;
use crate::native::{self, App, Cell, Cx, Done, End, Item, Look, Msg, Out, Row, View};
use crate::services::line::Heard;
use std::sync::mpsc::{Receiver, Sender, channel};

#[derive(Clone, Debug, PartialEq)]
enum What {
    Tap(Msg),
    Slide(Msg),
    Field(u16),
    Back,
    /// Nothing, but keeps what is below from being touched.
    Wall,
    Leave,
}

#[derive(Clone, Debug)]
pub(super) struct Hit {
    pub(super) r: Rect,
    what: What,
    /// On the body, which scrolls.
    body: bool,
    radius: f32,
}

#[derive(Default)]
struct Hold {
    id: i32,
    hit: Option<Hit>,
    from: (f32, f32),
    last: (f32, f32),
    at: f64,
    /// 0 still, 1 scrolls, 2 goes sideways, 3 a slider, 4 spent.
    way: u8,
    /// It began on the side, which scrolls by itself.
    side: bool,
}

pub(super) struct Host {
    id: &'static str,
    app: Box<dyn App>,
    pub(super) view: View,
    drawn: bool,
    hits: Vec<Hit>,
    pub(super) viewport: Rect,
    /// Where each item is in the whole body, and how tall that is.
    places: Vec<Rect>,
    total: i32,
    /// The part of the body that is on the layer starts here.
    first: i32,
    roll: Roll,
    speed: Speed,
    hold: Option<Hold>,
    lit: Option<(Id, Rect, Surface)>,
    pub(super) focus: Option<u16>,
    cursor: usize,
    /// How far a picture is enlarged, and which part is in the middle.
    zoom: f32,
    centre: (f32, f32),
    second: Option<(i32, f32, f32)>,
    pinch: Option<(f32, f32)>,
    tapped: f64,
    beat: f64,
    busy: usize,
    /// The items on the screen, and how many there are.
    shown: (std::ops::Range<usize>, usize),
    /// The whole side drawn once, where it is on the screen, how far it is scrolled, and its own hits.
    pub(super) side_pic: Surface,
    pub(super) side_view: Rect,
    pub(super) side_y: f32,
    /// How fast the side still glides after a flick.
    side_v: f32,
    pub(super) side_hits: Vec<Hit>,
    /// How far right a new page beside the side still is, as it slides in.
    pub(super) enter: Spring,
}

/// All of them: those that were opened stay as they were.
pub(super) struct Hosts {
    pub(super) all: Vec<Host>,
    send: Sender<(&'static str, Done)>,
    done: Receiver<(&'static str, Done)>,
}
impl Default for Hosts {
    fn default() -> Self {
        let (send, done) = channel();
        Hosts {
            all: vec![],
            send,
            done,
        }
    }
}

const PAD: f32 = 18.0;

/// Draws items. Measures first, so that both can't disagree.
struct Pen<'a> {
    text: &'a mut Text,
    t: &'a Theme,
    k: f32,
    f: f32,
    focus: Option<u16>,
    cursor: usize,
}

fn solid(c: u32) -> u32 {
    0xff00_0000 | c
}

impl Pen<'_> {
    fn px(&self, v: f32) -> i32 {
        (v * self.k).round() as i32
    }
    fn looks(&self, l: Look, on: bool) -> (Option<u32>, u32) {
        let t = self.t;
        match l {
            _ if on => (Some(t.primary), t.on_primary),
            Look::Plain => (None, t.text),
            Look::Quiet => (None, t.primary),
            Look::Tonal => (Some(t.secondary_container), t.on_secondary_container),
            Look::Filled => (Some(t.primary), t.on_primary),
            Look::Danger => (Some(0xba1a1a), 0xffffff),
            Look::Faint => (None, mix(t.surface, t.text_dim, 0.55)),
        }
    }
    fn say(
        &mut self,
        s: &mut Surface,
        x: i32,
        base: i32,
        w: i32,
        size: f32,
        text: &str,
        ink: u32,
        weight: Weight,
        middle: bool,
    ) -> f32 {
        let l = self.text.line(text, size * self.f, weight, w.max(1) as f32);
        let x = x as f32
            + if middle {
                (w as f32 - l.width) / 2.0
            } else {
                0.0
            };
        self.text.draw(s, &l, x, base as f32, solid(ink));
        l.width
    }
    fn glyph(&self, s: &mut Surface, name: &str, size: f32, mx: i32, my: i32, ink: u32) {
        debug_assert!(icons::path(name).is_some(), "no glyph {name}");
        let g = icons::glyph(name, self.px(size), ink);
        s.draw(&g, g.bounds(), mx - g.w / 2, my - g.h / 2, 1.0);
    }
    fn picture(&self, s: &mut Surface, p: &Surface, r: Rect, radius: f32, back: u32) {
        let c = if (p.w, p.h) == (r.w, r.h) {
            p.clone()
        } else {
            p.covering(r.w, r.h)
        };
        s.draw(&c, c.bounds(), r.x, r.y, 1.0);
        if radius > 0.0 {
            corners(s, r, radius, solid(back));
        }
    }

    fn chips(&mut self, list: &[(String, bool, Msg)], w: i32) -> (Vec<Rect>, i32) {
        let (h, gap) = (self.px(40.0), self.px(8.0));
        let (mut x, mut y, mut out) = (0, 0, vec![]);
        for (name, on, _) in list {
            let cw = (self
                .text
                .line(name, 14.0 * self.f, Weight::Medium, w as f32)
                .width as i32
                + self.px(if *on { 50.0 } else { 32.0 }))
            .min(w);
            if x > 0 && x + cw > w {
                (x, y) = (0, y + h + gap);
            }
            out.push(Rect::new(x, y, cw, h));
            x += cw + gap;
        }
        (out, y + h)
    }

    fn field(&mut self, w: i32, text: &str, lines: u16) -> (Vec<(usize, usize)>, i32, i32) {
        let step = (24.0 * self.f) as i32;
        if lines <= 1 {
            return (
                vec![(0, text.len())],
                step,
                self.px(56.0).max(step + self.px(20.0)),
            );
        }
        let l = self
            .text
            .wrap(text, 17.0 * self.f, Weight::Regular, w as f32);
        let h = (l.len() as i32).max(lines as i32) * step + self.px(24.0);
        (l, step, h)
    }

    fn height(&mut self, it: &Item, w: i32) -> i32 {
        match it {
            Item::Head(_) => self.px(16.0) + (26.0 * self.f) as i32,
            Item::Text { text, size, .. } => {
                self.text
                    .wrap(text, size * self.f, Weight::Regular, w as f32)
                    .len() as i32
                    * (size * 1.4 * self.f) as i32
                    + self.px(12.0)
            }
            Item::Row(r) if r.tall && !r.sub.is_empty() => {
                let side = if r.glyph.is_empty() { 0.0 } else { 38.0 }
                    + if matches!(r.end, End::None) {
                        0.0
                    } else {
                        60.0
                    };
                let n = self
                    .text
                    .wrap(
                        &r.sub,
                        13.0 * self.f,
                        Weight::Regular,
                        (w - 2 * self.px(PAD) - self.px(side)) as f32,
                    )
                    .len() as i32;
                self.px(68.0).max((48.0 * self.f) as i32 + self.px(18.0))
                    + (n - 1) * (18.0 * self.f) as i32
            }
            Item::Row(r) => {
                let lines = if r.sub.is_empty() { 30.0 } else { 48.0 };
                self.px(if r.sub.is_empty() { 56.0 } else { 68.0 })
                    .max((lines * self.f) as i32 + self.px(18.0))
            }
            Item::Slide { title, .. } if title.is_empty() => self.px(72.0),
            Item::Slide { .. } => self.px(96.0).max((24.0 * self.f) as i32 + self.px(68.0)),
            Item::Chips { title, list } => {
                if title.is_empty() {
                    self.chips(list, w).1 + self.px(8.0)
                } else {
                    self.chips(list, w - 2 * self.px(PAD)).1
                        + self.px(28.0)
                        + (28.0 * self.f) as i32
                }
            }
            Item::Field { text, lines, .. } => {
                self.field(
                    w - if *lines > 1 { 0 } else { self.px(104.0) },
                    text,
                    *lines,
                )
                .2
            }
            Item::Cells {
                cols,
                high,
                gap,
                list,
            } => {
                let g = self.px(*gap);
                let cw = (w - (cols - 1) * g) / cols;
                let h = if *high == 0.0 { cw } else { self.px(*high) };
                let rows = (list.len() as i32 + cols - 1) / cols;
                (rows * (h + g) - g).max(0)
            }
            Item::Buttons(_) => self.px(56.0),
            Item::Meter(_) => self.px(20.0),
            Item::Bubble { text, .. } => {
                let max = w * 3 / 4 - self.px(32.0);
                self.text
                    .wrap(text, 15.0 * self.f, Weight::Regular, max as f32)
                    .len() as i32
                    * (21.0 * self.f) as i32
                    + (18.0 * self.f) as i32
                    + self.px(26.0)
            }
            Item::Gap(h) => self.px(*h),
            Item::Art { big: false, .. } => self.px(64.0),
            Item::Art { big: true, .. } => self.px(220.0),
            Item::Hero { .. } => self.px(250.0),
            Item::Tiles(l) => (l.len() as i32 + 1) / 2 * self.px(124.0),
        }
    }

    /// `ends`: whether it is the first or last of rows that belong together.
    fn draw(
        &mut self,
        s: &mut Surface,
        it: &Item,
        r: Rect,
        ends: (bool, bool),
        hits: &mut Vec<Hit>,
        body: bool,
        paint: bool,
    ) {
        let t = self.t;
        let (big, small) = (self.px(20.0) as f32, self.px(4.0) as f32);
        let (a, b) = (
            if ends.0 { big } else { small },
            if ends.1 { big } else { small },
        );
        let pad = self.px(PAD);
        let mut hit = |r: Rect, what: What, radius: f32| {
            hits.push(Hit {
                r,
                what,
                body,
                radius,
            })
        };
        // A nothing to draw on, when only the places are wanted.
        let mut none = Surface::default();
        let s = if paint { s } else { &mut none };
        match it {
            Item::Gap(_) => {}
            Item::Tiles(list) => {
                let (gap, high) = (self.px(8.0), self.px(116.0));
                let w = (r.w - gap) / 2;
                for (i, tile) in list.iter().enumerate() {
                    let i = i as i32;
                    let c = Rect::new(r.x + i % 2 * (w + gap), r.y + i / 2 * (high + gap), w, high);
                    let pad = self.px(16.0);
                    s.round(c, self.px(24.0) as f32, solid(t.container_high));
                    let room = c.w - 2 * pad;
                    if let Some(v) = tile.meter {
                        let m = Rect::new(c.x + pad, c.y + pad + self.px(8.0), room, self.px(10.0));
                        s.round(m, m.h as f32 / 2.0, solid(t.container_highest));
                        let f = ((m.w as f32 * v.clamp(0.0, 1.0)) as i32).max(m.h);
                        s.round(
                            Rect::new(m.x, m.y, f, m.h),
                            m.h as f32 / 2.0,
                            solid(t.primary),
                        );
                    } else {
                        self.glyph(
                            s,
                            tile.glyph,
                            28.0,
                            c.x + pad + self.px(14.0),
                            c.y + pad + self.px(14.0),
                            t.text,
                        );
                    }
                    self.say(
                        s,
                        c.x + pad,
                        c.y + self.px(74.0),
                        room,
                        15.0,
                        &tile.title,
                        t.text_dim,
                        Weight::Regular,
                        false,
                    );
                    self.say(
                        s,
                        c.x + pad,
                        c.y + self.px(100.0),
                        room,
                        19.0,
                        &tile.value,
                        t.text,
                        Weight::Regular,
                        false,
                    );
                }
            }
            Item::Hero { top, name, sub } => {
                // The wallpaper's shapes in a rounded card, as OnePlus and Xiaomi start About.
                let mut c = Surface::new(r.w, r.h);
                c.clear(c.bounds(), solid(t.primary_container));
                let w = r.w as f32;
                for (size, x, y, lobes, depth, turn, rgb) in [
                    (1.1, -0.25, 0.15, 9.0, 0.06, 8.0, t.tertiary_container),
                    (0.8, 0.55, -0.35, 6.0, 0.1, 20.0, t.secondary_container),
                    (0.5, 0.62, 0.55, 12.0, 0.05, 0.0, t.primary),
                ] {
                    let i = icons::turned_cookie((w * size) as i32, lobes, depth, turn, rgb);
                    c.draw(
                        &i,
                        i.bounds(),
                        (w * x) as i32,
                        (r.h as f32 * y) as i32,
                        0.85,
                    );
                }
                let ink = t.on_primary_container;
                let mid = r.h / 2;
                self.say(
                    &mut c,
                    0,
                    mid - self.px(48.0),
                    r.w,
                    18.0,
                    top,
                    ink,
                    Weight::Medium,
                    true,
                );
                self.say(
                    &mut c,
                    0,
                    mid + self.px(14.0),
                    r.w,
                    44.0,
                    name,
                    ink,
                    Weight::Medium,
                    true,
                );
                self.say(
                    &mut c,
                    0,
                    mid + self.px(52.0),
                    r.w,
                    18.0,
                    sub,
                    ink,
                    Weight::Regular,
                    true,
                );
                c.cut_corners(c.bounds(), self.px(28.0) as f32);
                s.draw(&c, c.bounds(), r.x, r.y, 1.0);
            }
            Item::Art { glyph, big } => {
                let size = r.h;
                let (back, ink) = (t.primary_container, t.on_primary_container);
                let (bx, by) = if *big {
                    (r.x + r.w / 2, r.y + size / 2)
                } else {
                    (r.x + size / 2, r.y + size / 2)
                };
                if *big {
                    let small = size / 2;
                    let c = icons::turned_cookie(small, 6.0, 0.1, 0.0, t.tertiary_container);
                    s.draw(
                        &c,
                        c.bounds(),
                        bx - size / 2 + size * 62 / 100,
                        r.y - size / 50,
                        1.0,
                    );
                }
                let d = if *big { size * 9 / 10 } else { size };
                let c = icons::turned_cookie(d, if *big { 12.0 } else { 9.0 }, 0.05, 0.0, back);
                s.draw(&c, c.bounds(), bx - d / 2, by - d / 2, 1.0);
                if *glyph == "logo" {
                    let form = if r.w > self.px(560.0) {
                        "tablet"
                    } else {
                        "phone"
                    };
                    let l = icons::logo(form, d * 66 / 100);
                    s.draw(&l, l.bounds(), bx - l.w / 2, by - l.h / 2, 1.0);
                } else {
                    let g = icons::glyph(glyph, if *big { d / 2 } else { self.px(32.0) }, ink);
                    s.draw(&g, g.bounds(), bx - g.w / 2, by - g.h / 2, 1.0);
                }
            }
            Item::Head(h) => {
                self.say(
                    s,
                    r.x + self.px(4.0),
                    r.y + r.h - self.px(10.0),
                    r.w,
                    14.0,
                    h,
                    t.primary,
                    Weight::Medium,
                    false,
                );
            }
            Item::Text {
                text,
                size,
                dim,
                middle,
            } => {
                if !paint {
                    return;
                }
                let step = (size * 1.4 * self.f) as i32;
                let ink = if *dim { t.text_dim } else { t.text };
                for (i, (a, b)) in self
                    .text
                    .wrap(text, size * self.f, Weight::Regular, r.w as f32)
                    .into_iter()
                    .enumerate()
                {
                    self.say(
                        s,
                        r.x,
                        r.y + self.px(4.0) + step * i as i32 + (size * self.f) as i32,
                        r.w,
                        *size,
                        text[a..b].trim_end(),
                        ink,
                        Weight::Regular,
                        *middle,
                    );
                }
            }
            Item::Row(row) => {
                let Row {
                    glyph,
                    pic,
                    title,
                    sub,
                    end,
                    msg,
                    on,
                    ..
                } = row;
                let mid = r.y + r.h / 2;
                let mut right = r.x + r.w - pad;
                if paint {
                    s.round_corners(
                        r,
                        [a, a, b, b],
                        solid(if *on {
                            t.secondary_container
                        } else {
                            t.container
                        }),
                    );
                }
                if let Some(m) = msg {
                    hit(r, What::Tap(*m), small);
                }
                match end {
                    End::None => {}
                    End::More => {
                        if paint {
                            self.glyph(
                                s,
                                "chevron_right",
                                20.0,
                                right - self.px(8.0),
                                mid,
                                t.text_dim,
                            );
                        }
                        right -= self.px(28.0);
                    }
                    End::Check(on) => {
                        if paint && *on {
                            self.glyph(s, "check", 22.0, right - self.px(10.0), mid, t.primary);
                        }
                        right -= self.px(32.0);
                    }
                    End::Switch(on) => {
                        let tr = Rect::new(
                            right - self.px(48.0),
                            mid - self.px(14.0),
                            self.px(48.0),
                            self.px(28.0),
                        );
                        if paint {
                            s.round(
                                tr,
                                tr.h as f32 / 2.0,
                                solid(if *on { t.primary } else { t.container_highest }),
                            );
                            let d = self.px(if *on { 20.0 } else { 14.0 });
                            let cx = if *on {
                                tr.x + tr.w - self.px(14.0)
                            } else {
                                tr.x + self.px(14.0)
                            };
                            s.round(
                                Rect::new(cx - d / 2, mid - d / 2, d, d),
                                d as f32 / 2.0,
                                solid(if *on { t.on_primary } else { t.text_dim }),
                            );
                        }
                        right -= self.px(60.0);
                    }
                    End::Text(v) => {
                        let l = self
                            .text
                            .line(v, 14.0 * self.f, Weight::Regular, r.w as f32 / 2.0);
                        right -= l.width.ceil() as i32;
                        self.text.draw(
                            s,
                            &l,
                            right as f32,
                            mid as f32 + 5.0 * self.f,
                            solid(t.text_dim),
                        );
                        right -= self.px(12.0);
                    }
                    End::Buttons(list) => {
                        let d = self.px(48.0);
                        right += self.px(10.0);
                        for (g, m) in list.iter().rev() {
                            right -= d;
                            if paint {
                                self.glyph(s, g, 22.0, right + d / 2, mid, t.text_dim);
                            }
                            hit(
                                Rect::new(right, mid - d / 2, d, d),
                                What::Tap(*m),
                                d as f32 / 2.0,
                            );
                        }
                    }
                }
                let mut x = r.x + pad;
                if let Some(p) = pic {
                    let d = self.px(44.0);
                    if paint {
                        self.picture(
                            s,
                            &p.0,
                            Rect::new(r.x + self.px(12.0), mid - d / 2, d, d),
                            self.px(8.0) as f32,
                            if *on {
                                t.secondary_container
                            } else {
                                t.container
                            },
                        );
                    }
                    x = r.x + self.px(70.0);
                } else if !glyph.is_empty() {
                    if paint {
                        self.glyph(s, glyph, 22.0, x + self.px(11.0), mid, t.primary);
                    }
                    x += self.px(38.0);
                }
                if paint {
                    let step = (18.0 * self.f) as i32;
                    let lines = if row.tall && !sub.is_empty() {
                        self.text
                            .wrap(sub, 13.0 * self.f, Weight::Regular, (right - x) as f32)
                    } else {
                        vec![(0, sub.len())]
                    };
                    let mid = mid - (lines.len() as i32 - 1) * step / 2;
                    let up = if sub.is_empty() {
                        5.5 * self.f
                    } else {
                        -3.0 * self.f
                    } as i32;
                    self.say(
                        s,
                        x,
                        mid + up,
                        right - x,
                        16.0,
                        title,
                        t.text,
                        Weight::Medium,
                        false,
                    );
                    for (i, (a, b)) in lines.into_iter().enumerate().filter(|_| !sub.is_empty()) {
                        self.say(
                            s,
                            x,
                            mid + (17.0 * self.f) as i32 + i as i32 * step,
                            right - x,
                            13.0,
                            sub[a..b].trim_end(),
                            t.text_dim,
                            Weight::Regular,
                            false,
                        );
                    }
                }
            }
            Item::Slide {
                glyph,
                title,
                shown,
                value,
                msg,
            } => {
                let bar = Rect::new(
                    r.x + pad,
                    r.y + r.h - self.px(58.0),
                    r.w - 2 * pad,
                    self.px(44.0),
                );
                if paint {
                    s.round_corners(r, [a, a, b, b], solid(t.container));
                    let l =
                        self.text
                            .line(shown, 14.0 * self.f, Weight::Regular, bar.w as f32 / 2.0);
                    let base = r.y + self.px(10.0) + (16.0 * self.f) as i32;
                    self.text.draw(
                        s,
                        &l,
                        (bar.x + bar.w) as f32 - l.width,
                        base as f32,
                        solid(t.text_dim),
                    );
                    self.say(
                        s,
                        bar.x,
                        base,
                        bar.w - l.width as i32 - self.px(8.0),
                        16.0,
                        title,
                        t.text,
                        Weight::Medium,
                        false,
                    );
                    shade::slider(s, bar, *value, glyph, t, t.container_highest, self.k);
                }
                hit(bar, What::Slide(*msg), 0.0);
            }
            Item::Chips { title, list } => {
                // Without a title they are tabs and need no card.
                let pad = if title.is_empty() { 0 } else { pad };
                let mut y = r.y;
                if !title.is_empty() {
                    if paint {
                        s.round_corners(r, [a, a, b, b], solid(t.container));
                    }
                    y += self.px(14.0);
                    self.say(
                        s,
                        r.x + pad,
                        y + (15.0 * self.f) as i32,
                        r.w - 2 * pad,
                        16.0,
                        title,
                        t.text,
                        Weight::Medium,
                        false,
                    );
                    y += (28.0 * self.f) as i32;
                }
                let (places, _) = self.chips(list, r.w - 2 * pad);
                for ((name, on, m), c) in list.iter().zip(places) {
                    let c = Rect::new(r.x + pad + c.x, y + c.y, c.w, c.h);
                    if paint {
                        let (back, ink) = if *on {
                            (t.primary_container, t.on_primary_container)
                        } else {
                            (t.container_highest, t.text)
                        };
                        s.round(c, self.px(12.0) as f32, solid(back));
                        let mut x = c.x;
                        if *on {
                            self.glyph(s, "check", 18.0, c.x + self.px(19.0), c.y + c.h / 2, ink);
                            x += self.px(18.0);
                        }
                        self.say(
                            s,
                            x,
                            c.y + c.h / 2 + (5.0 * self.f) as i32,
                            c.x + c.w - x,
                            14.0,
                            name,
                            ink,
                            Weight::Medium,
                            true,
                        );
                    }
                    hit(c, What::Tap(*m), self.px(12.0) as f32);
                }
            }
            Item::Field {
                id,
                hint,
                text,
                secret,
                lines,
                ..
            } => {
                hit(
                    r,
                    What::Field(*id),
                    if *lines > 1 { -1.0 } else { r.h as f32 / 2.0 },
                );
                if !paint {
                    return;
                }
                let one = *lines <= 1;
                if one {
                    s.round(r, r.h as f32 / 2.0, solid(t.container_highest));
                }
                let shown = if *secret {
                    "•".repeat(text.chars().count())
                } else {
                    text.clone()
                };
                let (inset, top) = if one {
                    (self.px(22.0), 0)
                } else {
                    (0, self.px(8.0))
                };
                let (rows, step, _) = self.field(r.w - 2 * inset, &shown, *lines);
                let cursor = if *secret {
                    text.get(..self.cursor)
                        .map_or(0, |a| a.chars().count() * "•".len())
                } else {
                    self.cursor
                };
                let lit = self.focus == Some(*id);
                if text.is_empty() {
                    let base = if one {
                        r.y + r.h / 2 + (6.0 * self.f) as i32
                    } else {
                        r.y + top + (17.0 * self.f) as i32
                    };
                    self.say(
                        s,
                        r.x + inset,
                        base,
                        r.w - 2 * inset,
                        if one { 16.0 } else { 17.0 },
                        hint,
                        t.text_dim,
                        Weight::Regular,
                        false,
                    );
                }
                for (i, (a, b)) in rows.iter().enumerate() {
                    let base = if one {
                        r.y + r.h / 2 + (6.0 * self.f) as i32
                    } else {
                        r.y + top + i as i32 * step + (17.0 * self.f) as i32
                    };
                    let size = if one { 16.0 } else { 17.0 };
                    let mut part = &shown[*a..*b];
                    let mut from = *a;
                    // Only the end of a long line fits: show where the cursor is.
                    while one
                        && self
                            .text
                            .line(part, size * self.f, Weight::Regular, f32::MAX)
                            .width
                            > (r.w - 2 * inset) as f32
                        && from < cursor
                    {
                        let n = part.chars().next().map_or(0, char::len_utf8);
                        (part, from) = (&part[n..], from + n);
                    }
                    self.say(
                        s,
                        r.x + inset,
                        base,
                        r.w - 2 * inset,
                        size,
                        part,
                        t.text,
                        Weight::Regular,
                        false,
                    );
                    let last = i + 1 == rows.len();
                    if lit
                        && cursor >= from
                        && (cursor < *b || cursor == *b && (last || rows[i + 1].0 > *b))
                    {
                        let x = r.x
                            + inset
                            + self
                                .text
                                .line(
                                    &shown[from..cursor],
                                    size * self.f,
                                    Weight::Regular,
                                    f32::MAX,
                                )
                                .width as i32;
                        s.fill(
                            Rect::new(
                                x,
                                base - (16.0 * self.f) as i32,
                                self.px(2.0).max(2),
                                (21.0 * self.f) as i32,
                            ),
                            solid(t.primary),
                        );
                    }
                }
            }
            Item::Cells {
                cols,
                high,
                gap,
                list,
            } => {
                let g = self.px(*gap);
                let w = (r.w - (cols - 1) * g) / cols;
                let h = if *high == 0.0 { w } else { self.px(*high) };
                for (i, c) in list.iter().enumerate() {
                    let i = i as i32;
                    let c_at = Rect::new(r.x + i % cols * (w + g), r.y + i / cols * (h + g), w, h);
                    if paint {
                        self.cell(s, c, c_at);
                    }
                    if let Some(m) = c.msg {
                        hit(c_at, What::Tap(m), self.px(16.0).min(h / 2) as f32);
                    }
                }
            }
            Item::Buttons(list) => {
                let (h, gap) = (self.px(48.0), self.px(8.0));
                let mut x = r.x + r.w;
                for (name, look, m) in list.iter().rev() {
                    let w = self
                        .text
                        .line(name, 15.0 * self.f, Weight::Medium, r.w as f32)
                        .width as i32
                        + self.px(44.0);
                    x -= w;
                    let b = Rect::new(x, r.y + self.px(4.0), w, h);
                    if paint {
                        self.button(s, name, *look, b);
                    }
                    hit(b, What::Tap(*m), h as f32 / 2.0);
                    x -= gap;
                }
            }
            Item::Meter(v) => {
                let h = self.px(6.0);
                let m = Rect::new(r.x, r.y + (r.h - h) / 2, r.w, h);
                s.round(m, h as f32 / 2.0, solid(t.container_highest));
                s.round(
                    Rect::new(
                        m.x,
                        m.y,
                        ((m.w as f32 * v.clamp(0.0, 1.0)) as i32).max(h),
                        h,
                    ),
                    h as f32 / 2.0,
                    solid(t.primary),
                );
            }
            Item::Bubble { text, mine, foot } => {
                if !paint {
                    return;
                }
                let max = r.w * 3 / 4 - self.px(32.0);
                let rows = self
                    .text
                    .wrap(text, 15.0 * self.f, Weight::Regular, max as f32);
                let widest = rows
                    .iter()
                    .map(|(a, b)| {
                        self.text
                            .line(&text[*a..*b], 15.0 * self.f, Weight::Regular, f32::MAX)
                            .width as i32
                    })
                    .max()
                    .unwrap_or(0);
                let step = (21.0 * self.f) as i32;
                let w = widest.max(self.px(24.0)) + self.px(32.0);
                let b = Rect::new(
                    if *mine { r.x + r.w - w } else { r.x },
                    r.y,
                    w,
                    rows.len() as i32 * step + self.px(20.0),
                );
                let (back, ink) = if *mine {
                    (t.primary_container, t.on_primary_container)
                } else {
                    (t.container_high, t.text)
                };
                let (o, i) = (self.px(20.0) as f32, self.px(5.0) as f32);
                s.round_corners(
                    b,
                    [o, o, if *mine { i } else { o }, if *mine { o } else { i }],
                    solid(back),
                );
                for (n, (a, z)) in rows.iter().enumerate() {
                    self.say(
                        s,
                        b.x + self.px(16.0),
                        b.y + self.px(10.0) + n as i32 * step + (15.5 * self.f) as i32,
                        b.w,
                        15.0,
                        text[*a..*z].trim_end(),
                        ink,
                        Weight::Regular,
                        false,
                    );
                }
                let l = self
                    .text
                    .line(foot, 12.0 * self.f, Weight::Regular, r.w as f32);
                let x = if *mine {
                    (r.x + r.w) as f32 - l.width - 8.0 * self.k
                } else {
                    r.x as f32 + 8.0 * self.k
                };
                self.text.draw(
                    s,
                    &l,
                    x,
                    (b.y + b.h) as f32 + 14.0 * self.f,
                    solid(t.text_dim),
                );
            }
        }
    }

    fn button(&mut self, s: &mut Surface, name: &str, look: Look, b: Rect) {
        let (back, ink) = self.looks(look, false);
        if let Some(c) = back {
            s.round(b, b.h as f32 / 2.0, solid(c));
        }
        self.say(
            s,
            b.x,
            b.y + b.h / 2 + (5.3 * self.f) as i32,
            b.w,
            15.0,
            name,
            ink,
            Weight::Medium,
            true,
        );
    }

    fn cell(&mut self, s: &mut Surface, c: &Cell, r: Rect) {
        let t = self.t;
        let (back, ink) = self.looks(c.look, c.on && c.pic.is_none());
        let radius = (self.px(18.0) as f32).min(r.h as f32 / 2.0);
        let seen = !c.glyph.is_empty() || c.pic.is_some();
        if let Some(p) = &c.pic {
            let foot = if c.label.is_empty() {
                0
            } else {
                self.px(6.0) + (20.0 * self.f) as i32
            };
            let m = if c.on { self.px(8.0) } else { 0 };
            self.picture(
                s,
                &p.0,
                Rect::new(r.x + m, r.y + m, r.w - 2 * m, r.h - foot - 2 * m),
                if foot > 0 || m > 0 {
                    self.px(12.0) as f32
                } else {
                    self.px(4.0) as f32
                },
                t.surface,
            );
            if foot > 0 {
                self.say(
                    s,
                    r.x,
                    r.y + r.h - self.px(6.0),
                    r.w,
                    13.0,
                    &c.label,
                    t.text,
                    Weight::Regular,
                    true,
                );
            }
            if c.on {
                let d = self.px(26.0);
                s.round(
                    Rect::new(r.x + self.px(4.0), r.y + self.px(4.0), d, d),
                    d as f32 / 2.0,
                    solid(t.primary),
                );
                self.glyph(
                    s,
                    "check",
                    18.0,
                    r.x + self.px(4.0) + d / 2,
                    r.y + self.px(4.0) + d / 2,
                    t.on_primary,
                );
            }
            return;
        }
        if seen && !c.label.is_empty() {
            // A file: its kind on a plate and its name below.
            let foot = self.px(6.0) + (20.0 * self.f) as i32;
            let p = Rect::new(r.x, r.y, r.w, r.h - foot);
            s.round(
                p,
                self.px(12.0) as f32,
                solid(if c.on {
                    t.secondary_container
                } else {
                    t.container
                }),
            );
            self.glyph(
                s,
                if c.on { "check" } else { c.glyph },
                34.0,
                p.x + p.w / 2,
                p.y + p.h / 2,
                t.primary,
            );
            self.say(
                s,
                r.x,
                r.y + r.h - self.px(6.0),
                r.w,
                13.0,
                &c.label,
                t.text,
                Weight::Regular,
                true,
            );
            return;
        }
        // Single characters and days sit on a circle or pill, longer texts on a card.
        let card = c.text.is_empty() && !seen;
        let p = if card || r.w < r.h || r.h >= self.px(56.0) && !c.text.is_empty() || seen {
            r
        } else {
            let d = r.h.min(r.w);
            Rect::new(r.x + (r.w - d) / 2, r.y, d, d)
        };
        if let Some(b) = back {
            s.round(
                p,
                if card {
                    radius
                } else {
                    p.h.min(p.w) as f32 / 2.0
                },
                solid(b),
            );
        }
        if seen {
            return self.glyph(s, c.glyph, 26.0, r.x + r.w / 2, r.y + r.h / 2, ink);
        }
        if card {
            let (m, step) = (self.px(14.0), (20.0 * self.f) as i32);
            let most = ((r.h - 2 * m) / step).max(1) as usize;
            for (i, (a, b)) in self
                .text
                .wrap(
                    &c.label,
                    14.5 * self.f,
                    Weight::Regular,
                    (r.w - 2 * m) as f32,
                )
                .into_iter()
                .take(most)
                .enumerate()
            {
                self.say(
                    s,
                    r.x + m,
                    r.y + m + i as i32 * step + (14.0 * self.f) as i32,
                    r.w - 2 * m,
                    14.5,
                    c.label[a..b].trim_end(),
                    ink,
                    Weight::Regular,
                    false,
                );
            }
            return;
        }
        let size = if r.h >= self.px(56.0) { 24.0 } else { 15.0 };
        let up = if c.label.is_empty() {
            size * 0.36
        } else {
            size * 0.1
        };
        self.say(
            s,
            r.x,
            r.y + r.h / 2 + (up * self.f) as i32,
            r.w,
            size,
            &c.text,
            ink,
            if c.look == Look::Faint {
                Weight::Regular
            } else {
                Weight::Medium
            },
            true,
        );
        if !c.label.is_empty() {
            self.say(
                s,
                r.x,
                r.y + r.h / 2 + (size * 0.1 + 15.0) as i32 * self.f as i32,
                r.w,
                11.0,
                &c.label,
                if c.on { t.on_primary } else { t.text_dim },
                Weight::Regular,
                true,
            );
        }
        let (d, n) = (self.px(4.0), c.dots.min(3) as i32);
        for i in 0..n {
            let x = r.x + (r.w - n * d - (n - 1) * d / 2) / 2 + i * d * 3 / 2;
            s.round(
                Rect::new(x, p.y + p.h - d * 2, d, d),
                d as f32 / 2.0,
                solid(if c.on { t.on_primary } else { t.primary }),
            );
        }
    }
}

/// Puts the background back over the corners of something square.
pub(super) fn corners(s: &mut Surface, r: Rect, radius: f32, back: u32) {
    let n = radius.ceil() as i32;
    for y in 0..n {
        for x in 0..n {
            let d = (radius - x as f32 - 0.5).hypot(radius - y as f32 - 0.5) - radius + 0.5;
            if d <= 0.0 {
                continue;
            }
            let c = color(back & 0xff_ffff, d.min(1.0));
            for (px, py) in [
                (r.x + x, r.y + y),
                (r.x + r.w - 1 - x, r.y + y),
                (r.x + x, r.y + r.h - 1 - y),
                (r.x + r.w - 1 - x, r.y + r.h - 1 - y),
            ] {
                s.fill(Rect::new(px, py, 1, 1), c);
            }
        }
    }
}

/// Rows, sliders and chips next to each other look like one card.
fn joins(i: &Item) -> bool {
    matches!(i, Item::Row(_) | Item::Slide { .. })
        || matches!(i, Item::Chips { title, .. } if !title.is_empty())
}

impl Launcher {
    fn host(&self) -> Option<&Host> {
        let id = self.front()?;
        self.hosts.all.iter().find(|h| h.id == id)
    }
    pub(super) fn host_at(&self) -> Option<usize> {
        let id = self.front()?;
        self.hosts.all.iter().position(|h| h.id == id)
    }
    /// One of the shell's own apps is in front, of either kind.
    pub(super) fn native_front(&self) -> bool {
        self.front().is_some_and(|f| f.starts_with('@'))
    }

    /// Starts or wakes one of our apps. False when there is none with this id.
    pub(super) fn host_open(&mut self, id: &str, what: &str) -> Option<&'static str> {
        let at = match self.hosts.all.iter().position(|h| h.id[1..] == *id) {
            Some(i) => i,
            None => {
                let (id, app) = native::make(id)?;
                self.hosts.all.push(Host {
                    id,
                    app,
                    view: View::default(),
                    drawn: false,
                    hits: vec![],
                    viewport: Rect::default(),
                    places: vec![],
                    total: 0,
                    first: 0,
                    roll: Roll::default(),
                    speed: Speed::default(),
                    hold: None,
                    lit: None,
                    focus: None,
                    cursor: 0,
                    zoom: 1.0,
                    centre: (0.5, 0.5),
                    second: None,
                    pinch: None,
                    tapped: 0.0,
                    beat: 0.0,
                    busy: 0,
                    shown: (0..0, 0),
                    side_pic: Surface::default(),
                    side_view: Rect::default(),
                    side_y: 0.0,
                    side_v: 0.0,
                    side_hits: vec![],
                    enter: Spring::new(0.0, 16.0, 0.5).bouncy(0.8),
                });
                self.hosts.all.len() - 1
            }
        };
        self.hosts.all[at].drawn = false;
        let what = what.to_owned();
        self.with_app(at, |a, cx| a.opened(&what, cx));
        Some(self.hosts.all[at].id)
    }

    /// Lets an app do something, then does what it asked for.
    fn with_app(&mut self, at: usize, f: impl FnOnce(&mut dyn App, &mut Cx)) {
        let area = self.app_area();
        let size = (area.w as f32 / self.k, area.h as f32 / self.k);
        let h = &mut self.hosts.all[at];
        let mut cx = Cx {
            cfg: &mut self.cfg,
            line: &mut self.line,
            sys: &self.system,
            apps: &self.apps,
            wide: size.0 >= 700.0,
            size,
            k: self.k,
            out: vec![],
            jobs: &self.hosts.send,
            id: h.id,
            started: 0,
        };
        f(h.app.as_mut(), &mut cx);
        h.busy += cx.started;
        let out = cx.out;
        self.actions
            .extend(self.line.todo.drain(..).map(Action::Phone));
        for o in out {
            match o {
                Out::Close => self.window_gone(self.hosts.all[at].id),
                Out::Save(keys) => self.actions.push(Action::Save(keys)),
                Out::Change(c) => {
                    // As if it had happened: the report takes a moment.
                    let y = &mut self.system;
                    match c {
                        Change::Wifi(v) => y.wifi = Some(v),
                        Change::Bluetooth(v) => y.bluetooth = Some(v),
                        Change::Airplane(v) => y.airplane = Some(v),
                        Change::Brightness(v) => y.brightness = Some(v),
                        Change::Volume(v) => y.volume = Some(v),
                        Change::Torch(v) => y.torch = Some(v),
                        Change::Refresh => {}
                    }
                    self.actions.push(Action::Change(c));
                }
                Out::Go(id, what) => {
                    let from = Rect::new(self.w / 2, self.h / 2, 1, 1);
                    self.open_with(id, from, &what);
                }
                Out::Open(p) => self.actions.push(Action::Open(p)),
                Out::Run(a) => self.actions.push(Action::Run(a)),
                Out::Focus(None) => self.host_unfocus(at),
                Out::Focus(Some(f)) => {
                    let h = &mut self.hosts.all[at];
                    (h.focus, h.cursor) = (Some(f), usize::MAX);
                    self.keys_for_field();
                    self.show_keys(Typing::Native);
                }
                Out::Top => {
                    let d = self.px(48.0) as f32;
                    let h = &mut self.hosts.all[at];
                    if !h.side_hits.is_empty() {
                        // Another page beside the list: it slides in.
                        h.enter.jump(d);
                        h.enter.go(0.0, 0.0);
                    }
                    h.roll = Roll::default();
                    (h.zoom, h.centre) = (1.0, (0.5, 0.5));
                }
                Out::Reload => self.reload(),
                Out::Note { title, body } => {
                    let app = self.hosts.all[at].id[1..].to_owned();
                    let name = self.label(&app);
                    self.local_note(&name, &app, &title, &body);
                }
            }
        }
        self.draw_host();
    }

    /// The phone's modem has news.
    pub fn hear(&mut self, h: Heard) {
        let had = self.line.call.is_some();
        let tell = self.line.hear(h);
        match (had, self.line.call.is_some()) {
            (false, true) => self.show("call", ""),
            (true, false) if self.front() == Some("@call") => self.window_gone("@call"),
            _ => {}
        }
        if let Some((title, body, app)) = tell {
            let name = self.label(app);
            self.local_note(&name, app, &title, &body);
        }
        self.activity();
        self.draw_host();
    }
    /// Reminders for what is in the calendar.
    pub(super) fn remind(&mut self) {
        let now = native::agenda::now();
        let since = self.reminded.replace(now);
        let Some(since) = since.filter(|s| *s < now) else {
            return;
        };
        let text =
            std::fs::read_to_string(self.cfg.dir().join("apps/calendar.json")).unwrap_or_default();
        for (e, at) in
            native::agenda::due(&native::agenda::read(&text).unwrap_or_default(), since, now)
        {
            let when = if e.time.is_none() {
                "All day".into()
            } else {
                at.format(if self.cfg.on("clock24") {
                    "%H:%M"
                } else {
                    "%-I:%M %p"
                })
                .to_string()
            };
            let day = if at.date() == now.date() {
                String::new()
            } else {
                at.format("%A, ").to_string()
            };
            self.local_note("Calendar", "calendar", &e.title, &(day + &when));
        }
    }

    /// Takes one of our apps out of memory, unless it is doing something.
    pub(super) fn host_end(&mut self, id: &str) {
        self.hosts.all.retain(|h| h.id != id || h.busy > 0);
    }

    fn host_unfocus(&mut self, at: usize) {
        if self.hosts.all[at].focus.take().is_some() && self.keys.to == Typing::Native {
            self.hide_keys(false);
        }
    }
    pub(super) fn host_left(&mut self) {
        if let Some(i) = self.host_at() {
            self.hosts.all[i].focus = None;
            self.with_app(i, |a, cx| a.left(cx));
        }
    }
    /// The keyboard went away by itself.
    pub(super) fn host_blur(&mut self) {
        if let Some(i) = self.host_at()
            && self.hosts.all[i].focus.take().is_some()
        {
            self.draw_host();
        }
    }
    pub(super) fn host_again(&mut self) {
        self.hosts.all.iter_mut().for_each(|h| h.drawn = false);
        self.draw_host();
    }

    /// Asks the app in front what it shows and draws what differs.
    pub(super) fn draw_host(&mut self) {
        let Some(at) = self.host_at() else { return };
        self.host_dark();
        let area = self.app_area();
        let size = (area.w as f32 / self.k, area.h as f32 / self.k);
        let wide = size.0 >= 700.0;
        let f = self.k * self.cfg.num("fontScale").clamp(0.8, 1.5);
        let k = self.k;
        let px = |v: f32| (v * k).round() as i32;
        let h = &mut self.hosts.all[at];
        let new = {
            let cx = Cx {
                cfg: &mut self.cfg,
                line: &mut self.line,
                sys: &self.system,
                apps: &self.apps,
                wide,
                size,
                k,
                out: vec![],
                jobs: &self.hosts.send,
                id: h.id,
                started: 0,
            };
            h.app.view(&cx)
        };
        let old = std::mem::replace(&mut h.view, new);
        let v = &h.view;
        // The cursor may have been left behind by a change of the text.
        let asked = h.focus.and_then(|f| {
            v.body
                .iter()
                .chain(v.dialog.iter().flat_map(|d| &d.body))
                .chain(&v.side)
                .find_map(|i| {
                    if let Item::Field { id, text, .. } = i {
                        (*id == f).then_some(text)
                    } else {
                        None
                    }
                })
        });
        if let Some(t) = asked {
            h.cursor = h.cursor.min(t.len());
            while !t.is_char_boundary(h.cursor) {
                h.cursor -= 1;
            }
        }
        let mut pen = Pen {
            text: &mut self.text,
            t: &self.theme,
            k,
            f,
            focus: h.focus,
            cursor: h.cursor,
        };
        let pad = px(if wide { 24.0 } else { 16.0 });
        let top = area.y + px(64.0);
        let foot = if v.foot.is_empty() && v.said.is_empty() {
            0
        } else {
            px(68.0)
        };
        let side = if v.side.is_empty() {
            0
        } else {
            area.w
                * if v.side_part == 0 {
                    54
                } else {
                    v.side_part as i32
                }
                / 100
        };
        let room = area.w - side;
        let w = if v.full {
            room - 2 * pad
        } else {
            (room - 2 * pad).min(px(680.0))
        };
        let viewport = if v.picture.is_some() {
            Rect::new(0, top, area.w, area.h - px(64.0) - foot)
        } else {
            Rect::new(side + (room - w) / 2, top, w, area.h - px(64.0) - foot)
        };
        let dark = v.picture.is_some();
        let (back, ink) = if dark {
            (0xff00_0000, 0xffffff)
        } else {
            (solid(pen.t.surface), pen.t.text)
        };

        // --- what stays in place
        let same = |a: &View, b: &View| {
            (
                &a.title,
                a.back,
                &a.actions,
                &a.side,
                &a.foot,
                a.steps,
                &a.said,
                &a.empty,
                &a.dialog,
                a.picture.is_some(),
                a.body.is_empty(),
            ) == (
                &b.title,
                b.back,
                &b.actions,
                &b.side,
                &b.foot,
                b.steps,
                &b.said,
                &b.empty,
                &b.dialog,
                b.picture.is_some(),
                b.body.is_empty(),
            )
        };
        let frame = !h.drawn
            || viewport != h.viewport
            || !same(&old, v)
            || v.dialog.is_some()
            || v.side.iter().any(|i| matches!(i, Item::Field { .. }));
        let mut hits = vec![];
        let s = &mut self.layers[Id::App as usize].s;
        if (s.w, s.h) != (self.w, self.h) {
            *s = Surface::new(self.w, self.h);
        }
        if frame {
            s.clear(area, back);
        }
        let mid = area.y + px(32.0);
        let d = px(48.0);
        let mut x = px(if wide { 24.0 } else { 16.0 });
        if v.back {
            let b = Rect::new(px(4.0), mid - d / 2, d, d);
            if frame {
                pen.glyph(s, "arrow_back", 24.0, b.x + d / 2, mid, ink);
            }
            hits.push(Hit {
                r: b,
                what: What::Back,
                body: false,
                radius: d as f32 / 2.0,
            });
            x = px(60.0);
        }
        let mut right = area.w - px(8.0);
        for (g, m) in v.actions.iter().rev() {
            right -= d;
            if frame {
                pen.glyph(s, g, 24.0, right + d / 2, mid, ink);
            }
            hits.push(Hit {
                r: Rect::new(right, mid - d / 2, d, d),
                what: What::Tap(*m),
                body: false,
                radius: d as f32 / 2.0,
            });
        }
        if frame {
            pen.say(
                s,
                x,
                mid + (8.0 * f) as i32,
                right - x - px(8.0),
                22.0,
                &v.title,
                ink,
                Weight::Medium,
                false,
            );
        }
        let side_view = Rect::new(0, top, side, area.y + area.h - foot - top);
        if side > 0 && frame {
            // Drawn whole on a picture of its own, of which the screen shows a part.
            let w = side - pad - px(8.0);
            let gap = |it: &Item, last: bool| {
                if joins(it) && !last { px(2.0) } else { px(8.0) }
            };
            let ends = |i: usize| {
                (
                    i == 0 || !joins(&v.side[i - 1]),
                    v.side.get(i + 1).is_none_or(|n| !joins(n)),
                )
            };
            let mut total = 0;
            for (i, it) in v.side.iter().enumerate() {
                total += pen.height(it, w) + gap(it, ends(i).1);
            }
            let mut pic = Surface::new(side, total.max(side_view.h));
            pic.clear(pic.bounds(), back);
            let mut side_hits = vec![];
            let mut y = 0;
            for (i, it) in v.side.iter().enumerate() {
                let high = pen.height(it, w);
                pen.draw(
                    &mut pic,
                    it,
                    Rect::new(pad, y, w, high),
                    ends(i),
                    &mut side_hits,
                    false,
                    true,
                );
                y += high + gap(it, ends(i).1);
            }
            h.side_hits = side_hits;
            h.side_pic = pic;
            h.side_y = h
                .side_y
                .clamp(0.0, (h.side_pic.h - side_view.h).max(0) as f32);
        }
        h.side_view = side_view;
        if side == 0 {
            h.side_hits.clear();
        } else if frame {
            let y = h.side_y.round() as i32;
            s.clear(side_view, back);
            s.draw(&h.side_pic, Rect::new(0, y, side, side_view.h), 0, top, 1.0);
        }
        if foot > 0 {
            let r = Rect::new(0, area.y + area.h - foot, area.w, foot);
            let steps = v.steps.1 > 0;
            if frame && !dark {
                s.clear(
                    r,
                    solid(if steps {
                        pen.t.surface
                    } else {
                        pen.t.container
                    }),
                );
            }
            let w = if v.foot.is_empty() { 0 } else { r.w - 2 * pad };
            if frame && !v.said.is_empty() {
                let room = r.w - 2 * pad - if v.foot.is_empty() { 0 } else { r.w / 2 };
                pen.say(
                    s,
                    pad,
                    r.y + foot / 2 + (5.0 * f) as i32,
                    room,
                    15.0,
                    &v.said,
                    ink,
                    Weight::Regular,
                    false,
                );
            }
            let (quiet, rest): (Vec<_>, Vec<_>) = v
                .foot
                .iter()
                .cloned()
                .partition(|b| steps && b.1 == Look::Quiet);
            if steps {
                let (on, n) = (v.steps.0 as i32, v.steps.1 as i32);
                let (d, gap) = (px(8.0), px(6.0));
                let all = n * d + (n - 1) * gap + px(16.0);
                let mut x = area.w / 2 - all / 2;
                let y = r.y + px(6.0) + px(28.0) - d / 2;
                for i in 0..n {
                    let wide = if i == on { px(24.0) } else { d };
                    if frame {
                        let c = if i == on {
                            pen.t.primary
                        } else {
                            pen.t.outline
                        };
                        s.round(Rect::new(x, y, wide, d), d as f32 / 2.0, solid(c));
                    }
                    x += wide + gap;
                }
                for (i, b) in quiet.into_iter().enumerate() {
                    let bw = pen
                        .text
                        .line(&b.0, 15.0 * f, Weight::Medium, w as f32)
                        .width as i32
                        + px(44.0);
                    pen.draw(
                        s,
                        &Item::Buttons(vec![b]),
                        Rect::new(pad - px(12.0) + i as i32 * bw, r.y + px(6.0), bw, px(56.0)),
                        (true, true),
                        &mut hits,
                        false,
                        frame,
                    );
                }
            }
            pen.draw(
                s,
                &Item::Buttons(rest),
                Rect::new(pad, r.y + px(6.0), w, px(56.0)),
                (true, true),
                &mut hits,
                false,
                frame,
            );
        }
        if let Some((g, t)) = v.empty.as_ref().filter(|_| frame) {
            let (cx, cy) = (viewport.x + viewport.w / 2, viewport.y + viewport.h * 2 / 5);
            pen.glyph(s, g, 48.0, cx, cy - px(24.0), pen.t.text_dim);
            pen.say(
                s,
                viewport.x,
                cy + px(28.0),
                viewport.w,
                16.0,
                t,
                pen.t.text_dim,
                Weight::Regular,
                true,
            );
        }
        if frame {
            self.redraws += (area.w * area.h) as u64;
            self.layers[Id::App as usize].touch(area);
        }

        // --- the body
        let mut y = px(4.0);
        let mut places = Vec::with_capacity(v.body.len());
        let mut ends = Vec::with_capacity(v.body.len());
        // Items that didn't change are as tall as they were.
        let kept = h.drawn && h.viewport.w == viewport.w;
        for (i, it) in v.body.iter().enumerate() {
            let known = if kept && old.body.get(i) == Some(it) {
                h.places.get(i).map(|r| r.h)
            } else {
                None
            };
            let high = known.unwrap_or_else(|| pen.height(it, viewport.w));
            let e = (
                i == 0 || !joins(&v.body[i - 1]),
                v.body.get(i + 1).is_none_or(|n| !joins(n)),
            );
            places.push(Rect::new(0, y, viewport.w, high));
            ends.push(e);
            y += high + if joins(it) && !e.1 { px(2.0) } else { px(8.0) };
        }
        let total = if v.body.is_empty() { 0 } else { y + px(12.0) };
        let fresh = !kept || v.picture.is_some() != old.picture.is_some();
        let was_end = h.roll.x >= h.roll.max - 2.0;
        h.roll.max = (total - viewport.h).max(0) as f32;
        if v.bottom && (fresh || was_end) {
            h.roll.x = h.roll.max;
        }
        h.roll.x = h.roll.x.clamp(0.0, h.roll.max);
        if let Some(p) = &v.picture {
            if old.picture.as_ref() != Some(p) || fresh {
                let l = &mut self.layers[Id::List as usize];
                l.set((*p.0).clone());
                (h.zoom, h.centre) = (1.0, (0.5, 0.5));
            }
            hits.push(Hit {
                r: viewport,
                what: What::Wall,
                body: false,
                radius: 0.0,
            });
        } else {
            let high = total.max(viewport.h).min(MAX_SIDE);
            let l = &mut self.layers[Id::List as usize].s;
            let mut all = fresh;
            if (l.w, l.h) != (viewport.w, high) {
                *l = Surface::new(viewport.w, high);
                all = true;
            }
            // Only part of a very long body is there. Draw it again when that part runs out.
            let at = h.roll.x as i32;
            let mut first = h.first.clamp(0, (total - high).max(0));
            if at < first || at + viewport.h > first + high {
                first = (at + viewport.h / 2 - high / 2).clamp(0, (total - high).max(0));
            }
            all |= first != h.first;
            h.first = first;
            if all {
                l.clear(l.bounds(), back);
            }
            let mut damage = vec![];
            for (i, it) in v.body.iter().enumerate() {
                let p = places[i];
                let on = Rect::new(0, p.y - first, p.w, p.h);
                let cursor = matches!(it, Item::Field { .. });
                let paint = (all
                    || h.places.get(i) != Some(&p)
                    || old.body.get(i) != Some(it)
                    || cursor
                    || ends_of(&old.body, i) != ends[i])
                    && on.y < high
                    && on.y + on.h > 0;
                if paint && !all {
                    l.clear(on.clip(&l.bounds()), back);
                    damage.push(on);
                }
                let mut mine = vec![];
                pen.draw(l, it, on, ends[i], &mut mine, true, paint);
                hits.extend(mine.into_iter().map(|mut h| {
                    h.r.y += first;
                    h
                }));
            }
            if !all {
                // What was there before, between and below the new items.
                let mut y = 0;
                for p in places
                    .iter()
                    .map(|p| Rect::new(0, p.y - first, p.w, p.h))
                    .chain([Rect::new(0, high, 1, 1)])
                {
                    if p.y > y && h.places != places {
                        let r = Rect::new(0, y, viewport.w, p.y - y).clip(&l.bounds());
                        if !r.empty() {
                            l.clear(r, back);
                            damage.push(r);
                        }
                    }
                    y = p.y + p.h;
                }
            } else {
                damage.push(l.bounds());
            }
            for r in damage {
                self.redraws += (r.w * r.h.min(high)) as u64;
                self.layers[Id::List as usize].touch(r);
            }
        }
        h.places = places;
        h.total = total;
        h.viewport = viewport;

        // --- something to answer first
        if let Some(q) = h.view.dialog.clone() {
            hits.clear();
            let s = &mut self.layers[Id::App as usize].s;
            let w = (area.w - 2 * px(20.0)).min(px(440.0));
            let inner = w - 2 * px(24.0);
            let heights: Vec<i32> = q.body.iter().map(|i| pen.height(i, inner)).collect();
            let high = px(24.0 + 20.0)
                + (28.0 * f) as i32
                + heights.iter().sum::<i32>()
                + q.body.len() as i32 * px(8.0);
            let r = Rect::new(
                (area.w - w) / 2,
                area.y + px(40.0).min((area.h - high).max(0) / 2),
                w,
                high,
            );
            s.fill(area, 0x6600_0000);
            let face = if pen.t.dark {
                pen.t.container_high
            } else {
                pen.t.surface
            };
            s.round(r, 28.0 * k, solid(face));
            hits.push(Hit {
                r: area,
                what: What::Leave,
                body: false,
                radius: 0.0,
            });
            hits.push(Hit {
                r,
                what: What::Wall,
                body: false,
                radius: 0.0,
            });
            let mut y = r.y + px(24.0);
            pen.say(
                s,
                r.x + px(24.0),
                y + (20.0 * f) as i32,
                inner,
                20.0,
                &q.title,
                pen.t.text,
                Weight::Medium,
                false,
            );
            y += (28.0 * f) as i32 + px(8.0);
            for (i, (it, high)) in q.body.iter().zip(heights).enumerate() {
                let e = (
                    i == 0 || !joins(&q.body[i - 1]),
                    q.body.get(i + 1).is_none_or(|n| !joins(n)),
                );
                pen.draw(
                    s,
                    it,
                    Rect::new(r.x + px(24.0), y, inner, high),
                    e,
                    &mut hits,
                    false,
                    true,
                );
                y += high + px(8.0);
            }
            self.layers[Id::App as usize].touch(area);
        }
        if let Some((g, m)) = h.view.fab.filter(|_| h.view.dialog.is_none()) {
            let d = px(60.0);
            let m2 = px(6.0);
            let r = Rect::new(
                area.w - d - px(20.0),
                area.y + area.h - d - px(16.0) - foot,
                d,
                d,
            );
            let l = &mut self.layers[Id::Fab as usize];
            let size = d + 2 * m2;
            if !h.drawn || old.fab != h.view.fab || l.s.w != size {
                let mut s = Surface::new(size, size);
                let at = Rect::new(m2, m2, d, d);
                s.shadow(at, 18.0 * k, 5.0 * k, 2, 0.35);
                s.round(at, 18.0 * k, solid(pen.t.primary_container));
                pen.glyph(
                    &mut s,
                    g,
                    26.0,
                    m2 + d / 2,
                    m2 + d / 2,
                    pen.t.on_primary_container,
                );
                l.set(s);
            }
            hits.push(Hit {
                r,
                what: What::Tap(m),
                body: false,
                radius: -1.0,
            });
        }
        h.hits = hits;
        h.drawn = true;
        // A field may have asked for the keyboard before it was there to look at.
        if self.keys.to == Typing::Native {
            self.keys_for_field();
        }
        if !self.settled() {
            self.stamp_host();
        }
        if frame {
            self.draw_frame();
        }
    }

    /// Copies what is seen of the body onto the app layer, for when that moves as a whole.
    pub(super) fn stamp_host(&mut self) {
        let Some(put) = self.host_list() else { return };
        let fab = self.host_fab();
        let (low, high) = self.layers.split_at_mut(Id::List as usize);
        let app = &mut low[Id::App as usize].s;
        let list = &high[0].s;
        if put.from.w == put.to.w {
            app.draw(list, put.from, put.to.x, put.to.y, 1.0);
        } else {
            let mut part = Surface::new(put.from.w, put.from.h);
            part.draw(list, put.from, 0, 0, 1.0);
            let part = part.resized(put.to.w, put.to.h);
            app.draw(&part, part.bounds(), put.to.x, put.to.y, 1.0);
        }
        if let Some(f) = fab {
            app.draw(
                &high[Id::Fab as usize - Id::List as usize].s,
                f.from,
                f.to.x,
                f.to.y,
                1.0,
            );
            self.layers[Id::App as usize].touch(f.to);
        }
        self.layers[Id::App as usize].touch(put.to);
    }

    fn host_room(&self, v: Rect) -> i32 {
        v.h.min(self.h - self.keys.up.x.round() as i32 - v.y).max(0)
    }
    pub(super) fn host_list(&self) -> Option<Put> {
        let h = self.host()?;
        let v = h.viewport;
        if h.view.dialog.is_some() || h.view.empty.is_some() {
            return None;
        }
        if h.view.picture.is_some() {
            let s = &self.layers[Id::List as usize].s;
            let fit = (v.w as f32 / s.w as f32).min(v.h as f32 / s.h as f32) * h.zoom;
            let (w, hh) = (s.w as f32 * fit, s.h as f32 * fit);
            // Where the whole picture would be, and the part of it that is seen.
            let x = if w <= v.w as f32 {
                (v.w as f32 - w) / 2.0
            } else {
                (v.w as f32 / 2.0 - h.centre.0 * w).clamp(v.w as f32 - w, 0.0)
            };
            let y = if hh <= v.h as f32 {
                (v.h as f32 - hh) / 2.0
            } else {
                (v.h as f32 / 2.0 - h.centre.1 * hh).clamp(v.h as f32 - hh, 0.0)
            };
            let all = Rect::new(x as i32, y as i32, w as i32, hh as i32);
            let seen = all.clip(&Rect::new(0, 0, v.w, v.h));
            let from = Rect::new(
                ((seen.x - all.x) as f32 / fit) as i32,
                ((seen.y - all.y) as f32 / fit) as i32,
                (seen.w as f32 / fit) as i32,
                (seen.h as f32 / fit) as i32,
            )
            .clip(&s.bounds());
            return (!from.empty() && !seen.empty()).then_some(Put {
                id: Id::List,
                from,
                to: Rect::new(seen.x + v.x, seen.y + v.y, seen.w, seen.h),
            });
        }
        if h.places.is_empty() {
            return None;
        }
        let high = self.host_room(v);
        let y = (h.roll.x.round() as i32 - h.first)
            .clamp(0, (self.layers[Id::List as usize].s.h - high).max(0));
        let x = v.x + h.enter.x.round() as i32;
        let w = v.w.min(self.w - x);
        (high > 0 && w > 0).then_some(Put {
            id: Id::List,
            from: Rect::new(0, y, w, high),
            to: Rect::new(x, v.y, w, high),
        })
    }
    pub(super) fn host_fab(&self) -> Option<Put> {
        let h = self.host()?;
        if h.view.fab.is_none() || h.view.dialog.is_some() || self.keys.up.x > 0.0 {
            return None;
        }
        let r = h.hits.iter().rev().find(|h| h.radius == -1.0 && !h.body)?.r;
        let s = &self.layers[Id::Fab as usize].s;
        let m = (s.w - r.w) / 2;
        Some(Put {
            id: Id::Fab,
            from: s.bounds(),
            to: Rect::new(r.x - m, r.y - m, s.w, s.h),
        })
    }

    /// True while something moves.
    pub(super) fn host_tick(&mut self, dt: f32) -> bool {
        while let Ok((id, r)) = self.hosts.done.try_recv() {
            if let Some(i) = self.hosts.all.iter().position(|h| h.id == id) {
                self.hosts.all[i].busy = self.hosts.all[i].busy.saturating_sub(1);
                self.with_app(i, |a, cx| a.done(r, cx));
            }
        }
        let Some(at) = self.host_at() else {
            return false;
        };
        let t = self.clock;
        if self.hosts.all[at]
            .hold
            .as_ref()
            .is_some_and(|o| o.way == 0 && t - o.at > HOLD)
        {
            let hit = self.hosts.all[at].hold.as_mut().and_then(|o| {
                o.way = 5;
                o.hit.clone()
            });
            if let Some(Hit {
                what: What::Tap(m), ..
            }) = hit
            {
                let mut took = false;
                self.host_dark();
                self.with_app(at, |a, cx| took = a.hold(m, cx));
                if let Some(o) = self.hosts.all[at].hold.as_mut() {
                    o.way = if took { 4 } else { 5 };
                }
            }
        }
        if let Some(n) = self.hosts.all[at].app.every() {
            if self.hosts.all[at].beat + n <= t {
                self.hosts.all[at].beat = t;
                self.with_app(at, |a, cx| a.beat(cx));
            }
        } else {
            self.hosts.all[at].beat = t;
        }
        let Some(at) = self.host_at() else {
            return false;
        };
        let room = self.host_room(self.hosts.all[at].viewport);
        let layer = self.layers[Id::List as usize].s.h;
        let h = &mut self.hosts.all[at];
        if h.view.picture.is_none() {
            h.roll.max = (h.total - room).max(0) as f32;
            if h.hold.as_ref().is_none_or(|o| o.way != 1) {
                h.roll.step(dt);
            }
            if h.roll.x <= 0.0 || h.roll.x >= h.roll.max {
                h.roll.v = 0.0;
                h.roll.x = h.roll.x.clamp(0.0, h.roll.max);
            }
            let x = h.roll.x as i32;
            if h.total > layer && (x < h.first || x + room > h.first + layer) {
                self.draw_host();
            }
        }
        let h = &mut self.hosts.all[at];
        let y = h.roll.x as i32;
        let a = h.places.partition_point(|p| p.y + p.h <= y);
        let b = h.places.partition_point(|p| p.y < y + room);
        let shown = (a..b.max(a), h.places.len());
        if h.shown != shown {
            h.shown = shown;
            self.with_app(at, |app, cx| app.seen(a..b.max(a), cx));
        }
        let h = &mut self.hosts.all[at];
        if h.side_v != 0.0 {
            // A flicked side slows down as the body does, and stops at its ends.
            let most = (h.side_pic.h - h.side_view.h).max(0) as f32;
            h.side_y = (h.side_y + h.side_v * dt).clamp(0.0, most);
            h.side_v *= (-4.0 * dt).exp();
            if h.side_v.abs() < 20.0 || h.side_y <= 0.0 || h.side_y >= most {
                h.side_v = 0.0;
            }
            self.host_side(at);
        }
        let h = &mut self.hosts.all[at];
        h.enter.step(dt);
        h.roll.moving()
            || h.enter.moving()
            || h.side_v != 0.0
            || h.hold.as_ref().is_some_and(|o| o.way == 0)
    }
    /// How long nothing can happen by itself.
    pub(super) fn host_wait(&self) -> f64 {
        let busy = self.hosts.all.iter().any(|h| h.busy > 0);
        let beat = self
            .host()
            .and_then(|h| h.app.every().map(|n| (h.beat + n - self.clock).max(0.01)));
        beat.unwrap_or(1.0).min(if busy { 0.04 } else { 1.0 })
    }

    /// A number pad for a field that only takes numbers, letters for the rest.
    fn keys_for_field(&mut self) {
        let digits = self.host().is_some_and(|h| {
            h.view
                .body
                .iter()
                .chain(h.view.dialog.iter().flat_map(|d| &d.body))
                .chain(&h.view.side)
                .any(|i| matches!(i, Item::Field { id, digits: true, .. } if Some(*id) == h.focus))
        });
        self.set_digits(digits);
    }

    /// Shows the side as far as it is scrolled.
    fn host_side(&mut self, at: usize) {
        let h = &self.hosts.all[at];
        let (v, y) = (h.side_view, h.side_y.round() as i32);
        let s = &mut self.layers[Id::App as usize].s;
        if v.empty() || h.side_pic.w != v.w || v.clip(&s.bounds()) != v {
            return;
        }
        s.clear(v, 0);
        s.draw(&h.side_pic, Rect::new(0, y, v.w, v.h), v.x, v.y, 1.0);
        self.drew(Id::App, v);
    }

    fn host_light(&mut self, hit: &Hit) {
        if !matches!(hit.what, What::Tap(_) | What::Back) || hit.radius < 0.0 {
            return;
        }
        let Some(first) = self.host().map(|h| h.first) else {
            return;
        };
        let (id, r) = if hit.body {
            (
                Id::List,
                Rect::new(hit.r.x, hit.r.y - first, hit.r.w, hit.r.h),
            )
        } else {
            (Id::App, hit.r)
        };
        let s = &mut self.layers[id as usize].s;
        let r = r.clip(&s.bounds());
        if r.empty() {
            return;
        }
        let mut old = Surface::new(r.w, r.h);
        old.draw(s, r, 0, 0, 1.0);
        s.round(
            r,
            hit.radius,
            color(if self.theme.dark { 0xffffff } else { 0 }, 0.09),
        );
        self.drew(id, r);
        if let Some(i) = self.host_at() {
            self.hosts.all[i].lit = Some((id, r, old));
        }
    }
    fn host_dark(&mut self) {
        if let Some((id, r, old)) = self.host_at().and_then(|i| self.hosts.all[i].lit.take()) {
            let s = &mut self.layers[id as usize].s;
            if r.clip(&s.bounds()) == r {
                s.clear(r, 0);
                s.draw(&old, old.bounds(), r.x, r.y, 1.0);
                self.drew(id, r);
            }
        }
    }

    pub(super) fn host_touch(&mut self, what: Touch, id: i32, x: f32, y: f32) {
        let Some(at) = self.host_at() else { return };
        let (t, k) = (self.clock, self.k);
        let h = &mut self.hosts.all[at];
        // A second finger on a picture.
        if let Some(o) = h.hold.as_ref().filter(|o| o.id != id) {
            if h.view.picture.is_none() {
                return;
            }
            let far = |a: (f32, f32)| (a.0 - x).hypot(a.1 - y).max(1.0);
            match what {
                Touch::Down => {
                    h.second = Some((id, x, y));
                    h.pinch = Some((far(o.last), h.zoom));
                }
                Touch::Move if h.second.is_some_and(|s| s.0 == id) => {
                    if let Some((d, z)) = h.pinch {
                        h.zoom = (z * far(o.last) / d).clamp(1.0, 6.0);
                    }
                    h.second = Some((id, x, y));
                }
                _ => (h.second, h.pinch) = (None, None),
            }
            if let Some(o) = h.hold.as_mut() {
                o.way = 4;
            }
            return;
        }
        match what {
            Touch::Down => {
                h.speed.start(t, x, y);
                h.side_v = 0.0;
                let rolling = h.roll.v.abs() > 40.0;
                h.roll.v = 0.0;
                let (v, dy) = (h.viewport, h.roll.x.round());
                let on = v.has(x, y) && h.view.dialog.is_none() && h.view.picture.is_none();
                let sv = h.side_view;
                let side =
                    !on && h.view.dialog.is_none() && sv.has(x, y) && !h.side_hits.is_empty();
                let sy = h.side_y.round() as i32;
                // A hit on the side, where it is on the screen now.
                let on_side = || {
                    h.side_hits
                        .iter()
                        .rev()
                        .find(|o| o.r.has(x - sv.x as f32, y - sv.y as f32 + sy as f32))
                        .map(|o| Hit {
                            r: Rect::new(o.r.x + sv.x, o.r.y + sv.y - sy, o.r.w, o.r.h).clip(&sv),
                            ..o.clone()
                        })
                };
                let fab = h
                    .hits
                    .iter()
                    .rev()
                    .find(|h| !h.body && h.radius == -1.0 && h.r.has(x, y));
                let hit = fab
                    .cloned()
                    .or_else(|| side.then(on_side).flatten())
                    .or_else(|| {
                        h.hits
                            .iter()
                            .rev()
                            .find(|h| {
                                h.body == on
                                    && if on {
                                        h.r.has(x - v.x as f32, y - v.y as f32 + dy)
                                    } else {
                                        h.r.has(x, y)
                                    }
                            })
                            .cloned()
                    });
                let slide = matches!(
                    hit,
                    Some(Hit {
                        what: What::Slide(_),
                        ..
                    })
                );
                h.hold = Some(Hold {
                    id,
                    hit: hit.clone(),
                    from: (x, y),
                    last: (x, y),
                    at: t,
                    way: if rolling { 1 } else { 0 },
                    side,
                });
                if let Some(hit) = hit.filter(|_| !rolling && !slide) {
                    self.host_light(&hit);
                }
            }
            Touch::Move => {
                h.speed.add(t, x, y);
                let Some(o) = h.hold.as_mut() else { return };
                let (dx, dy) = (x - o.from.0, y - o.from.1);
                if matches!(o.way, 0 | 5) && dx.hypot(dy) > 9.0 * k {
                    let slide = matches!(
                        o.hit,
                        Some(Hit {
                            what: What::Slide(_),
                            ..
                        })
                    );
                    o.way = if h.view.picture.is_some() {
                        if h.zoom > 1.0 { 3 } else { 2 }
                    } else if slide && dx.abs() > dy.abs() {
                        3
                    } else if dx.abs() > dy.abs() * 1.5 {
                        2
                    } else {
                        1
                    };
                    self.host_dark();
                }
                let h = &mut self.hosts.all[at];
                let Some(o) = h.hold.as_mut() else { return };
                let by = (x - o.last.0, y - o.last.1);
                o.last = (x, y);
                match (o.way, &o.hit) {
                    (1, _) if o.side => {
                        let most = (h.side_pic.h - h.side_view.h).max(0) as f32;
                        h.side_y = (h.side_y - by.1).clamp(0.0, most);
                        self.host_side(at);
                    }
                    (1, _) if h.view.dialog.is_none() => {
                        h.roll.x = (h.roll.x - by.1).clamp(0.0, h.roll.max)
                    }
                    (3, _) if h.view.picture.is_some() => {
                        let s = &self.layers[Id::List as usize].s;
                        let v = h.viewport;
                        let fit = (v.w as f32 / s.w as f32).min(v.h as f32 / s.h as f32) * h.zoom;
                        let (w, hh) = (s.w as f32 * fit, s.h as f32 * fit);
                        let keep = |c: f32, by: f32, size: f32, room: f32| {
                            if size <= room {
                                0.5
                            } else {
                                (c - by / size).clamp(room / size / 2.0, 1.0 - room / size / 2.0)
                            }
                        };
                        h.centre = (
                            keep(h.centre.0, by.0, w, v.w as f32),
                            keep(h.centre.1, by.1, hh, v.h as f32),
                        );
                    }
                    (3, Some(hit)) => {
                        let hit = hit.clone();
                        self.host_slide(at, hit, x, false);
                    }
                    _ => {}
                }
            }
            Touch::Up | Touch::Cancel => {
                self.host_dark();
                let h = &mut self.hosts.all[at];
                let Some(o) = h.hold.take() else { return };
                (h.second, h.pinch) = (None, None);
                if what == Touch::Cancel {
                    return;
                }
                let (vx, vy) = h.speed.get(t);
                match o.way {
                    1 if o.side => h.side_v = (-vy).clamp(-8000.0 * k, 8000.0 * k),
                    1 => {
                        h.roll.v = if h.roll.max > 0.0 {
                            (-vy).clamp(-8000.0 * k, 8000.0 * k)
                        } else {
                            0.0
                        }
                    }
                    2 => {
                        let dx = x - o.from.0;
                        if dx.abs() > 60.0 * k || vx.abs() > 500.0 * k && vx * dx > 0.0 {
                            self.with_app(at, |a, cx| a.swipe(if dx < 0.0 { 1 } else { -1 }, cx));
                        }
                    }
                    3 if h.view.picture.is_none() => {
                        if let Some(hit) = o.hit {
                            self.host_slide(at, hit, x, true);
                        }
                    }
                    0 | 5 if h.view.picture.is_some() && h.viewport.has(x, y) => {
                        // Twice on a picture: close, and back.
                        if t - h.tapped < 0.35 {
                            let v = h.viewport;
                            (h.zoom, h.centre) = if h.zoom > 1.0 {
                                (1.0, (0.5, 0.5))
                            } else {
                                (
                                    2.5,
                                    ((x - v.x as f32) / v.w as f32, (y - v.y as f32) / v.h as f32),
                                )
                            };
                            h.tapped = 0.0;
                        } else {
                            h.tapped = t;
                        }
                    }
                    0 | 5 => match o.hit {
                        Some(
                            hit @ Hit {
                                what: What::Slide(_),
                                ..
                            },
                        ) => self.host_slide(at, hit, x, true),
                        Some(Hit {
                            what: What::Tap(m), ..
                        }) => self.with_app(at, |a, cx| a.tap(m, cx)),
                        Some(Hit {
                            what: What::Back | What::Leave,
                            ..
                        }) => self.host_back(),
                        Some(Hit {
                            what: What::Field(f),
                            r,
                            body,
                            ..
                        }) => self.host_field(at, f, r, body, x, y),
                        _ => {}
                    },
                    _ => {}
                }
            }
        }
    }

    fn host_slide(&mut self, at: usize, hit: Hit, x: f32, up: bool) {
        let What::Slide(m) = hit.what else { return };
        let left = if hit.body {
            self.hosts.all[at].viewport.x
        } else {
            0
        };
        let v = ((x - (left + hit.r.x) as f32 - hit.r.h as f32 / 2.0)
            / (hit.r.w - hit.r.h).max(1) as f32)
            .clamp(0.0, 1.0);
        self.with_app(at, |a, cx| a.slide(m, v, up, cx));
    }

    /// Puts the cursor where the finger was.
    fn host_field(&mut self, at: usize, id: u16, r: Rect, body: bool, x: f32, y: f32) {
        let h = &mut self.hosts.all[at];
        let (x, y) = if body {
            (x - h.viewport.x as f32, y - h.viewport.y as f32 + h.roll.x)
        } else {
            (x, y)
        };
        let f = self.k * self.cfg.num("fontScale").clamp(0.8, 1.5);
        let found = h
            .view
            .body
            .iter()
            .chain(h.view.dialog.iter().flat_map(|d| &d.body))
            .chain(&h.view.side)
            .find_map(|i| match i {
                Item::Field {
                    id: i, text, lines, ..
                } if *i == id => Some((text.clone(), *lines)),
                _ => None,
            });
        let Some((text, lines)) = found else { return };
        h.cursor = text.len();
        if lines > 1 {
            let mut pen = Pen {
                text: &mut self.text,
                t: &self.theme,
                k: self.k,
                f,
                focus: None,
                cursor: 0,
            };
            let (rows, step, _) = pen.field(r.w, &text, lines);
            let row = ((y - r.y as f32 - 8.0 * self.k) / step as f32).max(0.0) as usize;
            if let Some(&(a, b)) = rows.get(row) {
                let want = x - r.x as f32;
                h.cursor = text[a..b]
                    .char_indices()
                    .map(|(i, _)| a + i)
                    .chain([b])
                    .min_by_key(|i| {
                        (pen.text
                            .line(&text[a..*i], 17.0 * f, Weight::Regular, f32::MAX)
                            .width
                            - want)
                            .abs() as i32
                    })
                    .unwrap_or(b);
            }
        }
        h.focus = Some(id);
        self.keys_for_field();
        self.show_keys(Typing::Native);
        self.draw_host();
        self.host_follow(at);
    }

    /// Scrolls so that the cursor isn't behind the keyboard.
    fn host_follow(&mut self, at: usize) {
        let f = self.k * self.cfg.num("fontScale").clamp(0.8, 1.5);
        let keys = self.keys_height();
        let h = &mut self.hosts.all[at];
        let Some((i, text, lines)) = h.view.body.iter().enumerate().find_map(|(n, i)| match i {
            Item::Field {
                id, text, lines, ..
            } if Some(*id) == h.focus => Some((n, text.clone(), *lines)),
            _ => None,
        }) else {
            return;
        };
        let mut pen = Pen {
            text: &mut self.text,
            t: &self.theme,
            k: self.k,
            f,
            focus: None,
            cursor: 0,
        };
        let p = h.places[i];
        let (rows, step, _) = pen.field(p.w, &text, lines);
        let row = rows.iter().rposition(|r| r.0 <= h.cursor).unwrap_or(0) as i32;
        let (top, low) = if lines > 1 {
            (p.y + row * step, p.y + (row + 2) * step)
        } else {
            (p.y, p.y + p.h)
        };
        let room = (self.h - keys - h.viewport.y).min(h.viewport.h);
        let max = (h.total - room).max(0);
        let x = h.roll.x as i32;
        let to = if low > x + room {
            low - room
        } else if top < x {
            top
        } else {
            return;
        };
        h.roll.x = to.clamp(0, max) as f32;
        h.roll.max = max as f32;
    }

    pub(super) fn host_key(&mut self, k: Key) {
        let Some(at) = self.host_at() else { return };
        let h = &mut self.hosts.all[at];
        let Some(id) = h.focus else { return };
        let found = h
            .view
            .body
            .iter()
            .chain(h.view.dialog.iter().flat_map(|d| &d.body))
            .chain(&h.view.side)
            .find_map(|i| match i {
                Item::Field {
                    id: i, text, lines, ..
                } if *i == id => Some((text.clone(), *lines)),
                _ => None,
            });
        let Some((mut text, lines)) = found else {
            return;
        };
        let mut c = h.cursor.min(text.len());
        while !text.is_char_boundary(c) {
            c -= 1;
        }
        match k {
            Key::Enter if lines <= 1 => return self.with_app(at, |a, cx| a.enter(id, cx)),
            Key::Char(_) | Key::Enter => {
                let ch = if let Key::Char(ch) = k { ch } else { '\n' };
                text.insert(c, ch);
                c += ch.len_utf8();
            }
            Key::Back => {
                let Some(ch) = text[..c].chars().next_back() else {
                    return;
                };
                c -= ch.len_utf8();
                text.remove(c);
            }
            _ => return,
        }
        h.cursor = c;
        self.with_app(at, |a, cx| a.text(id, text, cx));
        self.host_follow(at);
    }

    pub(super) fn host_back(&mut self) {
        let Some(at) = self.host_at() else { return };
        if self.keys.to == Typing::Native && self.hosts.all[at].view.dialog.is_none() {
            self.hosts.all[at].focus = None;
            self.hide_keys(false);
            return self.draw_host();
        }
        let mut more = false;
        self.with_app(at, |a, cx| more = a.back(cx));
        if !more {
            self.stamp_host();
            self.window_gone(self.hosts.all[at].id);
        }
    }
}

fn ends_of(body: &[Item], i: usize) -> (bool, bool) {
    (
        i == 0 || body.get(i - 1).is_none_or(|b| !joins(b)),
        body.get(i + 1).is_none_or(|n| !joins(n)),
    )
}
