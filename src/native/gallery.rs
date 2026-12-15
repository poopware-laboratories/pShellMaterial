// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every picture on the device by month, and one at a time with pinch to zoom.
use super::pictures::{self, Loaded, Small};
use super::storage::{self as disk, Entry};
use super::*;
use std::ops::Range;

const OPEN: u16 = 1;
const DO: u16 = 2;
const WALL: i64 = 0;
const DELETE: i64 = 1;
const OK: i64 = 2;
const CANCEL: i64 = 3;
const SMALL: u32 = 200;

#[derive(Default)]
pub struct Gallery {
    all: Vec<Entry>,
    ready: bool,
    now: Option<usize>,
    /// From Files: this one alone, and back there.
    only: Option<PathBuf>,
    large: Option<(PathBuf, Pic)>,
    failed: bool,
    sure: bool,
    said: String,
    small: Small,
    /// Which pictures each item of the list holds.
    rows: Vec<Range<usize>>,
    seen: Range<usize>,
}
struct Found(Vec<Entry>);
struct Large(PathBuf, Option<Surface>);

fn month(e: &Entry) -> String {
    chrono::DateTime::<chrono::Local>::from(e.at)
        .format("%B %Y")
        .to_string()
}

impl Gallery {
    fn path(&self) -> Option<PathBuf> {
        self.only.clone().or_else(|| {
            self.now
                .and_then(|i| self.all.get(i))
                .map(|e| e.path.clone())
        })
    }
    fn open(&mut self, cx: &mut Cx) {
        self.said.clear();
        self.failed = false;
        self.sure = false;
        cx.out.push(Out::Top);
        if let Some(p) = self.path() {
            // Twice the screen is enough to zoom into.
            let (w, h) = ((cx.size.0 * cx.k) as u32 * 2, (cx.size.1 * cx.k) as u32 * 2);
            cx.work(move || {
                let s = pictures::fitting(&p, w.min(2560), h.min(2560));
                Large(p, s)
            });
        }
    }
    fn find(&mut self, cx: &mut Cx) {
        cx.work(|| Found(disk::pictures(&disk::home())));
    }
}

