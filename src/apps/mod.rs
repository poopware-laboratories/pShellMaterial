// SPDX-License-Identifier: AGPL-3.0-or-later
//! The bundled apps and the installed `.desktop` entries.

pub mod terminal;
pub mod theming;
pub mod waydroid;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub glyph: String,
    /// The plate behind the glyph; none for apps that bring their own icon.
    pub color: Option<u32>,
    pub argv: Vec<String>,
    pub env: Vec<(&'static str, String)>,
}

const BUNDLED: [(&str, &str, &str, u32); 11] = [
    ("calendar", "Calendar", "event", 0x1a73e8),
    ("calculator", "Calculator", "calculate", 0x3c7d3f),
    ("clock", "Clock", "schedule", 0x3f51b5),
    ("files", "Files", "folder", 0x1a73e8),
    ("gallery", "Gallery", "image", 0x0b57d0),
    ("notes", "Notes", "notes", 0xe37400),
    ("phone", "Phone", "call", 0x188038),
    ("messages", "Messages", "chat", 0x1a73e8),
    ("music", "Music", "music_note", 0xd81b60),
    ("flick", "Flick", "video_library", 0xc4302b),
    ("settings", "Settings", "settings", 0x5f6368),
];

/// The first match wins, so the most specific come first.
const GLYPHS: &[(&str, &str)] = &[
    ("Telephony", "call"),
    ("InstantMessaging", "chat"),
    ("Chat", "chat"),
    ("Email", "mail"),
    ("WebBrowser", "language"),
    ("TerminalEmulator", "terminal"),
    ("FileManager", "folder"),
    ("Calculator", "calculate"),
    ("Clock", "schedule"),
    ("TextEditor", "notes"),
    ("Settings", "settings"),
    ("Video", "movie"),
    ("Photography", "photo_camera"),
    ("Calendar", "event"),
    ("Office", "draft"),
    ("Development", "terminal"),
    ("Accessibility", "person"),
    ("Graphics", "image"),
    ("Audio", "music_note"),
    ("Music", "music_note"),
    ("AudioVideo", "video_library"),
    ("Network", "language"),
];

/// Splits a command the way the desktop entry rules say, without the codes for files (%U and the like).
fn command(s: &str) -> Option<Vec<String>> {
    let (mut out, mut word, mut any, mut quote) = (Vec::new(), String::new(), false, None);
    let mut it = s.chars();
    while let Some(c) = it.next() {
        match (c, quote) {
            ('\\', None | Some('"')) => word.push(it.next()?),
            (c, Some(q)) if c == q => quote = None,
            ('"' | '\'', None) => (quote, any) = (Some(c), true),
            (' ' | '\t', None) => {
                if any || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                any = false;
            }
            _ => word.push(c),
        }
    }
    if quote.is_some() {
        return None;
    }
    if any || !word.is_empty() {
        out.push(word);
    }
    out.retain(|a| !(a.len() == 2 && a.starts_with('%') && a != "%%"));
    Some(out.into_iter().map(|a| a.replace("%%", "%")).collect())
}

