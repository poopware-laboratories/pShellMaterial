// SPDX-License-Identifier: AGPL-3.0-or-later
//! Finding and joining Wi-Fi networks through NetworkManager.
//!
//! Passwords go there over D-Bus: never on a command line, in a file of ours or in a message.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Open,
    Psk,
    Sae,
    /// WEP and company networks, which need more than a password.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Net {
    pub raw: Vec<u8>,
    pub kind: Kind,
    pub strength: u8,
    pub active: bool,
    pub known: bool,
    pub path: String,
}
impl Net {
    pub fn name(&self) -> String {
        String::from_utf8_lossy(&self.raw).into_owned()
    }
    pub fn bars(&self) -> u32 {
        1 + (self.strength as u32 * 4 / 101).min(3)
    }
}

fn kind(flags: u32, wpa: u32, rsn: u32) -> Kind {
    let both = wpa | rsn;
    if both & 0x100 != 0 {
        Kind::Psk
    } else if both & 0x400 != 0 {
        Kind::Sae
    } else if both & 0x1800 != 0 || flags & 1 == 0 && both == 0 {
        Kind::Open
    } else {
        Kind::Other
    }
}

/// One entry per network: the connected one, then known ones, then the strongest.
fn merge(points: Vec<Net>) -> Vec<Net> {
    let mut best: Vec<Net> = vec![];
    for p in points.into_iter().filter(|p| p.raw.iter().any(|b| *b != 0)) {
        match best.iter_mut().find(|b| b.raw == p.raw) {
            Some(b) if (p.active, p.strength) > (b.active, b.strength) => *b = p,
            Some(_) => {}
            None => best.push(p),
        }
    }
    best.sort_by_key(|n| (!n.active, !n.known, 4 - n.bars(), n.name().to_lowercase()));
    best
}

