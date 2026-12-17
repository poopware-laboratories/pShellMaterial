// SPDX-License-Identifier: AGPL-3.0-or-later
//! A month, the day picked in it, and events that can repeat and remind.
use super::agenda::{self, Event};
use super::*;
use chrono::{Datelike, Days, Months, NaiveDate, NaiveTime, TimeDelta, Timelike};

const DAY: u16 = 1;
const EVENT: u16 = 2;
const DO: u16 = 3;
const REPEAT: u16 = 4;
const REMIND: u16 = 5;
const STEP_DAY: u16 = 6;
const STEP_TIME: u16 = 7;
const TURN: u16 = 8;
const NEW: i64 = 0;
const KEEP: i64 = 1;
const DELETE: i64 = 2;
const ALL_DAY: i64 = 3;
const TODAY: i64 = 4;
const TITLE: u16 = 1;
const REPEATS: [(&str, &str); 5] = [
    ("", "Never"),
    ("day", "Every day"),
    ("week", "Every week"),
    ("month", "Every month"),
    ("year", "Every year"),
];
const REMINDS: [(i64, &str); 5] = [
    (-1, "No"),
    (0, "At the time"),
    (10, "10 min before"),
    (60, "1 hour before"),
    (1440, "1 day before"),
];

pub struct Calendar {
    events: Vec<Event>,
    /// The file is there but makes no sense: nothing gets written over it.
    broken: bool,
    today: NaiveDate,
    picked: NaiveDate,
    month: NaiveDate,
    draft: Option<Event>,
}
impl Default for Calendar {
    fn default() -> Self {
        let today = agenda::now().date();
        Calendar {
            events: vec![],
            broken: false,
            today,
            picked: today,
            month: today.with_day(1).unwrap(),
            draft: None,
        }
    }
}

pub fn hour(t: NaiveTime, cx: &Cx) -> String {
    t.format(if cx.cfg.on("clock24") {
        "%H:%M"
    } else {
        "%-I:%M %p"
    })
    .to_string()
}

impl Calendar {
    fn pick(&mut self, d: NaiveDate) {
        self.picked = d;
        self.month = d.with_day(1).unwrap_or(d);
    }
    fn turn(&mut self, by: i32) {
        let m = Months::new(1);
        if let Some(d) = if by > 0 {
            self.month.checked_add_months(m)
        } else {
            self.month.checked_sub_months(m)
        } {
            self.month = d;
            self.picked = if (d.year(), d.month()) == (self.today.year(), self.today.month()) {
                self.today
            } else {
                d
            };
        }
    }
    fn save(&mut self, cx: &mut Cx) {
        if !self.broken {
            cx.store("calendar", &agenda::write(&self.events));
        }
    }
    fn grid(&self, high: f32) -> Vec<Item> {
        let first =
            self.month - TimeDelta::days(self.month.weekday().num_days_from_monday() as i64);
        let days: Vec<NaiveDate> = first.iter_days().take(42).collect();
        let events = agenda::between(&self.events, days[0], days[41]);
        let names = days[..7]
            .iter()
            .map(|d| Cell {
                text: d.format("%a").to_string(),
                look: Look::Faint,
                ..Default::default()
            })
            .collect();
        let cell = |d: &NaiveDate| Cell {
            text: d.day().to_string(),
            dots: events.iter().filter(|e| e.0 == *d).count().min(3) as u8,
            look: if *d == self.today {
                Look::Tonal
            } else if d.month() == self.month.month() {
                Look::Plain
            } else {
                Look::Faint
            },
            on: *d == self.picked,
            msg: Some((DAY, d.num_days_from_ce() as i64)),
            ..Default::default()
        };
        vec![
            Item::Cells {
                cols: 7,
                high: 26.0,
                gap: 0.0,
                list: names,
            },
            Item::Cells {
                cols: 7,
                high,
                gap: 2.0,
                list: days.iter().map(cell).collect(),
            },
        ]
    }
    fn editor(&self, e: &Event, cx: &Cx) -> View {
        let steps = |glyph, title: String, sub: &str, kind| {
            Item::Row(Row {
                glyph,
                title,
                sub: sub.into(),
                end: End::Buttons(vec![("remove", (kind, -1)), ("add", (kind, 1))]),
                ..Default::default()
            })
        };
        let mut body = vec![
            Item::Field {
                id: TITLE,
                hint: "What is it?".into(),
                text: e.title.clone(),
                secret: false,
                lines: 1,
                digits: false,
            },
            steps(
                "event",
                e.date.format("%a, %-d %b %Y").to_string(),
                "",
                STEP_DAY,
            ),
            Item::switch("light_mode", "All day", "", e.time.is_none(), (DO, ALL_DAY)),
        ];
        if let Some(t) = e.time {
            body.push(steps(
                "schedule",
                hour(t, cx),
                "Steps of 15 minutes",
                STEP_TIME,
            ));
        }
        body.push(Item::Chips {
            title: "Repeat".into(),
            list: REPEATS
                .iter()
                .enumerate()
                .map(|(i, r)| (r.1.into(), e.repeat == r.0, (REPEAT, i as i64)))
                .collect(),
        });
        body.push(Item::Chips {
            title: "Remind me".into(),
            list: REMINDS
                .iter()
                .map(|r| (r.1.into(), e.remind == r.0, (REMIND, r.0)))
                .collect(),
        });
        let mut v = View {
            back: true,
            title: if e.id == 0 { "New event" } else { "Event" }.into(),
            body,
            ..Default::default()
        };
        if e.id != 0 {
            v.actions.push(("delete", (DO, DELETE)));
        }
        if !e.title.trim().is_empty() {
            v.actions.push(("check", (DO, KEEP)));
        }
        v
    }
}

