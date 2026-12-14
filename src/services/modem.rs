// SPDX-License-Identifier: AGPL-3.0-or-later
//! Calls and messages through ModemManager. One thread listens, another does what it is told.

use crate::services::line::{Heard, Order, State, now};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const MM: &str = "org.freedesktop.ModemManager1";
const ROOT: &str = "/org/freedesktop/ModemManager1";

#[derive(Default)]
struct Now {
    modem: Option<String>,
    call: Option<String>,
}
#[derive(Clone)]
struct Link {
    bus: Connection,
    now: Arc<Mutex<Now>>,
    tell: Arc<dyn Fn(Heard) + Send + Sync>,
}

fn state(n: i32) -> State {
    match n {
        0 | 1 => State::Dialing,
        2 => State::Ringing,
        3 | 6 => State::Incoming,
        4 => State::Active,
        5 => State::Held,
        _ => State::Ended,
    }
}
/// "2026-12-14T15:20:31-03" has no minutes in its time zone.
fn stamp(t: &str) -> Option<i64> {
    let full = if t.len() == 22 {
        format!("{t}:00")
    } else {
        t.into()
    };
    chrono::DateTime::parse_from_rfc3339(&full)
        .ok()
        .map(|t| t.timestamp())
}

impl Link {
    fn at<'a>(&self, path: &'a str, part: &'a str) -> zbus::Result<Proxy<'a>> {
        zbus::blocking::proxy::Builder::new(&self.bus)
            .destination(MM)?
            .path(path)?
            .interface(format!("{MM}{part}"))?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
    }
    /// All properties at once.
    fn all(&self, path: &str, part: &str) -> zbus::Result<HashMap<String, OwnedValue>> {
        Proxy::new(&self.bus, MM, path, "org.freedesktop.DBus.Properties")?
            .call("GetAll", &format!("{MM}{part}"))
    }
    fn modem(&self) -> Option<String> {
        self.now.lock().ok()?.modem.clone()
    }

    fn find(&self) -> zbus::Result<()> {
        type Things = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;
        let om = Proxy::new(&self.bus, MM, ROOT, "org.freedesktop.DBus.ObjectManager")?;
        let things: Things = om.call("GetManagedObjects", &())?;
        if let Some((p, _)) = things
            .iter()
            .find(|t| t.1.contains_key(&format!("{MM}.Modem")))
        {
            self.attach(p.as_str())?;
        }
        Ok(())
    }
    fn attach(&self, path: &str) -> zbus::Result<()> {
        if let Ok(mut n) = self.now.lock() {
            if n.modem.is_some() {
                return Ok(());
            }
            n.modem = Some(path.into());
        }
        (self.tell)(Heard::Modem(true));
        // What came while nobody listened.
        let sms: Vec<OwnedObjectPath> = self.at(path, ".Modem.Messaging")?.call("List", &())?;
        for p in sms {
            self.sms(p.as_str())?;
        }
        let calls: Vec<OwnedObjectPath> = self.at(path, ".Modem.Voice")?.call("ListCalls", &())?;
        for p in calls {
            self.call(p.as_str())?;
        }
        Ok(())
    }
    fn lost(&self) {
        if let Ok(mut n) = self.now.lock() {
            *n = Now::default();
        }
        (self.tell)(Heard::Modem(false));
    }

    fn sms(&self, path: &str) -> zbus::Result<()> {
        let mut s = self.all(path, ".Sms")?;
        // 3 is received. With 2 more parts are on their way, and a signal tells when they are there.
        if s.get("State").and_then(|v| u32::try_from(v).ok()) != Some(3) {
            return Ok(());
        }
        let mut text = |k: &str| {
            s.remove(k)
                .and_then(|v| String::try_from(v).ok())
                .unwrap_or_default()
        };
        let at = stamp(&text("Timestamp")).unwrap_or_else(now);
        (self.tell)(Heard::Sms {
            number: text("Number"),
            text: text("Text"),
            at,
        });
        // It is ours now; a SIM card only holds a few dozen.
        if let Some(m) = self.modem() {
            self.at(&m, ".Modem.Messaging")?
                .call::<_, _, ()>("Delete", &OwnedObjectPath::try_from(path)?)?;
        }
        Ok(())
    }
    fn call(&self, path: &str) -> zbus::Result<()> {
        let mut c = self.all(path, ".Call")?;
        let number = |k: &str| c.get(k).and_then(|v| i32::try_from(v).ok()).unwrap_or(0);
        let (s, incoming) = (state(number("State")), number("Direction") == 1);
        let mut n = self.now.lock().unwrap_or_else(|e| e.into_inner());
        // A second call is left to the network.
        if s == State::Ended || n.call.is_some() {
            return Ok(());
        }
        n.call = Some(path.into());
        drop(n);
        (self.tell)(Heard::Call {
            number: c
                .remove("Number")
                .and_then(|v| String::try_from(v).ok())
                .unwrap_or_default(),
            incoming,
            state: s,
        });
        Ok(())
    }

