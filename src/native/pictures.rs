// SPDX-License-Identifier: AGPL-3.0-or-later
//! Opens pictures no larger than needed, the right way up. Small ones are kept in the cache folder.
use crate::draw::surface::Surface;
use image::{DynamicImage, ImageDecoder, ImageReader, imageops::FilterType};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::io::BufReader;
use std::path::{Path, PathBuf};

/// None also for files that make a decoder give up badly.
fn open(p: &Path) -> Option<DynamicImage> {
    std::panic::catch_unwind(|| decode(p)).ok().flatten()
}
fn decode(p: &Path) -> Option<DynamicImage> {
    let mut r = ImageReader::new(BufReader::new(std::fs::File::open(p).ok()?))
        .with_guessed_format()
        .ok()?;
    let mut l = image::Limits::default();
    l.max_alloc = Some(260 << 20);
    r.limits(l);
    let mut d = r.into_decoder().ok()?;
    let way = d.orientation().ok();
    let mut i = DynamicImage::from_decoder(d).ok()?;
    if let Some(w) = way {
        i.apply_orientation(w);
    }
    Some(i)
}
fn surface(i: &DynamicImage) -> Surface {
    let i = i.to_rgba8();
    Surface::from_rgba(i.width() as i32, i.height() as i32, &i, false)
}

/// As large as fits in `w` x `h`, never larger than it is.
pub fn fitting(p: &Path, w: u32, h: u32) -> Option<Surface> {
    let i = open(p)?;
    let small = if i.width() > w || i.height() > h {
        i.resize(w, h, FilterType::Triangle)
    } else {
        i
    };
    Some(surface(&small))
}

/// A small square, from the cache when it is there.
pub fn square(p: &Path, side: u32) -> Option<Surface> {
    let m = std::fs::metadata(p).ok()?;
    let mut h = std::hash::DefaultHasher::new();
    (p, m.modified().ok(), m.len(), side).hash(&mut h);
    let dir = super::storage::xdg("XDG_CACHE_HOME", ".cache").join("pshell/small");
    let kept = dir.join(format!("{:016x}.jpg", h.finish()));
    if let Some(i) = image::open(&kept)
        .ok()
        .filter(|i| i.width() == side && i.height() == side)
    {
        return Some(surface(&i));
    }
    let i = open(p)?;
    let i = DynamicImage::from(
        i.thumbnail_exact(
            i.width()
                .min(side * 2 * i.width() / i.width().min(i.height()).max(1))
                .max(1),
            i.height()
                .min(side * 2 * i.height() / i.width().min(i.height()).max(1))
                .max(1),
        )
        .to_rgb8(),
    )
    .resize_to_fill(side, side, FilterType::Triangle);
    let mut data = std::io::Cursor::new(vec![]);
    if i.write_to(&mut data, image::ImageFormat::Jpeg).is_ok() {
        let _ = super::write(&kept, data.get_ref()); // without the cache it is only slower
    }
    Some(surface(&i))
}

/// The small pictures that are on the screen now, loaded one after the other.
#[derive(Default)]
pub struct Small {
    have: HashMap<PathBuf, Option<super::Pic>>,
    want: Vec<PathBuf>,
    busy: bool,
}
pub struct Loaded(PathBuf, Option<Surface>);

impl Small {
    pub fn get(&self, p: &Path) -> Option<super::Pic> {
        self.have.get(p).cloned().flatten()
    }
    pub fn want(&mut self, list: Vec<PathBuf>, cx: &mut super::Cx, side: u32) {
        // Enough to scroll back a little, not a whole camera roll.
        if self.have.len() > 160 {
            self.have.retain(|p, _| list.contains(p));
        }
        self.want = list
            .into_iter()
            .filter(|p| !self.have.contains_key(p))
            .rev()
            .collect();
        self.next(cx, side);
    }
    fn next(&mut self, cx: &mut super::Cx, side: u32) {
        if self.busy {
            return;
        }
        if let Some(p) = self.want.pop() {
            self.busy = true;
            cx.work(move || {
                let s = square(&p, side);
                Loaded(p, s)
            });
        }
    }
    pub fn got(&mut self, l: Loaded, cx: &mut super::Cx, side: u32) {
        self.busy = false;
        self.have.insert(l.0, l.1.map(|s| super::Pic(s.into())));
        self.next(cx, side);
    }
}
