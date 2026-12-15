// SPDX-License-Identifier: AGPL-3.0-or-later
//! The settings file, shared with the Python shell. Keys we don't know stay as they are.

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub struct Config {
    file: PathBuf,
    pub all: Map<String, Value>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub page: usize,
    pub column: usize,
    pub row: usize,
}

fn defaults() -> Map<String, Value> {
    let v = json!({
        "seed": "#4285f4", "style": "tonal", "dark": false, "wallpaper": "bloom", "wallpaperInk": "",
        "columns": 4, "rows": 4, "drawerColumns": 5, "labels": true, "showSearch": true, "showGlance": true, "clock24": true,
        "home": ["calculator", "clock", "files", "notes", "settings"],
        "dock": ["phone", "messages", "firefox-esr", "org.mozilla.firefox", "firefox", "poopterm"],
        "homeAt": {}, "folders": {}, "themedIcons": true, "iconSize": 56, "iconShape": "circle", "cropIcons": true,
        "iconTheme": "", "icons": {}, "statusPad": 20, "clockPos": "left", "clockSeconds": false, "clockDate": false, "musicServer": "", "lockClockPos": "center", "lockClockSize": 1.0, "lockNotesShow": "cards", "lockLeft": "none", "lockRight": "none", "showWifi": true, "netSpeed": false,
        "cutout": "none", "cutX": 0.5, "cutY": 8.0, "cutW": 24.0, "cutH": 24.0, "cutOutline": false, "batteryStyle": "pill", "showNotifIcons": true, "fontScale": 1.0,
        "screenTimeout": 60, "sleepAfter": 0, "powerSleeps": false, "tapToWake": false, "lockOnStart": true, "lockNotes": true,
        "headsUp": true, "dnd": false, "sounds": true, "soundTheme": "", "muted": [], "notifiers": [], "themeApps": true, "island": true,
        "showMobile": true, "showSpeed": false, "language": "", "setupDone": false, "animScale": 1.0,
        "backEdge": "both", "pill": true, "knowsRecents": false, "autoRotate": true, "blur": true, "turned": 0, "kbdHeight": 1.0, "kbdLayout": "qwerty", "kbdBorders": true,
        "termSize": 13.0, "termKeys": true, "termColors": true, "termAuto": false,
        "tiles": ["wifi","mobile","bluetooth","dnd","torch","airplane","dark","themed","rotate"]
    });
    v.as_object().cloned().unwrap_or_default()
}

/// Whether the device has room for blur: 2 GB of memory and a processor with vector instructions. A Tegra 2,
/// like the Xoom's, has neither. Without /proc to read, such as on a Mac drawing pictures, it has.
pub fn strong() -> bool {
    let Ok(m) = std::fs::read_to_string("/proc/meminfo") else {
        return true;
    };
    let kb: u64 = m
        .lines()
        .find_map(|l| l.strip_prefix("MemTotal:"))
        .and_then(|v| v.trim().trim_end_matches(" kB").trim().parse().ok())
        .unwrap_or(0);
    let vectors = cfg!(any(target_arch = "aarch64", target_arch = "x86_64"))
        || std::fs::read_to_string("/proc/cpuinfo").is_ok_and(|c| c.contains("neon"));
    kb >= 1_800_000 && vectors
}

impl Config {
    pub fn load(file: &Path) -> Config {
        let mut all = defaults();
        let mut cut = false;
        // Blur is for phones that can afford it, unless someone chose.
        all.insert("blur".into(), Value::Bool(strong()));
        if let Some(Value::Object(saved)) = std::fs::read(file)
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
        {
            cut = saved.contains_key("cutout");
            for (k, v) in saved {
                // A value of the wrong kind is as good as none.
                if all
                    .get(&k)
                    .is_none_or(|d| std::mem::discriminant(d) == std::mem::discriminant(&v))
                {
                    all.insert(k, v);
                }
            }
        }
        let mut c = Config {
            file: file.to_owned(),
            all,
        };
        crate::launcher::cutout::settle(&mut c, cut);
        c
    }

