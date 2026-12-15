// SPDX-License-Identifier: AGPL-3.0-or-later
//! Phone, Messages and the screen of a call. They share the [`Line`](crate::services::line::Line) in `Cx`.
use super::*;
use crate::services::line::{self, Order, State};
use chrono::{Local, TimeZone};

const TAB: u16 = 1;
const KEY: u16 = 2;
const DO: u16 = 3;
const CALL: u16 = 4;
const PERSON: u16 = 5;
const WRITE: u16 = 6;
const NAME: u16 = 1;
const NUMBER: u16 = 2;
const TO: u16 = 3;
const BODY: u16 = 4;
const KEYS: &str = "123456789*0#";

fn when(at: i64, cx: &Cx, time: bool) -> String {
    let Some(t) = Local.timestamp_opt(at, 0).single() else {
        return String::new();
    };
    let hour = if cx.cfg.on("clock24") {
        "%H:%M"
    } else {
        "%-I:%M %p"
    };
    if t.date_naive() == Local::now().date_naive() {
        t.format(hour).to_string()
    } else {
        t.format(&if time {
            format!("%a %-d %b, {hour}")
        } else {
            "%-d %b".into()
        })
        .to_string()
    }
}
fn keypad(msg: u16) -> Item {
    Item::Cells {
        cols: 3,
        high: 60.0,
        gap: 10.0,
        list: KEYS
            .chars()
            .enumerate()
            .map(|(i, c)| Cell {
                text: c.into(),
                look: Look::Tonal,
                msg: Some((msg, i as i64)),
                ..Default::default()
            })
            .collect(),
    }
}
fn key(i: i64) -> char {
    KEYS.as_bytes()[i.clamp(0, 11) as usize] as char
}