    fn signal(&self, m: &zbus::Message) -> zbus::Result<()> {
        let h = m.header();
        let (path, face, name) = (
            h.path().map_or("", |p| p.as_str()),
            h.interface().map_or("", |i| i.as_str()),
            h.member().map_or("", |m| m.as_str()),
        );
        match (face.strip_prefix(MM).unwrap_or(face), name) {
            ("org.freedesktop.DBus.ObjectManager", "InterfacesAdded") => {
                let (p, faces): (
                    OwnedObjectPath,
                    HashMap<String, HashMap<String, OwnedValue>>,
                ) = m.body().deserialize()?;
                if faces.contains_key(&format!("{MM}.Modem")) {
                    self.attach(p.as_str())?;
                }
            }
            ("org.freedesktop.DBus.ObjectManager", "InterfacesRemoved") => {
                let (p, _): (OwnedObjectPath, Vec<String>) = m.body().deserialize()?;
                if self.modem().as_deref() == Some(p.as_str()) {
                    self.lost();
                    self.find()?;
                }
            }
            (".Modem.Messaging", "Added") => {
                let (p, received): (OwnedObjectPath, bool) = m.body().deserialize()?;
                if received {
                    self.sms(p.as_str())?;
                }
            }
            ("org.freedesktop.DBus.Properties", "PropertiesChanged")
                if path.contains("/SMS/") || path.contains("/Sms/") =>
            {
                let body = m.body();
                let (face, changed, _): (String, HashMap<String, Value>, Vec<String>) =
                    body.deserialize()?;
                if face.ends_with(".Sms") && matches!(changed.get("State"), Some(Value::U32(3))) {
                    self.sms(path)?;
                }
            }
            (".Modem.Voice", "CallAdded") => {
                let p: OwnedObjectPath = m.body().deserialize()?;
                self.call(p.as_str())?;
            }
            (".Call", "StateChanged") => {
                let (_, new, _): (i32, i32, u32) = m.body().deserialize()?;
                if self
                    .now
                    .lock()
                    .is_ok_and(|n| n.call.as_deref() != Some(path))
                {
                    return Ok(());
                }
                let s = state(new);
                if matches!(s, State::Active | State::Ended) {
                    self.sound(s == State::Active);
                }
                if s == State::Ended {
                    if let Ok(mut n) = self.now.lock() {
                        n.call = None;
                    }
                    if let Some(m) = self.modem() {
                        let _ = self
                            .at(&m, ".Modem.Voice")?
                            .call::<_, _, ()>("DeleteCall", &OwnedObjectPath::try_from(path)?);
                    }
                }
                (self.tell)(Heard::State(s));
            }
            _ => {}
        }
        Ok(())
    }

    /// Earpiece and microphone, where callaudiod is installed.
    fn sound(&self, call: bool) {
        std::thread::spawn(move || {
            let _ = Connection::session().and_then(|b| {
                b.call_method(
                    Some("org.mobian_project.CallAudio"),
                    "/org/mobian_project/CallAudio",
                    Some("org.mobian_project.CallAudio"),
                    "SelectMode",
                    &(call as u32),
                )
            });
        });
    }

    fn act(&self, o: Order) -> zbus::Result<()> {
        let none = || zbus::Error::Failure("This device has no phone modem".into());
        let mine = || self.now.lock().ok().and_then(|n| n.call.clone());
        match o {
            Order::Dial(n) => {
                let m = self.modem().ok_or_else(none)?;
                let p: OwnedObjectPath = self
                    .at(&m, ".Modem.Voice")?
                    .call("CreateCall", &HashMap::from([("number", Value::from(n))]))?;
                self.at(p.as_str(), ".Call")?
                    .call::<_, _, ()>("Start", &())?;
            }
            Order::Send(_, number, text) => {
                let m = self.modem().ok_or_else(none)?;
                let p: OwnedObjectPath = self.at(&m, ".Modem.Messaging")?.call(
                    "Create",
                    &HashMap::from([("number", Value::from(number)), ("text", Value::from(text))]),
                )?;
                self.at(p.as_str(), ".Sms")?.call::<_, _, ()>("Send", &())?;
            }
            Order::Accept | Order::HangUp | Order::Tone(_) => {
                let Some(c) = mine() else { return Ok(()) };
                let c = self.at(&c, ".Call")?;
                match o {
                    Order::Accept => c.call::<_, _, ()>("Accept", &())?,
                    Order::Tone(t) => c.call::<_, _, ()>("SendDtmf", &t.to_string())?,
                    _ => c.call::<_, _, ()>("Hangup", &())?,
                }
            }
        }
        Ok(())
    }
}

