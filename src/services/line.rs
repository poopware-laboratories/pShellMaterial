// SPDX-License-Identifier: AGPL-3.0-or-later
//! Calls, messages and contacts. What happens at the modem comes in through [`Line::hear`]; what should happen
//! there is collected in `todo`. `modem.rs` does the talking, so all of this works and is tested without one.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Dial(String),
    Accept,
    HangUp,
    Tone(char),
    /// The id of the message here, the number and the text.
    Send(i64, String, String),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Dialing,
    Ringing,
    Incoming,
    Active,
    Held,
    Ended,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Modem(bool),
    Call {
        number: String,
        incoming: bool,
        state: State,
    },
    State(State),
    Sms {
        number: String,
        text: String,
        at: i64,
    },
    Sent(i64, bool),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    pub id: i64,
    pub name: String,
    pub number: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub id: i64,
    pub number: String,
    pub body: String,
    pub at: i64,
    pub sent: bool,
    /// "", sending, sent or failed.
    pub state: String,
    pub seen: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Past {
    pub number: String,
    pub at: i64,
    pub seconds: i64,
    /// out, in, missed or declined.
    pub kind: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub number: String,
    pub incoming: bool,
    pub state: State,
    pub began: i64,
    pub answered: Option<i64>,
    declined: bool,
}

