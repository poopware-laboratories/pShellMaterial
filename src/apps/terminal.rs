// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Terminal app's engine, Poopterm: installing and updating it without root.
//!
//! Every version gets its own folder and `current` points at one of them. So an update only takes effect once
//! the new build has started, and can be undone. Downloads go through `curl`, which every distribution has.

use crate::native::{Item, storage};
use crate::services::about::run;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const REPO: &str = "poopware-laboratories/poopterm";

#[derive(Clone, Debug, Default)]
pub struct State {
    pub version: String,
    /// We installed it and can update it.
    pub ours: bool,
    pub before: String,
    pub error: String,
}

fn root() -> PathBuf {
    storage::xdg("XDG_DATA_HOME", ".local/share").join("pshellmaterial/poopterm")
}
fn parts(v: &str) -> Vec<u32> {
    v.trim_start_matches('v')
        .split('.')
        .filter_map(|p| p.parse().ok())
        .collect()
}
fn is_version(v: &str) -> bool {
    v.split('.').count() == 3
        && v.split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}
fn version(binary: &Path) -> String {
    run(&[&binary.to_string_lossy(), "--version"])
        .split_whitespace()
        .map(|w| w.trim_start_matches('v'))
        .find(|w| is_version(w))
        .unwrap_or_default()
        .to_owned()
}
fn versions() -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(root())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("bin/poopterm").exists())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| is_version(n))
        .collect();
    all.sort_by_key(|v| parts(v));
    all
}

pub fn state() -> State {
    if root().join("current/bin/poopterm").exists() {
        let now = std::fs::read_link(root().join("current"))
            .map(|l| l.to_string_lossy().into_owned())
            .unwrap_or_default();
        let before = versions()
            .into_iter()
            .rfind(|v| parts(v) < parts(&now))
            .unwrap_or_default();
        return State {
            version: now,
            ours: true,
            before,
            error: String::new(),
        };
    }
    State {
        version: version(Path::new("poopterm")),
        ..State::default()
    }
}

impl State {
    pub fn view(&self, body: &mut Vec<Item>, kind: u16, busy: bool) {
        body.push(Item::Head("Poopterm".into()));
        let sub = match (self.version.as_str(), self.ours) {
            ("", _) => "Not installed".to_owned(),
            (v, true) => format!("Version {v}"),
            (v, false) => format!("Version {v}, from your system's packages"),
        };
        body.push(Item::info("terminal", "Terminal app", sub));
        if busy {
            return;
        }
        if self.ours || self.version.is_empty() {
            body.push(Item::row(
                "download",
                if self.version.is_empty() {
                    "Install"
                } else {
                    "Look for an update"
                },
                "From its releases on GitHub",
                (kind, 0),
            ));
        }
        if !self.before.is_empty() {
            body.push(Item::row(
                "replay",
                format!("Go back to {}", self.before),
                "",
                (kind, 1),
            ));
        }
    }
}

fn curl(args: &[&str]) -> Result<String, String> {
    let o = Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--max-time",
            "600",
            "-A",
            "updater",
        ])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "This needs curl")?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    } else {
        Err("Couldn't reach GitHub".into())
    }
}

/// Whether the system's C library is musl: a program built for glibc can't start there.
fn musl() -> bool {
    std::fs::read_dir("/lib")
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("ld-musl-"))
}