#[cfg(not(target_os = "linux"))]
pub fn look(_scan: bool) -> Option<Vec<Net>> {
    let n = |name: &str, strength, kind, known| Net {
        raw: name.into(),
        kind,
        strength,
        active: known,
        known,
        path: name.into(),
    };
    Some(merge(vec![
        n("Garden", 70, Kind::Psk, false),
        n("Example Wi-Fi", 90, Kind::Psk, true),
        n("Library", 70, Kind::Open, false),
        n("Office", 40, Kind::Other, false),
        n("Upstairs", 10, Kind::Sae, false),
    ]))
}
#[cfg(not(target_os = "linux"))]
pub fn join(n: &Net, password: &str) -> Result<(), String> {
    if n.kind == Kind::Open || n.known || password != "wrongpass" {
        Ok(())
    } else {
        Err("Couldn't connect. Check the password".into())
    }
}
#[cfg(not(target_os = "linux"))]
pub fn forget(_: &Net) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "linux")]
pub use linux::{forget, join, look};
#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::collections::HashMap;
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

    const NM: &str = "org.freedesktop.NetworkManager";
    const ROOT: &str = "/org/freedesktop/NetworkManager";
    type Part = HashMap<String, OwnedValue>;

    fn at<'a>(b: &Connection, path: &str, iface: &str) -> zbus::Result<Proxy<'a>> {
        // Uncached: with a cache every access point would be watched for changes.
        zbus::blocking::proxy::Builder::new(b)
            .destination(NM)?
            .path(path.to_owned())?
            .interface(format!("{NM}{iface}"))?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
    }
    fn all(b: &Connection, path: &str, iface: &str) -> zbus::Result<Part> {
        let p: Proxy = zbus::blocking::proxy::Builder::new(b)
            .destination(NM)?
            .path(path.to_owned())?
            .interface("org.freedesktop.DBus.Properties")?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()?;
        p.call("GetAll", &(format!("{NM}{iface}"),))
    }
    fn num(p: &Part, k: &str) -> u32 {
        p.get(k)
            .and_then(|v| {
                u32::try_from(v.clone())
                    .ok()
                    .or_else(|| u8::try_from(v.clone()).ok().map(u32::from))
            })
            .unwrap_or(0)
    }
    fn bytes(v: &OwnedValue) -> Vec<u8> {
        Vec::<u8>::try_from(v.clone()).unwrap_or_default()
    }
    fn device(b: &Connection) -> Option<OwnedObjectPath> {
        let all_of: Vec<OwnedObjectPath> = at(b, ROOT, "").ok()?.call("GetDevices", &()).ok()?;
        all_of
            .into_iter()
            .find(|d| all(b, d.as_str(), ".Device").is_ok_and(|p| num(&p, "DeviceType") == 2))
    }
    fn saved(b: &Connection) -> HashMap<Vec<u8>, OwnedObjectPath> {
        let get = || -> zbus::Result<Vec<OwnedObjectPath>> {
            at(b, &format!("{ROOT}/Settings"), ".Settings")?.call("ListConnections", &())
        };
        let one = |p: OwnedObjectPath| {
            let c: HashMap<String, Part> = at(b, p.as_str(), ".Settings.Connection")
                .ok()?
                .call("GetSettings", &())
                .ok()?;
            Some((bytes(c.get("802-11-wireless")?.get("ssid")?), p))
        };
        get()
            .unwrap_or_default()
            .into_iter()
            .filter_map(one)
            .collect()
    }

    pub fn look(scan: bool) -> Option<Vec<Net>> {
        let b = Connection::system().ok()?;
        let dev = device(&b)?;
        let wireless = at(&b, dev.as_str(), ".Device.Wireless").ok()?;
        if scan {
            // It may just have done so, or the radio is off.
            let _ = wireless.call::<_, _, ()>("RequestScan", &(HashMap::<&str, Value>::new(),));
        }
        let points: Vec<OwnedObjectPath> = wireless.call("GetAllAccessPoints", &()).ok()?;
        let active: OwnedObjectPath = wireless.get_property("ActiveAccessPoint").ok()?;
        let known = saved(&b);
        let one = |p: OwnedObjectPath| {
            let a = all(&b, p.as_str(), ".AccessPoint").ok()?; // may have gone out of range meanwhile
            let raw = bytes(a.get("Ssid")?);
            Some(Net {
                kind: kind(num(&a, "Flags"), num(&a, "WpaFlags"), num(&a, "RsnFlags")),
                strength: num(&a, "Strength") as u8,
                active: p == active,
                known: known.contains_key(&raw),
                raw,
                path: p.to_string(),
            })
        };
        Some(merge(points.into_iter().filter_map(one).collect()))
    }

    fn denied(e: &zbus::Error) -> bool {
        matches!(e, zbus::Error::MethodError(n, ..) if n.contains("PermissionDenied"))
    }
    fn add(
        b: &Connection,
        dev: &OwnedObjectPath,
        n: &Net,
        password: &str,
        user: &str,
    ) -> zbus::Result<(OwnedObjectPath, OwnedObjectPath)> {
        let mut first: HashMap<&str, Value> =
            HashMap::from([("id", n.name().into()), ("type", "802-11-wireless".into())]);
        if !user.is_empty() {
            first.insert("permissions", vec![format!("user:{user}:")].into());
        }
        let mut c = HashMap::from([
            ("connection", first),
            (
                "802-11-wireless",
                HashMap::from([("ssid", Value::from(n.raw.clone()))]),
            ),
        ]);
        if n.kind != Kind::Open {
            c.insert(
                "802-11-wireless-security",
                HashMap::from([
                    (
                        "key-mgmt",
                        if n.kind == Kind::Sae {
                            "sae"
                        } else {
                            "wpa-psk"
                        }
                        .into(),
                    ),
                    ("psk", password.into()),
                ]),
            );
        }
        at(b, ROOT, "")?.call(
            "AddAndActivateConnection",
            &(c, dev, ObjectPath::try_from(n.path.as_str())?),
        )
    }

    /// Waits until it is connected or not. Without a password a known network uses the one it has.
    pub fn join(n: &Net, password: &str) -> Result<(), String> {
        let b = Connection::system().map_err(|_| "Wi-Fi is not available")?;
        let dev = device(&b).ok_or("Wi-Fi is not available")?;
        let known = saved(&b).remove(&n.raw).filter(|_| password.is_empty());
        let r = match &known {
            Some(p) => at(&b, ROOT, "")
                .and_then(|m| {
                    m.call(
                        "ActivateConnection",
                        &(p, &dev, ObjectPath::try_from(n.path.as_str())?),
                    )
                })
                .map(|a: OwnedObjectPath| (None, a)),
            None => add(&b, &dev, n, password, "")
                .or_else(|e| {
                    if denied(&e) {
                        add(
                            &b,
                            &dev,
                            n,
                            password,
                            &crate::users::lock::user().unwrap_or_default(),
                        )
                    } else {
                        Err(e)
                    }
                }) // theirs alone, which needs fewer rights
                .map(|(new, a)| (Some(new), a)),
        };
        let (new, active) = r.map_err(|e| {
            if denied(&e) {
                "You may not change networks"
            } else if format!("{e:?}").contains("Unknown") {
                "That network is out of range"
            } else {
                "Couldn't connect"
            }
        })?;
        for _ in 0..90 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            // It is thrown away when it fails.
            match all(&b, active.as_str(), ".Connection.Active").map_or(4, |p| num(&p, "State")) {
                2 => return Ok(()),
                4 => break,
                _ => {}
            }
        }
        if let Some(new) = new {
            // A wrong password must not be tried again and again.
            let _ = at(&b, new.as_str(), ".Settings.Connection")
                .and_then(|p| p.call::<_, _, ()>("Delete", &()));
        }
        Err(if n.kind == Kind::Open {
            "Couldn't connect"
        } else {
            "Couldn't connect. Check the password"
        }
        .into())
    }

    pub fn forget(n: &Net) -> Result<(), String> {
        let b = Connection::system().map_err(|e| e.to_string())?;
        let Some(p) = saved(&b).remove(&n.raw) else {
            return Ok(());
        };
        at(&b, p.as_str(), ".Settings.Connection")
            .and_then(|p| p.call::<_, _, ()>("Delete", &()))
            .map_err(|e| {
                if denied(&e) {
                    "You may not change networks".into()
                } else {
                    e.to_string()
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_entry_per_network() {
        let n = |name: &str, strength, active, known| Net {
            raw: name.into(),
            kind: Kind::Psk,
            strength,
            active,
            known,
            path: String::new(),
        };
        let l = merge(vec![
            n("b", 90, false, false),
            n("a", 20, false, true),
            n("a", 80, false, true),
            n("c", 10, true, true),
            n("c", 99, false, true),
            n("\0", 99, false, false),
        ]);
        let got: Vec<_> = l.iter().map(|n| (n.name(), n.bars())).collect();
        assert_eq!(got, [("c".into(), 1), ("a".into(), 4), ("b".into(), 4)]);
        assert_eq!(
            [
                kind(0, 0, 0),
                kind(1, 0, 0),
                kind(1, 0x100, 0x400),
                kind(1, 0, 0x400),
                kind(0, 0, 0x800),
                kind(1, 0, 0x200)
            ],
            [
                Kind::Open,
                Kind::Other,
                Kind::Psk,
                Kind::Sae,
                Kind::Open,
                Kind::Other
            ]
        );
    }
}