#[derive(Default)]
pub struct Line {
    file: PathBuf,
    pub contacts: Vec<Contact>,
    pub messages: Vec<Message>,
    pub calls: Vec<Past>,
    pub call: Option<Call>,
    pub modem: bool,
    pub problem: String,
    pub todo: Vec<Order>,
    /// Couldn't be read, so it isn't overwritten.
    broken: bool,
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
pub fn digits(n: &str) -> String {
    n.chars()
        .filter(|c| c.is_ascii_digit() || "+*#".contains(*c))
        .collect()
}
/// Do two spellings mean the same phone? Country and area codes may be missing from one.
pub fn same(a: &str, b: &str) -> bool {
    let cut = |n: &str| digits(n).trim_start_matches(['+', '0']).to_owned();
    let (a, b) = (cut(a), cut(b));
    let n = a.len().min(b.len()).min(10);
    if n < 7 {
        a == b
    } else {
        a[a.len() - n..] == b[b.len() - n..]
    }
}

impl Line {
    pub fn load(state: &Path) -> Line {
        let file = state.join("phone/phone.json");
        let mut l = Line {
            file,
            ..Default::default()
        };
        let mut new = false;
        let text = match std::fs::read_to_string(&l.file) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                new = true;
                import(&state.join("phone/phone.db"))
            }
            Err(_) => "?".into(),
        };
        if text.is_empty() {
            return l;
        }
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            eprintln!(
                "{}: can't be read; calls and messages won't be kept",
                l.file.display()
            );
            l.broken = true;
            return l;
        };
        let list = |k: &str| {
            v.get(k)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        fn t(v: &Value, k: &str) -> String {
            v.get(k).and_then(Value::as_str).unwrap_or("").to_owned()
        }
        // SQLite has numbers where this has true and false.
        fn n(v: &Value, k: &str) -> i64 {
            v.get(k).map_or(0, |v| {
                v.as_i64().unwrap_or(v.as_bool().unwrap_or(false) as i64)
            })
        }
        l.contacts = list("contacts")
            .iter()
            .map(|v| Contact {
                id: n(v, "id"),
                name: t(v, "name"),
                number: t(v, "number"),
            })
            .collect();
        l.messages = list("messages")
            .iter()
            .map(|v| Message {
                id: n(v, "id"),
                number: t(v, "number"),
                body: t(v, "body"),
                at: n(v, "time"),
                sent: n(v, "sent") != 0,
                state: t(v, "state"),
                seen: n(v, "seen") != 0,
            })
            .collect();
        l.calls = list("calls")
            .iter()
            .map(|v| Past {
                number: t(v, "number"),
                at: n(v, "time"),
                seconds: n(v, "seconds"),
                kind: t(v, "kind"),
            })
            .collect();
        l.messages.sort_by_key(|m| m.at);
        l.calls.sort_by_key(|m| m.at);
        // The shell ended before it heard how that went.
        l.messages
            .iter_mut()
            .filter(|m| m.state == "sending")
            .for_each(|m| m.state = "failed".into());
        if new {
            l.save();
        }
        l
    }
    fn save(&self) {
        if self.broken || self.file.as_os_str().is_empty() {
            return;
        }
        let v = json!({
            "contacts": self.contacts.iter().map(|c| json!({ "id": c.id, "name": c.name, "number": c.number })).collect::<Vec<_>>(),
            "messages": self.messages.iter().map(|m| json!({ "id": m.id, "number": m.number, "body": m.body, "time": m.at, "sent": m.sent, "state": m.state, "seen": m.seen })).collect::<Vec<_>>(),
            "calls": self.calls.iter().map(|c| json!({ "number": c.number, "time": c.at, "seconds": c.seconds, "kind": c.kind })).collect::<Vec<_>>(),
        });
        if let Err(e) = crate::native::write_private(&self.file, v.to_string().as_bytes()) {
            eprintln!("{}: {e}", self.file.display());
        }
    }

    pub fn name(&self, number: &str) -> Option<&str> {
        self.contacts
            .iter()
            .find(|c| same(&c.number, number))
            .map(|c| c.name.as_str())
    }
    /// The name, or else the number as it came.
    pub fn who(&self, number: &str) -> String {
        self.name(number).map(str::to_owned).unwrap_or_else(|| {
            if number.is_empty() {
                "Unknown number".into()
            } else {
                number.into()
            }
        })
    }
    pub fn keep_contact(&mut self, id: i64, name: &str, number: &str) {
        let c = Contact {
            id,
            name: name.trim().into(),
            number: number.trim().into(),
        };
        match self.contacts.iter_mut().find(|o| id != 0 && o.id == id) {
            Some(o) => *o = c,
            None => {
                let id = self.contacts.iter().map(|c| c.id).max().unwrap_or(0) + 1;
                self.contacts.push(Contact { id, ..c });
            }
        }
        self.contacts.sort_by_cached_key(|c| c.name.to_lowercase());
        self.save();
    }
    pub fn drop_contact(&mut self, id: i64) {
        self.contacts.retain(|c| c.id != id);
        self.save();
    }

    fn add(&mut self, number: &str, body: &str, sent: bool, at: i64) -> i64 {
        let id = self.messages.iter().map(|m| m.id).max().unwrap_or(0) + 1;
        self.messages.push(Message {
            id,
            number: number.into(),
            body: body.into(),
            at,
            sent,
            state: if sent { "sending" } else { "" }.into(),
            seen: sent,
        });
        self.messages.sort_by_key(|m| m.at);
        self.save();
        id
    }
    pub fn send(&mut self, number: &str, body: &str) {
        if !digits(number).is_empty() && !body.trim().is_empty() {
            let id = self.add(number, body.trim(), true, now());
            self.todo
                .push(Order::Send(id, digits(number), body.trim().into()));
        }
    }
    /// The newest message with each person and how many are unread, newest first.
    pub fn threads(&self) -> Vec<(&Message, usize)> {
        let mut out: Vec<(&Message, usize)> = vec![];
        for m in self.messages.iter().rev() {
            let i = out
                .iter()
                .position(|t| same(&t.0.number, &m.number))
                .unwrap_or_else(|| {
                    out.push((m, 0));
                    out.len() - 1
                });
            out[i].1 += !m.seen as usize;
        }
        out
    }
    pub fn thread(&self, number: &str) -> Vec<&Message> {
        self.messages
            .iter()
            .filter(|m| same(&m.number, number))
            .collect()
    }
    pub fn read(&mut self, number: &str) {
        let mut any = false;
        for m in self
            .messages
            .iter_mut()
            .filter(|m| !m.seen && same(&m.number, number))
        {
            (m.seen, any) = (true, true);
        }
        if any {
            self.save();
        }
    }
    pub fn drop_thread(&mut self, number: &str) {
        self.messages.retain(|m| !same(&m.number, number));
        self.save();
    }

    pub fn dial(&mut self, number: &str) {
        self.problem.clear();
        if !self.modem {
            self.problem = "This device has no phone modem".into();
        } else if self.call.is_none() && !digits(number).is_empty() {
            self.todo.push(Order::Dial(digits(number)));
        }
    }
    pub fn hang_up(&mut self) {
        if let Some(c) = &mut self.call {
            c.declined = true;
            self.todo.push(Order::HangUp);
        }
    }

    /// News from the modem. Returns what to tell the user: a title, a text, and the app that belongs to it.
    pub fn hear(&mut self, h: Heard) -> Option<(String, String, &'static str)> {
        match h {
            Heard::Modem(on) => {
                self.modem = on;
                if !on {
                    return self.state(State::Ended);
                }
            }
            Heard::Call {
                number,
                incoming,
                state,
            } => {
                if self.call.is_none() && state != State::Ended {
                    self.call = Some(Call {
                        number,
                        incoming,
                        state,
                        began: now(),
                        answered: (state == State::Active).then(now),
                        declined: false,
                    });
                }
            }
            Heard::State(s) => return self.state(s),
            Heard::Sms { number, text, at } => {
                self.add(&number, &text, false, at);
                return Some((self.who(&number), text, "messages"));
            }
            Heard::Sent(id, ok) => {
                let m = self.messages.iter_mut().find(|m| m.id == id)?;
                m.state = if ok { "sent" } else { "failed" }.into();
                let who = m.number.clone();
                self.save();
                if !ok {
                    return Some(("Message not sent".into(), self.who(&who), "messages"));
                }
            }
            Heard::Failed(why) => {
                self.problem = if why.is_empty() {
                    "The call didn't start".into()
                } else {
                    why
                }
            }
        }
        None
    }
    fn state(&mut self, s: State) -> Option<(String, String, &'static str)> {
        let c = self.call.as_mut()?;
        c.state = s;
        if s == State::Active && c.answered.is_none() {
            c.answered = Some(now());
        }
        if s != State::Ended {
            return None;
        }
        let c = self.call.take()?;
        let kind = if !c.incoming {
            "out"
        } else if c.answered.is_some() {
            "in"
        } else if c.declined {
            "declined"
        } else {
            "missed"
        };
        self.calls.push(Past {
            number: c.number.clone(),
            at: c.began,
            seconds: c.answered.map_or(0, |a| now() - a),
            kind: kind.into(),
        });
        let extra = self.calls.len().saturating_sub(500);
        self.calls.drain(..extra);
        self.save();
        (kind == "missed").then(|| ("Missed call".into(), self.who(&c.number), "phone"))
    }
}

