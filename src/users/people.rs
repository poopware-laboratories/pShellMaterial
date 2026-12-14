// SPDX-License-Identifier: AGPL-3.0-or-later
//! Accounts on this device.

use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    pub full: String,
    pub me: bool,
}

/// People's accounts: not system ones, and able to log in.
pub fn everyone() -> Vec<Person> {
    read(
        &std::fs::read_to_string("/etc/passwd").unwrap_or_default(),
        crate::users::lock::user().as_deref().unwrap_or(""),
    )
}
fn read(passwd: &str, me: &str) -> Vec<Person> {
    let one = |l: &str| {
        let f: Vec<&str> = l.split(':').collect();
        let [name, _, uid, _, about, _, shell] = f[..] else {
            return None;
        };
        let uid: u32 = uid.parse().ok()?;
        if !(1000..60000).contains(&uid) || shell.ends_with("nologin") || shell.ends_with("false") {
            return None;
        }
        let full = about
            .split(',')
            .next()
            .filter(|f| !f.is_empty())
            .map_or_else(|| name[..1].to_uppercase() + &name[1..], String::from);
        Some(Person {
            name: name.into(),
            full,
            me: name == me,
        })
    };
    let mut all: Vec<Person> = passwd.lines().filter_map(one).collect();
    all.sort_by_key(|p| (!p.me, p.full.to_lowercase()));
    all
}

/// Runs a command as root with sudo. The password goes through a pipe, never the command line.
fn root(password: &str, argv: &[&str], input: &str) -> Result<(), String> {
    let mut c = Command::new("sudo")
        .args(["-S", "-k", "-p", "", "--"])
        .args(argv)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "Managing users needs sudo")?;
    if let Some(mut i) = c.stdin.take() {
        let _ = i.write_all(format!("{password}\n{input}").as_bytes());
    }
    let o = c.wait_with_output().map_err(|e| e.to_string())?;
    if o.status.success() {
        return Ok(());
    }
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    if e.contains("incorrect password") || e.contains("no password") {
        return Err("That is not your password".into());
    }
    Err(e.trim().lines().last().unwrap_or("It did not work").into())
}

/// A login name made of a person's name.
pub fn login(full: &str) -> String {
    let plain = |c: char| match c {
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        c => c,
    };
    full.to_lowercase()
        .chars()
        .map(plain)
        .filter(char::is_ascii_alphanumeric)
        .skip_while(char::is_ascii_digit)
        .take(30)
        .collect()
}

pub fn add(mine: &str, name: &str, full: &str, password: &str) -> Result<(), String> {
    if !name.starts_with(|c: char| c.is_ascii_lowercase())
        || name.len() > 31
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b))
    {
        return Err(
            "Start the login name with a letter; use small letters, digits, - and _".into(),
        );
    }
    if std::fs::read_to_string("/etc/passwd")
        .unwrap_or_default()
        .lines()
        .any(|l| l.split(':').next() == Some(name))
    {
        return Err("That login name is taken".into());
    }
    if password.chars().count() < 4 || password.contains(['\n', '\0']) {
        return Err("Use a password of at least 4 characters".into());
    }
    let full = full.replace([':', ',', '\n', '\0'], " ");
    root(
        mine,
        &[
            "useradd",
            "--create-home",
            "--shell",
            "/bin/bash",
            "--comment",
            full.trim(),
            name,
        ],
        "",
    )?;
    // sudo may need no password, and then its first line would reach chpasswd: only the right line may.
    let set =
        r#"while IFS= read -r l; do case $l in "$1":*) printf "%s\n" "$l";; esac; done | chpasswd"#;
    root(
        mine,
        &["sh", "-c", set, "sh", name],
        &format!("{name}:{password}\n"),
    )
    .inspect_err(|_| {
        let _ = root(mine, &["userdel", "--remove", name], "");
    })
}

/// Deletes the account and its files.
pub fn remove(mine: &str, name: &str) -> Result<(), String> {
    if !everyone().iter().any(|p| p.name == name && !p.me) {
        return Err("That user can't be removed here".into());
    }
    root(mine, &["userdel", "--remove", name], "")
}

#[cfg(test)]
#[test]
fn people_not_services() {
    let l = read(
        "root:x:0:0:root:/root:/bin/bash\nbo:x:1001:1001:,,,:/home/bo:/bin/sh\nann:x:1000:1000:Ann Lee,,,:/home/ann:/bin/bash\nwww:x:1002:1:w:/:/usr/sbin/nologin\n",
        "bo",
    );
    assert_eq!(
        l.iter()
            .map(|p| (p.full.as_str(), p.me))
            .collect::<Vec<_>>(),
        [("Bo", true), ("Ann Lee", false)]
    );
    assert_eq!(login("2 Zoë Müller"), "zoemuller");
}
