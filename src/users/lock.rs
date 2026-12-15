// SPDX-License-Identifier: AGPL-3.0-or-later
//! Checking who is at the screen: a PIN of the shell's own, or the account's password.
//!
//! lock.json says which is on, holds the PIN's hash and counts wrong tries. It is apart from settings.json, so
//! resetting the settings doesn't remove the lock.

use serde_json::{Map, Value, json};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FREE_TRIES: i64 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Method {
    Swipe,
    Pin,
    Password,
}
impl Method {
    fn name(self) -> &'static str {
        ["swipe", "pin", "password"][self as usize]
    }
}

#[derive(Clone)]
pub struct Vault {
    file: PathBuf,
    d: Map<String, Value>,
    clock: fn() -> f64,
    check: fn(&str) -> bool,
}

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}
fn hash(secret: &str, salt: &[u8]) -> Option<[u8; 64]> {
    let mut out = [0; 64];
    scrypt::scrypt(
        secret.as_bytes(),
        salt,
        &scrypt::Params::new(15, 8, 1, 64).ok()?,
        &mut out,
    )
    .ok()?;
    Some(out)
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(s: &str) -> Option<Vec<u8>> {
    (s.len() % 2 == 0 && s.is_ascii()).then(|| {
        (0..s.len() / 2)
            .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok())
            .collect()
    })?
}
/// Takes as long wherever they differ.
fn equal(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && std::hint::black_box(a.iter().zip(b).fold(0, |d, (a, b)| d | (a ^ b))) == 0
}

impl Vault {
    pub fn load(state: &Path) -> Vault {
        Vault::with(state.join("lock.json"), now, password)
    }
    fn with(file: PathBuf, clock: fn() -> f64, check: fn(&str) -> bool) -> Vault {
        let d = match std::fs::read(&file) {
            Ok(t) => serde_json::from_slice(&t).ok(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Map::new()),
            Err(_) => None,
        };
        // What can't be read stays locked.
        let d = d.unwrap_or_else(|| Map::from_iter([("method".to_owned(), json!("password"))]));
        Vault {
            file,
            d,
            clock,
            check,
        }
    }

    pub fn method(&self) -> Method {
        match self.d.get("method").map(|m| m.as_str()) {
            None | Some(Some("swipe")) => Method::Swipe,
            Some(Some("pin")) => Method::Pin,
            _ => Method::Password,
        }
    }
    pub fn secure(&self) -> bool {
        self.method() != Method::Swipe
    }
    fn fails(&self) -> i64 {
        self.d.get("fails").and_then(Value::as_i64).unwrap_or(0)
    }
    fn penalty(&self) -> f64 {
        let n = self.fails() - FREE_TRIES;
        if n < 0 {
            0.0
        } else {
            3600f64.min(30.0 * 2f64.powi(n.min(20) as i32))
        }
    }
    /// Seconds until another try is allowed.
    pub fn wait(&self) -> i64 {
        let left = self.d.get("until").and_then(Value::as_f64).unwrap_or(0.0) - (self.clock)();
        // A clock that was set back must not lock anybody out for longer than the penalty.
        if left > 0.0 {
            left.min(self.penalty()).ceil() as i64
        } else {
            0
        }
    }
    fn save(&self) -> std::io::Result<()> {
        crate::native::write_private(
            &self.file,
            Value::Object(self.d.clone()).to_string().as_bytes(),
        )
    }

    /// `account`: the account's password, even when there is a PIN. For a forgotten PIN.
    /// Slow on purpose: call it on a thread.
    pub fn verify(&mut self, secret: &str, account: bool) -> bool {
        if !self.secure() {
            return true;
        }
        if self.wait() > 0 || secret.is_empty() {
            return false;
        }
        // Counted before the check, so that cutting the power meanwhile gains nothing.
        self.d.insert("fails".into(), json!(self.fails() + 1));
        self.d
            .insert("until".into(), json!((self.clock)() + self.penalty()));
        if let Err(e) = self.save() {
            eprintln!("lock: {e}");
        }
        let good = if self.method() == Method::Pin && !account {
            let part = |k: &str| self.d.get(k).and_then(Value::as_str).and_then(unhex);
            part("salt")
                .zip(part("hash"))
                .is_some_and(|(salt, want)| hash(secret, &salt).is_some_and(|h| equal(&h, &want)))
        } else {
            (self.check)(secret)
        };
        if good {
            self.d.insert("fails".into(), json!(0));
            self.d.insert("until".into(), json!(0));
            let _ = self.save();
        }
        good
    }

