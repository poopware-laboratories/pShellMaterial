// SPDX-License-Identifier: AGPL-3.0-or-later
//! Places first, then folders. Holding a file picks it; more can be picked with a tap.
use super::pictures::{Loaded, Small};
use super::storage::{self as disk, Entry, Kind, Order};
use super::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::ops::Range;
use std::path::Path;

const PLACE: u16 = 1;
const ENTRY: u16 = 2;
const DO: u16 = 3;
const ORDER: u16 = 4;
const NAME: u16 = 1;
const WORDS: u16 = 2;

const SEARCH: i64 = 0;
const MAKE: i64 = 1;
const GRID: i64 = 2;
const SORT: i64 = 3;
const COPY: i64 = 4;
const MOVE: i64 = 5;
const RENAME: i64 = 6;
const DELETE: i64 = 7;
const HERE: i64 = 8;
const CANCEL: i64 = 9;
const OK: i64 = 10;
const HIDDEN: i64 = 11;
const SMALL: u32 = 200;

#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Make,
    Rename,
    Sort,
    Delete,
}
struct Place {
    name: String,
    glyph: &'static str,
    path: PathBuf,
    space: Option<(u64, u64)>,
}

pub struct Files {
    folder: Option<PathBuf>,
    trail: Vec<(Option<PathBuf>, ())>,
    places: Vec<Place>,
    entries: Vec<Entry>,
    picked: BTreeSet<PathBuf>,
    /// What waits to be put somewhere, and whether it moves.
    carried: Option<(Vec<PathBuf>, bool)>,
    words: Option<String>,
    ask: Option<Ask>,
    reply: String,
    said: String,
    wrong: String,
    busy: bool,
    loading: bool,
    look: (Order, bool, bool), // order, grid, hidden
    small: Small,
    seen: Range<usize>,
    stamp: Option<std::time::SystemTime>,
    turn: u32,
}
impl Default for Files {
    fn default() -> Self {
        Files {
            folder: None,
            trail: vec![],
            places: vec![],
            entries: vec![],
            picked: BTreeSet::new(),
            carried: None,
            words: None,
            ask: None,
            reply: String::new(),
            said: String::new(),
            wrong: String::new(),
            busy: false,
            loading: false,
            look: (Order::Name, false, false),
            small: Small::default(),
            seen: 0..0,
            stamp: None,
            turn: 0,
        }
    }
}
struct Listed(u32, Result<Vec<Entry>, String>);
struct Moved(Result<(), String>);

fn changed(p: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}
pub fn glyph(k: Kind) -> &'static str {
    match k {
        Kind::Folder => "folder",
        Kind::Picture => "image",
        Kind::Music => "music_note",
        Kind::Film => "movie",
        Kind::Other => "draft",
    }
}
pub fn day(t: std::time::SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(t)
        .format("%-d %b %Y")
        .to_string()
}