fn in_path(program: &str) -> bool {
    if program.starts_with('/') {
        return Path::new(program).exists();
    }
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

pub fn parse(id: &str, text: &str, lang: &str) -> Option<App> {
    let mut inside = false;
    let mut e = std::collections::HashMap::new();
    for l in text.lines().map(str::trim) {
        if l.starts_with('[') {
            inside = l == "[Desktop Entry]";
        } else if let (true, Some((k, v))) = (inside && !l.starts_with('#'), l.split_once('=')) {
            e.entry(k.trim()).or_insert(v.trim());
        }
    }
    let get = |k: &str| e.get(k).copied().unwrap_or("");
    let yes = |k: &str| get(k).eq_ignore_ascii_case("true");
    let has = |k: &str| get(k).split(';').any(|d| d == "pShellMaterial");
    if get("Type") != "Application" || yes("NoDisplay") || yes("Hidden") || yes("Terminal") {
        return None;
    }
    if (!get("OnlyShowIn").is_empty() && !has("OnlyShowIn"))
        || has("NotShowIn")
        || (!get("TryExec").is_empty() && !in_path(get("TryExec")))
    {
        return None;
    }
    let short = lang.split('_').next().unwrap_or("");
    let name = [
        format!("Name[{lang}]"),
        format!("Name[{short}]"),
        "Name".into(),
    ]
    .iter()
    .map(|k| get(k))
    .find(|n| !n.is_empty())?;
    let argv = command(get("Exec")).filter(|a| !a.is_empty())?;
    let categories: HashSet<&str> = get("Categories").split(';').collect();
    let glyph = GLYPHS
        .iter()
        .find(|(c, _)| categories.contains(c))
        .map_or("apps", |g| g.1);
    Some(App {
        id: id.into(),
        name: name.into(),
        icon: get("Icon").into(),
        glyph: glyph.into(),
        color: None,
        argv,
        env: vec![],
    })
}

fn files(dir: &Path, out: &mut Vec<PathBuf>, deep: u8) {
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path())
        .collect();
    all.sort();
    for p in all {
        if p.is_dir() && deep > 0 {
            files(&p, out, deep - 1);
        } else if p.extension().is_some_and(|x| x == "desktop") {
            out.push(p);
        }
    }
}

/// Every app, sorted by name.
pub fn all(installed: bool) -> Vec<App> {
    let mut out: Vec<App> = BUNDLED
        .iter()
        .map(|&(id, name, glyph, c)| App {
            id: id.into(),
            name: name.into(),
            glyph: glyph.into(),
            color: Some(c),
            ..App::default()
        })
        .collect();
    if installed {
        let home = std::env::var("HOME").unwrap_or_default();
        let var = |k: &str, d: String| std::env::var(k).ok().filter(|v| !v.is_empty()).unwrap_or(d);
        let mut roots = vec![var("XDG_DATA_HOME", format!("{home}/.local/share"))];
        roots.extend(
            var("XDG_DATA_DIRS", "/usr/local/share:/usr/share".into())
                .split(':')
                .map(String::from),
        );
        roots.extend([
            format!("{home}/.local/share/flatpak/exports/share"),
            "/var/lib/flatpak/exports/share".into(),
        ]);
        let lang = var("LC_MESSAGES", var("LANG", String::new()));
        let lang = lang.split('.').next().unwrap_or("");
        // An entry hides the ones with its name further down, also when it isn't shown itself.
        let mut seen: HashSet<String> = out.iter().map(|a| a.id.clone()).collect();
        for r in roots {
            let mut found = Vec::new();
            files(&Path::new(&r).join("applications"), &mut found, 3);
            for f in found {
                let id = f
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                if seen.insert(id.clone())
                    && let Some(mut a) = std::fs::read_to_string(&f)
                        .ok()
                        .and_then(|t| parse(&id, &t, lang))
                {
                    if id == "poopterm" {
                        (a.name, a.icon, a.color) =
                            ("Terminal".into(), String::new(), Some(0x37474f));
                    }
                    out.push(a);
                }
            }
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands() {
        assert_eq!(
            command(r#"sh -c "a b" %U 50%% ''"#).unwrap(),
            ["sh", "-c", "a b", "50%", ""]
        );
        assert_eq!(command(r#"x "open"#), None);
    }

    #[test]
    fn entries() {
        let e = "[Desktop Entry]\nType=Application\nName=Web\nName[pt]=Rede\nExec=web %u\nCategories=Network;WebBrowser;\n[Desktop Action new]\nName=No\nExec=no";
        let a = parse("web", e, "pt_PT").unwrap();
        assert_eq!(
            (a.name.as_str(), a.glyph.as_str(), a.argv.len()),
            ("Rede", "language", 1)
        );
        for extra in [
            "NoDisplay=true",
            "Terminal=true",
            "OnlyShowIn=KDE;",
            "TryExec=/nope",
            "NotShowIn=pShellMaterial;",
        ] {
            assert_eq!(
                parse(
                    "web",
                    &e.replace("\n[Desktop Action", &format!("\n{extra}\n[Desktop Action")),
                    ""
                ),
                None,
                "{extra}"
            );
        }
    }
}