/// Starts listening. `tell` is called from other threads.
pub fn start(tell: impl Fn(Heard) + Send + Sync + 'static) -> Sender<Order> {
    let (send, todo) = channel();
    std::thread::spawn(move || {
        if let Err(e) = talk(Arc::new(tell), todo) {
            eprintln!("no calls or messages: {e}");
        }
    });
    send
}

fn talk(tell: Arc<dyn Fn(Heard) + Send + Sync>, todo: Receiver<Order>) -> zbus::Result<()> {
    let bus = zbus::blocking::connection::Builder::system()?
        .method_timeout(Duration::from_secs(90))
        .build()?;
    let l = Link {
        bus: bus.clone(),
        now: Default::default(),
        tell,
    };
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(MM)?
        .build();
    let signals = MessageIterator::for_match_rule(rule, &bus, Some(256))?;
    let names = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.DBus")?
        .member("NameOwnerChanged")?
        .arg(0, MM)?
        .build();
    let names = MessageIterator::for_match_rule(names, &bus, Some(16))?;
    let mine = l.clone();
    std::thread::spawn(move || {
        for m in signals.flatten() {
            if let Err(e) = mine.signal(&m) {
                eprintln!("modem: {e}");
            }
        }
    });
    let mine = l.clone();
    std::thread::spawn(move || {
        for m in names.flatten() {
            let Ok((_, _, new)) = m.body().deserialize::<(String, String, String)>() else {
                continue;
            };
            mine.lost();
            if !new.is_empty()
                && let Err(e) = mine.find()
            {
                eprintln!("modem: {e}");
            }
        }
    });
    // Without ModemManager this fails, and the signal above tells when it starts.
    if let Err(e) = l.find() {
        eprintln!("modem: {e}");
    }
    for o in todo {
        // Each on its own: hanging up mustn't wait until dialling is through.
        let l = l.clone();
        std::thread::spawn(move || {
            let r = l.act(o.clone());
            let why = r.as_ref().err().map(|e| match e {
                zbus::Error::MethodError(_, Some(why), _) => why.clone(),
                zbus::Error::Failure(why) => why.clone(),
                _ => String::new(),
            });
            match (o, why) {
                (Order::Send(id, ..), _) => (l.tell)(Heard::Sent(id, r.is_ok())),
                (Order::Dial(_), Some(why)) => (l.tell)(Heard::Failed(why)),
                (o, Some(why)) => eprintln!("modem: {o:?}: {why}"),
                _ => {}
            }
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, Write};
    use std::process::{Command, Stdio};

    /// Against a pretend ModemManager. In a Linux machine with python3-dbus:
    /// DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS FAKES=tests/fakes.py dbus-run-session ... --ignored
    #[test]
    #[ignore]
    fn with_a_modem() {
        let mut fakes = Command::new("python3")
            .arg(std::env::var("FAKES").unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut say = fakes.stdin.take().unwrap();
        let mut out = std::io::BufReader::new(fakes.stdout.take().unwrap()).lines();
        assert!(out.any(|l| l.unwrap().contains("ready")));
        let (send, heard) = channel();
        let send = Mutex::new(send);
        let orders = start(move |h| send.lock().unwrap().send(h).unwrap());
        let next = || {
            let h = heard.recv_timeout(Duration::from_secs(5)).expect("silence");
            println!("{h:?}");
            h
        };
        assert_eq!(next(), Heard::Modem(true));
        assert!(
            matches!(next(), Heard::Sms { text, .. } if text == "Arrived while the phone was off")
        );
        writeln!(say, "sms +351910000001 hello there").unwrap();
        assert!(
            matches!(next(), Heard::Sms { number, text, .. } if number == "+351910000001" && text == "hello there")
        );
        orders
            .send(Order::Send(7, "123".into(), "x".into()))
            .unwrap();
        assert_eq!(next(), Heard::Sent(7, true));
        writeln!(say, "ring +351910000002").unwrap();
        assert_eq!(
            next(),
            Heard::Call {
                number: "+351910000002".into(),
                incoming: true,
                state: State::Incoming
            }
        );
        orders.send(Order::Accept).unwrap();
        assert_eq!(next(), Heard::State(State::Active));
        orders.send(Order::Tone('5')).unwrap();
        orders.send(Order::HangUp).unwrap();
        assert_eq!(next(), Heard::State(State::Ended));
        orders.send(Order::Dial("456".into())).unwrap();
        assert!(matches!(next(), Heard::Call { number, incoming: false, .. } if number == "456"));
        while next() != Heard::State(State::Active) {}
        fakes.kill().unwrap();
        while next() != Heard::Modem(false) {}
        orders.send(Order::Dial("456".into())).unwrap();
        assert!(matches!(next(), Heard::Failed(w) if !w.is_empty()));
    }

    #[test]
    fn times() {
        assert_eq!(
            stamp("2026-12-14T15:20:31-03"),
            stamp("2026-12-14T18:20:31+00:00")
        );
        assert_eq!(stamp(""), None);
    }
}