impl Files {
    fn load(&mut self, cx: &mut Cx) {
        self.picked.clear();
        self.turn += 1;
        let Some(f) = self.folder.clone() else {
            let home = disk::home();
            self.entries.clear();
            self.places = disk::shelves(&home)
                .into_iter()
                .map(|(n, glyph, path)| Place {
                    name: n.into(),
                    glyph,
                    path,
                    space: None,
                })
                .collect();
            let user = home
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            for (name, glyph, path) in [("This device".to_owned(), "smartphone", home)]
                .into_iter()
                .chain(disk::cards(&user).into_iter().map(|c| {
                    (
                        c.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        "sd_card",
                        c,
                    )
                }))
            {
                let space = disk::space(&path);
                self.places.push(Place {
                    name,
                    glyph,
                    path,
                    space: space.or(Some((0, 0))),
                });
            }
            return;
        };
        self.stamp = changed(&f);
        let (order, words, hidden, turn) = (
            self.look.0,
            self.words.clone().unwrap_or_default(),
            self.look.2,
            self.turn,
        );
        self.loading = true;
        cx.work(move || {
            Listed(
                turn,
                disk::listing(&f, order, hidden, &words).map_err(|e| {
                    if e.kind() == std::io::ErrorKind::PermissionDenied {
                        "You may not look into this folder"
                    } else {
                        "This folder can't be opened"
                    }
                    .into()
                }),
            )
        });
    }
    fn enter(&mut self, to: PathBuf, cx: &mut Cx) {
        self.trail.push((self.folder.take(), ()));
        self.folder = Some(to);
        self.entries.clear();
        self.words = None;
        self.said.clear();
        cx.focus(None);
        cx.out.push(Out::Top);
        self.load(cx);
    }
    fn name(&self, p: &Path) -> String {
        self.places
            .iter()
            .find(|q| q.path == p)
            .map(|q| q.name.clone())
            .unwrap_or_else(|| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
    }
    fn across(&self, cx: &Cx) -> usize {
        if self.look.1 {
            ((cx.size.0 / 130.0) as usize).clamp(3, 8)
        } else {
            1
        }
    }
    fn set(&mut self, cx: &mut Cx) {
        // Keys of other versions stay.
        let mut v: Value = cx
            .load("files")
            .and_then(|t| serde_json::from_str(&t).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}));
        v["order"] = match self.look.0 {
            Order::Name => "name",
            Order::New => "new",
            Order::Large => "large",
        }
        .into();
        v["grid"] = self.look.1.into();
        v["hidden"] = self.look.2.into();
        cx.store("files", &v.to_string());
    }
    fn show_small(&mut self, cx: &mut Cx) {
        let n = self.across(cx);
        let (a, b) = (
            (self.seen.start * n).min(self.entries.len()),
            (self.seen.end * n).min(self.entries.len()),
        );
        let list = self.entries[a..b]
            .iter()
            .filter(|e| e.kind == Kind::Picture)
            .map(|e| e.path.clone())
            .collect();
        self.small.want(list, cx, SMALL);
    }
    fn dialog(&self) -> Option<Dialog> {
        let buttons = |yes: &str, look| {
            Item::Buttons(vec![
                ("Cancel".into(), Look::Quiet, (DO, CANCEL)),
                (yes.into(), look, (DO, OK)),
            ])
        };
        let n = self.picked.len();
        Some(match self.ask? {
            Ask::Sort => {
                let o = |i, name: &str, on| {
                    Item::Row(Row {
                        glyph: "",
                        title: name.into(),
                        msg: Some((ORDER, i)),
                        end: End::Check(on),
                        ..Default::default()
                    })
                };
                let mut body = vec![
                    o(0, "Name", self.look.0 == Order::Name),
                    o(1, "Newest first", self.look.0 == Order::New),
                    o(2, "Largest first", self.look.0 == Order::Large),
                ];
                body.push(Item::Gap(4.0));
                body.push(Item::switch("", "As a grid", "", self.look.1, (DO, GRID)));
                body.push(Item::switch(
                    "",
                    "Hidden files",
                    "",
                    self.look.2,
                    (DO, HIDDEN),
                ));
                Dialog {
                    title: "Sort by".into(),
                    body,
                }
            }
            Ask::Delete => Dialog {
                title: if n == 1 {
                    format!("Move {} to the trash?", self.name(self.picked.first()?))
                } else {
                    format!("Move {n} items to the trash?")
                },
                body: vec![buttons("Move to trash", Look::Filled)],
            },
            a => {
                let mut body = vec![Item::Field {
                    id: NAME,
                    hint: "Name".into(),
                    text: self.reply.clone(),
                    secret: false,
                    lines: 1,
                    digits: false,
                }];
                if !self.wrong.is_empty() {
                    body.push(Item::text(self.wrong.clone()));
                }
                body.push(buttons(
                    if a == Ask::Make { "Create" } else { "Rename" },
                    Look::Filled,
                ));
                Dialog {
                    title: if a == Ask::Make {
                        "New folder"
                    } else {
                        "Rename"
                    }
                    .into(),
                    body,
                }
            }
        })
    }
    fn answer(&mut self, cx: &mut Cx) {
        let ok = match self.ask {
            Some(Ask::Make) => self
                .folder
                .as_ref()
                .is_some_and(|f| disk::make(f, self.reply.trim())),
            Some(Ask::Rename) => self
                .picked
                .first()
                .is_some_and(|p| disk::rename(p, self.reply.trim())),
            Some(Ask::Delete) => {
                let left: Vec<PathBuf> = self
                    .picked
                    .iter()
                    .filter(|p| disk::trash(p).is_err())
                    .cloned()
                    .collect();
                self.said = left
                    .first()
                    .map(|p| format!("{} can't be deleted", self.name(p)))
                    .unwrap_or_default();
                true
            }
            _ => true,
        };
        if !ok {
            self.wrong = "That name is taken or not allowed".into();
            return;
        }
        self.ask = None;
        cx.focus(None);
        self.load(cx);
    }
}

impl App for Files {
    fn opened(&mut self, what: &str, cx: &mut Cx) {
        if let Some(v) = cx
            .load("files")
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        {
            let on = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
            self.look = (
                match v.get("order").and_then(Value::as_str) {
                    Some("new") => Order::New,
                    Some("large") => Order::Large,
                    _ => Order::Name,
                },
                on("grid"),
                on("hidden"),
            );
        }
        if Path::new(what).is_dir() {
            self.folder = Some(what.into());
        }
        self.load(cx);
    }