/// Gets the newest version, unless it is there already.
pub fn install() -> Result<(), String> {
    if musl() {
        return Err(
            "Poopterm's downloads are for systems with glibc, and this one has musl (Alpine, postmarketOS). \
             Install the package from the pShellMaterial release instead: sudo apk add --allow-untrusted ./poopterm-*.apk"
                .into(),
        );
    }
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "arm" => "armhf",
        a => a,
    };
    // The newest release with a package for this processor: not every release has one for each.
    let list: serde_json::Value = serde_json::from_str(&curl(&[&format!(
        "https://api.github.com/repos/{REPO}/releases?per_page=20"
    )])?)
    .map_err(|_| "GitHub answered something unexpected")?;
    let mut found = None;
    for r in list.as_array().into_iter().flatten() {
        if r["draft"].as_bool() == Some(true) || r["prerelease"].as_bool() == Some(true) {
            continue;
        }
        let Some(new) = r["tag_name"]
            .as_str()
            .and_then(|t| t.strip_prefix('v'))
            .filter(|v| is_version(v))
        else {
            continue;
        };
        let asset = r["assets"].as_array().into_iter().flatten().find(|a| {
            a["name"]
                .as_str()
                .is_some_and(|n| n.ends_with(&format!("_{arch}.deb")))
        });
        if let Some(a) = asset {
            found = Some((new.to_owned(), a.clone()));
            break;
        }
    }
    let (new, asset) = found.ok_or(format!(
        "Poopterm has no release for this processor ({arch}) yet. A package from your system works too"
    ))?;
    let new = new.as_str();
    let now = state();
    if now.ours && parts(&now.version) >= parts(new) {
        return Err("This is the newest version".into());
    }
    let want = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or("The release has no checksum, so it was not installed")?;
    let url = asset["browser_download_url"]
        .as_str()
        .filter(|u| u.starts_with(&format!("https://github.com/{REPO}/")))
        .ok_or("The release has an unexpected address")?;

    let tmp = root().join(".new");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let done = (|| {
        let deb = tmp.join("poopterm.deb").to_string_lossy().into_owned();
        curl(&["-o", &deb, url])?;
        if run(&["sha256sum", &deb]).split_whitespace().next() != Some(want) {
            return Err("The download does not match its checksum".into());
        }
        unpack(Path::new(&deb), &tmp.join("deb"))?;
        let got = version(&tmp.join("deb/usr/bin/poopterm"));
        if got != new {
            return Err(format!(
                "The new version did not start: it said {}",
                if got.is_empty() { "nothing" } else { &got }
            ));
        }
        let to = root().join(new);
        let _ = std::fs::remove_dir_all(&to);
        std::fs::rename(tmp.join("deb/usr"), to).map_err(|e| e.to_string())?;
        switch(new).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    done
}

/// Unpacks a Debian package's files: with dpkg-deb where there is one, otherwise by reading its ar
/// archive here and handing the files' tarball to tar, which every system has.
fn unpack(deb: &Path, out: &Path) -> Result<(), String> {
    let ok = |c: &mut Command| c.status().is_ok_and(|s| s.success());
    if ok(Command::new("dpkg-deb")
        .arg("-x")
        .arg(deb)
        .arg(out)
        .stderr(Stdio::null()))
    {
        return Ok(());
    }
    let bad = || "The package couldn't be opened".to_string();
    let data = std::fs::read(deb).map_err(|e| e.to_string())?;
    let mut at = 8;
    if !data.starts_with(b"!<arch>\n") {
        return Err(bad());
    }
    while at + 60 <= data.len() {
        let head = &data[at..at + 60];
        let name = String::from_utf8_lossy(&head[..16])
            .trim()
            .trim_end_matches('/')
            .to_owned();
        let size: usize = String::from_utf8_lossy(&head[48..58])
            .trim()
            .parse()
            .map_err(|_| bad())?;
        let body = data.get(at + 60..at + 60 + size).ok_or_else(bad)?;
        if name.starts_with("data.tar") {
            let tar = out.with_file_name(&name);
            std::fs::write(&tar, body).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
            let done = ok(Command::new("tar").arg("-xf").arg(&tar).arg("-C").arg(out));
            let _ = std::fs::remove_file(&tar);
            return if done { Ok(()) } else { Err(bad()) };
        }
        at += 60 + size + size % 2;
    }
    Err(bad())
}

pub fn rollback() -> Result<(), String> {
    let v = state().before;
    if v.is_empty() {
        Err("There is no older version".into())
    } else {
        switch(&v).map_err(|e| e.to_string())
    }
}

fn switch(v: &str) -> std::io::Result<()> {
    let root = root();
    let new = root.join("current.new");
    let _ = std::fs::remove_file(&new);
    std::os::unix::fs::symlink(v, &new)?;
    std::fs::rename(new, root.join("current"))?; // at once: the launcher never points at nothing
    let all = versions();
    for old in &all[..all.len().saturating_sub(2)] {
        if old != v {
            std::fs::remove_dir_all(root.join(old))?;
        }
    }
    let here = root.join("current");
    let text = std::fs::read_to_string(here.join("share/applications/poopterm.desktop"))?;
    let line = |l: &str| match l.split_once('=') {
        Some((k @ ("Exec" | "TryExec"), c)) => {
            let rest = c
                .split_once(' ')
                .map(|r| format!(" {}", r.1))
                .unwrap_or_default();
            format!("{k}={}{rest}", here.join("bin/poopterm").display())
        }
        Some(("Icon", _)) => format!(
            "Icon={}",
            here.join("share/icons/hicolor/512x512/apps/poopterm.png")
                .display()
        ),
        _ => l.to_owned(),
    };
    let to = storage::xdg("XDG_DATA_HOME", ".local/share").join("applications/poopterm.desktop");
    crate::native::write(
        &to,
        (text.lines().map(line).collect::<Vec<_>>().join("\n") + "\n").as_bytes(),
    )
}

/// The settings the Terminal app runs with. The user's own Poopterm settings are left alone.
pub fn config(state: &Path) -> PathBuf {
    state.join("terminal.toml")
}
pub fn configure(
    cfg: &crate::config::Config,
    t: &crate::draw::theme::Theme,
) -> std::io::Result<()> {
    let mut out = String::from("# Written by the shell. Change these in Settings > Terminal.\n");
    if cfg.on("termColors") {
        out += "theme = \"custom\"\n";
        for (k, c) in colours(t) {
            out += &format!("{k} = \"#{c:06x}\"\n");
        }
    }
    out += &format!(
        "font_size = {}\npadding = 6\ntouch_ui = \"on\"\nrestore_sessions = false\n",
        cfg.num("termSize")
    );
    for k in [
        "show_tabs",
        "show_new_tab_button",
        "show_settings_button",
        "show_bottom_bar",
    ] {
        out += &format!("{k} = false\n");
    }
    // What a phone has no use for, or the shell does itself. A key that doesn't exist turns a shortcut off.
    for k in [
        "new_tab",
        "close_tab",
        "next_tab",
        "previous_tab",
        "command_palette",
        "cycle_theme",
        "quick_select",
        "split_right",
        "split_down",
        "focus_pane_left",
        "focus_pane_right",
        "focus_pane_up",
        "focus_pane_down",
        "next_pane",
        "previous_pane",
    ] {
        out += &format!("shortcut_{k} = \"none\"\n");
    }
    let file = config(cfg.dir());
    if std::fs::read_to_string(&file).is_ok_and(|t| t == out) {
        Ok(())
    } else {
        crate::native::write(&file, out.as_bytes())
    }
}

/// The shell's colours for a terminal: familiar hues that lean towards the accent.
fn colours(t: &crate::draw::theme::Theme) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = [
        ("foreground", t.text),
        ("background", t.surface),
        ("border", t.outline),
    ]
    .into_iter()
    .map(|(k, c)| (k.to_owned(), c))
    .collect();
    let accent = crate::draw::theme::hue(t.primary);
    for (bright, tone) in [
        (0, if t.dark { 78.0 } else { 42.0 }),
        (8, if t.dark { 88.0 } else { 35.0 }),
    ] {
        for (i, h) in [25.0, 145.0, 90.0, 265.0, 330.0, 200.0]
            .into_iter()
            .enumerate()
        {
            let d = (accent - h + 540.0).rem_euclid(360.0) - 180.0;
            out.push((
                format!("color{}", bright + 1 + i),
                crate::draw::theme::colour(
                    (h + (d * 0.25).clamp(-12.0, 12.0)).rem_euclid(360.0),
                    48.0,
                    tone,
                ),
            ));
        }
    }
    out.extend(
        [
            (0, if t.dark { t.container_highest } else { t.text }),
            (7, t.text_dim),
            (8, t.outline),
            (15, t.text),
        ]
        .map(|(i, c)| (format!("color{i}"), c)),
    );
    out
}

