// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Calendar app's events: when they repeat and when to remind.
//!
//! `repeat` is "", day, week, month or year. `remind` is minutes before, or -1 for none.
use chrono::{Datelike, Days, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub id: i64,
    pub title: String,
    pub date: NaiveDate,
    /// None is all day.
    pub time: Option<NaiveTime>,
    pub minutes: i64,
    pub repeat: String,
    pub remind: i64,
}

impl Event {
    fn read(v: &Value) -> Option<Event> {
        let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
        let time = text("time");
        let repeat = text("repeat");
        Some(Event {
            id: v.get("id").and_then(Value::as_i64).unwrap_or(0),
            title: v.get("title")?.as_str()?.to_owned(),
            date: text("date").parse().ok()?,
            time: if time.is_empty() {
                None
            } else {
                Some(NaiveTime::parse_from_str(time, "%H:%M").ok()?)
            },
            minutes: v.get("minutes").and_then(Value::as_i64).unwrap_or(60),
            repeat: ["", "day", "week", "month", "year"]
                .contains(&repeat)
                .then(|| repeat.to_owned())?,
            remind: v.get("remind").and_then(Value::as_i64).unwrap_or(-1),
        })
    }
    fn write(&self) -> Value {
        json!({ "id": self.id, "title": self.title, "date": self.date.to_string(), "time": self.time.map_or(String::new(), |t| t.format("%H:%M").to_string()), "minutes": self.minutes, "repeat": self.repeat, "remind": self.remind })
    }
    fn start(&self, on: NaiveDate) -> NaiveDateTime {
        on.and_time(
            self.time
                .unwrap_or(NaiveTime::from_hms_opt(9, 0, 0).unwrap()),
        )
    }

    /// Every day from `first` to `last` on which it starts.
    pub fn days(&self, first: NaiveDate, last: NaiveDate) -> Vec<NaiveDate> {
        let start = self.date;
        match self.repeat.as_str() {
            "day" | "week" => {
                let step = if self.repeat == "day" { 1 } else { 7 };
                let ahead = (first - start).num_days().max(0);
                let from =
                    start.checked_add_days(Days::new(((ahead + step - 1) / step * step) as u64));
                std::iter::successors(from, |d| d.checked_add_days(Days::new(step as u64)))
                    .take_while(|d| *d <= last)
                    .collect()
            }
            "month" | "year" => {
                let from = start.max(first);
                let (mut y, mut m, mut out) = (from.year(), from.month(), vec![]);
                while (y, m) <= (last.year(), last.month()) {
                    if self.repeat == "month" || m == start.month() {
                        // The 31st, or 29 February: the last day of shorter months.
                        let d = (28..=start.day().max(28))
                            .rev()
                            .find_map(|d| NaiveDate::from_ymd_opt(y, m, d.min(start.day())));
                        out.extend(d.filter(|d| *d >= from && *d <= last));
                    }
                    (y, m) = if m < 12 { (y, m + 1) } else { (y + 1, 1) };
                }
                out
            }
            _ => [start]
                .into_iter()
                .filter(|d| (first..=last).contains(d))
                .collect(),
        }
    }
}

/// The events in the saved text. None when it isn't a list: then it must not be overwritten.
pub fn read(text: &str) -> Option<Vec<Event>> {
    if text.trim().is_empty() {
        return Some(vec![]);
    }
    Some(
        serde_json::from_str::<Vec<Value>>(text)
            .ok()?
            .iter()
            .filter_map(Event::read)
            .collect(),
    )
}
pub fn write(events: &[Event]) -> String {
    Value::from(events.iter().map(Event::write).collect::<Vec<_>>()).to_string()
}

/// The events of these days with the day each falls on, in order.
pub fn between(events: &[Event], first: NaiveDate, last: NaiveDate) -> Vec<(NaiveDate, Event)> {
    let mut out: Vec<_> = events
        .iter()
        .flat_map(|e| e.days(first, last).into_iter().map(|d| (d, e.clone())))
        .collect();
    out.sort_by_cached_key(|(d, e)| (*d, e.time, e.title.to_lowercase()));
    out
}

/// Events whose reminder falls after `since` and up to `now`. All-day events count from 9:00.
pub fn due(
    events: &[Event],
    since: NaiveDateTime,
    now: NaiveDateTime,
) -> Vec<(Event, NaiveDateTime)> {
    let mut out = vec![];
    for e in events.iter().filter(|e| e.remind >= 0) {
        let Some(early) = TimeDelta::try_minutes(e.remind).filter(|t| t.num_days() < 4000) else {
            continue;
        };
        out.extend(
            e.days((since + early).date(), (now + early).date())
                .into_iter()
                .map(|d| e.start(d))
                .filter(|s| since < *s - early && *s - early <= now)
                .map(|s| (e.clone(), s)),
        );
    }
    out
}

pub fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }
    fn event(date: &str, time: &str, repeat: &str, remind: i64) -> Event {
        Event::read(&json!({ "title": "x", "date": date, "time": time, "repeat": repeat, "remind": remind })).unwrap()
    }
    fn days(e: &Event, a: &str, b: &str) -> Vec<String> {
        e.days(d(a), d(b)).iter().map(|d| d.to_string()).collect()
    }

    #[test]
    fn repeating() {
        assert_eq!(
            days(
                &event("2026-01-31", "", "month", -1),
                "2026-02-01",
                "2026-04-30"
            ),
            ["2026-02-28", "2026-03-31", "2026-04-30"]
        );
        assert_eq!(
            days(
                &event("2024-02-29", "", "year", -1),
                "2026-01-01",
                "2028-12-31"
            ),
            ["2026-02-28", "2027-02-28", "2028-02-29"]
        );
        assert_eq!(
            days(
                &event("2026-12-01", "", "week", -1),
                "2026-12-10",
                "2026-12-25"
            ),
            ["2026-12-15", "2026-12-22"]
        );
        assert_eq!(
            days(
                &event("2026-12-12", "", "day", -1),
                "2026-12-01",
                "2026-12-14"
            ),
            ["2026-12-12", "2026-12-13", "2026-12-14"]
        );
        assert_eq!(
            days(
                &event("2026-12-31", "", "month", -1),
                "2026-12-01",
                "2026-12-30"
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            days(&event("2026-12-12", "", "", -1), "2026-12-12", "2026-12-12"),
            ["2026-12-12"]
        );
    }

    #[test]
    fn reminding() {
        let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
        let e = [event("2026-12-15", "00:05", "", 10)];
        assert_eq!(
            due(&e, at("2026-12-14 23:54"), at("2026-12-14 23:55")).len(),
            1
        );
        assert_eq!(
            due(&e, at("2026-12-14 23:55"), at("2026-12-14 23:56")).len(),
            0,
            "only once"
        );
        assert_eq!(
            due(
                &[event("2026-12-15", "", "", 1440)],
                at("2026-12-14 08:59"),
                at("2026-12-14 09:00")
            )
            .len(),
            1
        );
        assert_eq!(
            due(
                &[event("2026-12-15", "10:00", "", -1)],
                at("2026-12-01 08:59"),
                at("2026-12-30 09:00")
            )
            .len(),
            0
        );
    }

    #[test]
    fn saving() {
        let e = vec![
            event("2026-12-15", "10:30", "week", 10),
            event("2026-12-15", "", "", -1),
        ];
        assert_eq!(read(&write(&e)).unwrap(), e);
        assert_eq!(
            read(r#"[{"title":"a","date":"soon"},{"title":1,"date":"2026-01-01"}, 5]"#).unwrap(),
            []
        );
        assert!(read("{broken").is_none() && read("").unwrap().is_empty());
    }
}