    fn view(&mut self, cx: &Cx) -> View {
        let n = self.picked.len();
        let mut v = View {
            dialog: self.dialog(),
            ..Default::default()
        };
        let Some(folder) = &self.folder else {
            v.title = "Files".into();
            let cols = if cx.wide { 3 } else { 2 };
            let shelf: Vec<(usize, &Place)> = self
                .places
                .iter()
                .enumerate()
                .filter(|p| p.1.space.is_none())
                .collect();
            v.body.extend(
                shelf
                    .chunks(cols)
                    .enumerate()
                    .flat_map(|(r, c)| c.iter().enumerate().map(move |(i, p)| (r * cols + i, *p)))
                    .map(|(_, (i, p))| Item::row(p.glyph, p.name.clone(), "", (PLACE, i as i64))),
            );
            v.body.push(Item::Head("Storage".into()));
            for (i, p) in self
                .places
                .iter()
                .enumerate()
                .filter(|p| p.1.space.is_some())
            {
                let (free, all) = p.space.unwrap_or_default();
                v.body.push(Item::row(
                    p.glyph,
                    p.name.clone(),
                    format!("{} free of {}", disk::bytes(free), disk::bytes(all)),
                    (PLACE, i as i64),
                ));
                if all > 0 {
                    v.body.push(Item::Meter(1.0 - free as f32 / all as f32));
                }
            }
            return v;
        };
        v.back = true;
        v.full = self.look.1;
        v.title = if n > 0 {
            format!("{n} selected")
        } else {
            self.name(folder)
        };
        if n > 0 {
            v.actions = vec![
                ("content_copy", (DO, COPY)),
                ("drive_file_move", (DO, MOVE)),
            ];
            if n == 1 {
                v.actions.push(("edit", (DO, RENAME)));
            }
            v.actions.push(("delete", (DO, DELETE)));
        } else if self.words.is_some() {
            v.actions = vec![("close", (DO, SEARCH))];
        } else {
            v.actions = vec![
                ("search", (DO, SEARCH)),
                ("create_new_folder", (DO, MAKE)),
                ("sort", (DO, SORT)),
            ];
        }
        if let Some(w) = &self.words {
            v.body.push(Item::Field {
                id: WORDS,
                hint: format!("Search in {}", self.name(folder)),
                text: w.clone(),
                secret: false,
                lines: 1,
                digits: false,
            });
        }
        if self.look.1 {
            let cols = self.across(cx);
            for (r, row) in self.entries.chunks(cols).enumerate() {
                let list = row
                    .iter()
                    .enumerate()
                    .map(|(i, e)| Cell {
                        glyph: glyph(e.kind),
                        pic: self.small.get(&e.path),
                        label: e.name.clone(),
                        on: self.picked.contains(&e.path),
                        msg: Some((ENTRY, (r * cols + i) as i64)),
                        ..Default::default()
                    })
                    .collect();
                v.body.push(Item::Cells {
                    cols: cols as i32,
                    high: cx.size.0 / cols as f32 + 12.0,
                    gap: 10.0,
                    list,
                });
            }
        } else {
            for (i, e) in self.entries.iter().enumerate() {
                let on = self.picked.contains(&e.path);
                let sub = if e.kind == Kind::Folder {
                    day(e.at)
                } else {
                    format!("{} · {}", disk::bytes(e.size), day(e.at))
                };
                v.body.push(Item::Row(Row {
                    glyph: if on { "check" } else { glyph(e.kind) },
                    pic: self.small.get(&e.path).filter(|_| !on),
                    title: e.name.clone(),
                    sub,
                    msg: Some((ENTRY, i as i64)),
                    on,
                    ..Default::default()
                }));
            }
        }
        if self.entries.is_empty() && !self.loading {
            let text = if !self.said.is_empty() {
                self.said.clone()
            } else if self.words.as_ref().is_some_and(|w| !w.is_empty()) {
                "No files match".into()
            } else {
                "This folder is empty".into()
            };
            if self.words.is_some() {
                v.body.push(Item::Text {
                    text,
                    size: 16.0,
                    dim: true,
                    middle: true,
                })
            } else {
                v.empty = Some(("folder", text))
            }
        }
        if self.busy {
            v.said = "Working on it…".into();
        } else if let Some((_, moving)) = &self.carried {
            v.foot = vec![
                ("Cancel".into(), Look::Quiet, (DO, CANCEL)),
                (
                    if *moving { "Move here" } else { "Copy here" }.into(),
                    Look::Filled,
                    (DO, HERE),
                ),
            ];
        } else if !self.entries.is_empty() {
            v.said = self.said.clone();
        }
        v
    }

