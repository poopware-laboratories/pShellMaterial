// SPDX-License-Identifier: AGPL-3.0-or-later
//! An in-process calculator. No script engine or child process.
use super::*;
pub(super) const ID: &str = "@calculator";
const KEYS: [&str; 20] = [
    "C", "( )", "%", "÷", "7", "8", "9", "×", "4", "5", "6", "−", "1", "2", "3", "+", "0", ".",
    "⌫", "=",
];

#[derive(Default)]
pub(super) struct Calculator {
    expr: String,
    done: bool,
    error: bool,
    keys: Vec<Rect>,
    held: Option<(i32, usize)>,
    display: Rect,
}

struct Parser<'a>(&'a str);
impl Parser<'_> {
    fn take(&mut self, c: char) -> bool {
        if let Some(s) = self.0.strip_prefix(c) {
            self.0 = s;
            true
        } else {
            false
        }
    }
    fn factor(&mut self, depth: u8) -> Option<f64> {
        if depth > 32 {
            return None;
        }
        let neg = self.take('−') || self.take('-');
        let mut v = if self.take('(') {
            let result = self.sum(depth + 1)?;
            if !self.take(')') {
                return None;
            }
            result
        } else {
            let n = self
                .0
                .bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b'.')
                .count();
            if n == 0 {
                return None;
            }
            let (digits, rest) = self.0.split_at(n);
            self.0 = rest;
            digits.parse::<f64>().ok()?
        };
        while self.take('%') {
            v /= 100.
        }
        Some(if neg { -v } else { v })
    }
    fn product(&mut self, d: u8) -> Option<f64> {
        let mut v = self.factor(d)?;
        loop {
            if self.take('×') || self.0.starts_with('(') {
                v *= self.factor(d)?
            } else if self.take('÷') {
                v /= self.factor(d)?
            } else {
                return Some(v);
            }
        }
    }
    fn sum(&mut self, d: u8) -> Option<f64> {
        let mut v = self.product(d)?;
        loop {
            if self.take('+') {
                v += self.product(d)?
            } else if self.take('−') || self.take('-') {
                v -= self.product(d)?
            } else {
                return Some(v);
            }
        }
    }
}
fn result(expr: &str) -> Option<String> {
    let mut p = Parser(expr);
    let v = p.sum(0)?;
    if !p.0.is_empty() || !v.is_finite() {
        return None;
    }
    if v == 0. {
        return Some("0".into());
    }
    let digits = (11. - v.abs().log10().floor()).clamp(0., 120.) as usize;
    let mut out = format!("{v:.digits$}").replace('-', "−");
    if digits > 0 {
        out = out.trim_end_matches('0').trim_end_matches('.').into()
    }
    (out.len() <= 120 && out != "0" && out != "−0").then_some(out)
}
impl Calculator {
    fn press(&mut self, k: &str) {
        let op = |s: char| "+−×÷".contains(s);
        self.error = false;
        match k {
            "C" => self.expr.clear(),
            "⌫" => {
                if self.done {
                    self.expr.clear()
                } else {
                    self.expr.pop();
                }
            }
            "=" => {
                if let Some(v) = result(&self.expr) {
                    self.expr = v;
                    self.done = true
                } else {
                    self.error = !self.expr.is_empty()
                }
                return;
            }
            _ => {
                if self.done && !k.starts_with(op) && k != "%" {
                    self.expr.clear()
                }
                if self.expr.len() >= 128 {
                    return;
                }
                if k == "( )" {
                    let close = self.expr.matches('(').count() > self.expr.matches(')').count()
                        && self
                            .expr
                            .ends_with(|c: char| c.is_ascii_digit() || c == ')' || c == '%');
                    self.expr.push(if close { ')' } else { '(' });
                } else {
                    if k.starts_with(op)
                        && self.expr.ends_with(op)
                        && !(k == "−" && self.expr.ends_with(['×', '÷']))
                    {
                        self.expr.pop();
                    }
                    self.expr.push_str(k);
                }
            }
        }
        self.done = false
    }
}
impl Launcher {
    pub(super) fn draw_calculator(&mut self) {
        if self.front() != Some(ID) {
            return;
        }
        let area = self.app_area();
        let (w, h) = (area.w, area.h);
        let s = &mut self.layers[Id::App as usize].s;
        if (s.w, s.h) != (self.w, self.h) {
            *s = Surface::new(self.w, self.h)
        }
        s.clear(area, 0xff000000 | self.theme.surface);
        let pad = self.px(14.);
        let gap = self.px(7.);
        let wide = w > self.px(600.) && w > h;
        let cw = if wide {
            w / 2 - pad
        } else {
            (w - 2 * pad).min(self.px(540.))
        };
        let ch = if wide {
            h - 2 * pad
        } else {
            (h - self.px(126.)).min(self.px(448.))
        };
        let left = if wide { w - cw - pad } else { (w - cw) / 2 };
        let top = area.y + h - pad - ch;
        self.calc.display = Rect::new(
            pad,
            area.y,
            if wide { left - 2 * pad } else { w - 2 * pad },
            if wide { h } else { top - area.y },
        );
        self.calc.held = None;
        self.calc.keys.clear();
        for i in 0..20 {
            self.calc.keys.push(Rect::new(
                left + i % 4 * (cw + gap) / 4,
                top + i / 4 * (ch + gap) / 5,
                (cw - 3 * gap) / 4,
                (ch - 4 * gap) / 5,
            ));
            self.calc_button(i as usize, false);
        }
        self.calc_readout();
        self.draw_frame();
        self.drew(Id::App, area);
    }
    fn calc_button(&mut self, i: usize, down: bool) {
        let r = self.calc.keys[i];
        let t = &self.theme;
        let (bg, fg) = match i {
            19 => (t.primary, t.on_primary),
            0..=2 => (t.secondary_container, t.on_secondary_container),
            _ if i % 4 == 3 => (t.primary_container, t.on_primary_container),
            _ => (t.container_high, t.text),
        };
        let s = &mut self.layers[Id::App as usize].s;
        s.clear(r, 0xff000000 | t.surface);
        s.round(
            r,
            r.h.min(r.w) as f32 * if down { 0.24 } else { 0.5 },
            0xff000000 | if down { mix(bg, fg, 0.15) } else { bg },
        );
        let (x, y) = r.middle();
        let size = (28. * self.k).min(r.h as f32 * 0.55).min(r.w as f32 * 0.42);
        if i == 18 {
            let g = icons::glyph("backspace", size as i32, fg);
            s.draw(&g, g.bounds(), x as i32 - g.w / 2, y as i32 - g.h / 2, 1.);
        } else {
            let line = self.text.line(KEYS[i], size, Weight::Medium, r.w as f32);
            self.text.draw(
                s,
                &line,
                x - line.width / 2.,
                y + size * 0.35,
                0xff000000 | fg,
            );
        }
        self.drew(Id::App, r);
    }
    fn calc_readout(&mut self) {
        let r = self.calc.display;
        let s = &mut self.layers[Id::App as usize].s;
        s.clear(r, 0xff000000 | self.theme.surface);
        let expr = &self.calc.expr;
        let hint = if self.calc.error {
            "Can't calculate that".into()
        } else if self.calc.done || !expr.contains(['+', '−', '×', '÷', '%', '(']) {
            String::new()
        } else {
            result(expr).unwrap_or_default()
        };
        let value = if expr.is_empty() { "0" } else { expr };
        let k = self.k.min(r.h as f32 / 145.);
        let y = r.y as f32 + r.h as f32 * 0.55;
        for (text, size, base, fg) in [
            (value, 58., y, self.theme.text),
            (hint.as_str(), 22., y + 38. * k, self.theme.text_dim),
        ] {
            let mut size = size * k;
            let mut line = self.text.line(text, size, Weight::Regular, 1e6);
            if line.width > r.w as f32 {
                size = (size * r.w as f32 / line.width).max(18. * k);
                let mut tail = text;
                if self.text.line(tail, size, Weight::Regular, 1e6).width <= r.w as f32 {
                    line = self.text.line(tail, size, Weight::Regular, r.w as f32);
                } else {
                    while self.text.line(tail, size, Weight::Regular, 1e6).width
                        > r.w as f32 - 22. * k
                        && !tail.is_empty()
                    {
                        tail = &tail[tail.chars().next().unwrap().len_utf8()..];
                    }
                    line = self
                        .text
                        .line(&format!("…{tail}"), size, Weight::Regular, r.w as f32);
                }
            }
            self.text.draw(
                s,
                &line,
                (r.x + r.w) as f32 - line.width,
                base,
                0xff000000 | fg,
            );
        }
        self.drew(Id::App, r);
    }
    pub(super) fn calc_touch(&mut self, what: Touch, id: i32, x: f32, y: f32) {
        if what == Touch::Down
            && self.calc.held.is_none()
            && let Some(i) = self.calc.keys.iter().position(|r| r.has(x, y))
        {
            self.calc.held = Some((id, i));
            self.calc_button(i, true);
        }
        if let Some((finger, i)) = self.calc.held
            && id == finger
            && matches!(what, Touch::Up | Touch::Cancel)
        {
            self.calc.held = None;
            self.calc_button(i, false);
            if what == Touch::Up && self.calc.keys[i].has(x, y) {
                self.calc.press(KEYS[i]);
                self.calc_readout();
            }
        }
    }
}
#[test]
fn arithmetic() {
    for (expr, want) in [
        ("2+3×4", "14"),
        ("2(3+4)", "14"),
        ("−8÷2", "−4"),
        ("25%×80", "20"),
        ("0.1+0.2", "0.3"),
    ] {
        assert_eq!(result(expr).as_deref(), Some(want))
    }
    for bad in ["1÷0", "1..2", "2+", "()", "3)", "2×(3"] {
        assert!(result(bad).is_none())
    }
}

#[cfg(test)]
impl Calculator {
    pub(super) fn test_key(&self, i: usize) -> (f32, f32) {
        self.keys[i].middle()
    }
    pub(super) fn test_value(&self) -> &str {
        &self.expr
    }
}