    /// `fresh` is the new PIN, or the account's password. The error is a sentence for the user.
    pub fn change(&mut self, current: &str, to: Method, fresh: &str) -> Result<(), String> {
        if to == Method::Pin
            && !((4..=16).contains(&fresh.len()) && fresh.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err("Use 4 to 16 digits".into());
        }
        if self.secure() && !self.verify(current, false) {
            return Err(match self.wait() {
                0 => match self.method() {
                    Method::Pin => "That isn't your current PIN".into(),
                    _ => "That isn't your current password".into(),
                },
                s => format!("Try again in {s} seconds"),
            });
        }
        // Shows that the password works here before anybody depends on it.
        if to == Method::Password && !(self.check)(fresh) {
            return Err("That is not your account password".into());
        }
        let mut d = Map::from_iter([("method".to_owned(), json!(to.name()))]);
        if to == Method::Pin {
            let mut salt = [0; 16];
            let h = std::fs::File::open("/dev/urandom")
                .and_then(|mut f| f.read_exact(&mut salt))
                .ok()
                .and_then(|_| hash(fresh, &salt))
                .ok_or("The PIN couldn't be set")?;
            d.insert("salt".into(), json!(hex(&salt)));
            d.insert("hash".into(), json!(hex(&h)));
        }
        let old = std::mem::replace(&mut self.d, d);
        self.save().map_err(|e| {
            self.d = old;
            format!("Couldn't save: {e}")
        })
    }
}

pub fn user() -> Option<String> {
    // SAFETY: the entry belongs to the C library and is copied before anything else can ask for one.
    unsafe {
        let p = libc::getpwuid(libc::getuid());
        (!p.is_null())
            .then(|| {
                std::ffi::CStr::from_ptr((*p).pw_name)
                    .to_str()
                    .ok()
                    .map(String::from)
            })
            .flatten()
    }
}

/// Asks the helper that PAM itself uses, which may read the password file: it only checks the user who runs it.
/// This file has no C library and so can't load PAM.
fn password(secret: &str) -> bool {
    if secret.contains('\0') {
        return false;
    }
    let Some(helper) = [
        "/usr/sbin/unix_chkpwd",
        "/sbin/unix_chkpwd",
        "/usr/bin/unix_chkpwd",
        "/run/wrappers/bin/unix_chkpwd",
    ]
    .into_iter()
    .find(|p| Path::new(p).exists()) else {
        eprintln!("no unix_chkpwd: passwords can't be checked");
        return false;
    };
    let Some(user) = user() else { return false };
    let Ok(mut c) = Command::new(helper)
        .args([&user, "nonull"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let sent = c.stdin.take().is_some_and(|mut i| {
        i.write_all(secret.as_bytes())
            .and_then(|_| i.write_all(&[0]))
            .is_ok()
    });
    c.wait().is_ok_and(|s| s.success()) && sent
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering::Relaxed};

    static NOW: AtomicI64 = AtomicI64::new(1_000_000);

    #[test]
    fn pins_and_penalties() {
        let f = std::env::temp_dir().join(format!("pshell-lock-{}/lock.json", std::process::id()));
        let load = || Vault::with(f.clone(), || NOW.load(Relaxed) as f64, |p| p == "secret");
        let mut v = load();
        assert!(!v.secure() && v.verify("", false));
        assert!(
            v.change("", Method::Pin, "12a4").is_err() && v.change("", Method::Pin, "123").is_err()
        );
        assert!(v.change("", Method::Password, "wrong").is_err() && !v.secure());
        v.change("", Method::Pin, "1234").unwrap();
        assert!(
            load().method() == Method::Pin
                && !std::fs::read_to_string(&f).unwrap().contains("1234")
        );
        assert!(v.verify("1234", false) && v.verify("secret", true) && !v.verify("1234", true));
        assert!(v.change("9999", Method::Swipe, "").is_err() && v.secure());
        for _ in 0..4 {
            v = load(); // starting again doesn't forget the tries
            assert!(!v.verify("0000", false));
        }
        assert_eq!(v.wait(), 30);
        assert!(
            !v.verify("1234", false),
            "not even the right one while waiting"
        );
        NOW.fetch_add(30, Relaxed);
        assert!(!v.verify("0000", false));
        assert_eq!(v.wait(), 60);
        NOW.fetch_sub(100_000, Relaxed);
        assert_eq!(v.wait(), 60, "a clock set back doesn't lock anybody out");
        NOW.fetch_add(100_060, Relaxed);
        v.change("1234", Method::Password, "secret").unwrap();
        assert!(v.verify("secret", false) && v.wait() == 0);
        std::fs::write(&f, "{").unwrap();
        assert!(load().method() == Method::Password);
        // As the Python shell wrote it: hashlib.scrypt(b"2468", salt=bytes(16), n=2**15, r=8, p=1).
        std::fs::write(&f, r#"{"method": "pin", "salt": "00000000000000000000000000000000", "hash": "65ecba23769e388b409660c097c58f8765af78a3dd9b3682a76c3ee519820deb2dbb2ea7d20e29316229334d1d51bed5db1ebd571f00e609e659e192e139efb2"}"#).unwrap();
        assert!(load().verify("2468", false) && !load().verify("2469", false));
        std::fs::remove_dir_all(f.parent().unwrap()).unwrap();
    }
}