#[derive(Default)]
pub struct Phone {
    tab: i64,
    number: String,
    /// The contact being changed: id (0 is new), name, number.
    edit: Option<(i64, String, String)>,
}
impl App for Phone {
    fn opened(&mut self, _: &str, cx: &mut Cx) {
        cx.line.problem.clear();
    }
    fn view(&mut self, cx: &Cx) -> View {
        if let Some((id, name, number)) = &self.edit {
            let f = |id, hint: &str, text: &String| Item::Field {
                id,
                hint: hint.into(),
                text: text.clone(),
                secret: false,
                lines: 1,
                digits: false,
            };
            let mut v = View {
                back: true,
                title: if *id == 0 { "New contact" } else { "Contact" }.into(),
                body: vec![f(NAME, "Name", name), f(NUMBER, "Number", number)],
                ..Default::default()
            };
            if *id != 0 {
                v.body.push(Item::Buttons(vec![
                    ("Write".into(), Look::Tonal, (DO, 5)),
                    ("Call".into(), Look::Filled, (DO, 4)),
                ]));
                v.actions.push(("delete", (DO, 3)));
            }
            if !name.trim().is_empty() && !line::digits(number).is_empty() {
                v.actions.push(("check", (DO, 2)));
            }
            return v;
        }
        let mut v = View {
            title: "Phone".into(),
            ..Default::default()
        };
        v.body.push(Item::Chips {
            title: String::new(),
            list: ["Keypad", "Recents", "Contacts"]
                .iter()
                .enumerate()
                .map(|(i, t)| (t.to_string(), self.tab == i as i64, (TAB, i as i64)))
                .collect(),
        });
        if !cx.line.problem.is_empty() {
            v.body.push(Item::Text {
                text: cx.line.problem.clone(),
                size: 15.0,
                dim: false,
                middle: true,
            });
        }
        match self.tab {
            0 => {
                v.body.push(Item::Text {
                    text: cx.line.name(&self.number).unwrap_or(" ").into(),
                    size: 15.0,
                    dim: true,
                    middle: true,
                });
                v.body.push(Item::Text {
                    text: if self.number.is_empty() {
                        " ".into()
                    } else {
                        self.number.clone()
                    },
                    size: 30.0,
                    dim: false,
                    middle: true,
                });
                v.body.push(keypad(KEY));
                let some = !self.number.is_empty();
                let c = |glyph, look, i| Cell {
                    glyph,
                    look,
                    msg: some.then_some((DO, i)),
                    ..Default::default()
                };
                let side = if some { Look::Plain } else { Look::Faint };
                v.body.push(Item::Cells {
                    cols: 3,
                    high: 60.0,
                    gap: 10.0,
                    list: vec![
                        c("person_add", side, 1),
                        c("call", if some { Look::Filled } else { Look::Tonal }, 0),
                        c("backspace", side, 6),
                    ],
                });
            }
            1 => {
                for (i, c) in cx.line.calls.iter().enumerate().rev().take(200) {
                    let (glyph, more) = match c.kind.as_str() {
                        "out" => ("call_made", ""),
                        "in" => ("call_received", ""),
                        "missed" => ("call_missed", " · Missed"),
                        _ => ("call_end", " · Declined"),
                    };
                    v.body.push(Item::Row(Row {
                        glyph,
                        title: cx.line.who(&c.number),
                        sub: when(c.at, cx, true) + more,
                        msg: Some((CALL, i as i64)),
                        ..Default::default()
                    }));
                }
                if cx.line.calls.is_empty() {
                    v.body.push(Item::Text {
                        text: "No calls yet".into(),
                        size: 16.0,
                        dim: true,
                        middle: true,
                    });
                }
            }
            _ => {
                v.fab = Some(("person_add", (DO, 1)));
                for c in &cx.line.contacts {
                    v.body.push(Item::Row(Row {
                        glyph: "person",
                        title: c.name.clone(),
                        sub: c.number.clone(),
                        end: End::Buttons(vec![
                            ("chat", (WRITE, c.id)),
                            ("call", (DO, 100 + c.id)),
                        ]),
                        msg: Some((PERSON, c.id)),
                        ..Default::default()
                    }));
                }
                if cx.line.contacts.is_empty() {
                    v.body.push(Item::Text {
                        text: "No contacts yet".into(),
                        size: 16.0,
                        dim: true,
                        middle: true,
                    });
                }
                v.body.push(Item::Gap(76.0));
            }
        }
        v
    }
    fn tap(&mut self, m: Msg, cx: &mut Cx) {
        match (m, self.edit.clone()) {
            ((TAB, i), _) => self.tab = i,
            ((KEY, i), _) if self.number.len() < 32 => self.number.push(key(i)),
            ((CALL, i), _) => {
                if let Some(n) = cx.line.calls.get(i as usize).map(|c| c.number.clone()) {
                    cx.line.dial(&n);
                }
            }
            ((PERSON, id), _) => {
                self.edit = cx
                    .line
                    .contacts
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| (c.id, c.name.clone(), c.number.clone()))
            }
            ((WRITE, id), _) => {
                if let Some(c) = cx.line.contacts.iter().find(|c| c.id == id) {
                    cx.kit.out.push(Out::Go("messages", c.number.clone()));
                }
            }
            ((DO, 0), _) => cx.line.dial(&self.number),
            ((DO, 1), _) => {
                self.edit = Some((
                    0,
                    String::new(),
                    if self.tab == 0 {
                        self.number.clone()
                    } else {
                        String::new()
                    },
                ));
                cx.focus(Some(NAME));
            }
            ((DO, 2), Some((id, name, number))) => {
                cx.line.keep_contact(id, &name, &number);
                (self.edit, self.tab) = (None, 2);
                cx.focus(None);
            }
            ((DO, 3), Some((id, ..))) => {
                cx.line.drop_contact(id);
                self.edit = None;
                cx.focus(None);
            }
            ((DO, 4), Some((.., n))) => cx.line.dial(&n),
            ((DO, 5), Some((.., n))) => cx.out.push(Out::Go("messages", n)),
            ((DO, 6), _) => drop(self.number.pop()),
            ((DO, i), _) if i > 100 => {
                if let Some(n) = cx
                    .line
                    .contacts
                    .iter()
                    .find(|c| c.id == i - 100)
                    .map(|c| c.number.clone())
                {
                    cx.line.dial(&n);
                }
            }
            _ => {}
        }
    }
    fn hold(&mut self, m: Msg, _: &mut Cx) -> bool {
        match m {
            (KEY, 10) => self.number.push('+'),
            (DO, 6) => self.number.clear(),
            _ => return false,
        }
        true
    }
    fn text(&mut self, f: u16, t: String, _: &mut Cx) {
        if let Some(e) = &mut self.edit {
            if f == NAME { e.1 = t } else { e.2 = t }
        }
    }
    fn enter(&mut self, f: u16, cx: &mut Cx) {
        cx.focus((f == NAME).then_some(NUMBER));
    }
    fn back(&mut self, cx: &mut Cx) -> bool {
        cx.focus(None);
        self.edit.take().is_some()
    }
}