impl App for Gallery {
    fn opened(&mut self, what: &str, cx: &mut Cx) {
        self.only = (!what.is_empty()).then(|| what.into());
        if self.only.is_some() {
            (self.now, self.large) = (None, None);
            self.open(cx);
        } else {
            self.find(cx);
        }
    }
    fn view(&mut self, cx: &Cx) -> View {
        if let Some(p) = self.path() {
            let mut v = View {
                back: true,
                title: p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                said: self.said.clone(),
                ..Default::default()
            };
            match &self.large {
                // The one before stays until this one is there.
                Some((_, pic)) if !self.failed => v.picture = Some(pic.clone()),
                _ => {
                    v.empty = Some((
                        "image",
                        if self.failed {
                            "This picture can't be opened"
                        } else {
                            ""
                        }
                        .into(),
                    ))
                }
            }
            v.actions = vec![("palette", (DO, WALL)), ("delete", (DO, DELETE))];
            if self.sure {
                v.dialog = Some(Dialog {
                    title: "Move this picture to the trash?".into(),
                    body: vec![Item::Buttons(vec![
                        ("Cancel".into(), Look::Quiet, (DO, CANCEL)),
                        ("Move to trash".into(), Look::Filled, (DO, OK)),
                    ])],
                });
            }
            return v;
        }
        let cols = ((cx.size.0 / 150.0) as usize).max(3);
        let mut v = View {
            title: "Gallery".into(),
            full: true,
            ..Default::default()
        };
        self.rows.clear();
        let mut i = 0;
        while i < self.all.len() {
            let m = month(&self.all[i]);
            let end = i + self.all[i..].iter().take_while(|e| month(e) == m).count();
            v.body.push(Item::Head(m));
            self.rows.push(i..i);
            while i < end {
                let to = (i + cols).min(end);
                let list = (i..to)
                    .map(|n| Cell {
                        pic: self.small.get(&self.all[n].path),
                        look: Look::Tonal,
                        msg: Some((OPEN, n as i64)),
                        ..Default::default()
                    })
                    .collect();
                v.body.push(Item::Cells {
                    cols: cols as i32,
                    high: 0.0,
                    gap: 8.0,
                    list,
                });
                self.rows.push(i..to);
                i = to;
            }
        }
        if self.all.is_empty() {
            v.empty = Some((
                "image",
                if self.ready {
                    "No pictures in Pictures or Downloads"
                } else {
                    "Looking for pictures…"
                }
                .into(),
            ));
        }
        v
    }
    fn tap(&mut self, m: Msg, cx: &mut Cx) {
        match m {
            (OPEN, i) => {
                (self.now, self.large) = (Some(i as usize), None);
                self.open(cx);
            }
            (DO, WALL) => {
                if let Some(p) = self.path() {
                    if let Some(c) = crate::draw::theme::seed_of(&p) {
                        cx.set("seed", format!("#{c:06x}"));
                    }
                    cx.set(
                        "wallpaper",
                        format!("file://{}", p.to_string_lossy().replace(' ', "%20")),
                    );
                    self.said = "Wallpaper changed".into();
                    cx.out.push(Out::Reload);
                }
            }
            (DO, DELETE) => self.sure = true,
            (DO, OK) => {
                self.sure = false;
                let Some(p) = self.path() else { return };
                if disk::trash(&p).is_err() {
                    self.said = "This picture can't be deleted".into();
                    return;
                }
                self.all.retain(|e| e.path != p);
                self.large = None;
                if self.only.is_some() {
                    self.back(cx);
                } else if self.all.is_empty() {
                    self.now = None;
                } else {
                    self.now = self.now.map(|i| i.min(self.all.len() - 1));
                    self.open(cx);
                }
            }
            _ => self.sure = false,
        }
    }
    fn swipe(&mut self, by: i32, cx: &mut Cx) {
        if let Some(i) = self.now {
            let to = (i as i64 + by as i64).clamp(0, self.all.len() as i64 - 1) as usize;
            if to != i {
                self.now = Some(to);
                self.open(cx);
            }
        }
    }
    fn back(&mut self, cx: &mut Cx) -> bool {
        self.said.clear();
        if std::mem::take(&mut self.sure) {
            return true;
        }
        if self.only.take().is_some() {
            cx.out.push(Out::Go("files", String::new()));
            return true;
        }
        self.large = None;
        self.now.take().is_some()
    }
    fn done(&mut self, r: Done, cx: &mut Cx) {
        let r = match r.downcast::<Found>() {
            Ok(f) => {
                self.ready = true;
                let open = self.path();
                self.all = f.0;
                if self.only.is_none() && open.is_some() {
                    self.now = self.all.iter().position(|e| Some(&e.path) == open.as_ref());
                }
                return;
            }
            Err(r) => r,
        };
        let r = match r.downcast::<Large>() {
            Ok(l) => {
                if self.path().as_ref() == Some(&l.0) {
                    let Large(p, s) = *l;
                    self.failed = s.is_none();
                    self.large = s.map(|s| (p, Pic(s.into())));
                }
                return;
            }
            Err(r) => r,
        };
        if let Ok(l) = r.downcast::<Loaded>() {
            self.small.got(*l, cx, SMALL);
        }
    }
    fn seen(&mut self, items: Range<usize>, cx: &mut Cx) {
        self.seen = items;
        if self.path().is_some() {
            return;
        }
        let rows =
            &self.rows[self.seen.start.min(self.rows.len())..self.seen.end.min(self.rows.len())];
        let list = rows
            .iter()
            .flat_map(|r| r.clone())
            .filter_map(|i| self.all.get(i))
            .map(|e| e.path.clone())
            .collect();
        self.small.want(list, cx, SMALL);
    }
    fn left(&mut self, _: &mut Cx) {
        self.large = None;
    }
}
