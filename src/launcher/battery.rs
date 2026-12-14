// SPDX-License-Identifier: AGPL-3.0-or-later
//! Expressive battery with a two-tone face. The number changes ink at the fill edge.
use super::*;

fn light(c: u32) -> bool {
    ((c >> 16) & 255) * 213 + ((c >> 8) & 255) * 715 + (c & 255) * 72 > 127500
}

impl Launcher {
    pub(super) fn battery_icon(&mut self, level: u8, charging: bool, ink: u32) -> Surface {
        let n = level.min(100);
        let style = self.cfg.str("batteryStyle");
        let solid = |c| 0xff000000 | c;
        let ink = ink & 0xffffff;
        let dp = |x: f32| (x * self.k).round() as i32;
        let h = dp(16.).max(8);
        let number = style != "icon";
        let percent = style == "percent";
        let fill = match (charging, n, light(ink)) {
            (true, _, true) => 0x4ade80,
            (true, _, false) => 0x1f9d4d,
            (_, 0..=15, true) => 0xff6b5e,
            (_, 0..=15, false) => 0xd93025,
            (_, 16..=30, true) => 0xfacc15,
            (_, 16..=30, false) => 0xe6a700,
            _ => ink,
        };
        let word = if percent {
            format!("{n}%")
        } else if number {
            n.to_string()
        } else {
            String::new()
        };
        let size = if percent { 13. } else { 11.5 } * self.k;
        let line = self.text.line(&word, size, Weight::Medium, dp(52.) as f32);
        let bolt = if charging {
            dp(if number && !percent { 11. } else { 14. })
        } else {
            0
        };
        let content = line.width.ceil() as i32 + bolt;
        let w = if percent {
            content
        } else {
            dp(if number && charging { 37. } else { 28. })
        };
        let mut img = Surface::new(if percent { w } else { w + dp(4.) }, h);
        let edge = ((w as f32 * n as f32 / 100.).round() as i32).max(dp(3.));
        if !percent {
            let rad = 5. * self.k;
            let end = if n >= 94 { rad } else { 1.5 * self.k };
            img.round(Rect::new(0, 0, w, h), rad, color(fill, 0.32));
            img.round_corners(Rect::new(0, 0, edge, h), [rad, end, end, rad], solid(fill));
            img.round(
                Rect::new(w + dp(1.), (h - dp(6.)) / 2, dp(2.), dp(6.)),
                self.k,
                if n >= 99 {
                    solid(fill)
                } else {
                    color(fill, 0.45)
                },
            );
        }
        for (x, width, c) in if percent {
            [(0, w, ink), (0, 0, ink)]
        } else {
            [
                (0, edge, if light(fill) { 0x101510 } else { 0xffffff }),
                (edge, w - edge, ink),
            ]
        } {
            if width <= 0 {
                continue;
            }
            let mut face = Surface::new(w, h);
            let left = (w - content) / 2;
            self.text.draw(
                &mut face,
                &line,
                left as f32,
                h as f32 / 2. + size * 0.36,
                solid(c),
            );
            if charging {
                let g = icons::glyph("bolt", bolt, c);
                face.draw(&g, g.bounds(), left + content - bolt, (h - bolt) / 2, 1.);
            }
            img.draw(&face, Rect::new(x, 0, width, h), x, 0, 1.);
        }
        img
    }
}
