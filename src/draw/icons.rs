// SPDX-License-Identifier: AGPL-3.0-or-later
//! The icons of installed apps and the device's logo; glyphs and plates come from pshell-kit.

use crate::apps::App;
use crate::draw::surface::Surface;
use crate::draw::theme::Theme;
use std::path::{Path, PathBuf};

pub use pshell_kit::draw::icons::*;
macro_rules! own {
    ($($n:literal),*) => { &[$(($n, include_str!(concat!("../../data/icons/", $n, ".svg")))),*] };
}
const OWN: &[(&str, &str)] = own!(
    "calculator",
    "calendar",
    "clock",
    "files",
    "flick",
    "gallery",
    "messages",
    "music",
    "notes",
    "phone",
    "settings"
);

/// Shell controls specific to pShellMaterial live beside its app icons.
pub fn glyph(name: &str, px: i32, rgb: u32) -> Surface {
    if name == "screenshot" {
        let art = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#{rgb:06x}" d="M7 3H5a2 2 0 0 0-2 2v2h2V5h2zm10 0v2h2v2h2V5a2 2 0 0 0-2-2zM3 17v2a2 2 0 0 0 2 2h2v-2H5v-2zm16 0v2h-2v2h2a2 2 0 0 0 2-2v-2zM9 7h6a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2zm0 2v6h6V9z"/></svg>"##
        );
        return svg(art.as_bytes(), px).unwrap_or_else(|| Surface::new(px, px));
    }
    pshell_kit::draw::icons::glyph(name, px, rgb)
}

/// The project's logo for a kind of device: phone, tablet, laptop or desktop.
pub fn logo(form: &str, px: i32) -> Surface {
    let text = match form {
        "tablet" => include_str!("../../data/logos/tablet.svg"),
        "laptop" => include_str!("../../data/logos/laptop.svg"),
        "desktop" => include_str!("../../data/logos/desktop.svg"),
        _ => include_str!("../../data/logos/phone.svg"),
    };
    svg(text.as_bytes(), px).unwrap_or_else(|| Surface::new(px, px))
}

fn middle(on: &mut Surface, s: &Surface) {
    let (x, y) = ((on.w - s.w) / 2, (on.h - s.h) / 2);
    on.draw(s, s.bounds(), x, y, 1.0);
}

/// An image file, as large as fits in a square.
fn file(p: &Path, px: i32, cover: bool) -> Option<Surface> {
    if p.extension().is_some_and(|e| e == "svg") {
        return svg(&std::fs::read(p).ok()?, px);
    }
    let s = Surface::open(p)?;
    if cover {
        return Some(s.covering(px, px));
    }
    let k = px as f32 / s.w.max(s.h) as f32;
    Some(s.resized((s.w as f32 * k) as i32, (s.h as f32 * k) as i32))
}

/// Finds an icon by name in the icon themes.
fn themed(name: &str, theme: &str) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    if name.starts_with('/') {
        return Some(PathBuf::from(name)).filter(|p| p.is_file());
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let roots = [
        format!("{home}/.local/share/icons"),
        format!("{home}/.local/share/flatpak/exports/share/icons"),
        "/var/lib/flatpak/exports/share/icons".into(),
        "/usr/share/icons".into(),
    ];
    for t in [theme, "hicolor", "breeze", "Adwaita"]
        .iter()
        .filter(|t| !t.is_empty())
    {
        for r in &roots {
            let base = Path::new(r).join(t);
            if !base.is_dir() {
                continue;
            }
            for size in [
                "scalable", "256x256", "192x192", "128x128", "512x512", "96x96", "64x64", "48x48",
                "64", "48",
            ] {
                for ext in ["svg", "png"] {
                    let f = format!("{name}.{ext}");
                    if let Some(p) = [
                        base.join(size).join("apps").join(&f),
                        base.join("apps").join(size).join(&f),
                    ]
                    .into_iter()
                    .find(|p| p.is_file())
                    {
                        return Some(p);
                    }
                }
            }
        }
    }
    ["svg", "png"]
        .iter()
        .map(|e| PathBuf::from(format!("/usr/share/pixmaps/{name}.{e}")))
        .find(|p| p.is_file())
}

/// What an app's icon looks like: the same rules as the Qt shell.
pub fn face(app: &App, cfg: &crate::config::Settings, th: &Theme, px: i32) -> Surface {
    let shape = cfg.str("iconShape");
    let pick = cfg.all["icons"].get(&app.id);
    let picked = |k: &str| {
        pick.and_then(|p| p.get(k))
            .and_then(|v| v.as_str())
            .filter(|v| !v.is_empty())
    };
    let crop = cfg.on("cropIcons");
    let clipped = |s: Surface| {
        let mut out = plate(shape, px, 0);
        let (x, y) = ((px - s.w) / 2, (px - s.h) / 2);
        for (i, p) in out.px.iter_mut().enumerate() {
            let (sx, sy) = (i as i32 % px - x, i as i32 / px - y);
            let c = if s.bounds().has(sx as f32, sy as f32) {
                s.at(sx, sy)
            } else {
                0
            };
            *p = crate::draw::surface::scale(c, (*p >> 24) + (*p >> 31));
        }
        out
    };
    if let Some(s) = picked("file").and_then(|f| file(Path::new(f), px, crop)) {
        return if crop { clipped(s) } else { s };
    }
    if cfg.on("themedIcons") {
        let (back, ink) = if th.dark {
            (th.secondary_container, th.on_secondary_container)
        } else {
            (th.primary_container, th.on_primary_container)
        };
        let mut s = plate(shape, px, back);
        middle(
            &mut s,
            &glyph(picked("glyph").unwrap_or(&app.glyph), px / 2, ink),
        );
        return s;
    }
    if pick.is_none()
        && let Some(s) = OWN
            .iter()
            .find(|o| o.0 == app.id)
            .and_then(|o| svg(o.1.as_bytes(), px))
    {
        return if crop { clipped(s) } else { s };
    }
    let color = picked("color")
        .and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok())
        .or(app.color);
    if let Some(c) = color {
        let mut s = plate(shape, px, c);
        middle(
            &mut s,
            &glyph(picked("glyph").unwrap_or(&app.glyph), px / 2, 0xffffff),
        );
        return s;
    }
    let inner = if crop { px * 68 / 100 } else { px };
    let own = themed(&app.icon, cfg.str("iconTheme"))
        .and_then(|p| file(&p, inner, false))
        .unwrap_or_else(|| glyph(&app.glyph, inner, th.primary));
    if !crop {
        let mut s = Surface::new(px, px);
        middle(&mut s, &own);
        return s;
    }
    let mut s = plate(shape, px, 0xffffff);
    middle(&mut s, &own);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_we_use_exists() {
        for g in [
            "search",
            "apps",
            "palette",
            "settings",
            "info",
            "close",
            "folder",
            "add",
            "home",
            "event",
            "calculate",
            "schedule",
            "image",
            "notes",
            "call",
            "chat",
            "mail",
            "language",
            "terminal",
            "music_note",
        ] {
            assert!(path(g).is_some(), "{g}");
            assert!(glyph(g, 24, 0xffffff).px.iter().any(|&p| p != 0), "{g}");
        }
        for (n, t) in OWN {
            assert!(svg(t.as_bytes(), 48).is_some(), "{n}");
        }
        assert_ne!(
            glyph("screenshot", 24, 0xffffff).px,
            glyph("apps", 24, 0xffffff).px
        );
    }
}