#[derive(Default)]
pub struct Messages {
    open: Option<String>,
    to: Option<String>,
    draft: String,
    sure: bool,
}
impl Messages {
    fn show(&mut self, n: String, cx: &mut Cx) {
        cx.line.read(&n);
        (self.open, self.to) = (Some(n), None);
        self.draft.clear();
        cx.focus(None);
        cx.out.push(Out::Top);
    }
    fn send(&mut self, cx: &mut Cx) {
        if let Some(n) = &self.open {
            cx.line.send(n, &self.draft);
            self.draft.clear();
        }
    }
    fn found<'a>(&self, cx: &'a Cx) -> Vec<&'a line::Contact> {
        let q = self.to.as_deref().unwrap_or("").trim().to_lowercase();
        cx.line
            .contacts
            .iter()
            .filter(|c| (c.name.clone() + &c.number).to_lowercase().contains(&q))
            .take(20)
            .collect()
    }
}
impl App for Messages {
    fn opened(&mut self, what: &str, cx: &mut Cx) {
        if !what.is_empty() {
            self.show(what.into(), cx);
        }
    }
    fn view(&mut self, cx: &Cx) -> View {
        if let Some(n) = &self.open {
            let mut v = View {
                back: true,
                title: cx.line.who(n),
                bottom: true,
                actions: vec![("call", (DO, 0)), ("delete", (DO, 1))],
                ..Default::default()
            };
            for m in cx.line.thread(n) {
                let foot = match m.state.as_str() {
                    "failed" => "Not sent".into(),
                    "sending" => "Sending".into(),
                    _ => when(m.at, cx, true),
                };
                v.body.push(Item::Bubble {
                    text: m.body.clone(),
                    mine: m.sent,
                    foot,
                });
            }
            v.body.push(Item::Field {
                id: BODY,
                hint: "Text message".into(),
                text: self.draft.clone(),
                secret: false,
                lines: 1,
                digits: false,
            });
            if !self.draft.trim().is_empty() {
                v.body
                    .push(Item::Buttons(vec![("Send".into(), Look::Filled, (DO, 2))]));
            }
            if self.sure {
                v.dialog = Some(Dialog {
                    title: "Delete this conversation?".into(),
                    body: vec![Item::Buttons(vec![
                        ("Cancel".into(), Look::Quiet, (DO, 3)),
                        ("Delete".into(), Look::Danger, (DO, 4)),
                    ])],
                });
            }
            return v;
        }
        if let Some(to) = &self.to {
            let mut v = View {
                back: true,
                title: "New message".into(),
                body: vec![Item::Field {
                    id: TO,
                    hint: "Name or number".into(),
                    text: to.clone(),
                    secret: false,
                    lines: 1,
                    digits: false,
                }],
                ..Default::default()
            };
            if line::digits(to).len() > 2 {
                v.body
                    .push(Item::row("chat", format!("Write to {to}"), "", (DO, 5)));
            }
            v.body.extend(
                self.found(cx)
                    .iter()
                    .map(|c| Item::row("person", c.name.clone(), c.number.clone(), (PERSON, c.id))),
            );
            return v;
        }
        let mut v = View {
            title: "Messages".into(),
            fab: Some(("chat", (DO, 6))),
            ..Default::default()
        };
        for (m, unread) in cx.line.threads() {
            let text: String = m
                .body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(90)
                .collect();
            let end = if unread > 0 {
                format!("{unread} new")
            } else {
                when(m.at, cx, false)
            };
            v.body.push(Item::Row(Row {
                glyph: "person",
                title: cx.line.who(&m.number),
                sub: if m.sent { format!("You: {text}") } else { text },
                end: End::Text(end),
                msg: Some((TAB, m.id)),
                on: unread > 0,
                ..Default::default()
            }));
        }
        if v.body.is_empty() {
            v.empty = Some(("chat", "No messages yet".into()));
        }
        v
    }
    fn tap(&mut self, m: Msg, cx: &mut Cx) {
        match m {
            (TAB, id) => {
                if let Some(n) = cx
                    .line
                    .messages
                    .iter()
                    .find(|m| m.id == id)
                    .map(|m| m.number.clone())
                {
                    self.show(n, cx);
                }
            }
            (PERSON, id) => {
                if let Some(n) = cx
                    .line
                    .contacts
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.number.clone())
                {
                    self.show(n, cx);
                }
            }
            (DO, 0) => {
                if let Some(n) = &self.open {
                    cx.line.dial(n);
                    if !cx.line.problem.is_empty() {
                        cx.out.push(Out::Go("phone", String::new()));
                    }
                }
            }
            (DO, 1) => self.sure = true,
            (DO, 2) => self.send(cx),
            (DO, 3) => self.sure = false,
            (DO, 4) => {
                self.sure = false;
                if let Some(n) = self.open.take() {
                    cx.line.drop_thread(&n);
                }
            }
            (DO, 5) => {
                if let Some(n) = self.to.take() {
                    self.show(n, cx);
                }
            }
            (DO, 6) => {
                self.to = Some(String::new());
                cx.focus(Some(TO));
            }
            _ => {}
        }
    }
    fn text(&mut self, f: u16, t: String, _: &mut Cx) {
        if f == TO {
            self.to = Some(t)
        } else {
            self.draft = t
        }
    }
    fn enter(&mut self, f: u16, cx: &mut Cx) {
        if f == BODY {
            self.send(cx);
        } else if self.to.as_ref().is_some_and(|t| line::digits(t).len() > 2) {
            self.tap((DO, 5), cx);
        }
    }
    fn back(&mut self, cx: &mut Cx) -> bool {
        cx.focus(None);
        std::mem::take(&mut self.sure) || self.open.take().is_some() || self.to.take().is_some()
    }
    fn every(&self) -> Option<f64> {
        self.open.is_some().then_some(1.0)
    }
    fn beat(&mut self, cx: &mut Cx) {
        if let Some(n) = &self.open {
            cx.line.read(n);
        }
    }
}