impl App for Calendar {
    fn opened(&mut self, what: &str, cx: &mut Cx) {
        let e = agenda::read(&cx.load("calendar").unwrap_or_default());
        self.broken = e.is_none();
        self.events = e.unwrap_or_default();
        self.beat(cx);
        if let Some(date) = what
            .split(':')
            .next()
            .and_then(|s| s.parse::<NaiveDate>().ok())
        {
            self.pick(date);
            self.draft = what
                .split_once(':')
                .and_then(|(_, id)| id.parse::<i64>().ok())
                .and_then(|id| self.events.iter().find(|e| e.id == id).cloned());
            cx.out.push(Out::Top);
        }
    }
    fn view(&mut self, cx: &Cx) -> View {
        if let Some(e) = &self.draft {
            return self.editor(e, cx);
        }
        let mut v = View {
            title: self.month.format("%B %Y").to_string(),
            fab: Some(("add", (DO, NEW))),
            ..Default::default()
        };
        if self.picked != self.today {
            v.actions.push(("event", (DO, TODAY)));
        }
        v.actions
            .extend([("arrow_back", (TURN, -1)), ("arrow_forward", (TURN, 1))]);
        let grid = self.grid(if cx.wide {
            ((cx.size.1 - 120.0) / 6.0).clamp(40.0, 92.0)
        } else {
            48.0
        });
        if cx.wide {
            v.side = grid
        } else {
            v.body = grid
        }
        v.body
            .push(Item::Head(self.picked.format("%A, %-d %B").to_string()));
        let day = agenda::between(&self.events, self.picked, self.picked);
        if day.is_empty() {
            v.body.push(Item::text(if self.broken {
                "The saved events can't be read, so new ones won't be kept"
            } else {
                "Nothing planned. Tap + to add something."
            }));
        }
        for (_, e) in day {
            let repeat = if e.repeat.is_empty() {
                String::new()
            } else {
                format!(" · every {}", e.repeat)
            };
            v.body.push(Item::row(
                "event",
                e.title.clone(),
                e.time.map_or("All day".into(), |t| hour(t, cx)) + &repeat,
                (EVENT, e.id),
            ));
        }
        v.body.push(Item::Gap(76.0));
        v
    }
    fn tap(&mut self, m: Msg, cx: &mut Cx) {
        match (m, &mut self.draft) {
            ((DAY, n), _) => {
                if let Some(d) = NaiveDate::from_num_days_from_ce_opt(n as i32) {
                    self.pick(d);
                }
            }
            ((TURN, by), _) => self.turn(by as i32),
            ((DO, TODAY), _) => self.pick(self.today),
            ((DO, NEW), _) => {
                let h = agenda::now().hour() + 1;
                self.draft = Some(Event {
                    id: 0,
                    title: String::new(),
                    date: self.picked,
                    time: NaiveTime::from_hms_opt(h, 0, 0),
                    minutes: 60,
                    repeat: String::new(),
                    remind: 10,
                });
                cx.focus(Some(TITLE));
            }
            ((EVENT, id), _) => self.draft = self.events.iter().find(|e| e.id == id).cloned(),
            ((DO, KEEP), Some(e)) if !e.title.trim().is_empty() => {
                let mut e = e.clone();
                e.title = e.title.trim().into();
                let date = e.date;
                match self.events.iter_mut().find(|o| e.id != 0 && o.id == e.id) {
                    Some(o) => *o = e,
                    None => {
                        e.id = self.events.iter().map(|e| e.id).max().unwrap_or(0) + 1;
                        self.events.push(e);
                    }
                }
                self.draft = None;
                self.pick(date);
                self.save(cx);
                cx.focus(None);
            }
            ((DO, DELETE), Some(e)) => {
                let id = e.id;
                self.events.retain(|e| e.id != id);
                self.draft = None;
                self.save(cx);
                cx.focus(None);
            }
            ((DO, ALL_DAY), Some(e)) => {
                e.time = if e.time.is_some() {
                    None
                } else {
                    NaiveTime::from_hms_opt(9, 0, 0)
                }
            }
            ((STEP_DAY, by), Some(e)) => {
                e.date = if by > 0 {
                    e.date.checked_add_days(Days::new(1))
                } else {
                    e.date.checked_sub_days(Days::new(1))
                }
                .unwrap_or(e.date)
            }
            ((STEP_TIME, by), Some(e)) => {
                e.time = e
                    .time
                    .map(|t| t.overflowing_add_signed(TimeDelta::minutes(15 * by)).0)
            }
            ((REPEAT, i), Some(e)) => e.repeat = REPEATS[i as usize].0.into(),
            ((REMIND, n), Some(e)) => e.remind = n,
            _ => {}
        }
    }
    fn text(&mut self, _: u16, t: String, _: &mut Cx) {
        if let Some(e) = &mut self.draft {
            e.title = t;
        }
    }
    fn back(&mut self, cx: &mut Cx) -> bool {
        cx.focus(None);
        self.draft.take().is_some()
    }
    fn swipe(&mut self, by: i32, _: &mut Cx) {
        if self.draft.is_none() {
            self.turn(by);
        }
    }
    fn every(&self) -> Option<f64> {
        Some(30.0)
    }
    fn beat(&mut self, _: &mut Cx) {
        let now = agenda::now().date();
        if now != self.today {
            if self.picked == self.today && self.draft.is_none() {
                self.pick(now);
            }
            self.today = now;
        }
    }
}