    /// Writes only these keys over what is in the file now: another program may have changed the rest.
    pub fn save(&self, keys: &[&str]) -> std::io::Result<()> {
        let mut now: Map<String, Value> = match std::fs::read(&self.file) {
            // Never replace a file we can't read with a nearly empty one.
            Ok(d) => serde_json::from_slice(&d)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
            Err(e) => return Err(e),
        };
        for k in keys {
            now.insert((*k).into(), self.all[*k].clone());
        }
        if let Some(d) = self.file.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = self.file.with_extension("json.new");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&now)?)?;
        std::fs::rename(tmp, &self.file)
    }

    /// The folder everything is kept in.
    pub fn dir(&self) -> &Path {
        self.file.parent().unwrap_or(Path::new("."))
    }

    /// Whether a setting changes anything that is drawn.
    pub fn shows(key: &str) -> bool {
        const UNSEEN: [&str; 21] = [
            "screenTimeout",
            "sleepAfter",
            "powerSleeps",
            "tapToWake",
            "lockOnStart",
            "headsUp",
            "dnd",
            "sounds",
            "soundTheme",
            "muted",
            "notifiers",
            "themeApps",
            "language",
            "setupDone",
            "knowsRecents",
            "autoRotate",
            "turned",
            "animScale",
            "termSize",
            "termColors",
            "settingsPage",
        ];
        !UNSEEN.contains(&key)
    }
    /// Everything as it was at first. Returns what there is to save.
    pub fn reset(&mut self) -> Vec<&'static str> {
        static ALL: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
        let all = ALL.get_or_init(defaults);
        let met = self.on("setupDone");
        self.all.extend(all.clone());
        self.all.insert("setupDone".into(), met.into());
        crate::launcher::cutout::settle(self, false);
        all.keys().map(String::as_str).collect()
    }

    /// Only changes to painted content invalidate cached home layers.
    pub fn redraw_needed(&self, next: &Self) -> bool {
        defaults()
            .keys()
            .filter(|k| Config::shows(k))
            .any(|key| self.all.get(key) != next.all.get(key))
            || self.all.get("fontScale") != next.all.get("fontScale")
            || self.all.get("tiles") != next.all.get("tiles")
    }

    pub fn on(&self, k: &str) -> bool {
        self.all[k].as_bool().unwrap_or(false)
    }
    pub fn int(&self, k: &str, lo: i64, hi: i64) -> i32 {
        self.all[k]
            .as_f64()
            .unwrap_or(lo as f64)
            .clamp(lo as f64, hi as f64) as i32
    }
    pub fn num(&self, k: &str) -> f32 {
        self.all[k].as_f64().unwrap_or(0.0) as f32
    }
    pub fn str(&self, k: &str) -> &str {
        self.all[k].as_str().unwrap_or("")
    }
    pub fn list(&self, k: &str) -> Vec<String> {
        strings(&self.all[k])
    }
    pub fn seed(&self) -> u32 {
        u32::from_str_radix(self.str("seed").trim_start_matches('#'), 16).unwrap_or(0x4285f4)
    }
    pub fn place(&self, id: &str) -> Option<Place> {
        let p = self.all["homeAt"].get(id)?;
        let n = |k| p.get(k).and_then(Value::as_u64).map(|v| v as usize);
        Some(Place {
            page: n("page")?,
            column: n("column")?,
            row: n("row")?,
        })
    }
    pub fn set_places(&mut self, places: &[(String, Place)]) {
        let m = places
            .iter()
            .map(|(id, p)| {
                (
                    id.clone(),
                    json!({"page": p.page, "column": p.column, "row": p.row}),
                )
            })
            .collect();
        self.all.insert("homeAt".into(), Value::Object(m));
    }
    pub fn folder(&self, id: &str) -> Option<(String, Vec<String>)> {
        let f = self.all["folders"].get(id)?;
        Some((
            f.get("name").and_then(Value::as_str).unwrap_or("").into(),
            f.get("apps").map(strings).unwrap_or_default(),
        ))
    }
    fn set_folder(&mut self, id: &str, name: &str, apps: &[String]) {
        if let Some(m) = self.all["folders"].as_object_mut() {
            m.insert(id.into(), json!({"name": name, "apps": apps}));
        }
    }
    fn move_place(&mut self, from: &str, to: &str) {
        if let Some(m) = self.all["homeAt"].as_object_mut()
            && let Some(p) = m.remove(from)
        {
            m.insert(to.into(), p);
        }
    }

    pub fn add_home(&mut self, id: &str) {
        let mut h = self.list("home");
        if !h.iter().any(|a| a == id) {
            h.push(id.into());
            self.all.insert("home".into(), json!(h));
        }
    }
    pub fn add_dock(&mut self, id: &str) {
        let mut d = self.list("dock");
        if !d.iter().any(|a| a == id) {
            d.push(id.into());
            self.all.insert("dock".into(), json!(d));
        }
    }
    pub fn remove_dock(&mut self, id: &str) {
        let d: Vec<_> = self.list("dock").into_iter().filter(|a| a != id).collect();
        self.all.insert("dock".into(), json!(d));
    }
    pub fn remove_home(&mut self, id: &str) {
        let h: Vec<_> = self.list("home").into_iter().filter(|a| a != id).collect();
        self.all.insert("home".into(), json!(h));
        self.all["homeAt"].as_object_mut().map(|m| m.remove(id));
        self.all["folders"].as_object_mut().map(|m| m.remove(id));
    }

    /// Drops one icon on another: both go into a folder, where the one below was.
    pub fn into_folder(&mut self, app: &str, target: &str) {
        let mut home = self.list("home");
        if app == target
            || app.starts_with("folder-")
            || !home.iter().any(|a| a == app)
            || !home.iter().any(|a| a == target)
        {
            return;
        }
        home.retain(|a| a != app);
        self.all["homeAt"].as_object_mut().map(|m| m.remove(app));
        if let Some((name, mut apps)) = self.folder(target) {
            apps.push(app.into());
            self.set_folder(target, &name, &apps);
        } else {
            let used = self.all["folders"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.keys())
                .filter_map(|k| k.strip_prefix("folder-")?.parse::<u32>().ok())
                .max();
            let id = format!("folder-{}", used.unwrap_or(0) + 1);
            self.set_folder(&id, "", &[target.into(), app.into()]);
            self.move_place(target, &id);
            home.iter_mut()
                .filter(|a| *a == target)
                .for_each(|a| *a = id.clone());
        }
        self.all.insert("home".into(), json!(home));
    }

    /// Takes an app out of a folder and puts it on the home screen. A folder with one app left becomes that app.
    pub fn out_of_folder(&mut self, folder: &str, app: &str) {
        let Some((name, mut apps)) = self.folder(folder) else {
            return;
        };
        apps.retain(|a| a != app);
        let mut home = self.list("home");
        if let [last] = &apps[..] {
            home.iter_mut()
                .filter(|a| *a == folder)
                .for_each(|a| *a = last.clone());
            self.move_place(folder, last);
            self.all["folders"]
                .as_object_mut()
                .map(|m| m.remove(folder));
        } else {
            self.set_folder(folder, &name, &apps);
        }
        home.push(app.into());
        self.all.insert("home".into(), json!(home));
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(String::from))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_come_and_go() {
        let mut c = Config::load(Path::new("/nonexistent"));
        c.set_places(&[(
            "clock".into(),
            Place {
                page: 1,
                column: 2,
                row: 0,
            },
        )]);
        c.into_folder("notes", "clock");
        assert_eq!(
            c.list("home"),
            ["calculator", "folder-1", "files", "settings"]
        );
        assert_eq!(
            c.place("folder-1"),
            Some(Place {
                page: 1,
                column: 2,
                row: 0
            })
        );
        c.into_folder("files", "folder-1");
        c.into_folder("folder-1", "calculator"); // a folder doesn't go into a folder
        assert_eq!(c.folder("folder-1").unwrap().1, ["clock", "notes", "files"]);
        c.out_of_folder("folder-1", "notes");
        c.out_of_folder("folder-1", "files");
        assert_eq!(
            c.list("home"),
            ["calculator", "clock", "settings", "notes", "files"]
        );
        assert_eq!(
            c.place("clock"),
            Some(Place {
                page: 1,
                column: 2,
                row: 0
            })
        );
        assert!(c.folder("folder-1").is_none());
    }

    #[test]
    fn saving_keeps_other_settings() {
        let f = std::env::temp_dir().join(format!("pshell-test-{}.json", std::process::id()));
        std::fs::write(&f, r#"{"kbdHeight": 1.2, "rows": "many", "dark": true}"#).unwrap();
        let mut c = Config::load(&f);
        assert!(c.on("dark"));
        assert_eq!(c.int("rows", 3, 7), 4);
        c.add_home("gallery");
        c.save(&["home"]).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(
            (
                v["kbdHeight"].as_f64(),
                v["rows"].as_str(),
                v["home"][5].as_str()
            ),
            (Some(1.2), Some("many"), Some("gallery"))
        );
        std::fs::write(&f, "broken").unwrap();
        assert!(c.save(&["home"]).is_err());
        assert_eq!(std::fs::read(&f).unwrap(), b"broken");
        std::fs::remove_file(f).unwrap();
    }
}

#[test]
fn page_navigation_preserves_home_cache() {
    let old = Config::load(Path::new("/nonexistent"));
    let mut new = Config::load(Path::new("/nonexistent"));
    new.all.insert("settingsPage".into(), "Icons".into());
    new.all.insert("screenTimeout".into(), 60.into());
    assert!(!old.redraw_needed(&new));
    new.all.insert("labels".into(), false.into());
    assert!(old.redraw_needed(&new));
}