    fn tap(&mut self, m: Msg, cx: &mut Cx) {
        self.said.clear();
        match m {
            (PLACE, i) => {
                if let Some(p) = self.places.get(i as usize).map(|p| p.path.clone()) {
                    self.enter(p, cx);
                }
            }
            (ENTRY, i) => {
                let Some(e) = self.entries.get(i as usize).cloned() else {
                    return;
                };
                if !self.picked.is_empty() {
                    self.hold(m, cx);
                } else if e.kind == Kind::Folder {
                    self.enter(e.path, cx);
                } else if e.kind == Kind::Picture {
                    cx.out
                        .push(Out::Go("gallery", e.path.to_string_lossy().into_owned()));
                } else {
                    cx.out.push(Out::Open(e.path));
                }
            }
            (ORDER, i) => {
                self.look.0 = [Order::Name, Order::New, Order::Large][i.clamp(0, 2) as usize];
                self.ask = None;
                self.set(cx);
                cx.out.push(Out::Top);
                self.load(cx);
            }
            (DO, SEARCH) => {
                let on = self.words.is_none();
                self.words = on.then(String::new);
                cx.focus(on.then_some(WORDS));
                self.load(cx);
            }
            (DO, what @ (MAKE | RENAME)) => {
                self.reply = if what == RENAME {
                    self.picked
                        .first()
                        .map(|p| {
                            p.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned()
                        })
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                self.wrong.clear();
                self.ask = Some(if what == RENAME {
                    Ask::Rename
                } else {
                    Ask::Make
                });
                cx.focus(Some(NAME));
            }
            (DO, SORT) => self.ask = Some(Ask::Sort),
            (DO, DELETE) => self.ask = Some(Ask::Delete),
            (DO, GRID) => {
                self.look.1 = !self.look.1;
                self.set(cx);
                cx.out.push(Out::Top);
            }
            (DO, HIDDEN) => {
                self.look.2 = !self.look.2;
                self.set(cx);
                self.load(cx);
            }
            (DO, what @ (COPY | MOVE)) => {
                self.carried = Some((
                    std::mem::take(&mut self.picked).into_iter().collect(),
                    what == MOVE,
                ));
            }
            (DO, HERE) => {
                if let (Some((paths, moving)), Some(to)) =
                    (self.carried.take(), self.folder.clone())
                {
                    self.busy = true;
                    cx.work(move || Moved(disk::transfer(&paths, &to, moving)));
                }
            }
            (DO, CANCEL) => {
                if self.ask.take().is_none() {
                    self.carried = None;
                }
                cx.focus(None);
            }
            (DO, OK) => self.answer(cx),
            _ => {}
        }
    }
    fn hold(&mut self, m: Msg, _: &mut Cx) -> bool {
        let (ENTRY, i) = m else { return false };
        let Some(e) = self.entries.get(i as usize) else {
            return false;
        };
        if !self.picked.remove(&e.path) {
            self.picked.insert(e.path.clone());
        }
        true
    }
    fn text(&mut self, f: u16, t: String, cx: &mut Cx) {
        if f == WORDS {
            self.words = Some(t);
            self.load(cx);
        } else {
            self.reply = t;
            self.wrong.clear();
        }
    }
    fn enter(&mut self, f: u16, cx: &mut Cx) {
        if f == NAME {
            self.answer(cx)
        } else {
            cx.focus(None)
        }
    }
    fn back(&mut self, cx: &mut Cx) -> bool {
        self.said.clear();
        cx.focus(None);
        if self.ask.take().is_some() {
        } else if !self.picked.is_empty() {
            self.picked.clear();
        } else if self.words.take().is_some() {
            self.load(cx);
        } else if self.folder.is_some() {
            self.folder = self.trail.pop().and_then(|t| t.0);
            self.entries.clear();
            cx.out.push(Out::Top);
            self.load(cx);
        } else {
            return false;
        }
        true
    }
    fn done(&mut self, r: Done, cx: &mut Cx) {
        let r = match r.downcast::<Listed>() {
            Ok(l) => {
                // An answer to an older question.
                if l.0 == self.turn {
                    self.loading = false;
                    match l.1 {
                        Ok(e) => self.entries = e,
                        Err(e) => (self.entries, self.said) = (vec![], e),
                    }
                    self.show_small(cx);
                }
                return;
            }
            Err(r) => r,
        };
        let r = match r.downcast::<Moved>() {
            Ok(m) => {
                self.busy = false;
                self.load(cx);
                self.said = m.0.err().unwrap_or_default();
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
        self.show_small(cx);
    }
    fn every(&self) -> Option<f64> {
        Some(1.0)
    }
    fn beat(&mut self, cx: &mut Cx) {
        // A download, or another program.
        if let Some(f) = &self.folder
            && self.picked.is_empty()
            && self.ask.is_none()
            && !self.loading
            && changed(f) != self.stamp
        {
            self.load(cx);
        }
    }
}
