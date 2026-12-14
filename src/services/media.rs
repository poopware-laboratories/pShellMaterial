// SPDX-License-Identifier: AGPL-3.0-or-later
//! What is playing, from any app that speaks MPRIS.

use crate::launcher::Media;
use crate::native::{Pic, pictures};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use zbus::blocking::{Connection, MessageIterator, Proxy, fdo::DBusProxy};
use zbus::zvariant::{OwnedValue, Value};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

pub struct Players {
    bus: Connection,
    now: Mutex<Option<String>>,
    art: Mutex<(String, Option<Pic>)>,
}

fn text(v: &Value) -> String {
    match v {
        Value::Str(s) => s.to_string(),
        Value::Array(a) => a.iter().map(text).collect::<Vec<_>>().join(", "),
        Value::Value(v) => text(v),
        _ => String::new(),
    }
}

impl Players {
    /// `told` is called at the start and whenever something changes.
    pub fn new(
        told: impl Fn(Option<Media>) + Send + Clone + 'static,
    ) -> zbus::Result<Arc<Players>> {
        let bus = Connection::session()?;
        let me = Arc::new(Players {
            bus: bus.clone(),
            now: Mutex::default(),
            art: Mutex::default(),
        });
        told(me.look());
        for rule in [
            "type='signal',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',path='/org/mpris/MediaPlayer2'",
            "type='signal',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0namespace='org.mpris.MediaPlayer2'",
        ] {
            let (me, told) = (me.clone(), told.clone());
            let it = MessageIterator::for_match_rule(rule, &bus, None)?;
            std::thread::spawn(move || {
                for _ in it {
                    told(me.look());
                }
            });
        }
        Ok(me)
    }

    fn look(&self) -> Option<Media> {
        let names = DBusProxy::new(&self.bus).ok()?.list_names().ok()?;
        let one = |name: String| {
            let p: Proxy = Proxy::new(
                &self.bus,
                name.clone(),
                "/org/mpris/MediaPlayer2",
                "org.freedesktop.DBus.Properties",
            )
            .ok()?;
            let all: HashMap<String, OwnedValue> = p.call("GetAll", &(PLAYER,)).ok()?;
            let status = text(all.get("PlaybackStatus")?);
            let Value::Dict(d) = &**all.get("Metadata")? else {
                return None;
            };
            let mut data: HashMap<String, String> =
                d.iter().map(|(k, v)| (text(k), text(v))).collect();
            let mut get = |k| data.remove(k).unwrap_or_default();
            let (title, artist, art) =
                (get("xesam:title"), get("xesam:artist"), get("mpris:artUrl"));
            (!title.is_empty() && status != "Stopped")
                .then(|| (status == "Playing", name, title, artist, art))
        };
        let best = names
            .iter()
            .filter(|n| n.starts_with(PREFIX))
            .filter_map(|n| one(n.to_string()))
            .max_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        *self.now.lock().ok()? = best.as_ref().map(|b| b.1.clone());
        let (playing, _, title, artist, art) = best?;
        Some(Media {
            title,
            artist,
            playing,
            art: self.picture(&art),
        })
    }
    /// Remote pictures would tell a server what is playing: only local ones are shown.
    fn picture(&self, url: &str) -> Option<Pic> {
        let mut last = self.art.lock().ok()?;
        if last.0 != url {
            let file = url
                .strip_prefix("file://")
                .map(|f| PathBuf::from(f.replace("%20", " ")));
            *last = (
                url.into(),
                file.and_then(|f| pictures::square(&f, 144))
                    .map(|s| Pic(s.into())),
            );
        }
        last.1.clone()
    }

    /// "PlayPause", "Next" or "Previous".
    pub fn act(&self, what: &str) {
        let Some(name) = self.now.lock().ok().and_then(|n| n.clone()) else {
            return;
        };
        if let Err(e) = Proxy::new(&self.bus, name, "/org/mpris/MediaPlayer2", PLAYER)
            .and_then(|p| p.call_noreply(what, &()))
        {
            eprintln!("player: {e}");
        }
    }
}
