// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shaping and drawing text.

use crate::draw::surface::Surface;
use std::path::PathBuf;
use swash::scale::{Render, ScaleContext, Source, image::Image};
use swash::shape::ShapeContext;
use swash::zeno::{Format, Vector};
use swash::{CacheKey, FontDataRef, FontRef, StringId};

#[derive(Clone, Copy, PartialEq)]
pub enum Weight {
    Regular,
    Medium,
}

struct Font {
    data: Vec<u8>,
    /// Which one, in a file with several.
    index: usize,
    key: CacheKey,
}

pub struct Text {
    fonts: [Font; 2],
    shape: ShapeContext,
    scale: ScaleContext,
}

/// One line, ready to draw.
pub struct Line {
    glyphs: Vec<(u16, f32)>,
    pub width: f32,
    size: f32,
    weight: Weight,
}

/// A font the shell can use, the best first. Distributions put them in different folders.
fn find(name: &str) -> Option<Vec<u8>> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::var_os("PSHELL_FONTS")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    dirs.extend([
        home.join(".local/share/fonts"),
        "/usr/share/fonts".into(),
        "/usr/local/share/fonts".into(),
        "/run/current-system/sw/share/X11/fonts".into(),
        "/System/Library/Fonts/Supplemental".into(),
    ]);
    let wanted = [
        format!("Inter-{name}.otf"),
        format!("Inter-{name}.ttf"),
        "Inter.ttc".into(),
        format!("NotoSans-{name}.ttf"),
        format!("NotoSans-{name}.otf"),
        "NotoSans-Regular.ttf".into(),
        "DejaVuSans.ttf".into(),
        "LiberationSans-Regular.ttf".into(),
        "Arial.ttf".into(),
    ];
    let mut best: Option<(usize, PathBuf)> = None;
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                dirs.push(p);
            } else if let Some(i) = wanted
                .iter()
                .position(|w| e.file_name() == w.as_str())
                .filter(|i| best.as_ref().is_none_or(|b| *i <= b.0))
            {
                best = Some((i, p));
            }
        }
    }
    std::fs::read(best?.1).ok()
}

impl Text {
    pub fn new() -> Result<Text, String> {
        let load = |name: &str| {
            let data =
                find(name).ok_or("no font found: install Inter, Noto Sans or DejaVu Sans")?;
            let named = |f: &FontRef| {
                f.localized_strings()
                    .find_by_id(StringId::Full, None)
                    .is_some_and(|s| s.chars().eq(format!("Inter {name}").chars()))
            };
            let index = FontDataRef::new(&data)
                .and_then(|d| d.fonts().position(|f| named(&f)))
                .unwrap_or(0);
            let key = FontRef::from_index(&data, index)
                .ok_or("the font can't be read")?
                .key;
            Ok::<_, String>(Font { data, index, key })
        };
        Ok(Text {
            fonts: [load("Regular")?, load("Medium")?],
            shape: ShapeContext::new(),
            scale: ScaleContext::new(),
        })
    }

    fn font(fonts: &[Font; 2], w: Weight) -> FontRef<'_> {
        let f = &fonts[w as usize];
        let mut r = FontRef::from_index(&f.data, f.index).expect("read once already");
        r.key = f.key;
        r
    }

    /// Cuts what doesn't fit in `max` and ends it with an ellipsis.
    pub fn line(&mut self, text: &str, size: f32, weight: Weight, max: f32) -> Line {
        let whole = self.shaped(text, size, weight);
        if whole.width <= max {
            return whole;
        }
        let mut s: Vec<char> = text.chars().collect();
        while s.pop().is_some() {
            let t: String = s.iter().collect::<String>().trim_end().to_owned() + "…";
            let l = self.shaped(&t, size, weight);
            if l.width <= max || s.is_empty() {
                return l;
            }
        }
        whole
    }

    /// Where the lines of a longer text start and end, in bytes. Breaks between words, or inside one that is too long.
    pub fn wrap(&mut self, text: &str, size: f32, weight: Weight, max: f32) -> Vec<(usize, usize)> {
        let mut out = vec![];
        let mut at = 0;
        for part in text.split('\n') {
            let end = at + part.len();
            let mut from = at;
            if self.shaped(part, size, weight).width > max {
                let (mut x, mut pos) = (0.0, at);
                for word in part.split_inclusive(' ') {
                    let w = self.shaped(word, size, weight).width;
                    let bare = self.shaped(word.trim_end(), size, weight).width;
                    if x + bare > max && pos > from {
                        out.push((from, pos));
                        (from, x) = (pos, 0.0);
                    }
                    if bare > max {
                        for (i, c) in word.char_indices() {
                            let cw = self.shaped(c.encode_utf8(&mut [0; 4]), size, weight).width;
                            if x + cw > max && pos + i > from {
                                out.push((from, pos + i));
                                (from, x) = (pos + i, 0.0);
                            }
                            x += cw;
                        }
                    } else {
                        x += w;
                    }
                    pos += word.len();
                }
            }
            out.push((from, end));
            at = end + 1;
        }
        out
    }

    fn shaped(&mut self, text: &str, size: f32, weight: Weight) -> Line {
        let mut sh = self
            .shape
            .builder(Self::font(&self.fonts, weight))
            .size(size)
            .build();
        sh.add_str(text);
        let (mut glyphs, mut x) = (Vec::new(), 0.0);
        sh.shape_with(|c| {
            for g in c.glyphs {
                glyphs.push((g.id, x + g.x));
                x += g.advance;
            }
        });
        Line {
            glyphs,
            width: x,
            size,
            weight,
        }
    }

    /// `y` is the baseline.
    pub fn draw(&mut self, s: &mut Surface, l: &Line, x: f32, y: f32, color: u32) {
        let mut scaler = self
            .scale
            .builder(Self::font(&self.fonts, l.weight))
            .size(l.size)
            .hint(false)
            .build();
        for &(id, gx) in &l.glyphs {
            let at = x + gx;
            let mut img = Image::new();
            let ok = Render::new(&[Source::Outline])
                .format(Format::Alpha)
                .offset(Vector::new(at.fract(), 0.0))
                .render_into(&mut scaler, id, &mut img);
            if ok && img.placement.width > 0 {
                let p = img.placement;
                s.mask(
                    at.floor() as i32 + p.left,
                    y.round() as i32 - p.top,
                    p.width as i32,
                    &img.data,
                    color,
                );
            }
        }
    }

    /// White text on a picture: a soft dark edge keeps it readable, as Trebuchet does.
    pub fn draw_shaded(
        &mut self,
        s: &mut Surface,
        l: &Line,
        x: f32,
        y: f32,
        color: u32,
        shade: bool,
    ) {
        if shade {
            for (dx, dy, a) in [
                (0.0, 1.0, 0.30),
                (-1.0, 1.0, 0.14),
                (1.0, 1.0, 0.14),
                (0.0, 2.0, 0.14),
            ] {
                self.draw(s, l, x + dx, y + dy, crate::draw::surface::color(0, a));
            }
        }
        self.draw(s, l, x, y, color);
    }
}