#[cfg(test)]
#[test]
fn versions_compare_as_numbers() {
    assert!(
        parts("v0.10.2") > parts("0.9.9")
            && is_version("1.2.3")
            && !is_version("1.2")
            && !is_version("1.2.x")
    );
}

#[test]
fn packages_open_without_dpkg() {
    let dir = std::env::temp_dir().join(format!("pshell-deb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("tree/usr/bin")).unwrap();
    std::fs::write(dir.join("tree/usr/bin/poopterm"), "hi").unwrap();
    let tar = dir.join("data.tar");
    assert!(
        Command::new("tar")
            .arg("-cf")
            .arg(&tar)
            .arg("-C")
            .arg(dir.join("tree"))
            .arg("usr")
            .status()
            .unwrap()
            .success()
    );
    let tar = std::fs::read(&tar).unwrap();
    let member = |name: &str, body: &[u8]| {
        let mut m = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            name,
            0,
            0,
            0,
            100644,
            body.len()
        )
        .into_bytes();
        m.extend_from_slice(body);
        if body.len() % 2 == 1 {
            m.push(b'\n');
        }
        m
    };
    let mut deb = b"!<arch>\n".to_vec();
    deb.extend(member("debian-binary", b"2.0\n"));
    deb.extend(member("control.tar", b"x"));
    deb.extend(member("data.tar", &tar));
    std::fs::write(dir.join("p.deb"), deb).unwrap();
    unpack(&dir.join("p.deb"), &dir.join("out")).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("out/usr/bin/poopterm")).unwrap(),
        "hi"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
