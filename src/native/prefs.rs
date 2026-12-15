// SPDX-License-Identifier: AGPL-3.0-or-later
//! The pages of Settings. Most of them are only a table: see [`page`].

use super::storage::bytes;
use super::*;
use crate::draw::theme::Theme;
use crate::launcher::{Change, cutout};
use crate::services::about::{self, Group};
use crate::services::mixer;
use crate::services::wifi::{self, Kind, Net};
use crate::users::lock::{Method, Vault};
use crate::users::people::{self, Person};
use std::collections::HashSet;

/// What a page is made of.
enum P {
    Head(&'static str),
    Say(&'static str),
    /// Setting, glyph, title, text below.
    Switch(&'static str, &'static str, &'static str, &'static str),
    /// Setting, title, and what it can be.
    Pick(
        &'static str,
        &'static str,
        &'static [(&'static str, &'static str)],
    ),
    /// Setting, title, smallest, largest, step, unit.
    Range(&'static str, &'static str, f32, f32, f32, Unit),
    Light,
    Volume,
    Seeds,
    Wallpapers,
    Cutouts,
    Tiles,
    Page(&'static str, &'static str, &'static str, &'static str),
}
#[derive(Clone, Copy)]
enum Unit {
    Percent,
    Dp,
    Plain,
    Time,
}
use P::*;
use Unit::*;

const SLEEP: &[(&str, &str)] = &[
    ("0", "Never"),
    ("30", "30 seconds"),
    ("120", "2 minutes"),
    ("300", "5 minutes"),
    ("900", "15 minutes"),
];
const SEEDS: [(&str, u32); 10] = [
    ("Blue", 0x4285f4),
    ("Teal", 0x00897b),
    ("Green", 0x3c7d3f),
    ("Lime", 0x827717),
    ("Amber", 0xb26a00),
    ("Orange", 0xe37400),
    ("Red", 0xc5221f),
    ("Rose", 0xd81b60),
    ("Purple", 0x8e24aa),
    ("Indigo", 0x3f51b5),
];
/// Quick settings tiles: name in the settings, name on the screen, glyph.
const TILES: [(&str, &str, &str); 8] = [
    ("wifi", "Wi-Fi", "wifi"),
    ("bluetooth", "Bluetooth", "bluetooth"),
    ("airplane", "Airplane mode", "flight"),
    ("dnd", "Do not disturb", "do_not_disturb_on"),
    ("torch", "Torch", "bolt"),
    ("rotate", "Auto-rotate", "screen_rotation"),
    ("dark", "Dark theme", "dark_mode"),
    ("themed", "Themed icons", "palette"),
];
/// Glyphs offered for an app's icon.
const GLYPHS: [&str; 36] = [
    "apps",
    "home",
    "search",
    "settings",
    "folder",
    "image",
    "notes",
    "event",
    "calculate",
    "schedule",
    "call",
    "chat",
    "mail",
    "language",
    "terminal",
    "music_note",
    "photo_camera",
    "android",
    "star",
    "palette",
    "bolt",
    "lock",
    "person",
    "group",
    "keyboard",
    "smartphone",
    "wifi",
    "bluetooth",
    "notifications",
    "flight",
    "light_mode",
    "dark_mode",
    "timer",
    "favorite",
    "play_arrow",
    "info",
];

fn page(name: &str) -> (&'static str, &'static [P]) {
    match name {
        "Display" => (
            "Display",
            &[
                Head("Brightness"),
                Light,
                Head("Screen"),
                Range(
                    "screenTimeout",
                    "Turn the screen off after",
                    0.0,
                    600.0,
                    15.0,
                    Time,
                ),
                Pick("sleepAfter", "Sleep after the screen turns off", SLEEP),
                Switch(
                    "powerSleeps",
                    "power_settings_new",
                    "Sleep with the power button",
                    "Otherwise it only turns the screen off",
                ),
                Switch(
                    "tapToWake",
                    "smartphone",
                    "Touch to wake",
                    "If the screen still feels touch while it is dark",
                ),
                Switch(
                    "autoRotate",
                    "screen_rotation",
                    "Auto-rotate",
                    "Turn the picture with the device. Off keeps it as it is now.",
                ),
                Switch("dark", "dark_mode", "Dark theme", ""),
                Switch(
                    "blur",
                    "blur_on",
                    "Blur",
                    "Behind the app list. Off is faster on older devices",
                ),
                Switch(
                    "desktop",
                    "computer",
                    "Desktop mode",
                    "Windows, a taskbar and a mouse, for big screens",
                ),
                Head("Text and motion"),
                Range("fontScale", "Text size", 0.8, 1.5, 0.05, Percent),
                Pick(
                    "animScale",
                    "Animations",
                    &[
                        ("0", "Off"),
                        ("0.5", "Fast"),
                        ("1", "Normal"),
                        ("1.5", "Slow"),
                    ],
                ),
            ],
        ),
        "Notifications" => (
            "Sound and notifications",
            &[
                Head("Volume"),
                Volume,
                Head("Sounds"),
                Switch(
                    "sounds",
                    "music_note",
                    "Play sounds",
                    "Notifications, timers, calls and the charger. Quiet while Do not disturb is on.",
                ),
                Head("Notifications"),
                Switch("headsUp", "notifications", "Pop up on screen", ""),
                Switch(
                    "dnd",
                    "do_not_disturb_on",
                    "Do not disturb",
                    "Only urgent notifications pop up",
                ),
                Switch(
                    "showNotifIcons",
                    "smartphone",
                    "Icons in the status bar",
                    "",
                ),
            ],
        ),
        "Colour" => (
            "Wallpaper and colour",
            &[
                Head("Wallpaper"),
                Wallpapers,
                Pick(
                    "wallpaperInk",
                    "Text on the wallpaper",
                    &[("", "Automatic"), ("light", "Light"), ("dark", "Dark")],
                ),
                Head("Colours"),
                Switch("dark", "dark_mode", "Dark theme", ""),
                Seeds,
                Pick(
                    "style",
                    "Style",
                    &[
                        ("tonal", "Tonal"),
                        ("expressive", "Expressive"),
                        ("vibrant", "Vibrant"),
                        ("neutral", "Neutral"),
                        ("mono", "Monochrome"),
                    ],
                ),
                Switch(
                    "themeApps",
                    "palette",
                    "Colour other apps too",
                    "Programs made with GTK and Qt follow from their next start",
                ),
            ],
        ),
        "Home" => (
            "Home screen",
            &[
                Head("Grid"),
                Range("columns", "Columns", 3.0, 8.0, 1.0, Plain),
                Range("rows", "Rows", 3.0, 8.0, 1.0, Plain),
                Range(
                    "drawerColumns",
                    "Columns in the app list",
                    3.0,
                    8.0,
                    1.0,
                    Plain,
                ),
                Head("Show"),
                Switch("labels", "chat", "App labels", ""),
                Switch("showGlance", "event", "Day and date", ""),
                Switch("showSearch", "search", "Search bar", ""),
                Say("Hold an app to move it. Drop one app on another to make a folder."),
            ],
        ),
        "StatusBar" => (
            "Status bar",
            &[
                Head("Camera cutout"),
                Cutouts,
                Range("statusPad", "Space at the corners", 4.0, 60.0, 1.0, Dp),
                Head("Clock"),
                Pick(
                    "clockPos",
                    "Position",
                    &[("left", "Left"), ("center", "Centre"), ("right", "Right")],
                ),
                Switch("clock24", "schedule", "24-hour clock", ""),
                Switch(
                    "clockSeconds",
                    "schedule",
                    "Show seconds",
                    "When there is room",
                ),
                Switch("clockDate", "event", "Show the date", "Beside the clock"),
                Head("Icons"),
                Pick(
                    "batteryStyle",
                    "Battery",
                    &[
                        ("pill", "With number"),
                        ("icon", "Plain"),
                        ("percent", "Percent"),
                        ("none", "Hidden"),
                    ],
                ),
                Say("Green while charging, yellow under 30%, red under 15%."),
                Switch("showNotifIcons", "notifications", "Notification icons", ""),
                Switch("showWifi", "wifi", "Wi-Fi", ""),
                Switch(
                    "netSpeed",
                    "swap_vert",
                    "Network speed",
                    "How fast things come in and go out",
                ),
            ],
        ),
        "QuickSettings" => ("Quick settings", &[Head("Tiles"), Tiles]),
        "Keys" => (
            "Keyboard",
            &[
                Pick(
                    "kbdLayout",
                    "Layout",
                    &[
                        ("qwerty", "QWERTY"),
                        ("qwertz", "QWERTZ"),
                        ("azerty", "AZERTY"),
                    ],
                ),
                Range("kbdHeight", "Height", 0.8, 1.3, 0.05, Percent),
                Switch("kbdBorders", "keyboard", "Key borders", ""),
            ],
        ),
        "Gestures" => (
            "Gestures",
            &[
                Pick(
                    "backEdge",
                    "Swipe from the edge to go back",
                    &[
                        ("both", "Both edges"),
                        ("left", "Left"),
                        ("right", "Right"),
                        ("off", "Off"),
                    ],
                ),
                Switch(
                    "pill",
                    "smartphone",
                    "Show the navigation pill",
                    "Flick it up for home. Swipe up and stop, or hold it, for recent apps. Swipe along it for the last app.",
                ),
            ],
        ),
        "Icons" => (
            "Icons",
            &[
                Switch(
                    "themedIcons",
                    "palette",
                    "Material icons",
                    "One style in your colours. Off shows the icons apps come with.",
                ),
                Pick(
                    "iconShape",
                    "Shape",
                    &[
                        ("circle", "Circle"),
                        ("squircle", "Squircle"),
                        ("rounded", "Rounded"),
                        ("square", "Square"),
                        ("cookie", "Cookie"),
                    ],
                ),
                Range("iconSize", "Size", 40.0, 76.0, 2.0, Dp),
                Switch(
                    "cropIcons",
                    "image",
                    "Fit all icons to the shape",
                    "Off shows pictures as they are",
                ),
                Page(
                    "IconPicker",
                    "star",
                    "Change one app's icon",
                    "Its symbol and colour",
                ),
            ],
        ),
        "Network" => ("Network", &[]),
        "Security" => (
            "Lock screen",
            &[
                Head("Look"),
                Pick(
                    "lockClockPos",
                    "Clock",
                    &[("center", "In the middle"), ("left", "On the left")],
                ),
                Range("lockClockSize", "Clock size", 0.7, 1.4, 0.05, Percent),
                Pick(
                    "lockNotesShow",
                    "Notifications",
                    &[
                        ("cards", "Cards"),
                        ("count", "How many"),
                        ("none", "Hidden"),
                    ],
                ),
                Head("Shortcuts"),
                Say("Hold a shortcut to use it, without unlocking."),
                Pick(
                    "lockLeft",
                    "Left corner",
                    &[
                        ("none", "None"),
                        ("torch", "Torch"),
                        ("dnd", "Do not disturb"),
                    ],
                ),
                Pick(
                    "lockRight",
                    "Right corner",
                    &[
                        ("none", "None"),
                        ("torch", "Torch"),
                        ("dnd", "Do not disturb"),
                    ],
                ),
            ],
        ),
        "Users" => ("Users", &[]),
        "Language" => ("Language", &[]),
        "Terminal" => (
            "Terminal",
            &[
                Head("Text"),
                Range("termSize", "Text size", 8.0, 24.0, 1.0, Plain),
                Switch("termColors", "palette", "Use the theme's colours", ""),
            ],
        ),
        "Android" => ("Android apps", &[]),
        "IconPicker" => ("Choose an app", &[]),
        _ => ("About this device", &[]),
    }
}

fn shown(v: f32, u: Unit) -> String {
    match u {
        Percent => format!("{}%", (v * 100.0).round()),
        Dp => format!("{v} dp"),
        Plain => v.to_string(),
        Time if v <= 0.0 => "Never".into(),
        Time if v < 60.0 => format!("{v} seconds"),
        Time => format!(
            "{} min{}",
            (v / 60.0) as i32,
            if v % 60.0 > 0.0 {
                format!(" {} s", v % 60.0)
            } else {
                String::new()
            }
        ),
    }
}
/// What a choice in a table stands for.
fn value(t: &str, now: &serde_json::Value) -> serde_json::Value {
    if now.is_number() {
        t.parse::<f64>().unwrap_or(0.0).into()
    } else {
        t.into()
    }
}

// What was touched.
const ITEM: u16 = 1; // of the page's table
const CHOICE: u16 = 2; // item * 100 + which
const SEED: u16 = 3;
const PAPER: u16 = 4;
const TILE: u16 = 5;
const CUT: u16 = 6;
const CUTS: u16 = 7;
const RADIO: u16 = 8;
const NET: u16 = 9;
const FORGET: u16 = 10;
const OK: u16 = 11;
const CANCEL: u16 = 12;
const METHOD: u16 = 13;
const USER: u16 = 14;
const LANG: u16 = 15;
const DROID: u16 = 16;
const FACT: u16 = 17;
const RESET: u16 = 18;
const APP: u16 = 19;
const GLYPH: u16 = 20;
const TINT: u16 = 21;
const PLAIN: u16 = 22;
const MUTE: u16 = 23;
const TEST: u16 = 24;
const TERM: u16 = 25;
const FINGER: u16 = 26;
const SIDE: u16 = 27; // a page in the list beside it
const MIX: u16 = 28; // one app's volume
/// The search field above that list.
const FIND: u16 = 9;
const SETUP: u16 = 60;

#[derive(Default)]
enum Ask {
    #[default]
    Nothing,
    Join(Net),
    Lock(Method),
    Add,
    Remove(Person),
}

/// Results of slow work.
struct Nets(Option<Vec<Net>>);
struct Streams(Vec<mixer::Stream>);
struct Mixed;
struct Joined(Result<(), String>);
struct Did(Result<(), String>);
struct Langs(Vec<(String, String)>);
struct Droid(&'static str, String);
struct Facts(Vec<Group>, about::Overview);
struct Papers(Vec<PathBuf>);
struct Term(crate::apps::terminal::State);

#[derive(Default)]
pub struct Prefs {
    page: &'static str,
    /// The page to go back to; nothing is the overview.
    from: &'static str,
    note: String,
    busy: bool,
    ask: Ask,
    fields: [String; 4],
    nets: Option<Vec<Net>>,
    people: Vec<Person>,
    langs: Vec<(String, String)>,
    droid: (&'static str, String),
    facts: Vec<Group>,
    overview: about::Overview,
    open: HashSet<&'static str>,
    papers: Vec<PathBuf>,
    small: pictures::Small,
    sure: bool,
    app: String,
    term: crate::apps::terminal::State,
    fingers: crate::services::finger::Fingers,
    /// The name on the account card beside the page.
    me: String,
    /// Shown by the setup, which has its own frame around the page.
    pub inside: bool,
    /// The apps playing sound, once asked.
    streams: Option<Vec<mixer::Stream>>,
    /// What the list beside the page is searched for.
    query: String,
    /// Each page's round coloured badge, and for which size and theme they were made.
    badges: Vec<Pic>,
    badges_for: (i32, bool),
}

pub const PAGES: [&str; 18] = [
    "Network",
    "Display",
    "Notifications",
    "Colour",
    "Home",
    "Icons",
    "StatusBar",
    "QuickSettings",
    "Security",
    "Users",
    "Keys",
    "Gestures",
    "Language",
    "Terminal",
    "Android",
    "About",
    "IconPicker",
    "Icon",
];

fn press(title: &str, look: Look, m: Msg) -> (String, Look, Msg) {
    (title.into(), look, m)
}
fn field(id: u16, hint: &str, text: &str, secret: bool) -> Item {
    Item::Field {
        id,
        hint: hint.into(),
        text: text.into(),
        secret,
        lines: 1,
        digits: false,
    }
}

/// A field for a PIN, typed on a number pad.
fn pin(mut f: Item) -> Item {
    if let Item::Field { digits, .. } = &mut f {
        *digits = true;
    }
    f
}

impl Prefs {
    fn go(&mut self, page: &'static str, cx: &mut Cx) {
        *self = Prefs {
            from: if page == "IconPicker" {
                "Icons"
            } else if page == "Icon" {
                "IconPicker"
            } else {
                ""
            },
            small: std::mem::take(&mut self.small),
            app: std::mem::take(&mut self.app),
            me: std::mem::take(&mut self.me),
            inside: self.inside,
            streams: self.streams.take(),
            query: std::mem::take(&mut self.query),
            badges: std::mem::take(&mut self.badges),
            badges_for: self.badges_for,
            page,
            ..Default::default()
        };
        cx.out.push(Out::Top);
        match page {
            "Network" => {
                cx.change(Change::Refresh);
                cx.work(|| Nets(wifi::look(true)));
            }
            "Notifications" => {
                self.streams = None;
                cx.work(|| Streams(mixer::streams()));
            }
            "Users" => self.people = people::everyone(),
            "Language" => cx.work(|| Langs(languages(&about::run(&["locale", "-a"])))),
            "Android" => self.droid_look(cx),
            "About" => cx.work(|| Facts(about::all(), about::overview())),
            "Colour" => cx.work(|| Papers(crate::launcher::wallpapers())),
            "Terminal" => cx.work(|| Term(crate::apps::terminal::state())),
            "Security" => self.fingers.look(cx),
            _ => {}
        }
    }
    /// Settings' list beside the page, where there is room for both; not inside the setup.
    fn two_panes(&self, cx: &Cx) -> bool {
        cx.wide && cx.size.1 >= 520.0 && !self.inside
    }
    /// Badges as One UI has them: a white symbol on the page's own colour.
    fn badges(&mut self, cx: &Cx) {
        use crate::launcher::settings::{PAGES as LIST, page_colour};
        let (d, dark) = ((44.0 * cx.k).round() as i32, cx.cfg.on("dark"));
        if self.badges_for == (d, dark) && self.badges.len() == LIST.len() {
            return;
        }
        let r = (32.0 * cx.k).round() as i32;
        let at = crate::draw::surface::Rect::new((d - r) / 2, (d - r) / 2, r, r);
        self.badges = LIST
            .iter()
            .map(|(p, glyph, _, _)| {
                let mut s = Surface::new(d, d);
                s.round(at, r as f32 / 2.0, 0xff00_0000 | page_colour(p, dark));
                let g = crate::draw::icons::glyph(glyph, (18.0 * cx.k).round() as i32, 0xffffff);
                s.draw(&g, g.bounds(), (d - g.w) / 2, (d - g.h) / 2, 1.0);
                Pic(std::sync::Arc::new(s))
            })
            .collect();
        self.badges_for = (d, dark);
    }
    fn side(&self) -> Vec<Item> {
        use crate::launcher::settings::{GROUPS, PAGES as LIST, finds};
        let now = match self.page {
            "IconPicker" | "Icon" => "Icons",
            p => p,
        };
        let users = LIST.iter().position(|p| p.0 == "Users").unwrap_or(0);
        let query = self.query.trim().to_lowercase();
        let mut out = vec![field(FIND, "Search", &self.query, false)];
        if !query.is_empty() {
            let found: Vec<_> = LIST
                .iter()
                .enumerate()
                .filter(|(_, (p, _, n, s))| finds(p, n, s, &query))
                .map(|(i, (p, _, title, _))| {
                    Item::Row(Row {
                        pic: self.badges.get(i).cloned(),
                        title: (*title).into(),
                        msg: Some((SIDE, i as i64)),
                        on: now == *p,
                        ..Default::default()
                    })
                })
                .collect();
            if found.is_empty() {
                out.push(Item::text("No settings match"));
            }
            out.extend(found);
            return out;
        }
        out.extend([
            Item::Row(Row {
                glyph: "person",
                title: self.me.clone(),
                sub: "Account".into(),
                msg: Some((SIDE, users as i64)),
                on: now == "Users",
                ..Default::default()
            }),
            Item::Gap(4.0),
        ]);
        for (i, (p, glyph, title, _)) in LIST.iter().enumerate() {
            if *p == "Users" {
                continue;
            }
            if GROUPS.contains(p) {
                out.push(Item::Gap(4.0));
            }
            out.push(Item::Row(Row {
                pic: self.badges.get(i).cloned(),
                glyph: if self.badges.is_empty() { glyph } else { "" },
                title: (*title).into(),
                msg: Some((SIDE, i as i64)),
                on: now == *p,
                ..Default::default()
            }));
        }
        out
    }
    fn droid_look(&mut self, cx: &mut Cx) {
        cx.work(|| {
            let (stage, v) = crate::apps::waydroid::state();
            Droid(stage, v)
        });
    }
    fn set(&mut self, key: &'static str, v: impl Into<serde_json::Value>, cx: &mut Cx) {
        cx.set(key, v);
        if crate::config::Config::shows(key) {
            cx.out.push(Out::Reload);
        }
    }
    fn ask(&mut self, a: Ask, focus: Option<u16>, cx: &mut Cx) {
        (self.ask, self.fields, self.note) = (a, Default::default(), String::new());
        cx.focus(focus);
    }
    pub fn asking(&self) -> bool {
        !matches!(self.ask, Ask::Nothing)
    }
    fn secure(&self, cx: &Cx) -> Method {
        Vault::load(cx.cfg.dir()).method()
    }

    fn table(&self, body: &mut Vec<Item>, cx: &Cx) {
        let c = &*cx.cfg;
        for (i, p) in page(self.page).1.iter().enumerate() {
            let i = i as i64;
            let item = match *p {
                Head(t) => Item::Head(t.into()),
                Say(t) => Item::text(t),
                Switch("powerSleeps", ..) | Pick("sleepAfter", ..) if !cx.sys.can_sleep => continue,
                // A tablet decides this by itself.
                Range("columns" | "drawerColumns", ..) if cx.wide => continue,
                Switch(k, g, t, s) => Item::switch(g, t, s, c.on(k), (ITEM, i)),
                Pick(k, t, l) => {
                    let now = &c.all[k];
                    let on = |v: &str| {
                        now.as_str() == Some(v) || now.is_number() && now.as_f64() == v.parse().ok()
                    };
                    Item::Chips {
                        title: t.into(),
                        list: l
                            .iter()
                            .enumerate()
                            .map(|(n, (v, name))| {
                                (name.to_string(), on(v), (CHOICE, i * 100 + n as i64))
                            })
                            .collect(),
                    }
                }
                Range(k, t, a, b, _, u) => Item::Slide {
                    glyph: "",
                    title: t.into(),
                    shown: shown(c.num(k), u),
                    value: ((c.num(k) - a) / (b - a)).clamp(0.0, 1.0),
                    msg: (ITEM, i),
                },
                Light => match cx.sys.brightness {
                    Some(v) => Item::Slide {
                        glyph: "light_mode",
                        title: String::new(),
                        shown: String::new(),
                        value: v,
                        msg: (ITEM, i),
                    },
                    None => Item::text("This screen's brightness can't be changed."),
                },
                Volume => match cx.sys.volume {
                    Some(v) => Item::Slide {
                        glyph: "volume_up",
                        title: String::new(),
                        shown: String::new(),
                        value: v,
                        msg: (ITEM, i),
                    },
                    None => Item::text("No sound output was found."),
                },
                Seeds => {
                    let now = c.seed();
                    let one = |(n, (name, s)): (usize, &(&str, u32))| {
                        // The colour its name says. Styles such as Expressive turn the hue on the way to
                        // the theme, which made Blue look green here.
                        let t = Theme::new(*s, c.on("dark"), "tonal");
                        Cell {
                            pic: Some(dot(t.primary, cx.k)),
                            label: name.to_string(),
                            on: now == *s,
                            msg: Some((SEED, n as i64)),
                            ..Default::default()
                        }
                    };
                    Item::Cells {
                        cols: if cx.wide { 10 } else { 5 },
                        high: 84.0,
                        gap: 4.0,
                        list: SEEDS.iter().enumerate().map(one).collect(),
                    }
                }
                Wallpapers => {
                    let now = c.str("wallpaper");
                    let mut list = vec![Cell {
                        glyph: "palette",
                        label: "Your colours".into(),
                        on: !now.contains(':'),
                        msg: Some((PAPER, -1)),
                        ..Default::default()
                    }];
                    // Any picture: Gallery opens, where one becomes the wallpaper.
                    list.push(Cell {
                        glyph: "add",
                        label: "From Gallery".into(),
                        msg: Some((PAPER, -2)),
                        ..Default::default()
                    });
                    list.extend(self.papers.iter().enumerate().map(|(n, p)| Cell {
                        glyph: "image",
                        pic: self.small.get(p),
                        on: paper(p) == now,
                        msg: Some((PAPER, n as i64)),
                        ..Default::default()
                    }));
                    Item::Cells {
                        cols: if cx.wide { 7 } else { 4 },
                        high: 0.0,
                        gap: 6.0,
                        list,
                    }
                }
                Cutouts => {
                    let on = cutout::chosen(c);
                    body.push(Item::Chips {
                        title: "Your phone".into(),
                        list: cutout::PHONES
                            .iter()
                            .enumerate()
                            .map(|(n, p)| (p.0.to_string(), on == Some(n), (CUT, n as i64)))
                            .collect(),
                    });
                    if c.str("cutout") == "none" {
                        continue;
                    }
                    for (n, (k, t, a, b)) in cutout::SLIDES.into_iter().enumerate() {
                        let v = c.num(k);
                        let say = if k == "cutX" {
                            format!("{:.1}%", v * 100.0)
                        } else {
                            format!("{v:.1}")
                        };
                        body.push(Item::Slide {
                            glyph: "",
                            title: t.into(),
                            shown: say,
                            value: ((v - a) / (b - a)).clamp(0.0, 1.0),
                            msg: (CUTS, n as i64),
                        });
                    }
                    Item::switch(
                        "photo_camera",
                        "Outline the cutout",
                        "Move it until the line surrounds your camera",
                        c.on("cutOutline"),
                        (CUTS, 9),
                    )
                }
                Tiles => {
                    let on = c.list("tiles");
                    body.extend(TILES.iter().enumerate().map(|(n, (k, name, g))| {
                        Item::switch(g, *name, "", on.iter().any(|t| t == k), (TILE, n as i64))
                    }));
                    continue;
                }
                Page(_, g, t, s) => Item::row(g, t, s, (ITEM, i)),
            };
            body.push(item);
        }
    }

    fn network(&self, body: &mut Vec<Item>, cx: &Cx) {
        let y = cx.sys;
        let mut radio = |g, name, on: Option<bool>, n| {
            body.push(match on {
                Some(on) => Item::switch(g, name, "", on, (RADIO, n)),
                None => Item::info(g, name, "Not available"),
            });
        };
        radio("wifi", "Wi-Fi", y.wifi, 0);
        radio("bluetooth", "Bluetooth", y.bluetooth, 1);
        radio("flight", "Airplane mode", y.airplane, 2);
        if y.wifi != Some(true) {
            return;
        }
        body.push(Item::Head("Wi-Fi networks".into()));
        match &self.nets {
            None => body.push(Item::text("Looking for networks…")),
            Some(l) if l.is_empty() => body.push(Item::text("No networks in range.")),
            Some(l) => body.extend(l.iter().enumerate().map(|(i, n)| {
                let sub = match (n.active, n.known, n.kind) {
                    (true, ..) => "Connected",
                    (_, true, _) => "Saved",
                    (_, _, Kind::Other) => "Needs more than a password, so not from here",
                    (_, _, Kind::Open) => "Open: others can read what is sent",
                    _ => "",
                };
                let bars = ["▂", "▂▄", "▂▄▆", "▂▄▆█"][n.bars() as usize - 1];
                let end = if n.known {
                    End::Buttons(vec![("delete", (FORGET, i as i64))])
                } else {
                    End::Text(bars.into())
                };
                Item::Row(Row {
                    glyph: if n.kind == Kind::Open { "wifi" } else { "lock" },
                    title: n.name(),
                    sub: sub.into(),
                    end,
                    on: n.active,
                    msg: (n.kind != Kind::Other || n.known).then_some((NET, i as i64)),
                    ..Default::default()
                })
            })),
        }
    }

    fn security(&self, body: &mut Vec<Item>, cx: &Cx) {
        let m = self.secure(cx);
        body.push(Item::Head("Unlock with".into()));
        for (n, (g, t, s)) in [
            ("smartphone", "Swipe", "No protection"),
            ("calculate", "PIN", "4 to 16 digits"),
            ("keyboard", "Password", "The one of your account"),
        ]
        .into_iter()
        .enumerate()
        {
            body.push(Item::Row(Row {
                glyph: g,
                title: t.into(),
                sub: s.into(),
                end: End::Check(m as usize == n),
                on: m as usize == n,
                msg: Some((METHOD, n as i64)),
                ..Default::default()
            }));
        }
        if m == Method::Swipe {
            return;
        }
        self.fingers.view(body, FINGER);
        body.push(Item::Head("While locked".into()));
        body.push(Item::switch(
            "notes",
            "Show what notifications say",
            "Off shows only which app they are from",
            cx.cfg.on("lockNotes"),
            (METHOD, 10),
        ));
        body.push(Item::switch(
            "restart_alt",
            "Lock when the device starts",
            "Turn off if a login screen already asks",
            cx.cfg.on("lockOnStart"),
            (METHOD, 11),
        ));
    }

    fn dialog(&self, cx: &Cx) -> Option<Dialog> {
        let f = |i: usize| self.fields[i].as_str();
        let (title, mut body, ok) = match &self.ask {
            Ask::Nothing => return None,
            Ask::Join(n) => (n.name(), vec![field(0, "Password", f(0), true)], "Connect"),
            Ask::Lock(to) => {
                let now = self.secure(cx);
                let mut b = vec![];
                if now != Method::Swipe {
                    b.push((if now == Method::Pin { pin } else { |f| f })(field(
                        0,
                        if now == Method::Pin {
                            "Your PIN now"
                        } else {
                            "Your password now"
                        },
                        f(0),
                        true,
                    )));
                }
                match to {
                    Method::Swipe => {}
                    Method::Pin => b.extend([
                        pin(field(1, "New PIN, 4 to 16 digits", f(1), true)),
                        pin(field(2, "The same again", f(2), true)),
                    ]),
                    Method::Password => b.push(field(1, "Password of your account", f(1), true)),
                }
                (
                    ["Remove the lock?", "Set a PIN", "Use your password"][*to as usize].to_owned(),
                    b,
                    if *to == Method::Swipe {
                        "Remove"
                    } else {
                        "Set"
                    },
                )
            }
            Ask::Add => (
                "New user".into(),
                vec![
                    field(0, "Name", f(0), false),
                    field(1, "Login name", f(1), false),
                    field(2, "Their password", f(2), true),
                    field(3, "Your own password", f(3), true),
                ],
                "Add",
            ),
            Ask::Remove(p) => (
                format!("Remove {}?", p.full),
                vec![
                    Item::text("This deletes their files for good."),
                    field(3, "Your own password", f(3), true),
                ],
                "Delete user and files",
            ),
        };
        if !self.note.is_empty() || self.busy {
            body.push(Item::Text {
                text: if self.busy {
                    "One moment…".into()
                } else {
                    self.note.clone()
                },
                size: 14.0,
                dim: false,
                middle: false,
            });
        }
        let look = if matches!(self.ask, Ask::Remove(_)) {
            Look::Danger
        } else {
            Look::Filled
        };
        body.push(Item::Buttons(vec![
            press("Cancel", Look::Quiet, (CANCEL, 0)),
            press(ok, look, (OK, 0)),
        ]));
        Some(Dialog { title, body })
    }

    /// The dialog's main button.
    fn act(&mut self, cx: &mut Cx) {
        if self.busy {
            return;
        }
        let f = self.fields.clone();
        self.note.clear();
        match &self.ask {
            Ask::Nothing => return,
            Ask::Join(n) => {
                if f[0].chars().count() < 8 && n.kind == Kind::Psk {
                    self.note = "It has at least 8 characters".into();
                    return;
                }
                let n = n.clone();
                cx.work(move || Joined(wifi::join(&n, &f[0])));
            }
            Ask::Lock(to) => {
                if *to == Method::Pin && f[1] != f[2] {
                    self.note = "The two PINs differ".into();
                    return;
                }
                let (to, dir) = (*to, cx.cfg.dir().to_owned());
                cx.work(move || Did(Vault::load(&dir).change(&f[0], to, &f[1])));
            }
            Ask::Add => cx.work(move || Did(people::add(&f[3], &f[1], &f[0], &f[2]))),
            Ask::Remove(p) => {
                let name = p.name.clone();
                cx.work(move || Did(people::remove(&f[3], &name)));
            }
        }
        self.busy = true;
        cx.focus(None);
    }

    fn android(&self, body: &mut Vec<Item>) {
        let (t, s) = match self.droid.0 {
            "" => ("Looking", ""),
            "kernel" => (
                "This kernel can't run Android apps",
                "Waydroid needs the binder driver, which has to be part of the kernel",
            ),
            "missing" => (
                "Waydroid is not installed",
                "Install the waydroid package of your distribution, then come back",
            ),
            "init" => (
                "Waydroid needs its Android system",
                "Run this once in the terminal. It downloads about 1 GB: sudo waydroid init",
            ),
            "sound" => (
                "Sound is not running",
                "Waydroid needs PulseAudio, or PipeWire with its PulseAudio part (pipewire-pulse)",
            ),
            "stopped" => ("Ready to start", "Takes a moment the first time"),
            _ => ("Running", self.droid.1.as_str()),
        };
        body.extend([Item::Head("Waydroid".into()), Item::info("android", t, s)]);
        match self.droid.0 {
            "stopped" => body.push(Item::row(
                "play_arrow",
                if self.busy { "Starting" } else { "Start" },
                "",
                (DROID, 0),
            )),
            "running" => body.extend([
                Item::row("smartphone", "Open the Android screen", "", (DROID, 1)),
                Item::row(
                    "apps",
                    "Give each app its own window",
                    "Start Waydroid again afterwards",
                    (DROID, 2),
                ),
                Item::row("close", "Stop", "Frees memory and battery", (DROID, 3)),
            ]),
            _ => {}
        }
        body.push(Item::text(
            "Installed Android apps appear among your other apps.",
        ));
    }

    fn about(&self, body: &mut Vec<Item>, cx: &Cx) {
        if self.facts.is_empty() {
            body.push(Item::text("Looking…"));
            return;
        }
        // As phones from Xiaomi show it: the device large, then its main figures on tiles.
        let o = &self.overview;
        body.push(Item::Hero {
            top: o.model.clone(),
            name: "pShellMaterial".into(),
            sub: env!("CARGO_PKG_VERSION").into(),
        });
        // "3.1 / 16 GB": the unit once where both have it.
        let of = |(used, total): (u64, u64)| {
            let (u, t) = (bytes(used), bytes(total));
            match (u.rsplit_once(' '), t.rsplit_once(' ')) {
                (Some((n, a)), Some((_, b))) if a == b => format!("{n} / {t}"),
                _ => format!("{u} / {t}"),
            }
        };
        let part = |(used, total): (u64, u64)| (total > 0).then(|| used as f32 / total as f32);
        let (w, h) = ((cx.size.0 * cx.k) as i32, (cx.size.1 * cx.k) as i32);
        body.push(Item::Tiles(vec![
            Tile {
                glyph: "smartphone",
                title: "Device name".into(),
                value: if o.name.is_empty() {
                    o.model.clone()
                } else {
                    o.name.clone()
                },
                meter: None,
            },
            Tile {
                glyph: "storage",
                title: "Storage".into(),
                value: of(o.storage),
                meter: part(o.storage),
            },
        ]));
        let screen = if o.screen.is_empty() {
            format!("{} × {}", w.max(h), w.min(h))
        } else {
            o.screen.clone()
        };
        for (title, value) in [
            ("Processor", format!("{}, {} cores", o.processor, o.cores)),
            ("Memory", of(o.memory)),
            ("Screen", screen),
            ("System", o.system.clone()),
            ("Kernel", o.kernel.clone()),
        ] {
            body.push(Item::Row(Row {
                title: title.into(),
                end: End::Text(value),
                ..Default::default()
            }));
        }
        let mut n = 0;
        for (title, list) in &self.facts {
            body.push(Item::Head((*title).into()));
            for f in list {
                let hidden = f.private && !self.open.contains(f.name);
                body.push(Item::Row(Row {
                    title: f.name.into(),
                    sub: if hidden {
                        "Tap to show".into()
                    } else {
                        f.value.clone()
                    },
                    msg: f.private.then_some((FACT, n)),
                    tall: true,
                    ..Default::default()
                }));
                n += 1;
            }
        }
        body.push(Item::Head("Software licences".into()));
        body.push(Item::text("pShellMaterial © 2026 Poopware Laboratories. Free software under the GNU AGPL version 3 or later, without warranty."));
        body.push(Item::text("Licence texts, credits and third-party notices are in /usr/share/doc/pshellmaterial or /usr/share/licenses/pshellmaterial."));
        body.push(Item::Head("Start over".into()));
        body.push(Item::row(
            "smartphone",
            "Run the setup again",
            "Wi-Fi, colours, gestures and the lock",
            (SETUP, 0),
        ));
        body.push(Item::row(
            "restart_alt",
            if self.sure {
                "Tap again to reset every setting"
            } else {
                "Reset settings"
            },
            "Colours, layout and icons. Notes, files and the lock stay.",
            (RESET, 0),
        ));
    }

    fn icon(&self, body: &mut Vec<Item>, cx: &Cx) {
        let Some(app) = cx.apps.iter().find(|a| a.id == self.app) else {
            return;
        };
        let th = Theme::new(cx.cfg.seed(), cx.cfg.on("dark"), cx.cfg.str("style"));
        let face = crate::draw::icons::face(app, cx.cfg, &th, (72.0 * cx.k) as i32);
        let pick = |k: &str| {
            cx.cfg.all["icons"][&self.app][k]
                .as_str()
                .unwrap_or("")
                .to_owned()
        };
        body.push(Item::Cells {
            cols: 1,
            high: 112.0,
            gap: 0.0,
            list: vec![Cell {
                pic: Some(Pic(face.into())),
                label: app.name.clone(),
                ..Default::default()
            }],
        });
        if !cx.cfg.on("themedIcons") {
            body.push(Item::Head("Colour".into()));
            let now = pick("color");
            body.push(Item::Cells {
                cols: if cx.wide { 10 } else { 5 },
                high: 84.0,
                gap: 4.0,
                list: SEEDS
                    .iter()
                    .enumerate()
                    .map(|(n, (name, s))| Cell {
                        pic: Some(dot(*s, cx.k)),
                        label: name.to_string(),
                        on: now == format!("#{s:06x}"),
                        msg: Some((TINT, n as i64)),
                        ..Default::default()
                    })
                    .collect(),
            });
        }
        body.push(Item::Head("Symbol".into()));
        let now = pick("glyph");
        body.push(Item::Cells {
            cols: if cx.wide { 12 } else { 6 },
            high: 0.0,
            gap: 4.0,
            list: GLYPHS
                .iter()
                .enumerate()
                .map(|(n, g)| Cell {
                    glyph: g,
                    on: now == *g,
                    msg: Some((GLYPH, n as i64)),
                    ..Default::default()
                })
                .collect(),
        });
        body.push(Item::Buttons(vec![press(
            "Use its own icon",
            Look::Tonal,
            (PLAIN, 0),
        )]));
    }
    fn change_icon(&mut self, key: &str, v: String, cx: &mut Cx) {
        let mut all = cx.cfg.all["icons"].as_object().cloned().unwrap_or_default();
        if key.is_empty() {
            all.remove(&self.app);
        } else {
            let one = all
                .entry(self.app.clone())
                .or_insert_with(|| serde_json::json!({}));
            if let Some(o) = one.as_object_mut() {
                o.remove("file");
                o.insert(key.into(), v.into());
            }
        }
        self.set("icons", all, cx);
    }
}

/// A disc of one colour. Kept, because a new picture each time would be drawn again each time.
fn dot(rgb: u32, k: f32) -> Pic {
    use std::sync::Mutex;
    static MADE: Mutex<Vec<(u32, i32, Pic)>> = Mutex::new(vec![]);
    let px = (44.0 * k) as i32;
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(d) = made.iter().find(|d| (d.0, d.1) == (rgb, px)) {
        return d.2.clone();
    }
    let pic = Pic(crate::draw::icons::plate("circle", px, rgb).into());
    made.push((rgb, px, pic.clone()));
    pic
}

/// How a wallpaper is written in the settings: ours by name, because the folder may move.
fn paper(p: &std::path::Path) -> String {
    if crate::launcher::wallpaper_folders()
        .iter()
        .any(|d| p.parent() == Some(d))
    {
        format!(
            "picture:{}",
            p.file_stem().unwrap_or_default().to_string_lossy()
        )
    } else {
        format!("file://{}", p.to_string_lossy().replace(' ', "%20"))
    }
}

/// `locale -a` as (id, name): UTF-8 ones, without the C locale.
fn languages(listed: &str) -> Vec<(String, String)> {
    const NAMES: [(&str, &str); 34] = [
        ("ar", "العربية"),
        ("bg", "Български"),
        ("ca", "Català"),
        ("cs", "Čeština"),
        ("da", "Dansk"),
        ("de", "Deutsch"),
        ("el", "Ελληνικά"),
        ("en", "English"),
        ("es", "Español"),
        ("et", "Eesti"),
        ("fi", "Suomi"),
        ("fr", "Français"),
        ("he", "עברית"),
        ("hi", "हिन्दी"),
        ("hr", "Hrvatski"),
        ("hu", "Magyar"),
        ("id", "Indonesia"),
        ("it", "Italiano"),
        ("ja", "日本語"),
        ("ko", "한국어"),
        ("lt", "Lietuvių"),
        ("lv", "Latviešu"),
        ("nb", "Norsk bokmål"),
        ("nl", "Nederlands"),
        ("pl", "Polski"),
        ("pt", "Português"),
        ("ro", "Română"),
        ("ru", "Русский"),
        ("sk", "Slovenčina"),
        ("sl", "Slovenščina"),
        ("sv", "Svenska"),
        ("tr", "Türkçe"),
        ("uk", "Українська"),
        ("zh", "中文"),
    ];
    let one = |id: &str| {
        let (place, rest) = id.split_once('.')?;
        let set = rest.split('@').next()?.to_lowercase();
        let (lang, land) = place.split_once('_').unwrap_or((place, ""));
        if !matches!(set.as_str(), "utf8" | "utf-8") || !(2..4).contains(&lang.len()) {
            return None;
        }
        let name = NAMES.iter().find(|n| n.0 == lang).map_or(lang, |n| n.1);
        Some((
            id.to_owned(),
            if land.is_empty() {
                name.into()
            } else {
                format!("{name} ({land})")
            },
        ))
    };
    let mut all: Vec<_> = listed.split_whitespace().filter_map(one).collect();
    all.sort_by(|a, b| a.1.cmp(&b.1));
    all.dedup();
    all
}

impl App for Prefs {
    fn opened(&mut self, what: &str, cx: &mut Cx) {
        let name = PAGES
            .iter()
            .copied()
            .find(|p| *p == what)
            .unwrap_or("About");
        self.me = people::everyone()
            .into_iter()
            .find(|p| p.me)
            .map(|p| p.full)
            .filter(|n| !n.is_empty())
            .or_else(|| std::env::var("USER").ok())
            .unwrap_or_else(|| "You".into());
        self.go(name, cx);
    }

    fn view(&mut self, cx: &Cx) -> View {
        let mut body = vec![];
        self.table(&mut body, cx);
        let mut title = page(self.page).0.to_owned();
        let note = if matches!(self.ask, Ask::Nothing) {
            self.note.clone()
        } else {
            String::new()
        };
        match self.page {
            "Network" => self.network(&mut body, cx),
            "Security" => {
                // The PIN and the like first, then how the lock screen looks.
                let look = std::mem::take(&mut body);
                self.security(&mut body, cx);
                body.extend(look);
            }
            "Android" => self.android(&mut body),
            "About" => self.about(&mut body, cx),
            "Users" => {
                body.push(Item::Head("People on this device".into()));
                body.extend(self.people.iter().enumerate().map(|(i, p)| {
                    let end = if p.me {
                        End::None
                    } else {
                        End::Buttons(vec![("delete", (USER, i as i64))])
                    };
                    Item::Row(Row {
                        glyph: "person",
                        title: p.full.clone(),
                        sub: if p.me { "You".into() } else { p.name.clone() },
                        end,
                        ..Default::default()
                    })
                }));
                body.push(Item::row("add", "Add a user", "", (USER, -1)));
                body.push(Item::text("Each person has their own apps, files, colours and lock. To change over, hold the power button and choose Switch user. That closes your apps."));
            }
            "Language" => {
                let now = cx.cfg.str("language");
                let row = |name: &str, on, n| {
                    Item::Row(Row {
                        title: name.into(),
                        end: End::Check(on),
                        on,
                        msg: Some((LANG, n)),
                        ..Default::default()
                    })
                };
                body.push(row("Same as the system", now.is_empty(), -1));
                body.extend(
                    self.langs
                        .iter()
                        .enumerate()
                        .map(|(i, (id, name))| row(name, now == id, i as i64)),
                );
                body.push(Item::text("For apps, from their next start. The shell itself is only in English so far. More languages can be installed with your system's own tools."));
            }
            "Notifications" => {
                // Each app's volume, under the device's.
                let at = body
                    .iter()
                    .position(|i| matches!(i, Item::Head(h) if h == "Sounds"))
                    .unwrap_or(body.len());
                let mut more = vec![Item::Head("App volume".into())];
                match &self.streams {
                    None => more.push(Item::text("Looking for apps playing sound…")),
                    Some(l) if l.is_empty() => more.push(Item::text(
                        "Apps playing sound show here, each with its own volume.",
                    )),
                    Some(l) => more.extend(l.iter().enumerate().map(|(n, s)| Item::Slide {
                        glyph: if s.muted || s.volume == 0.0 {
                            "volume_off"
                        } else {
                            "music_note"
                        },
                        title: s.name.clone(),
                        shown: format!("{}%", (s.volume * 100.0).round()),
                        value: if s.muted { 0.0 } else { s.volume },
                        msg: (MIX, n as i64),
                    })),
                }
                body.splice(at..at, more);
                body.push(Item::row("chat", "Send a test notification", "", (TEST, 0)));
                let (known, muted) = (cx.cfg.list("notifiers"), cx.cfg.list("muted"));
                if !known.is_empty() {
                    body.push(Item::Head("Allow notifications from".into()));
                    body.extend(known.iter().enumerate().map(|(i, n)| {
                        Item::switch("", n.clone(), "", !muted.contains(n), (MUTE, i as i64))
                    }));
                }
            }
            "Terminal" => self.term.view(&mut body, TERM, self.busy),
            "IconPicker" => {
                let custom = &cx.cfg.all["icons"];
                body.extend(cx.apps.iter().enumerate().map(|(i, a)| {
                    let g = GLYPHS
                        .iter()
                        .copied()
                        .find(|g| *g == a.glyph)
                        .unwrap_or("apps");
                    Item::row(
                        g,
                        a.name.clone(),
                        if custom.get(&a.id).is_some() {
                            "Changed"
                        } else {
                            ""
                        },
                        (APP, i as i64),
                    )
                }));
            }
            "Icon" => {
                title = "Icon".into();
                self.icon(&mut body, cx);
            }
            _ => {}
        }
        let two = self.two_panes(cx);
        if two {
            self.badges(cx);
        }
        if two && self.from.is_empty() {
            // The bar is over the list; the page has its name on top.
            body.insert(
                0,
                Item::Text {
                    text: std::mem::replace(&mut title, "Settings".into()),
                    size: 24.0,
                    dim: false,
                    middle: false,
                },
            );
        }
        View {
            title,
            // Beside the list, only pages within a page go back.
            back: !two || !self.from.is_empty(),
            body,
            side: if two { self.side() } else { vec![] },
            side_part: 36,
            said: note,
            dialog: self.dialog(cx),
            ..Default::default()
        }
    }

    fn tap(&mut self, (kind, n): Msg, cx: &mut Cx) {
        self.note.clear();
        let at = n.max(0) as usize;
        if kind == SIDE {
            if let Some(p) = crate::launcher::settings::PAGES.get(at) {
                self.go(p.0, cx);
            }
            return;
        }
        match kind {
            ITEM => match page(self.page).1.get(at) {
                Some(Switch(k, ..)) => {
                    let on = !cx.cfg.on(k);
                    self.set(k, on, cx);
                }
                Some(Page(p, ..)) => self.go(p, cx),
                _ => {}
            },
            CHOICE => {
                if let Some(Pick(k, _, l)) = page(self.page).1.get(at / 100)
                    && let Some((v, _)) = l.get(at % 100)
                {
                    let v = value(v, &cx.cfg.all[*k]);
                    self.set(k, v, cx);
                }
            }
            SEED => self.set("seed", format!("#{:06x}", SEEDS[at].1), cx),
            PAPER if n == -2 => cx.out.push(Out::Go("gallery", String::new())),
            PAPER => {
                let v = if n < 0 {
                    "bloom".into()
                } else {
                    self.papers.get(at).map(|p| paper(p)).unwrap_or_default()
                };
                // The colours follow a picture, as on Android.
                if let Some(c) = self
                    .papers
                    .get(at)
                    .filter(|_| n >= 0)
                    .and_then(|p| crate::draw::theme::seed_of(p))
                {
                    cx.set("seed", format!("#{c:06x}"));
                }
                self.set("wallpaper", v, cx);
            }
            TILE => {
                let (k, mut on) = (TILES[at].0, cx.cfg.list("tiles"));
                if on.iter().any(|t| t == k) {
                    on.retain(|t| t != k)
                } else {
                    on.push(k.into())
                }
                self.set("tiles", on, cx);
            }
            CUT => {
                cutout::choose(cx.cfg, at);
                cx.out.extend([
                    Out::Save(vec!["cutout", "cutX", "cutY", "cutW", "cutH"]),
                    Out::Reload,
                ]);
            }
            CUTS => {
                let on = !cx.cfg.on("cutOutline");
                self.set("cutOutline", on, cx);
            }
            RADIO => {
                let y = cx.sys;
                let c = [
                    Change::Wifi(y.wifi != Some(true)),
                    Change::Bluetooth(y.bluetooth != Some(true)),
                    Change::Airplane(y.airplane != Some(true)),
                ][at.min(2)];
                cx.change(c);
            }
            NET => {
                let Some(net) = self.nets.as_ref().and_then(|l| l.get(at)).cloned() else {
                    return;
                };
                if net.active || self.busy {
                } else if net.known || net.kind == Kind::Open {
                    self.note = format!("Connecting to {}…", net.name());
                    self.busy = true;
                    cx.work(move || Joined(wifi::join(&net, "")));
                } else {
                    self.ask(Ask::Join(net), Some(0), cx);
                }
            }
            FORGET => {
                if let Some(net) = self.nets.as_ref().and_then(|l| l.get(at)).cloned() {
                    self.note = format!("Forgetting {}", net.name());
                    cx.work(move || Joined(wifi::forget(&net)));
                }
            }
            OK => self.act(cx),
            CANCEL => self.ask(Ask::Nothing, None, cx),
            METHOD if n == 10 || n == 11 => {
                let k = if n == 10 { "lockNotes" } else { "lockOnStart" };
                let on = !cx.cfg.on(k);
                self.set(k, on, cx);
            }
            METHOD => {
                let to = [Method::Swipe, Method::Pin, Method::Password][at.min(2)];
                let now = self.secure(cx);
                if to != now || to == Method::Pin {
                    self.ask(
                        Ask::Lock(to),
                        Some(if now == Method::Swipe { 1 } else { 0 }),
                        cx,
                    );
                }
            }
            USER if n < 0 => self.ask(Ask::Add, Some(0), cx),
            USER => {
                if let Some(p) = self.people.get(at).cloned() {
                    self.ask(Ask::Remove(p), Some(3), cx);
                }
            }
            LANG => {
                let v = if n < 0 {
                    String::new()
                } else {
                    self.langs.get(at).map(|l| l.0.clone()).unwrap_or_default()
                };
                self.set("language", v, cx);
            }
            DROID => {
                let run = |l: &[&str]| Out::Run(l.iter().map(|s| s.to_string()).collect());
                cx.out.push(match n {
                    0 => run(&["waydroid", "session", "start"]),
                    1 => run(&["waydroid", "show-full-ui"]),
                    2 => run(&[
                        "waydroid",
                        "prop",
                        "set",
                        "persist.waydroid.multi_windows",
                        "true",
                    ]),
                    _ => run(&["waydroid", "session", "stop"]),
                });
                self.busy = n == 0;
            }
            FACT => {
                if let Some(f) = self.facts.iter().flat_map(|g| &g.1).nth(at)
                    && !self.open.remove(f.name)
                {
                    self.open.insert(f.name);
                }
            }
            SETUP => cx.out.push(Out::Go("setup", String::new())),
            RESET if self.sure => {
                self.sure = false;
                let keys = crate::config::reset(cx.cfg);
                cx.out.extend([Out::Save(keys), Out::Reload]);
                self.note = "Settings are as they were at first".into();
            }
            RESET => self.sure = true,
            APP => {
                if let Some(a) = cx.apps.get(at) {
                    self.app = a.id.clone();
                    self.go("Icon", cx);
                }
            }
            GLYPH => self.change_icon("glyph", GLYPHS[at].into(), cx),
            TINT => self.change_icon("color", format!("#{:06x}", SEEDS[at].1), cx),
            PLAIN => self.change_icon("", String::new(), cx),
            MUTE => {
                let (known, mut muted) = (cx.cfg.list("notifiers"), cx.cfg.list("muted"));
                if let Some(k) = known.get(at) {
                    if muted.contains(k) {
                        muted.retain(|m| m != k)
                    } else {
                        muted.push(k.clone())
                    }
                    self.set("muted", muted, cx);
                }
            }
            TEST => cx.out.push(Out::Note {
                title: "Test notification".into(),
                body: "This is how notifications look.".into(),
            }),
            TERM if !self.busy => {
                self.busy = true;
                self.note = if n == 0 {
                    "Installing. This can take a while…".into()
                } else {
                    String::new()
                };
                cx.work(move || {
                    match if n == 0 {
                        crate::apps::terminal::install()
                    } else {
                        crate::apps::terminal::rollback()
                    } {
                        Ok(()) => Term(crate::apps::terminal::state()),
                        Err(e) => Term(crate::apps::terminal::State {
                            error: e,
                            ..crate::apps::terminal::state()
                        }),
                    }
                });
            }
            FINGER => self.fingers.tap(n, cx),
            _ => {}
        }
    }

    fn slide(&mut self, (kind, n): Msg, v: f32, up: bool, cx: &mut Cx) {
        let (key, a, b, step) = match kind {
            MIX => {
                let Some(s) = self.streams.as_mut().and_then(|l| l.get_mut(n as usize)) else {
                    return;
                };
                let old = s.volume;
                (s.volume, s.muted) = (v, v == 0.0);
                // Not for every pixel a finger moves: each step of five, and where it lets go.
                if up || ((old * 20.0).round() != (v * 20.0).round()) {
                    let name = s.name.clone();
                    cx.work(move || {
                        for id in mixer::ids_of(&name) {
                            mixer::set(id, v);
                        }
                        Mixed
                    });
                }
                return;
            }
            CUTS => {
                let (k, _, a, b) = cutout::SLIDES[(n as usize).min(3)];
                (k, a, b, if k == "cutX" { 0.0025 } else { 0.5 })
            }
            _ => match page(self.page).1.get(n as usize) {
                Some(Range(k, _, a, b, s, _)) => (*k, *a, *b, *s),
                Some(Light) => return cx.change(Change::Brightness(v)),
                Some(Volume) => return cx.change(Change::Volume(v)),
                _ => return,
            },
        };
        let v = a + ((b - a) * v / step).round() * step;
        let v = (v as f64 * 10000.0).round() / 10000.0;
        if up {
            // Drawing everything again is too slow to follow the finger.
            self.set(
                key,
                if step >= 1.0 {
                    serde_json::Value::from(v as i64)
                } else {
                    v.into()
                },
                cx,
            );
        } else {
            cx.cfg.all.insert(key.into(), v.into());
        }
    }

    fn text(&mut self, id: u16, t: String, _: &mut Cx) {
        if id == FIND {
            self.query = t;
            return;
        }
        let i = id as usize;
        if matches!(self.ask, Ask::Add)
            && i == 0
            && self.fields[1] == people::login(&self.fields[0])
        {
            self.fields[1] = people::login(&t);
        }
        if i < 4 {
            self.fields[i] = t;
        }
    }
    fn enter(&mut self, id: u16, cx: &mut Cx) {
        if id == FIND {
            // The first page found.
            use crate::launcher::settings::{PAGES as LIST, finds};
            let q = self.query.trim().to_lowercase();
            if let Some(p) = LIST.iter().find(|(p, _, n, s)| finds(p, n, s, &q)) {
                self.go(p.0, cx);
            }
            cx.focus(None);
            return;
        }
        let order: &[u16] = match self.ask {
            Ask::Lock(Method::Pin) => &[0, 1, 2],
            Ask::Lock(Method::Password) => &[0, 1],
            Ask::Add => &[0, 1, 2, 3],
            _ => &[],
        };
        match order.iter().find(|o| **o > id) {
            Some(next) => cx.focus(Some(*next)),
            None => self.act(cx),
        }
    }

    fn back(&mut self, cx: &mut Cx) -> bool {
        if !matches!(self.ask, Ask::Nothing) {
            self.ask(Ask::Nothing, None, cx);
        } else if self.two_panes(cx) && !self.query.is_empty() {
            // Back from a search first leaves the search.
            self.query.clear();
            cx.focus(None);
        } else if self.from.is_empty() && self.two_panes(cx) {
            cx.out.push(Out::Close);
        } else if self.from.is_empty() {
            cx.out.push(Out::Go("settings", String::new()));
        } else {
            self.go(self.from, cx);
        }
        true
    }
    fn left(&mut self, cx: &mut Cx) {
        // Passwords that were typed don't stay.
        (self.ask, self.fields) = (Ask::Nothing, Default::default());
        self.fingers.stop();
        let _ = cx;
    }

    fn done(&mut self, r: Done, cx: &mut Cx) {
        let r = match r.downcast::<pictures::Loaded>() {
            Ok(l) => return self.small.got(*l, cx, 320),
            Err(r) => r,
        };
        let r = match r.downcast::<crate::services::finger::Told>() {
            Ok(t) => return self.fingers.told(*t, cx),
            Err(r) => r,
        };
        if let Some(Streams(l)) = r.downcast_ref() {
            self.streams = Some(l.clone());
        } else if r.is::<Mixed>() {
        } else if let Some(Nets(l)) = r.downcast_ref() {
            self.nets = Some(l.clone().unwrap_or_default());
        } else if let Some(Joined(r)) = r.downcast_ref() {
            self.busy = false;
            match r {
                Ok(()) => self.ask(Ask::Nothing, None, cx),
                Err(e) => self.note = e.clone(),
            }
            cx.change(Change::Refresh);
            cx.work(|| Nets(wifi::look(false)));
        } else if let Some(Did(r)) = r.downcast_ref() {
            self.busy = false;
            match r {
                Ok(()) => {
                    self.ask(Ask::Nothing, None, cx);
                    self.note = "Done".into();
                }
                Err(e) => {
                    (self.note, self.fields[0]) = (
                        e.clone(),
                        if matches!(self.ask, Ask::Lock(_)) {
                            String::new()
                        } else {
                            self.fields[0].clone()
                        },
                    )
                }
            }
            if self.page == "Users" {
                self.people = people::everyone();
            }
        } else if let Ok(r) = r
            .downcast::<Langs>()
            .map(|l| self.langs = l.0)
            .or_else(|r| {
                r.downcast::<Facts>()
                    .map(|f| (self.facts, self.overview) = (f.0, f.1))
            })
            .or_else(|r| {
                r.downcast::<Droid>().map(|d| {
                    self.busy &= d.0 != "running";
                    self.droid = (d.0, d.1);
                })
            })
            .or_else(|r| {
                r.downcast::<Term>().map(|t| {
                    self.busy = false;
                    self.note = t.0.error.clone();
                    self.term = t.0;
                })
            })
            .or_else(|r| {
                r.downcast::<Papers>().map(|p| {
                    self.papers = p.0;
                    self.small.want(self.papers.clone(), cx, 320);
                })
            })
        {
            r
        } else {
            self.busy = false;
        }
    }

    fn every(&self) -> Option<f64> {
        match self.page {
            "Network" => Some(10.0),
            "Android" => Some(3.0),
            "About" => Some(30.0),
            "Security" if self.fingers.busy() => Some(0.2),
            _ => None,
        }
    }
    fn beat(&mut self, cx: &mut Cx) {
        match self.page {
            "Network" if !self.busy && cx.sys.wifi == Some(true) => {
                cx.work(|| Nets(wifi::look(true)))
            }
            "Android" => self.droid_look(cx),
            "About" => cx.work(|| Facts(about::all(), about::overview())),
            "Security" => self.fingers.beat(cx),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn languages_by_their_own_names() {
        let l = languages("C\nC.utf8\nPOSIX\nde_DE.utf8\nde_AT\nen_GB.UTF-8\nsr_RS.utf8@latin\n");
        assert_eq!(
            l.iter().map(|l| l.1.as_str()).collect::<Vec<_>>(),
            ["Deutsch (DE)", "English (GB)", "sr (RS)"]
        );
    }
    #[test]
    fn times() {
        assert_eq!(
            [0.0, 45.0, 60.0, 150.0].map(|v| shown(v, Time)),
            ["Never", "45 seconds", "1 min", "2 min 30 s"]
        );
    }
}