/// The database of the Python shell, read with the Python it needed. It stays where it is.
fn import(db: &Path) -> String {
    if !db.exists() {
        return String::new();
    }
    const READ: &str = "import json,sqlite3,sys\nd=sqlite3.connect('file:'+sys.argv[1]+'?mode=ro',uri=True);d.row_factory=sqlite3.Row\nprint(json.dumps({t:[dict(r) for r in d.execute('select * from '+t)] for t in ('contacts','messages','calls')}))";
    let o = std::process::Command::new("python3")
        .args(["-I", "-c", READ])
        .arg(db)
        .output();
    match o {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            eprintln!(
                "{}: the old contacts and messages need python3 to be taken over",
                db.display()
            );
            String::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert!(
            same("+55 (85) 99999-1234", "085 99999-1234")
                && same("999991234", "+5585999991234")
                && same("190", "190")
        );
        assert!(!same("190", "1190") && !same("999991234", "999991235"));
    }

    #[test]
    fn a_call_and_a_message() {
        let d = std::env::temp_dir().join(format!("pshell-line-{}", std::process::id()));
        let mut l = Line::load(&d);
        l.dial("123");
        assert!(l.todo.is_empty() && !l.problem.is_empty());
        l.hear(Heard::Modem(true));
        l.keep_contact(0, "Ana", "+55 85 99999-1234");
        l.dial("(85) 99999-1234");
        assert_eq!(l.todo, [Order::Dial("85999991234".into())]);
        let call = |s| Heard::Call {
            number: "85999991234".into(),
            incoming: true,
            state: s,
        };
        l.hear(call(State::Incoming));
        assert_eq!(
            l.hear(Heard::State(State::Ended)),
            Some(("Missed call".into(), "Ana".into(), "phone"))
        );
        l.hear(call(State::Incoming));
        l.hang_up();
        assert_eq!(l.hear(Heard::State(State::Ended)), None);
        l.hear(call(State::Incoming));
        l.hear(Heard::State(State::Active));
        l.hear(Heard::Modem(false)); // the modem went away with the call
        assert!(l.call.is_none());
        assert_eq!(
            l.calls.iter().map(|c| c.kind.as_str()).collect::<Vec<_>>(),
            ["missed", "declined", "in"]
        );
        l.hear(Heard::Sms {
            number: "+5585999991234".into(),
            text: "oi".into(),
            at: 5,
        });
        l.send("85999991234", " olá ");
        assert_eq!(
            (
                l.threads().len(),
                l.threads()[0].1,
                l.thread("999991234").len()
            ),
            (1, 1, 2)
        );
        let id = l.messages.last().unwrap().id;
        let mut again = Line::load(&d);
        assert_eq!(
            again.messages.last().unwrap().state,
            "failed",
            "never heard back"
        );
        l.hear(Heard::Sent(id, true));
        l.read("999991234");
        again = Line::load(&d);
        assert_eq!(
            (&again.messages, &again.contacts, &again.calls),
            (&l.messages, &l.contacts, &l.calls)
        );
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(d.join("phone/phone.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        std::fs::write(d.join("phone/phone.json"), "{oops").unwrap();
        Line::load(&d).keep_contact(0, "B", "1");
        assert_eq!(
            std::fs::read_to_string(d.join("phone/phone.json")).unwrap(),
            "{oops"
        );
        std::fs::remove_dir_all(d).unwrap();
    }
}