/// On the screen while there is a call.
#[derive(Default)]
pub struct Calling {
    keys: bool,
    typed: String,
}
impl App for Calling {
    fn opened(&mut self, _: &str, _: &mut Cx) {
        *self = Calling::default();
    }
    fn view(&mut self, cx: &Cx) -> View {
        let Some(c) = &cx.line.call else {
            return View {
                title: "Call ended".into(),
                ..Default::default()
            };
        };
        let state = match c.state {
            State::Dialing => "Calling…".into(),
            State::Ringing => "Ringing…".into(),
            State::Incoming => "Incoming call".into(),
            State::Held => "On hold".into(),
            State::Ended => "Call ended".into(),
            State::Active => {
                let s = c.answered.map_or(0, |a| line::now() - a).max(0);
                if s >= 3600 {
                    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
                } else {
                    format!("{:02}:{:02}", s / 60, s % 60)
                }
            }
        };
        let big = |text: String, size, dim| Item::Text {
            text,
            size,
            dim,
            middle: true,
        };
        let mut body = vec![
            Item::Gap(if self.keys {
                4.0
            } else {
                (cx.size.1 * 0.12).min(110.0)
            }),
            big(cx.line.who(&c.number), 32.0, false),
            big(
                if cx.line.name(&c.number).is_some() {
                    format!("{} · {state}", c.number)
                } else {
                    state
                },
                16.0,
                true,
            ),
        ];
        let cell = |glyph, look, i| Cell {
            glyph,
            look,
            msg: Some((DO, i)),
            ..Default::default()
        };
        if c.state == State::Incoming {
            body.push(Item::Gap((cx.size.1 * 0.3).min(260.0)));
            body.push(Item::Cells {
                cols: 2,
                high: 76.0,
                gap: 24.0,
                list: vec![
                    cell("call_end", Look::Danger, 1),
                    cell("call", Look::Filled, 0),
                ],
            });
        } else {
            if self.keys {
                body.push(big(
                    if self.typed.is_empty() {
                        " ".into()
                    } else {
                        self.typed.clone()
                    },
                    22.0,
                    false,
                ));
                body.push(keypad(KEY));
            } else {
                body.push(Item::Gap((cx.size.1 * 0.3).min(260.0)));
            }
            body.push(Item::Cells {
                cols: 2,
                high: 76.0,
                gap: 24.0,
                list: vec![
                    cell(
                        "dialpad",
                        if self.keys { Look::Filled } else { Look::Tonal },
                        2,
                    ),
                    cell("call_end", Look::Danger, 1),
                ],
            });
        }
        View {
            title: String::new(),
            body,
            ..Default::default()
        }
    }
    fn tap(&mut self, m: Msg, cx: &mut Cx) {
        match m {
            (DO, 0) => cx.line.todo.push(Order::Accept),
            (DO, 1) => cx.line.hang_up(),
            (DO, 2) => self.keys = !self.keys,
            (KEY, i) => {
                self.typed.push(key(i));
                cx.line.todo.push(Order::Tone(key(i)));
            }
            _ => {}
        }
        if cx.line.call.is_none() {
            cx.close();
        }
    }
    fn every(&self) -> Option<f64> {
        Some(1.0)
    }
}
