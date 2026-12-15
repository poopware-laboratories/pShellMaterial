// SPDX-License-Identifier: AGPL-3.0-or-later
//! Logging in through greetd, the service that starts our login screen.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;

fn ask(s: &mut UnixStream, msg: Value) -> Result<Value, String> {
    let mut go = || -> std::io::Result<Value> {
        let data = msg.to_string();
        s.write_all(&(data.len() as u32).to_ne_bytes())?;
        s.write_all(data.as_bytes())?;
        let mut n = [0; 4];
        s.read_exact(&mut n)?;
        let mut all = vec![0; (u32::from_ne_bytes(n) as usize).min(1 << 20)];
        s.read_exact(&mut all)?;
        Ok(serde_json::from_slice(&all)?)
    };
    go().map_err(|e| format!("The login service failed: {e}"))
}

/// The session starts once the login screen ends.
pub fn login(user: &str, secret: &str, cmd: &[&str]) -> Result<(), String> {
    let path = std::env::var("GREETD_SOCK").map_err(|_| "Not started by greetd")?;
    let s = UnixStream::connect(path).map_err(|e| format!("No login service: {e}"))?;
    talk(s, user, secret, cmd)
}
fn talk(mut s: UnixStream, user: &str, secret: &str, cmd: &[&str]) -> Result<(), String> {
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(60)));
    let is = |r: &Value, t: &str| r["type"] == t;
    let mut r = ask(&mut s, json!({"type": "create_session", "username": user}))?;
    for _ in 0..20 {
        if !is(&r, "auth_message") {
            break;
        }
        let wanted = matches!(r["auth_message_type"].as_str(), Some("secret" | "visible"));
        r = ask(
            &mut s,
            json!({"type": "post_auth_message_response", "response": wanted.then_some(secret)}),
        )?;
    }
    if is(&r, "success") {
        r = ask(
            &mut s,
            json!({"type": "start_session", "cmd": cmd, "env": []}),
        )?;
    }
    if is(&r, "success") {
        return Ok(());
    }
    let _ = ask(&mut s, json!({"type": "cancel_session"}));
    Err(if r["error_type"] == "auth_error" {
        "Wrong password. Try again."
    } else {
        r["description"].as_str().unwrap_or("Couldn't log in")
    }
    .into())
}

#[cfg(test)]
#[test]
fn logging_in() {
    let serve = |mut s: UnixStream| {
        let mut seen = vec![];
        loop {
            let mut n = [0; 4];
            if s.read_exact(&mut n).is_err() {
                return seen;
            }
            let mut all = vec![0; u32::from_ne_bytes(n) as usize];
            s.read_exact(&mut all).unwrap();
            let m: Value = serde_json::from_slice(&all).unwrap();
            let r = match m["type"].as_str().unwrap() {
                "create_session" => json!({"type": "auth_message", "auth_message_type": "info", "auth_message": "Hello"}),
                "post_auth_message_response" if m["response"].is_null() => json!({"type": "auth_message", "auth_message_type": "secret", "auth_message": "Password:"}),
                "post_auth_message_response" if m["response"] != "right" => json!({"type": "error", "error_type": "auth_error", "description": "x"}),
                _ => json!({"type": "success"}),
            }
            .to_string();
            s.write_all(&(r.len() as u32).to_ne_bytes()).unwrap();
            s.write_all(r.as_bytes()).unwrap();
            seen.push(m["type"].as_str().unwrap().to_owned());
        }
    };
    for (word, end) in [("right", "start_session"), ("wrong", "cancel_session")] {
        let (a, b) = UnixStream::pair().unwrap();
        let t = std::thread::spawn(move || serve(b));
        let r = talk(a, "ann", word, &["pshellmaterial-session"]);
        assert_eq!(r.is_ok(), word == "right");
        assert_eq!(t.join().unwrap().last().unwrap(), end);
    }
}
