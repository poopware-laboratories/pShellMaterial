// SPDX-License-Identifier: AGPL-3.0-or-later
//! Short texts. Kept in `apps/notes.json` as `[{"text": …, "at": milliseconds}]`.
use super::*;
use serde_json::{Value, json};

const NEW: u16 = 1;
const OPEN: u16 = 2;
const DELETE: u16 = 4;
const EDITOR: u16 = 1;

#[derive(Default)]
pub struct Notes {
    all: Vec<Value>,
    read: bool,
    /// The file is there but makes no sense: then it isn't touched.
    broken: bool,
    now: Option<usize>,
    changed: bool,
}

fn text(v: &Value) -> &str {
    v.get("text").and_then(Value::as_str).unwrap_or("")
}

impl Notes {
    fn read(&mut self, cx: &Cx) {
        if std::mem::replace(&mut self.read, true) {
            return;
        }
        match cx
            .load("notes")
            .map(|t| serde_json::from_str::<Vec<Value>>(&t))
        {
            Some(Ok(v)) => {
                self.all = v
                    .into_iter()
                    .filter(|v| !text(v).trim().is_empty())
                    .collect()
            }
            Some(Err(_)) => self.broken = true,
            None => {}
        }
    }
    fn save(&mut self, cx: &mut Cx) {
        if std::mem::take(&mut self.changed) && !self.broken {
            cx.store("notes", &Value::Array(self.all.clone()).to_string());
        }
    }
    fn finish(&mut self, cx: &mut Cx) {
        if let Some(i) = self.now.take()
            && text(&self.all[i]).trim().is_empty()
        {
            self.all.remove(i);
        }
        cx.focus(None);
        self.save(cx);
    }
}

impl App for Notes {
    fn view(&mut self, cx: &Cx) -> View {
        self.read(cx);
        if let Some(i) = self.now {
            return View {
                back: true,
                actions: vec![("delete", (DELETE, 0))],
                body: vec![Item::Field {
                    id: EDITOR,
                    hint: "Write something".into(),
                    text: text(&self.all[i]).into(),
                    secret: false,
                    lines: 12,
                    digits: false,
                }],
                ..Default::default()
            };
        }
        let cols = ((cx.size.0 / 260.0) as i32).clamp(2, 5);
        let list = self
            .all
            .iter()
            .enumerate()
            .map(|(i, n)| Cell {
                label: text(n).into(),
                look: Look::Tonal,
                msg: Some((OPEN, i as i64)),
                ..Default::default()
            })
            .collect();
        View {
            title: "Notes".into(),
            full: true,
            body: if self.all.is_empty() {
                vec![]
            } else {
                vec![
                    Item::Cells {
                        cols,
                        high: 152.0,
                        gap: 8.0,
                        list,
                    },
                    Item::Gap(88.0),
                ]
            },
            fab: (!self.broken).then_some(("add", (NEW, 0))),
            empty: self.all.is_empty().then(|| {
                (
                    "notes",
                    if self.broken {
                        "The notes file can't be read. It was left as it is."
                    } else {
                        "No notes yet"
                    }
                    .into(),
                )
            }),
            ..Default::default()
        }
    }
    fn tap(&mut self, m: Msg, cx: &mut Cx) {
        match m {
            (NEW, _) => {
                self.all.insert(
                    0,
                    json!({"text": "", "at": chrono::Utc::now().timestamp_millis()}),
                );
                self.now = Some(0);
                cx.out.push(Out::Top);
                cx.focus(Some(EDITOR));
            }
            (OPEN, i) if (i as usize) < self.all.len() => {
                self.now = Some(i as usize);
                cx.out.push(Out::Top);
            }
            (DELETE, _) => {
                if let Some(i) = self.now.take() {
                    self.all.remove(i);
                    self.changed = true;
                }
                self.finish(cx);
            }
            _ => {}
        }
    }
    fn text(&mut self, _: u16, t: String, _: &mut Cx) {
        if let Some(i) = self.now {
            self.all[i] = json!({"text": t, "at": chrono::Utc::now().timestamp_millis()});
            self.changed = true;
        }
    }
    fn back(&mut self, cx: &mut Cx) -> bool {
        let was = self.now.is_some();
        self.finish(cx);
        was
    }
    fn every(&self) -> Option<f64> {
        self.changed.then_some(0.5)
    }
    fn beat(&mut self, cx: &mut Cx) {
        self.save(cx);
    }
    fn left(&mut self, cx: &mut Cx) {
        self.save(cx);
    }
}
