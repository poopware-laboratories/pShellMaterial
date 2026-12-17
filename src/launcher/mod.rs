// SPDX-License-Identifier: AGPL-3.0-or-later
//! The home screen: what it shows and how it answers to touch. Knows nothing about the hardware.
//!
//! The screen is at most three layers, bottom to top. Each is drawn when its content changes and then only
//! moved. The bottom one holds everything that stays in place: wallpaper, status bar, dock and search bar.
//!
//! The upper two must not cover each other: where they do, the first Tegras add them up instead of putting
//! one over the other. So the pages end where the app list begins, and while a menu or folder is open the
//! icons of the page are drawn on the bottom layer ("flat") and the pages layer is off.

use crate::apps::App;
use crate::config::{Config, Place};
use crate::draw::icons;
use crate::draw::motion::{Roll, Speed, Spring};
use crate::draw::surface::{Rect, Surface, color};
use crate::draw::text::{Text, Weight};
use crate::draw::theme::Theme;
use crate::services::line::{Line, Order};
use std::collections::HashMap;

mod battery;
mod calculator;
mod desktop;
pub mod cutout;
mod host;
mod keys;
mod locker;
mod pop;
mod recents;
pub mod settings;
mod shade;
mod timepiece;
mod widgets;
mod window;
#[cfg(target_os = "linux")]
pub use keys::key_for;
pub use keys::{Key, Typing};
pub use locker::Leave;
pub use pop::Media;
pub use shade::{Change, Note, System};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Id {
    Base,
    Pages,
    Sheet,
    Over,
    Thumb,
    App,
    Keys,
    Shade,
    Level,
    List,
    Fab,
    /// An app that is almost as small as its icon.
    Mini,
    Lock,
    /// A picture of the screen with something in front: the menu of the power button.
    Cover,
    /// The home screen as it was when the app list began to rise, and below it the same blurred.
    Behind,
}
pub const LAYERS: usize = 15;

/// A picture, and which part of it changed since the screen last took it.
#[derive(Default)]
pub struct Layer {
    pub s: Surface,
    pub damage: Vec<Rect>,
    pub opaque: bool,
}

impl Layer {
    pub fn touch(&mut self, r: Rect) {
        let r = r.clip(&self.s.bounds());
        if r.empty() {
            return;
        }
        if r == self.s.bounds() {
            self.damage.clear();
        }
        if !self.damage.iter().any(|d| d.clip(&r) == r) {
            self.damage.push(r);
        }
    }
    fn set(&mut self, s: Surface) {
        self.s = s;
        self.touch(self.s.bounds());
    }
}

/// Part of a layer somewhere on the screen. Another size than `from` means scaled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Put {
    pub id: Id,
    pub from: Rect,
    pub to: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Launch(App),
    Save(Vec<&'static str>),
    /// For the app in front.
    Finger(Touch, i32, f32, f32),
    Type(Key),
    /// A file, for whichever program it belongs to.
    Open(std::path::PathBuf),
    Run(Vec<String>),
    Phone(Order),
    /// On or off.
    Screen(bool),
    Leave(Leave),
    /// An event that has a sound, and whether it may be heard.
    Sound(&'static str, bool),
    Quiet(&'static str),
    /// To the player: PlayPause, Next or Previous.
    Play(&'static str),
    /// A key of a real keyboard, for the app in front.
    Key(u16, i32),
    /// Ends an app.
    Close(String),
    /// Whether the fingerprint reader should wait for a finger.
    Scan(bool),
    Back,
    /// No app is in front any more.
    Home,
    Change(Change),
    NoteOpen(u32),
    NoteGone(u32),
    Screenshot,
}

/// Who follows a finger until it is lifted.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Owner {
    Shell,
    Keys,
    App,
    Lock,
    Pop,
}

/// What the shell's own finger is for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Home,
    /// On the status bar: from there the shade can be pulled down.
    Status,
    Shade,
    Window,
}

#[derive(Clone, Debug, PartialEq)]
enum Do {
    Settings(&'static str),
    AllApps,
    Recent,
    WidgetPicker,
    AddWidget(widgets::Kind),
    EditWidget(usize, widgets::EditKind),
    RemoveWidget(usize),
    Open(String),
    AddHome(String),
    Remove(String),
    OutOfFolder(String, String),
    ToDock(String),
    OutOfDock(String),
}

#[derive(Clone, Debug, PartialEq)]
enum Over {
    None,
    Menu(Vec<(Rect, Do)>),
    Folder(String, Vec<(Rect, String)>),
    Icon,
}

#[derive(Clone, Debug, PartialEq)]
enum Hit {
    Nothing,
    Home(String),
    Widget(usize),
    Dock(String),
    Drawer(String),
    Search,
    Item(usize),
    Inside,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    None,
    Pressed,
    /// Held long enough for a menu; moving on picks the icon up.
    Held,
    Pages,
    Sheet,
    List,
    Letters,
    Carry,
    /// Up from the bottom edge, with the app list open: home.
    Away,
    Dead,
}

struct Dims {
    status: i32,
    bar: cutout::Bar,
    cut: Option<cutout::Cut>,
    pages: Rect,
    cols: i32,
    rows: i32,
    dock: Rect,
    search: Rect,
    dots: i32,
    icon: i32,
    head: i32,
    dcols: i32,
    cell: i32,
    margin: i32,
}

const MAX_SIDE: i32 = 4096; // of a layer, on the Xoom's display controller
const HOLD: f64 = 0.4;

pub struct Launcher {
    pub w: i32,
    pub h: i32,
    k: f32,
    pub cfg: Config,
    theme: Theme,
    apps: Vec<App>,
    text: Text,
    faces: HashMap<String, Surface>,
    wall: Surface,
    /// Whether the Behind layer shows the home screen as it is now.
    behind_ok: bool,
    /// What is behind the keyboard, frosted, taken as it comes up.
    keys_back: Option<Surface>,
    /// Something behind the keyboard changed since; when it was last taken; and whether it is being taken.
    frost_stale: bool,
    frost_at: f64,
    frosting: bool,
    /// The wallpaper with its shading, to draw on again.
    wall_under: Option<Surface>,
    pub layers: [Layer; LAYERS],
    d: Dims,
    placed: Vec<(String, Place)>,
    pages: usize,
    first: usize, // the page at the left edge of the pages layer
    now: String,
    /// The network's speed, in bytes a second, while the status bar shows it.
    net_speed: Option<f64>,
    date: (String, String),
    battery: Option<(u8, bool)>,
    wifi: bool,
    page: Spring,
    sheet: Spring,
    /// The arrow above the dock: 1 points up, 0 is flat. And how it was last drawn, in tenths.
    caret: Spring,
    caret_drawn: i32,
    roll: Roll,
    letters: Vec<(char, i32)>,
    letter: Option<char>,
    stamped: bool,
    square: bool, // the corners of the app list, once it fills the screen
    flat: Option<Vec<Rect>>,
    flat_left: u8,
    caught: bool, // a finger went down on a page that was still moving
    over: Over,
    over_at: Rect,
    over_from: (f32, f32),
    zoom: Spring,
    grip: Grip,
    hit: Hit,
    lit: Option<(Id, Rect, Surface)>,
    down: (f32, f32),
    last: (f32, f32),
    from: f32,
    since: f64,
    edge: f64,
    speed: Speed,
    clock: f64,
    carried: Option<String>,
    widgets: widgets::Widgets,
    mode: Mode,
    watch: timepiece::Clock,
    calc: calculator::Calculator,
    panel: settings::Panel,
    owners: Vec<(i32, Owner)>,
    /// What was typed into the search field, and which apps that leaves in the list.
    query: String,
    listed: Vec<usize>,
    want_keys: bool,
    keys: keys::Keys,
    shade: shade::Shade,
    system: System,
    window: Option<window::Window>,
    hosts: host::Hosts,
    pub line: Line,
    lock: locker::Locker,
    pop: pop::Pop,
    recents: recents::Recents,
    card: window::Card,
    /// The hint about gestures was shown since the start.
    taught: bool,
    /// There is a sensor for how the device is held.
    rotates: bool,
    turn: u8,
    /// The wallpaper for the other way round.
    other_wall: Option<Surface>,
    /// Until when the calendar was looked at.
    reminded: Option<chrono::NaiveDateTime>,
    actions: Vec<Action>,
    /// How many pixels were drawn. Doesn't grow while something only moves.
    pub redraws: u64,
    desk: desktop::Desk,
}

/// Where the wallpapers that come with the shell are.
pub fn wallpaper_folders() -> Vec<std::path::PathBuf> {
    let own = std::env::var_os("PSHELL_WALLPAPERS").map(Into::into);
    own.into_iter()
        .chain(["/usr/share/pshellmaterial/wallpapers".into()])
        .collect()
}
/// Those, and pictures of the user's own.
pub fn wallpapers() -> Vec<std::path::PathBuf> {
    use crate::native::storage::{Kind, kind, xdg};
    let list = |d: std::path::PathBuf| {
        let mut l: Vec<_> = std::fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| kind(&p.to_string_lossy()) == Kind::Picture)
            .collect();
        l.sort();
        l
    };
    let mut all: Vec<_> = wallpaper_folders().into_iter().flat_map(list).collect();
    let mine = xdg("XDG_PICTURES_DIR", "Pictures");
    all.extend(
        list(mine.join("Wallpapers"))
            .into_iter()
            .chain(list(mine))
            .take(60),
    );
    all
}

use pshell_kit::pen::mix;
pub use desktop::{LEFT, Mouse, Win};

impl Launcher {
    pub fn new(w: i32, h: i32, k: f32, cfg: Config, apps: Vec<App>) -> Result<Launcher, String> {
        let theme = Theme::new(cfg.seed(), cfg.on("dark"), cfg.str("style"));
        let line = Line::load(cfg.dir());
        let lock = locker::Locker::new(crate::users::lock::Vault::load(cfg.dir()));
        let mut l = Launcher {
            w,
            h,
            k,
            theme,
            apps,
            text: Text::new()?,
            faces: HashMap::new(),
            wall: Surface::default(),
            behind_ok: false,
            keys_back: None,
            frost_stale: false,
            frost_at: 0.0,
            frosting: false,
            wall_under: None,
            layers: Default::default(),
            d: Self::dims(w, h, k, &cfg, 0),
            cfg,
            placed: vec![],
            pages: 1,
            first: 0,
            now: String::new(),
            net_speed: None,
            date: Default::default(),
            battery: None,
            wifi: false,
            page: Spring::new(0.0, 15.0, 0.5),
            sheet: Spring::new(0.0, 15.0, 0.5),
            caret: Spring::new(1.0, 18.0, 0.01).bouncy(0.35),
            caret_drawn: i32::MIN,
            roll: Roll::default(),
            letters: vec![],
            letter: None,
            stamped: false,
            square: false,
            flat: None,
            flat_left: 0,
            caught: false,
            over: Over::None,
            over_at: Rect::default(),
            over_from: (0.0, 0.0),
            zoom: Spring::new(1.0, 26.0, 0.004),
            grip: Grip::None,
            hit: Hit::Nothing,
            lit: None,
            down: (0.0, 0.0),
            last: (0.0, 0.0),
            from: 0.0,
            since: 0.0,
            edge: 0.0,
            speed: Speed::default(),
            clock: 0.0,
            carried: None,
            widgets: Default::default(),
            mode: Mode::Home,
            owners: vec![],
            watch: Default::default(),
            calc: Default::default(),
            panel: settings::Panel::default(),
            query: String::new(),
            listed: vec![],
            want_keys: false,
            keys: keys::Keys::new(),
            shade: shade::Shade::new(),
            system: System::default(),
            window: None,
            hosts: Default::default(),
            line,
            lock,
            pop: Default::default(),
            recents: Default::default(),
            card: Default::default(),
            taught: false,
            rotates: false,
            turn: 0,
            other_wall: None,
            reminded: None,
            actions: vec![],
            redraws: 0,
            desk: Default::default(),
        };
        for id in [Id::Base, Id::App, Id::Keys, Id::List] {
            l.layers[id as usize].opaque = true;
        }
        l.reload();
        Ok(l)
    }

    /// Draws everything again: after a change of settings or apps.
    pub fn reload(&mut self) {
        crate::draw::motion::set_scale(self.cfg.num("animScale"));
        self.theme = Theme::new(self.cfg.seed(), self.cfg.on("dark"), self.cfg.str("style"));
        self.d = Self::dims(self.w, self.h, self.k, &self.cfg, self.turn);
        self.faces.clear();
        self.other_wall = None;
        self.wall = self.wallpaper();
        self.keys_back = None;
        self.draw_all();
    }

    pub fn set_rotates(&mut self) {
        self.rotates = true;
        self.shade_changed();
    }
    /// Nothing is under a finger or open that would lose its place.
    pub fn calm(&self) -> bool {
        self.owners.is_empty()
            && !self.lock.menu
            && !self.recents.on
            && self.carried.is_none()
            && self.shade.open.x == 0.0
            && (self.window.is_none() || self.settled())
    }
    /// The screen has another shape now: the device was turned.
    pub fn resize(&mut self, w: i32, h: i32, turn: u8) {
        if (w, h, turn) == (self.w, self.h, self.turn) {
            return;
        }
        let same = (w, h) == (self.w, self.h);
        self.cancel_widget_edit();
        self.stamp_list();
        self.stamp_host();
        let app = (self.desk.on || self.window.is_some())
            .then(|| self.layers[Id::App as usize].s.clone());
        let (page, opened) = (self.page_now(), self.opened());
        self.hide_keys(true);
        self.close_over();
        (self.grip, self.want_keys, self.stamped) = (Grip::None, false, false);
        (self.w, self.h, self.turn) = (w, h, turn);
        if self.desk.on {
            self.desk_step(0.0, 0.0);
        }
        self.d = Self::dims(w, h, self.k, &self.cfg, turn);
        if !same {
            let wall = self
                .other_wall
                .take()
                .filter(|o| (o.w, o.h) == (w, h))
                .unwrap_or_else(|| self.wallpaper());
            self.other_wall = Some(std::mem::replace(&mut self.wall, wall));
        }
        self.page.jump((page * w as usize) as f32);
        self.sheet.jump(if opened { h as f32 } else { 0.0 });
        self.pop.until = 0.0;
        let l = &mut self.layers[Id::App as usize];
        l.set(Surface::new(w, h));
        if let Some(a) = app {
            // Until the app has drawn itself in its new shape.
            l.s.stretch(&a, a.bounds(), Rect::new(0, 0, w, h));
        }
        self.window_moved();
        self.draw_all();
        self.shade_changed();
    }

    fn draw_all(&mut self) {
        self.widgets.edit = None;
        self.desk.all = self.desk.on;
        (self.flat, self.lit) = (None, None);
        self.arrange();
        let last = (self.pages - 1) as f32 * self.w as f32;
        if self.page.to > last {
            self.page.jump(last);
        }
        self.refresh_widgets();
        self.draw_base();
        self.draw_pages();
        self.search();
        self.draw_thumb();
        self.draw_frame();
        self.draw_settings();
        self.draw_calculator();
        self.draw_clock();
        self.host_again();
        self.lock_changed();
    }

    fn dims(w: i32, h: i32, k: f32, cfg: &crate::config::Settings, turn: u8) -> Dims {
        let px = |v: f32| (v * k).round() as i32;
        let wide = w > px(700.0);
        // A tablet: room both ways, so larger icons in fewer, wider columns.
        let roomy = wide && h >= px(600.0);
        let icon = px(cfg.int("iconSize", 40, 76) as f32 * if roomy { 1.3 } else { 1.0 });
        let margin = px(if wide { 32.0 } else { 12.0 });
        let searching = cfg.on("showSearch") && h >= px(480.0);
        let sw = if wide {
            px(560.0).min(w - 2 * margin)
        } else {
            w - px(48.0)
        };
        let search = Rect::new(
            (w - sw) / 2,
            h - px(if searching { 52.0 + 40.0 } else { 14.0 }),
            sw,
            px(if searching { 52.0 } else { 0.0 }),
        );
        let dock = Rect::new(
            margin,
            search.y - icon - px(28.0),
            w - 2 * margin,
            icon + px(20.0),
        );
        let cut = if turn % 2 == 1 {
            None
        } else {
            cutout::of(cfg, w, h)
        };
        // A phone on its side has no room for more than icons.
        let low = h < px(480.0);
        let pad = px(cfg.int("statusPad", 4, 60) as f32).min(w / 6);
        let bar = if turn % 2 == 1 {
            cutout::side_bar(cfg, w, h, turn, pad, k)
        } else {
            cutout::bar(cut, w, pad, k)
        };
        let status = bar.height;
        let top = status
            + px(if !cfg.on("showGlance") || low {
                12.0
            } else if roomy {
                170.0
            } else {
                122.0
            });
        let dots = dock.y - px(30.0);
        let cols = if roomy {
            ((w - 2 * margin) / px(170.0)).clamp(4, 7)
        } else if wide {
            (w - px(24.0)) / px(112.0)
        } else {
            cfg.int("columns", 3, 6)
        };
        let dcols = if wide {
            ((w - 2 * margin) / px(118.0)).max(4)
        } else {
            cfg.int("drawerColumns", 3, 7)
        };
        let cell = icon + px(if cfg.on("labels") { 48.0 } else { 26.0 });
        let pages = Rect::new(0, top, w, (dots - px(10.0) - top).max(1));
        let rows = cfg
            .int("rows", 3, 7)
            .min(pages.h / (icon + px(if cfg.on("labels") { 28.0 } else { 6.0 })))
            .max(1);
        Dims {
            status,
            bar,
            cut,
            pages,
            cols,
            rows,
            dock,
            search,
            dots,
            icon,
            head: status + px(84.0),
            dcols,
            cell,
            margin,
        }
    }

    fn px(&self, v: f32) -> i32 {
        (v * self.k).round() as i32
    }
    fn app(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.id == id)
    }
    fn dock(&self) -> Vec<String> {
        self.cfg
            .list("dock")
            .into_iter()
            .filter(|a| self.app(a).is_some())
            .take(6)
            .collect()
    }

    // --- pictures --------------------------------------------------------

    fn wallpaper(&self) -> Surface {
        let (w, h) = (self.w, self.h);
        let name = self.cfg.str("wallpaper");
        let file = if let Some(n) = name.strip_prefix("picture:") {
            wallpaper_folders()
                .into_iter()
                .map(|d| d.join(format!("{n}.jpg")))
                .find(|f| f.is_file())
        } else {
            name.strip_prefix("file://")
                .map(|f| f.replace("%20", " ").into())
        };
        if let Some(s) = file.and_then(|f| Surface::open(&f)) {
            return s.covering(w, h);
        }
        let t = &self.theme;
        let mut s = Surface::new(w, h);
        s.clear(
            s.bounds(),
            0xff00_0000
                | if t.dark {
                    t.surface
                } else {
                    mix(t.surface, t.primary_container, 0.45)
                },
        );
        let (a, b, c) = if t.dark {
            (
                mix(t.surface, t.primary_container, 0.75),
                mix(t.surface, t.tertiary_container, 0.6),
                mix(t.surface, t.secondary_container, 0.7),
            )
        } else {
            (
                mix(t.primary_container, t.primary, 0.12),
                t.tertiary_container,
                mix(t.secondary_container, t.primary, 0.08),
            )
        };
        // "Bloom", as the Python shell drew it.
        for (size, x, y, lobes, depth, turn, c) in [
            (1.25, 0.2, 0.3, 9.0, 0.06, 8.0, a),
            (0.7, -0.22, 0.56, 6.0, 0.1, 20.0, b),
            (0.42, 0.66, 0.2, 12.0, 0.05, 0.0, c),
        ] {
            let i = icons::turned_cookie((w as f32 * size) as i32, lobes, depth, turn, c);
            s.draw(
                &i,
                i.bounds(),
                (w as f32 * x) as i32,
                (h as f32 * y) as i32,
                1.0,
            );
        }
        s
    }

    /// Text on the wallpaper, and whether it needs a shadow.
    fn ink(&self) -> (u32, bool) {
        let picture = self.cfg.str("wallpaper").contains(':');
        match self.cfg.str("wallpaperInk") {
            "dark" if picture => (0xff1c_1b1f, false),
            _ if picture => (0xffff_ffff, true),
            _ => (0xff00_0000 | self.theme.text, false),
        }
    }

    fn face(&mut self, id: &str) -> Surface {
        if let Some(s) = self.faces.get(id) {
            return s.clone();
        }
        let px = self.d.icon;
        let s = if let Some((_, apps)) = self.cfg.folder(id) {
            let mut s = icons::plate(
                "circle",
                px,
                if self.theme.dark {
                    self.theme.container_highest
                } else {
                    self.theme.container_high
                },
            );
            let small = px * 34 / 100;
            let gap = px * 5 / 100;
            let from = (px - 2 * small - gap) / 2;
            let shown: Vec<String> = apps
                .into_iter()
                .filter(|a| self.app(a).is_some())
                .take(4)
                .collect();
            for (i, a) in shown.iter().enumerate() {
                let f = self.face(a).resized(small, small);
                s.draw(
                    &f,
                    f.bounds(),
                    from + i as i32 % 2 * (small + gap),
                    from + i as i32 / 2 * (small + gap),
                    1.0,
                );
            }
            s
        } else if let Some(a) = self.app(id) {
            icons::face(a, &self.cfg, &self.theme, px)
        } else {
            Surface::new(px, px)
        };
        self.faces.insert(id.into(), s.clone());
        s
    }

    fn label(&self, id: &str) -> String {
        match self.cfg.folder(id) {
            Some((n, _)) => n,
            None => self.app(id).map(|a| a.name.clone()).unwrap_or_default(),
        }
    }

    /// An icon with its name below, centred on `cx`.
    fn draw_app(&mut self, on: Id, id: &str, cx: i32, top: i32, w: i32, ink: Option<(u32, bool)>) {
        let f = self.face(id);
        let icon = self.d.icon;
        // Larger icons, as on a tablet, have larger names.
        let (size, base) = if icon > self.px(64.0) {
            (14.0 * self.k, top + icon + self.px(22.0))
        } else {
            (12.0 * self.k, top + icon + self.px(19.0))
        };
        let name = self.label(id);
        let s = &mut self.layers[on as usize].s;
        s.draw(&f, f.bounds(), cx - icon / 2, top, 1.0);
        if let Some((c, shade)) = ink {
            let l = self.text.line(&name, size, Weight::Regular, (w - 8) as f32);
            self.text
                .draw_shaded(s, &l, cx as f32 - l.width / 2.0, base as f32, c, shade);
        }
    }

    fn drew(&mut self, id: Id, r: Rect) {
        self.redraws += (r.w * r.h) as u64;
        self.layers[id as usize].touch(r);
        // What the keyboard frosts changed under it.
        if id == Id::App
            && !self.frosting
            && self.keys_back.is_some()
            && self.keys.up.x > 0.0
            && r.y + r.h > self.h - self.keys_height()
        {
            self.frost_stale = true;
        }
    }

    fn draw_base(&mut self) {
        // The home screen changes, and with it what the app list blurs.
        self.behind_ok = false;
        self.layers[0].s = self.wall.clone();
        let (w, h) = (self.w, self.h);
        let (ink, shade) = self.ink();
        if shade {
            let (top, low) = (self.px(90.0), self.px(170.0));
            let s = &mut self.layers[0].s;
            s.veil(Rect::new(0, 0, w, top), 0, 0.28, 0.0);
            s.veil(Rect::new(0, h - low, w, low), 0, 0.0, 0.30);
        }
        self.wall_under = Some(self.layers[0].s.clone());
        self.draw_status();
        for (i, id) in self.dock().iter().enumerate() {
            let r = self.dock_cell(i);
            self.draw_app(Id::Base, id, r.x + r.w / 2, r.y + self.px(8.0), r.w, None);
        }
        if self.d.search.h > 0 {
            let r = self.d.search;
            let t = &self.theme;
            // Flat, a little see-through, as in the Python shell.
            let (back, ic, dim) = (
                mix(
                    self.wall_at(r.x + r.w / 2, r.y + r.h / 2),
                    t.container_high,
                    0.75,
                ),
                t.primary,
                t.text_dim,
            );
            let g = icons::glyph("search", self.px(22.0), ic);
            let hint = self
                .text
                .line("Search apps", 15.0 * self.k, Weight::Regular, r.w as f32);
            let (gx, gy, tx, ty) = (
                r.x + self.px(18.0),
                r.y + (r.h - g.h) / 2,
                r.x + self.px(52.0),
                r.y as f32 + r.h as f32 / 2.0 + 5.4 * self.k,
            );
            let s = &mut self.layers[0].s;
            s.round(r, r.h as f32 / 2.0, 0xff00_0000 | back);
            s.draw(&g, g.bounds(), gx, gy, 1.0);
            self.text.draw(s, &hint, tx as f32, ty, 0xff00_0000 | dim);
        }
        self.draw_dots();
        self.caret_drawn = i32::MIN;
        self.draw_caret();
        self.draw_pill(Id::Base, h - self.nav(), ink);
        self.drew(Id::Base, Rect::new(0, 0, w, h));
    }

    /// Puts the wallpaper back before drawing on it again.
    fn wipe(&mut self, r: Rect) {
        if let Some(u) = &self.wall_under {
            let r = r.clip(&u.bounds());
            for y in r.y..r.y + r.h {
                let i = (y * u.w + r.x) as usize;
                self.layers[0].s.px[i..i + r.w as usize]
                    .copy_from_slice(&u.px[i..i + r.w as usize]);
            }
        }
    }

    /// Clock, Wi-Fi and battery, at some height of a layer.
    fn status_on(&mut self, on: Id, at: i32, ink: u32, shade: bool) {
        let bar = self.d.bar;
        let shared = bar.left == bar.right;
        let mid = at + bar.middle;
        let glyph = |name: &str, px: i32| icons::glyph(name, px, ink & 0xff_ffff);
        let bell = (self.cfg.on("showNotifIcons") && !self.shade.notes.is_empty())
            .then(|| glyph("notifications", self.px(15.0)));
        let wifi = (self.wifi && self.cfg.on("showWifi")).then(|| glyph("wifi", self.px(16.0)));
        let battery = self
            .battery
            .filter(|_| self.cfg.str("batteryStyle") != "none")
            .map(|(n, charging)| self.battery_icon(n, charging, ink));
        // The network's speed, two lines of small numbers as on Samsung phones.
        let meter = self.net_speed.filter(|_| self.cfg.on("netSpeed")).map(|b| {
            let (n, unit) = speed(b);
            let size = 9.0 * self.k;
            let (a, b) = (
                self.text.line(&n, size, Weight::Medium, f32::MAX),
                self.text.line(&unit, size, Weight::Regular, f32::MAX),
            );
            let w = a.width.max(b.width).ceil() as i32 + 1;
            let mut m = Surface::new(w, (22.0 * self.k) as i32);
            let c = 0xff00_0000 | (ink & 0xff_ffff);
            self.text
                .draw(&mut m, &a, (w as f32 - a.width) / 2.0, 9.5 * self.k, c);
            self.text
                .draw(&mut m, &b, (w as f32 - b.width) / 2.0, 20.0 * self.k, c);
            m
        });
        let gap = (6.0 * self.k) as i32;
        let s = &mut self.layers[on as usize].s;
        let mut right = bar.right.1;
        // The clock goes before anything else when there is little room.
        let least = bar.right.0 + if shared { (44.0 * self.k) as i32 } else { 0 };
        for g in [battery, wifi, meter]
            .into_iter()
            .flatten()
            .filter(|g| bar.right.1 - g.w >= least)
        {
            if right - g.w < least {
                break;
            }
            right -= g.w;
            s.draw(&g, g.bounds(), right, mid - g.h / 2, 1.0);
            right -= gap;
        }
        let (from, to) = if shared {
            (bar.left.0, right)
        } else {
            bar.left
        };
        let room = (to - from).max(1) as f32;
        // With the date beside it, when chosen and there is room: "14:35 Tue 15".
        let dated = format!(
            "{}  {} {}",
            self.now,
            self.date.0.chars().take(3).collect::<String>(),
            self.date.1.split(' ').next().unwrap_or("")
        );
        let mut t = self
            .text
            .line(&self.now, 13.5 * self.k, Weight::Medium, f32::MAX);
        if self.cfg.on("clockDate") && !self.date.0.is_empty() {
            let d = self
                .text
                .line(&dated, 13.5 * self.k, Weight::Medium, f32::MAX);
            if d.width <= room {
                t = d;
            }
        }
        if t.width > room {
            // Rather no seconds than half a time.
            let short = self
                .now
                .splitn(3, ':')
                .take(2)
                .collect::<Vec<_>>()
                .join(":");
            t = self.text.line(&short, 13.5 * self.k, Weight::Medium, room);
        }
        let tw = t.width.ceil() as i32;
        let x = match self.cfg.str("clockPos") {
            // In the middle only where no camera is.
            "center" if self.d.cut.is_none() || mid - at > self.d.bar.height / 2 + gap => {
                ((self.w - tw) / 2).min(to - tw).max(from)
            }
            "right" if shared => (to - tw).max(from),
            _ => from,
        };
        self.text
            .draw_shaded(s, &t, x as f32, mid as f32 + 4.8 * self.k, ink, shade);
        // Beside the clock: to its right, or on the left when the clock is elsewhere.
        let (mut bx, end) = if x == from {
            (x + tw + gap, to)
        } else {
            (from, x - gap)
        };
        if let Some(g) = bell
            && bx + g.w <= end
        {
            s.draw(&g, g.bounds(), bx, mid - g.h / 2, 1.0);
            bx += g.w + gap;
        }
        self.pop.chip = Rect::default();
        if let Some((name, what, _)) = &self.pop.doing {
            let (pad, side) = ((8.0 * self.k) as i32, (14.0 * self.k) as i32);
            let room = (end - bx - 2 * pad - side - gap).min((150.0 * self.k) as i32);
            let l = self
                .text
                .line(what, 12.0 * self.k, Weight::Medium, room.max(0) as f32);
            if room as f32 >= 34.0 * self.k {
                let high = (20.0 * self.k) as i32;
                let r = Rect::new(
                    bx,
                    mid - high / 2,
                    l.width.ceil() as i32 + 2 * pad + side + gap / 2,
                    high,
                );
                s.round(r, high as f32 / 2.0, 0xff00_0000 | self.theme.primary);
                let g = icons::glyph(name, side, self.theme.on_primary);
                s.draw(&g, g.bounds(), r.x + pad, mid - g.h / 2, 1.0);
                self.text.draw(
                    s,
                    &l,
                    (r.x + pad + side + gap / 2) as f32,
                    mid as f32 + 4.3 * self.k,
                    0xff00_0000 | self.theme.on_primary,
                );
                self.pop.chip = Rect::new(r.x, 0, r.w, self.d.status);
            }
        }
        if let (Some(c), true) = (self.d.cut, self.cfg.on("cutOutline")) {
            self.outline(on, at, c);
        }
    }

    /// A line around the camera, to line the settings up with the glass.
    fn outline(&mut self, on: Id, at: i32, c: cutout::Cut) {
        let n = (2.0 * self.k) as i32;
        let r = Rect::new(
            c.x as i32 - n,
            at + c.y as i32 - n,
            c.w as i32 + 2 * n,
            c.h as i32 + 2 * n,
        );
        let hole = Rect::new(r.x + n, r.y + n, r.w - 2 * n, r.h - 2 * n);
        let mut s = Surface::new(r.w, r.h);
        s.round(s.bounds(), r.w.min(r.h) as f32 / 2.0, 0xffe5_3935);
        s.round(
            Rect::new(n, n, hole.w, hole.h),
            hole.w.min(hole.h) as f32 / 2.0,
            0xff00_0000,
        );
        self.layers[on as usize]
            .s
            .draw(&s, s.bounds(), r.x, r.y, 1.0);
    }

    fn draw_status(&mut self) {
        // The clock behind the app list moved on: its blurred copy is taken again when next needed.
        self.behind_ok = false;
        let (ink, shade) = self.ink();
        let pad = self.px(22.0);
        let area = Rect::new(0, 0, self.w, self.d.pages.y);
        self.wipe(area);
        self.status_on(Id::Base, 0, ink, shade);
        if self.cfg.on("showGlance") && self.h >= self.px(480.0) && !self.date.0.is_empty() {
            // The day, large, and the date under it; larger on a tablet.
            let max = self.w as f32 * 0.8;
            let big = self.w > self.px(700.0) && self.h >= self.px(600.0);
            let (a, b, gap, down) = if big {
                (56.0, 22.0, 36.0, 96.0)
            } else {
                (34.0, 16.0, 24.0, 64.0)
            };
            let day = self
                .text
                .line(&self.date.0, a * self.k, Weight::Regular, max);
            let date = self
                .text
                .line(&self.date.1, b * self.k, Weight::Regular, max);
            let dim = if shade {
                ink
            } else {
                0xff00_0000 | self.theme.text_dim
            };
            let x = if big {
                self.d.margin + self.px(12.0)
            } else {
                self.px(28.0).max(pad)
            } as f32;
            let y = self.d.status as f32 + down * self.k;
            let s = &mut self.layers[0].s;
            self.text.draw_shaded(s, &day, x, y, ink, shade);
            self.text
                .draw_shaded(s, &date, x, y + gap * self.k, dim, shade);
        }
        self.drew(Id::Base, area);
    }

    /// The arrow that shows where the app list is, as in Trebuchet. Drawn again only when its bend changes.
    fn draw_caret(&mut self) {
        let q = (self.caret.x * 10.0).round() as i32;
        if q == self.caret_drawn || self.d.search.h == 0 && self.d.dock.h == 0 {
            return;
        }
        self.caret_drawn = q;
        let (ink, _) = self.ink();
        let size = self.px(32.0);
        let area = Rect::new(
            self.w / 2 - size / 2,
            self.d.dock.y - self.px(18.0),
            size,
            size / 2,
        );
        self.wipe(area);
        let rise = 14.0 * q as f32 / 10.0;
        let (y0, y1) = (50.0 + rise / 2.0, 50.0 - rise / 2.0);
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><path d="M28 {y0:.1}L50 {y1:.1}L72 {y0:.1}" fill="none" stroke="#{:06x}" stroke-width="7" stroke-linecap="round" stroke-linejoin="round" opacity="0.85"/></svg>"##,
            ink & 0xff_ffff
        );
        if let Some(c) = icons::svg(svg.as_bytes(), size) {
            self.layers[0].s.draw(
                &c,
                Rect::new(0, size / 4, size, area.h),
                area.x,
                area.y,
                1.0,
            );
        }
        self.drew(Id::Base, area);
    }

    fn draw_dots(&mut self) {
        let (ink, _) = self.ink();
        let (size, gap, y) = (self.px(6.0), self.px(7.0), self.d.dots);
        let area = Rect::new(0, y - size, self.w, size * 2);
        self.wipe(area);
        let n = self.pages as i32;
        if n > 1 {
            let on = self.page_now() as i32;
            let mut x = (self.w - n * size - (n - 1) * gap) / 2;
            for i in 0..n {
                self.layers[0].s.round(
                    Rect::new(x, y - size / 2, size, size),
                    size as f32 / 2.0,
                    color(ink, if i == on { 0.95 } else { 0.4 }),
                );
                x += size + gap;
            }
        }
        self.drew(Id::Base, area);
    }

    /// Gives every icon a place. Icons that were never moved fill the free ones, low on the page where thumbs reach.
    fn arrange(&mut self) {
        self.arrange_widgets();
        let (cols, rows) = (self.d.cols as usize, self.d.rows as usize);
        let (mut out, mut rest): (Vec<(String, Place)>, Vec<String>) = (vec![], vec![]);
        for id in self.cfg.list("home") {
            let real = self.app(&id).is_some()
                || self
                    .cfg
                    .folder(&id)
                    .is_some_and(|f| f.1.iter().any(|a| self.app(a).is_some()));
            if !real {
                continue;
            }
            match self.cfg.place(&id) {
                Some(p)
                    if p.column < cols
                        && p.row < rows
                        && p.page < 30
                        && !self.widget_occupied(p)
                        && !out.iter().any(|o| o.1 == p) =>
                {
                    out.push((id, p))
                }
                _ => rest.push(id),
            }
        }
        let mut i = rows.saturating_sub(rest.len().div_ceil(cols)) * cols;
        let mut page = 0;
        for id in rest {
            loop {
                let p = Place {
                    page,
                    column: i % cols,
                    row: i / cols,
                };
                i += 1;
                if i >= cols * rows {
                    (i, page) = (0, page + 1);
                }
                if !self.widget_occupied(p) && !out.iter().any(|o| o.1 == p) {
                    out.push((id, p));
                    break;
                }
            }
        }
        self.pages = out
            .iter()
            .map(|o| o.1.page + 1)
            .chain(self.widgets.layout.iter().map(|w| w.place.page + 1))
            .max()
            .unwrap_or(1);
        self.placed = out;
    }

    fn window(&self) -> usize {
        self.total().min((MAX_SIDE / self.w).max(1) as usize)
    }
    /// Pages, with an empty one to drop on while an icon is carried.
    fn total(&self) -> usize {
        self.pages + usize::from(self.carried.is_some() || self.widget_extra_page())
    }
    fn page_now(&self) -> usize {
        (self.page.to / self.w as f32)
            .round()
            .clamp(0.0, self.total() as f32 - 1.0) as usize
    }

    fn cell(&self, p: Place) -> Rect {
        // In line with the dock on a tablet.
        let side = if self.w > self.px(700.0) && self.h >= self.px(600.0) {
            self.d.margin
        } else {
            self.px(12.0)
        };
        let (cw, ch) = (
            (self.w - 2 * side) as f32 / self.d.cols as f32,
            self.d.pages.h as f32 / self.d.rows as f32,
        );
        Rect::new(
            side + (p.column as f32 * cw) as i32,
            (p.row as f32 * ch) as i32,
            cw as i32,
            ch as i32,
        )
    }
    /// Where the icon itself is in its cell.
    fn icon_top(&self, cell: Rect) -> i32 {
        let label = if self.cfg.on("labels") {
            self.px(24.0)
        } else {
            0
        };
        cell.y + (cell.h - self.d.icon - label) / 2
    }
    fn dock_cell(&self, i: usize) -> Rect {
        let n = self.dock().len().max(1) as i32;
        let w = (self.d.dock.w / n).min(self.px(112.0));
        Rect::new(
            (self.w - w * n) / 2 + w * i as i32,
            self.d.dock.y,
            w,
            self.d.dock.h,
        )
    }

    fn draw_pages(&mut self) {
        // The home screen changes, and with it what the app list blurs.
        self.behind_ok = false;
        self.unflatten();
        let n = self.window();
        self.first = self.page_now().saturating_sub(n / 2).min(self.total() - n);
        let mut s = Surface::new(self.w * n as i32, self.d.pages.h);
        std::mem::swap(&mut self.layers[Id::Pages as usize].s, &mut s);
        let ink = self.cfg.on("labels").then(|| self.ink());
        for (id, p) in self.placed.clone() {
            if p.page < self.first || p.page >= self.first + n || self.carried.as_ref() == Some(&id)
            {
                continue;
            }
            let c = self.cell(p);
            let x = (p.page - self.first) as i32 * self.w + c.x + c.w / 2;
            self.draw_app(Id::Pages, &id, x, self.icon_top(c), c.w, ink);
        }
        for i in 0..n {
            self.paint_widgets(Id::Pages, self.first + i, i as i32 * self.w, 0);
        }
        let b = self.layers[Id::Pages as usize].s.bounds();
        self.drew(Id::Pages, b);
    }

    // --- all apps --------------------------------------------------------

    fn slot(&self, i: usize) -> Rect {
        let w = (self.w - 2 * self.d.margin) / self.d.dcols;
        let i = i as i32;
        Rect::new(
            self.d.margin + i % self.d.dcols * w,
            self.d.head + i / self.d.dcols * self.d.cell,
            w,
            self.d.cell,
        )
    }

    fn draw_sheet(&mut self) {
        // More apps than fit in one layer: smaller steps between them instead of losing some.
        let most = ((MAX_SIDE - self.d.head - self.px(24.0)) / self.d.cell).max(1);
        self.d.dcols = self
            .d
            .dcols
            .max((self.listed.len() as i32 + most - 1) / most);
        let rows = (self.listed.len() as i32 + self.d.dcols - 1) / self.d.dcols;
        let h = (self.d.head + rows * self.d.cell + self.px(24.0)).max(self.h);
        if (
            self.layers[Id::Sheet as usize].s.w,
            self.layers[Id::Sheet as usize].s.h,
        ) != (self.w, h)
        {
            self.layers[Id::Sheet as usize].s = Surface::new(self.w, h);
        }
        self.draw_head(0);
        self.sheet_back(Rect::new(0, self.d.head, self.w, h - self.d.head));
        let ink = self
            .cfg
            .on("labels")
            .then_some((0xff00_0000 | self.theme.text, false));
        self.letters.clear();
        if self.listed.is_empty() {
            let l = self.text.line(
                "No apps found",
                15.0 * self.k,
                Weight::Regular,
                self.w as f32,
            );
            let (x, y) = (
                (self.w as f32 - l.width) / 2.0,
                self.d.head as f32 + 48.0 * self.k,
            );
            self.text.draw(
                &mut self.layers[Id::Sheet as usize].s,
                &l,
                x,
                y,
                0xff00_0000 | self.theme.text_dim,
            );
        }
        for i in 0..self.listed.len() {
            let a = self.listed[i];
            let (id, r) = (self.apps[a].id.clone(), self.slot(i));
            self.draw_app(Id::Sheet, &id, r.x + r.w / 2, r.y + self.px(10.0), r.w, ink);
            let c = self.apps[a].name.chars().next().map_or('#', |c| {
                if c.is_alphabetic() {
                    c.to_uppercase().next().unwrap_or(c)
                } else {
                    '#'
                }
            });
            if self.letters.last().is_none_or(|l| l.0 != c) {
                self.letters.push((c, r.y - self.d.head));
            }
        }
        self.roll.max = (h - self.h) as f32;
        self.stamped = false;
        self.drew(Id::Sheet, Rect::new(0, 0, self.w, h));
    }

    /// The top of the app list, at any height of its layer.
    /// Whether the app list shows the home screen blurred through it.
    pub fn blurs(&self) -> bool {
        self.cfg.on("blur")
    }

    /// The app list's background: its colour, or with blur that colour over what is behind it.
    fn sheet_back(&mut self, r: Rect) {
        let back = self.theme.container;
        let veil = if self.theme.dark { 0.72 } else { 0.66 };
        let blur = self.blurs();
        let s = &mut self.layers[Id::Sheet as usize].s;
        let r = r.clip(&s.bounds());
        if blur {
            s.clear(r, 0);
            s.fill(r, crate::draw::surface::color(back, veil));
        } else {
            s.clear(r, 0xff00_0000 | back);
        }
    }

    /// Takes the home screen as it is, and a blurred copy below it. Once each time the app list rises: the
    /// list then only moves over it, as it did before blur.
    fn snap_behind(&mut self) {
        let (w, h) = (self.w, self.h);
        let mut puts = vec![Put {
            id: Id::Base,
            from: Rect::new(0, 0, w, h),
            to: Rect::new(0, 0, w, h),
        }];
        let x = self.page.x.round() as i32 - self.first as i32 * w;
        let seen =
            Rect::new(x, 0, w, self.d.pages.h).clip(&self.layers[Id::Pages as usize].s.bounds());
        if !seen.empty() {
            puts.push(Put {
                id: Id::Pages,
                from: seen,
                to: Rect::new(seen.x - x, self.d.pages.y, seen.w, seen.h),
            });
        }
        let mut home = Surface::new(w, h);
        self.compose_scene(&mut home, &puts);
        let soft = home.blurred();
        let mut s = Surface::new(w, 2 * h);
        let n = (w * h) as usize;
        s.px[..n].copy_from_slice(&home.px);
        s.px[n..].copy_from_slice(&soft.px);
        self.layers[Id::Behind as usize].s = s;
        self.layers[Id::Behind as usize].opaque = true;
        self.behind_ok = true;
        self.redraws += 2 * (w * h) as u64;
        self.layers[Id::Behind as usize].touch(Rect::new(0, 0, w, 2 * h));
    }

    fn drawer_search_bar(&self, at: i32) -> Rect {
        let w = (self.w - 2 * self.d.margin - self.px(12.0)).min(self.px(640.0));
        Rect::new(
            (self.w - w) / 2,
            at + self.d.status + self.px(18.0),
            w,
            self.px(48.0),
        )
    }

    fn draw_head(&mut self, at: i32) {
        let (w, head, r) = (self.w, self.d.head, self.px(28.0) as f32);
        let t = &self.theme;
        let (field, dim, ic) = (
            0xff00_0000 | t.container_highest,
            0xff00_0000 | t.text_dim,
            t.text_dim,
        );
        let top = at + self.d.status;
        let bar = self.drawer_search_bar(at);
        let g = icons::glyph("search", self.px(22.0), ic);
        let (typing, asked) = (self.keys.to == Typing::Search, !self.query.is_empty());
        let words = if asked {
            self.query.as_str()
        } else if typing {
            ""
        } else {
            "Search apps"
        };
        let hint = self.text.line(
            words,
            15.5 * self.k,
            Weight::Regular,
            (bar.w - self.px(110.0)) as f32,
        );
        let (caret, bright) = (0xff00_0000 | t.primary, 0xff00_0000 | t.text);
        let clear = asked.then(|| icons::glyph("close", self.px(20.0), ic));
        let grip = Rect::new(
            (w - self.px(32.0)) / 2,
            top + self.px(5.0),
            self.px(32.0),
            self.px(4.0),
        );
        let (gx, tx, ty) = (
            bar.x + self.px(18.0),
            (bar.x + self.px(52.0)) as f32,
            bar.y as f32 + bar.h as f32 / 2.0 + 5.6 * self.k,
        );
        self.sheet_back(Rect::new(0, at, w, head));
        let s = &mut self.layers[Id::Sheet as usize].s;
        if !self.square {
            s.cut_top_corners(Rect::new(0, at, w, head), r);
        }
        s.round(grip, grip.h as f32 / 2.0, color(dim, 0.5));
        s.round(bar, bar.h as f32 / 2.0, field);
        s.draw(&g, g.bounds(), gx, bar.y + (bar.h - g.h) / 2, 1.0);
        self.text
            .draw(s, &hint, tx, ty, if asked { bright } else { dim });
        if typing {
            let (cw, ch) = (((1.5 * self.k) as i32).max(2), (20.0 * self.k) as i32);
            s.fill(
                Rect::new(
                    (tx + hint.width) as i32 + 2,
                    bar.y + (bar.h - ch) / 2,
                    cw,
                    ch,
                ),
                caret,
            );
        }
        if let Some(g) = clear {
            s.draw(
                &g,
                g.bounds(),
                bar.x + bar.w - bar.h / 2 - g.w / 2,
                bar.y + (bar.h - g.h) / 2,
                1.0,
            );
        }
        if self.square || at > 0 {
            self.status_on(Id::Sheet, at, 0xff00_0000 | self.theme.text, false);
        }
    }

    /// The list has round corners while it moves. When it fills the screen it has none, and shows the
    /// status bar itself, which is below it then.
    fn corners(&mut self, square: bool) {
        if std::mem::replace(&mut self.square, square) == square || self.stamped {
            return;
        }
        let r = self.px(28.0);
        let strip = Rect::new(0, 0, self.w, self.d.status.max(r));
        self.sheet_back(strip);
        if square {
            self.status_on(Id::Sheet, 0, 0xff00_0000 | self.theme.text, false);
        } else {
            let s = &mut self.layers[Id::Sheet as usize].s;
            s.cut_top_corners(strip, r as f32);
        }
        self.drew(Id::Sheet, strip);
    }

    /// Draws the icons of this page on the bottom layer.
    fn flatten(&mut self) {
        self.unflatten();
        let (page, ink) = (self.page_now(), self.cfg.on("labels").then(|| self.ink()));
        let mut areas = vec![];
        for (id, p) in self.placed.clone() {
            if p.page == page && self.carried.as_ref() != Some(&id) {
                let c = self.cell(p);
                let y = self.d.pages.y;
                self.draw_app(Id::Base, &id, c.x + c.w / 2, y + self.icon_top(c), c.w, ink);
                let r = Rect::new(c.x, y + c.y, c.w, c.h);
                self.drew(Id::Base, r);
                areas.push(r);
            }
        }
        for r in self.paint_widgets(Id::Base, page, 0, self.d.pages.y) {
            self.drew(Id::Base, r);
            areas.push(r);
        }
        (self.flat, self.flat_left) = (Some(areas), 2);
    }
    fn unflatten(&mut self) {
        for r in self.flat.take().unwrap_or_default() {
            self.wipe(r);
            self.drew(Id::Base, r);
        }
    }

    /// The scroll handle at the right, with the letter while a finger holds it.
    fn draw_thumb(&mut self) {
        let (w, h) = (self.px(88.0), self.px(56.0));
        let mut s = Surface::new(w, h);
        let t = &self.theme;
        let (bar, len) = (self.px(5.0), self.px(44.0));
        s.round(
            Rect::new(w - self.px(6.0) - bar, (h - len) / 2, bar, len),
            bar as f32 / 2.0,
            0xff00_0000
                | if self.letter.is_some() {
                    t.primary
                } else {
                    t.outline
                },
        );
        if let Some(c) = self.letter {
            s.round_corners(
                Rect::new(0, 0, h, h),
                [
                    h as f32 / 2.0,
                    h as f32 / 2.0,
                    self.px(6.0) as f32,
                    h as f32 / 2.0,
                ],
                0xff00_0000 | t.primary,
            );
            let ink = 0xff00_0000 | t.on_primary;
            let l = self
                .text
                .line(&c.to_string(), 26.0 * self.k, Weight::Medium, h as f32);
            self.text.draw(
                &mut s,
                &l,
                (h as f32 - l.width) / 2.0,
                h as f32 / 2.0 + 9.5 * self.k,
                ink,
            );
        }
        self.layers[Id::Thumb as usize].set(s);
        self.redraws += (w * h) as u64;
    }

    // --- menus and folders -----------------------------------------------

    fn shown_over(&mut self, s: Surface, at: Rect, from: (f32, f32)) {
        self.layers[Id::Over as usize].set(s);
        self.redraws += (at.w * at.h) as u64;
        (self.over_at, self.over_from) = (at, from);
        // Whatever was settling by its last pixels is there now.
        self.page.jump(self.page.to);
        self.sheet.jump(self.sheet.to);
        self.zoom.x = 0.72;
        self.zoom.go(1.0, 0.0);
    }

    /// Rows beside an icon, or around a point of the wallpaper.
    fn menu(&mut self, items: Vec<(&str, &str, Do)>, around: Rect) {
        let (row, gap, w, m) = (self.px(48.0), self.px(2.0), self.px(224.0), self.px(10.0));
        let n = items.len() as i32;
        let h = n * row + (n - 1) * gap;
        let mut s = Surface::new(w + 2 * m, h + 2 * m);
        let big = self.px(20.0) as f32;
        let small = self.px(5.0) as f32;
        let blur = m as f32 * 0.8;
        s.shadow(Rect::new(m, m, w, h), big, blur, 1, 0.30);
        let mut rows = vec![];
        for (i, (text, icon, what)) in items.into_iter().enumerate() {
            let i = i as i32;
            let r = Rect::new(m, m + i * (row + gap), w, row);
            let (a, b) = (
                if i == 0 { big } else { small },
                if i == n - 1 { big } else { small },
            );
            s.round_corners(
                r,
                [a, a, b, b],
                0xff00_0000
                    | if self.theme.dark {
                        self.theme.container_highest
                    } else {
                        self.theme.surface
                    },
            );
            let g = icons::glyph(icon, self.px(21.0), self.theme.text_dim);
            s.draw(
                &g,
                g.bounds(),
                r.x + self.px(16.0),
                r.y + (row - g.h) / 2,
                1.0,
            );
            let l = self.text.line(
                text,
                14.5 * self.k,
                Weight::Medium,
                (w - self.px(64.0)) as f32,
            );
            let (x, y) = (
                (r.x + self.px(52.0)) as f32,
                r.y as f32 + row as f32 / 2.0 + 5.2 * self.k,
            );
            self.text
                .draw(&mut s, &l, x, y, 0xff00_0000 | self.theme.text);
            rows.push((r, what));
        }
        let (cx, _) = around.middle();
        // Above the icon when there is room, as Trebuchet does.
        let above = around.y - s.h + m / 2;
        let least = if self.opened() {
            self.d.head
        } else {
            self.d.status
        };
        let y = if above >= least {
            above
        } else {
            (around.y + around.h - m / 2).min(self.h - s.h)
        };
        let x = (cx as i32 - s.w / 2).clamp(0, self.w - s.w);
        let at = Rect::new(x, y, s.w, s.h);
        self.over = Over::Menu(rows);
        self.shown_over(
            s,
            at,
            (
                cx,
                if above >= least {
                    (y + at.h) as f32
                } else {
                    y as f32
                },
            ),
        );
    }

    fn open_folder(&mut self, id: &str, around: Rect) {
        let Some((name, apps)) = self.cfg.folder(id) else {
            return;
        };
        let apps: Vec<String> = apps.into_iter().filter(|a| self.app(a).is_some()).collect();
        let cols = (apps.len() as f32).sqrt().ceil().clamp(2.0, 4.0) as i32;
        let (cw, ch, pad, m) = (
            self.px(92.0),
            self.d.icon + self.px(44.0),
            self.px(14.0),
            self.px(12.0),
        );
        let rows = (apps.len() as i32 + cols - 1) / cols;
        let (w, h) = (cols * cw + 2 * pad, rows * ch + 2 * pad + self.px(40.0));
        let mut s = Surface::new(w + 2 * m, h + 2 * m);
        let back = if self.theme.dark {
            self.theme.container_high
        } else {
            self.theme.surface
        };
        let panel = Rect::new(m, m, w, h);
        s.shadow(panel, self.px(28.0) as f32, m as f32 * 0.8, 2, 0.32);
        s.round(panel, self.px(28.0) as f32, 0xff00_0000 | back);
        let (ink, dim) = (
            0xff00_0000 | self.theme.text,
            0xff00_0000 | self.theme.text_dim,
        );
        let mut hits = vec![];
        for (i, a) in apps.iter().enumerate() {
            let r = Rect::new(
                m + pad + i as i32 % cols * cw,
                m + pad + i as i32 / cols * ch,
                cw,
                ch,
            );
            let (f, n) = (self.face(a), self.label(a));
            s.draw(
                &f,
                f.bounds(),
                r.x + (cw - f.w) / 2,
                r.y + self.px(6.0),
                1.0,
            );
            let l = self
                .text
                .line(&n, 12.5 * self.k, Weight::Medium, (cw - 8) as f32);
            self.text.draw(
                &mut s,
                &l,
                r.x as f32 + (cw as f32 - l.width) / 2.0,
                (r.y + self.px(25.0) + f.h) as f32,
                ink,
            );
            hits.push((r, a.clone()));
        }
        let title = if name.is_empty() {
            "Folder".into()
        } else {
            name
        };
        let l = self
            .text
            .line(&title, 15.0 * self.k, Weight::Medium, (w - 2 * pad) as f32);
        let x = (s.w as f32 - l.width) / 2.0;
        self.text
            .draw(&mut s, &l, x, (m + h) as f32 - 18.0 * self.k, dim);
        let (cx, cy) = around.middle();
        let x = (cx as i32 - s.w / 2).clamp(0, (self.w - s.w).max(0));
        let y = (cy as i32 - s.h / 2).clamp(self.d.status, (self.h - s.h).max(self.d.status));
        let at = Rect::new(x, y, s.w, s.h);
        self.over = Over::Folder(id.into(), hits);
        self.shown_over(s, at, (cx, cy));
    }

    fn close_over(&mut self) {
        self.over = Over::None;
        self.zoom.jump(1.0);
    }

    fn run(&mut self, what: Do) {
        self.close_over();
        match what {
            // Which page it should open on isn't passed on yet: the app can't be told.
            Do::Settings(page) => self.settings_shortcut(page),
            Do::AllApps => self.sheet.go(self.h as f32, 0.0),
            Do::Recent => self.open_recents(),
            Do::WidgetPicker => self.widget_picker(),
            Do::AddWidget(kind) => self.add_widget(kind),
            Do::EditWidget(index, kind) => self.edit_widget(index, kind, (0, 0)),
            Do::RemoveWidget(index) => self.remove_widget(index),
            Do::Open(id) => self.launch(&id),
            Do::ToDock(id) => {
                self.cfg.add_dock(&id);
                self.docked();
            }
            Do::OutOfDock(id) => {
                self.cfg.remove_dock(&id);
                self.docked();
            }
            Do::AddHome(id) => {
                self.pin_places();
                self.cfg.add_home(&id);
                self.rearranged();
            }
            Do::Remove(id) => {
                self.pin_places();
                self.cfg.remove_home(&id);
                self.rearranged();
            }
            Do::OutOfFolder(f, id) => {
                self.pin_places();
                self.cfg.out_of_folder(&f, &id);
                self.rearranged();
            }
        }
    }

    /// Keeps the others where they are when one comes or goes.
    fn pin_places(&mut self) {
        let p = self.placed.clone();
        self.cfg.set_places(&p);
    }

    /// The dock changed: lay everything out again, since its icons share the room.
    fn docked(&mut self) {
        self.arrange();
        self.draw_base();
        self.draw_pages();
        self.actions.push(Action::Save(vec!["dock"]));
    }

    /// Whether another app fits in the dock.
    fn dock_room(&self, id: &str) -> bool {
        let d = self.dock();
        d.len() < 5 && !d.iter().any(|a| a == id)
    }

    fn rearranged(&mut self) {
        self.faces.retain(|id, _| !id.starts_with("folder-"));
        self.arrange();
        let p = self.placed.clone();
        self.cfg.set_places(&p);
        let last = (self.pages - 1) as f32 * self.w as f32;
        if self.page.to > last {
            self.page.go(last, 0.0);
        }
        self.draw_pages();
        self.draw_dots();
        self.actions
            .push(Action::Save(vec!["home", "homeAt", "folders"]));
    }

    pub fn launch(&mut self, id: &str) {
        let (x, y) = self.down;
        self.launch_from(id, Rect::new(x as i32, y as i32, 1, 1));
    }

    // --- touch -----------------------------------------------------------

    fn opened(&self) -> bool {
        self.sheet.to > 0.0
    }

    /// What is under a point, and where on the screen it is.
    fn find(&self, x: f32, y: f32) -> (Hit, Rect) {
        let (ox, oy) = (x - self.over_at.x as f32, y - self.over_at.y as f32);
        let moved = |r: &Rect| Rect::new(r.x + self.over_at.x, r.y + self.over_at.y, r.w, r.h);
        match &self.over {
            Over::Menu(rows) => {
                if let Some(i) = rows.iter().position(|r| r.0.has(ox, oy)) {
                    return (Hit::Item(i), moved(&rows[i].0));
                }
                return (Hit::Nothing, self.over_at);
            }
            Over::Folder(_, apps) => {
                if let Some(i) = apps.iter().position(|r| r.0.has(ox, oy)) {
                    return (Hit::Item(i), moved(&apps[i].0));
                }
                return (
                    if self.over_at.has(x, y) {
                        Hit::Inside
                    } else {
                        Hit::Nothing
                    },
                    self.over_at,
                );
            }
            _ => {}
        }
        if self.opened() {
            if y < self.d.head as f32 {
                let bar = self.drawer_search_bar(0);
                return if bar.has(x, y) {
                    (Hit::Search, bar)
                } else {
                    (Hit::Nothing, Rect::default())
                };
            }
            for (i, a) in self.listed.iter().map(|a| &self.apps[*a]).enumerate() {
                let r = self.slot(i);
                let r = Rect::new(r.x, r.y - self.roll.x as i32, r.w, r.h);
                if r.has(x, y) {
                    return (Hit::Drawer(a.id.clone()), r);
                }
            }
            return (Hit::Nothing, Rect::default());
        }
        if self.cfg.on("showSearch") && self.d.search.has(x, y) {
            return (Hit::Search, self.d.search);
        }
        for (i, id) in self.dock().into_iter().enumerate() {
            let r = self.dock_cell(i);
            if r.has(x, y) {
                return (Hit::Dock(id), r);
            }
        }
        if let Some((i, r)) = self.widget_hit(x, y) {
            return (Hit::Widget(i), r);
        }
        if let Some(p) = self.place_at(x, y)
            && let Some((id, _)) = self.placed.iter().find(|o| o.1 == p)
        {
            let c = self.cell(p);
            let top = self.icon_top(c);
            let r = Rect::new(c.x, c.y + self.d.pages.y, c.w, c.h);
            // The gaps between icons belong to the wallpaper.
            if y - self.d.pages.y as f32 > (top - self.px(8.0)) as f32 {
                return (
                    Hit::Home(id.clone()),
                    Rect::new(r.x, top + self.d.pages.y, r.w, self.d.icon + self.px(24.0)),
                );
            }
        }
        (Hit::Nothing, Rect::default())
    }

    fn place_at(&self, x: f32, y: f32) -> Option<Place> {
        if !self.d.pages.has(x, y) {
            return None;
        }
        let side = self.px(12.0) as f32;
        let column = ((x - side) / ((self.w as f32 - 2.0 * side) / self.d.cols as f32))
            .clamp(0.0, self.d.cols as f32 - 1.0) as usize;
        let row = ((y - self.d.pages.y as f32) / (self.d.pages.h as f32 / self.d.rows as f32))
            .clamp(0.0, self.d.rows as f32 - 1.0) as usize;
        Some(Place {
            page: self.page_now(),
            column,
            row,
        })
    }

    /// Darkens what is under the finger. Only that piece is drawn.
    fn light(&mut self, r: Rect) {
        let (id, r, round) = match &self.hit {
            Hit::Home(_) => {
                let x = r.x + (self.page_now() - self.first.min(self.page_now())) as i32 * self.w;
                (
                    Id::Pages,
                    Rect::new(
                        x + (r.w - self.d.icon) / 2,
                        r.y - self.d.pages.y,
                        self.d.icon,
                        self.d.icon,
                    ),
                    true,
                )
            }
            Hit::Dock(_) => (
                Id::Base,
                Rect::new(
                    r.x + (r.w - self.d.icon) / 2,
                    r.y + self.px(8.0),
                    self.d.icon,
                    self.d.icon,
                ),
                true,
            ),
            Hit::Drawer(_) => (
                Id::Sheet,
                Rect::new(
                    r.x + (r.w - self.d.icon) / 2,
                    r.y + self.roll.x as i32 + self.px(10.0),
                    self.d.icon,
                    self.d.icon,
                ),
                true,
            ),
            Hit::Item(_) if matches!(self.over, Over::Menu(_)) => (
                Id::Over,
                Rect::new(r.x - self.over_at.x, r.y - self.over_at.y, r.w, r.h),
                false,
            ),
            _ => return,
        };
        let radius = if round {
            r.w as f32 / 2.0
        } else {
            self.px(5.0) as f32
        };
        let s = &mut self.layers[id as usize].s;
        let r = r.clip(&s.bounds());
        if r.empty() {
            return;
        }
        let mut old = Surface::new(r.w, r.h);
        old.draw(s, r, 0, 0, 1.0);
        let shade = color(
            if self.theme.dark { 0xffffff } else { 0 },
            if round { 0.22 } else { 0.10 },
        );
        s.round(r, radius, shade);
        self.lit = Some((id, r, old));
        self.drew(id, r);
    }

    fn unlight(&mut self) {
        if let Some((id, r, old)) = self.lit.take() {
            let s = &mut self.layers[id as usize].s;
            if r.clip(&s.bounds()) == r {
                s.clear(r, 0);
                s.draw(&old, old.bounds(), r.x, r.y, 1.0);
                self.drew(id, r);
            }
        }
    }

    /// Any finger on the screen. Typing and apps use them all, the shell itself only the first.
    pub fn finger(&mut self, what: Touch, id: i32, x: f32, y: f32, t: f64) {
        self.clock = t;
        if self.wakes(what) {
            self.owners.retain(|o| o.0 != id);
            return;
        }
        if self.lock.menu {
            return self.menu_touch(what, x, y);
        }
        if self.recents.on && !self.popped().is_some_and(|r| r.has(x, y)) && !self.locked() {
            return self.recents_touch(what, x, y);
        }
        self.recents_watch(x, y);
        let locked = self.locked();
        let owner = if what == Touch::Down {
            let busy = self
                .owners
                .iter()
                .any(|o| matches!(o.1, Owner::Shell | Owner::Lock));
            let a = self.app_area();
            let keys = self.keys.to != Typing::Nobody
                && y >= self.h as f32 - self.keys.up.x
                && y < (self.h - self.nav()) as f32;
            let o = if self.popped().is_some_and(|r| r.has(x, y)) {
                Owner::Pop
            } else if locked {
                if keys { Owner::Keys } else { Owner::Lock }
            } else if self.lock.on && y < self.d.status as f32 {
                return; // a call in front of the lock: nothing else is open
            } else if self.shade.open.x > 0.0 {
                Owner::Shell
            } else if keys {
                Owner::Keys
            } else if self.settled() && a.has(x, y) && !self.at_edge(x) {
                Owner::App
            } else {
                Owner::Shell
            };
            if matches!(o, Owner::Shell | Owner::Lock) && busy {
                return;
            }
            self.owners.retain(|o| o.0 != id);
            self.owners.push((id, o));
            o
        } else {
            let Some(&(_, o)) = self.owners.iter().find(|o| o.0 == id) else {
                return;
            };
            if what != Touch::Move {
                self.owners.retain(|o| o.0 != id);
            }
            o
        };
        match owner {
            Owner::Keys => self.keys_touch(what, id, x, y),
            Owner::Lock => self.lock_touch(what, x, y),
            Owner::Pop => self.pop_touch(what, x, y),
            Owner::App if self.front() == Some(timepiece::ID) => self.clock_touch(what, id, x, y),
            Owner::App if self.front() == Some(calculator::ID) => self.calc_touch(what, id, x, y),
            Owner::App if self.front() == Some(settings::PANEL) => {
                self.settings_touch(what, id, x, y)
            }
            Owner::App if self.native_front() => self.host_touch(what, id, x, y),
            Owner::App => self.actions.push(Action::Finger(what, id, x, y)),
            Owner::Shell => self.touch(what, x, y, t),
        }
    }

    /// The shell's own finger. `t` is in seconds and only ever grows.
    pub fn touch(&mut self, what: Touch, x: f32, y: f32, t: f64) {
        self.clock = t;
        if what == Touch::Down {
            self.window_leaves();
            self.mode = if self.shade.open.x > 0.0 {
                Mode::Shade
            } else if y < self.d.status as f32 {
                Mode::Status
            } else if self.window.is_some() {
                Mode::Window
            } else {
                Mode::Home
            };
        }
        match self.mode {
            Mode::Home => self.home_touch(what, x, y, t),
            Mode::Shade => self.shade_touch(what, x, y, t),
            Mode::Window => self.window_touch(what, x, y, t),
            Mode::Status => match what {
                Touch::Down => {
                    (self.down, self.last) = ((x, y), (x, y));
                    self.speed.start(t, x, y);
                }
                Touch::Up if (x - self.down.0).hypot(y - self.down.1) < 16.0 * self.k => {
                    self.status_tap(x, y)
                }
                Touch::Move
                    if y - self.down.1 > 8.0 * self.k
                        && self.window.as_ref().is_none_or(|_| self.settled()) =>
                {
                    self.pull_shade(y)
                }
                _ => {}
            },
        }
    }

    fn home_touch(&mut self, what: Touch, x: f32, y: f32, t: f64) {
        if self.widgets.edit.is_some() {
            return self.touch_widget_edit(what, x, y);
        }
        if what == Touch::Move
            && self.grip == Grip::Held
            && let Hit::Widget(index) = self.hit
            && (x - self.down.0).hypot(y - self.down.1) > self.px(12.0) as f32
        {
            let start = self.widgets.layout[index].place;
            let offset = self
                .widget_place_at(self.down.0, self.down.1)
                .map_or((0, 0), |p| {
                    (
                        p.column.saturating_sub(start.column),
                        p.row.saturating_sub(start.row),
                    )
                });
            self.grip = Grip::None;
            self.edit_widget(index, widgets::EditKind::Move, offset);
            return self.touch_widget_edit(what, x, y);
        }
        match what {
            Touch::Down => {
                (self.down, self.last, self.since) = ((x, y), (x, y), t);
                self.speed.start(t, x, y);
                self.caught = false;
                let rolling = self.roll.v.abs() > 50.0;
                self.roll.v = 0.0;
                let (hit, r) = self.find(x, y);
                self.hit = hit;
                self.grip = if rolling { Grip::List } else { Grip::Pressed };
                // Catching something that still moves.
                if self.over == Over::None {
                    let part = self.sheet.x / self.h as f32;
                    if self.sheet.moving() && (0.02..0.98).contains(&part) {
                        self.from = self.sheet.x + y;
                        self.sheet.jump(self.sheet.x);
                        self.grip = Grip::Sheet;
                        return;
                    }
                    if !self.opened() && (self.page.x - self.page.to).abs() > 8.0 {
                        self.from = self.page.x + x;
                        self.page.jump(self.page.x);
                        self.grip = Grip::Pages;
                        self.caught = true;
                        return;
                    }
                    if self.opened()
                        && self.roll.max > 0.0
                        && x > (self.w - self.px(28.0)) as f32
                        && y > self.d.head as f32
                    {
                        self.grip = Grip::Letters;
                        self.to_letter(y);
                        return;
                    }
                }
                if self.grip == Grip::Pressed {
                    self.light(r);
                }
            }
            Touch::Move => {
                self.speed.add(t, x, y);
                let (dx, dy) = (x - self.down.0, y - self.down.1);
                let slop = 12.0 * self.k;
                if matches!(self.grip, Grip::Pressed | Grip::Held) && dx.hypot(dy) > slop {
                    self.unlight();
                    self.grip = self.begin(dx, dy, x, y);
                }
                if self.caught && dx.hypot(dy) > slop {
                    self.caught = false;
                    if dy.abs() > dx.abs() {
                        // It didn't want the page: that goes home by itself, and the swipe counts.
                        let page = (self.page.x / self.w as f32)
                            .round()
                            .clamp(0.0, (self.total() - 1) as f32);
                        self.page.go(page * self.w as f32, 0.0);
                        self.grip = Grip::Pressed;
                        self.grip = self.begin(dx, dy, x, y);
                    }
                }
                match self.grip {
                    Grip::Pages => {
                        let (at, end) = (self.from - x, (self.total() - 1) as f32 * self.w as f32);
                        let out = if at < 0.0 {
                            at
                        } else if at > end {
                            at - end
                        } else {
                            0.0
                        };
                        self.page.jump(at - out * 0.7);
                    }
                    Grip::Sheet => self.sheet.jump((self.from - y).clamp(0.0, self.h as f32)),
                    Grip::List => self.roll.drag(self.last.1 - y),
                    Grip::Letters => self.to_letter(y),
                    Grip::Carry => {
                        self.over_at.x = x as i32 - self.over_at.w / 2;
                        self.over_at.y = y as i32 - self.over_at.h / 2;
                        let m = 36.0 * self.k;
                        if x > m && x < self.w as f32 - m {
                            self.edge = t;
                        }
                    }
                    _ => {}
                }
                self.last = (x, y);
            }
            Touch::Up | Touch::Cancel => self.released(what == Touch::Cancel, x, y, t),
        }
    }

    /// The finger moved away from where it went down: what does it drag?
    fn begin(&mut self, dx: f32, dy: f32, x: f32, y: f32) -> Grip {
        if self.grip == Grip::Held {
            let id = match &self.hit {
                Hit::Home(id) => id.clone(),
                Hit::Drawer(id) if !self.cfg.list("home").contains(id) => {
                    let id = id.clone();
                    self.pin_places();
                    self.cfg.add_home(&id);
                    self.arrange();
                    self.sheet.go(0.0, 0.0);
                    id
                }
                _ => return Grip::Dead,
            };
            let f = self.face(&id);
            // Slightly larger than on the page, so it looks lifted.
            let big = f.resized(f.w * 11 / 10, f.h * 11 / 10);
            let at = Rect::new(x as i32 - big.w / 2, y as i32 - big.h / 2, big.w, big.h);
            self.layers[Id::Over as usize].set(big);
            (self.over, self.over_at, self.edge) = (Over::Icon, at, self.clock);
            self.zoom.jump(1.0);
            self.carried = Some(id);
            self.draw_pages();
            return Grip::Carry;
        }
        if self.over != Over::None {
            return Grip::Dead;
        }
        if self.opened() {
            if dy < 0.0 && dy.abs() > dx.abs() && self.down.1 >= (self.h - self.nav()) as f32 {
                return Grip::Away;
            }
            if dy > 0.0
                && dy.abs() > dx.abs()
                && (self.roll.x <= 0.5 || self.down.1 < self.d.head as f32)
            {
                self.from = self.sheet.x + y;
                self.hide_keys(true);
                return Grip::Sheet;
            }
            self.hide_keys(false);
            return if self.down.1 < self.d.head as f32 {
                Grip::Dead
            } else {
                Grip::List
            };
        }
        if dx.abs() > dy.abs() {
            self.from = self.page.x + x;
            return Grip::Pages;
        }
        if dy < 0.0 {
            self.from = self.sheet.x + y;
            return Grip::Sheet;
        }
        self.pull_shade(y);
        Grip::None
    }

    fn released(&mut self, cancel: bool, x: f32, y: f32, t: f64) {
        self.unlight();
        let (vx, vy) = if cancel {
            (0.0, 0.0)
        } else {
            self.speed.get(t)
        };
        let fast = 450.0 * self.k;
        match std::mem::replace(&mut self.grip, Grip::None) {
            Grip::Pressed if !cancel => self.tapped(),
            Grip::Pages => {
                let w = self.w as f32;
                let here = self.page.x / w;
                let to = if vx.abs() > fast {
                    if vx < 0.0 {
                        here.floor() + 1.0
                    } else {
                        here.ceil() - 1.0
                    }
                } else {
                    here.round()
                };
                self.page
                    .go(to.clamp(0.0, self.total() as f32 - 1.0) * w, -vx);
                self.draw_dots();
            }
            Grip::Sheet => {
                let open = if vy.abs() > fast {
                    vy < 0.0
                } else {
                    self.sheet.x > self.h as f32 * 0.5
                };
                self.sheet.go(if open { self.h as f32 } else { 0.0 }, -vy);
            }
            Grip::Away if !cancel && self.down.1 - y > 40.0 * self.k => self.home(),
            Grip::List => self.roll.v = (-vy).clamp(-8000.0 * self.k, 8000.0 * self.k),
            Grip::Letters => {
                self.letter = None;
                self.draw_thumb();
            }
            Grip::Carry => self.dropped(cancel, x, y),
            _ => {}
        }
    }

    fn tapped(&mut self) {
        let hit = std::mem::replace(&mut self.hit, Hit::Nothing);
        match (self.over.clone(), hit) {
            (Over::Menu(rows), Hit::Item(i)) => return self.run(rows[i].1.clone()),
            (Over::Folder(_, apps), Hit::Item(i)) => {
                self.close_over();
                return self.launch(&apps[i].1);
            }
            (Over::Folder(..), Hit::Inside) => return,
            (Over::Menu(_) | Over::Folder(..), _) => return self.close_over(),
            (_, Hit::Home(id)) if id.starts_with("folder-") => {
                let (_, r) = self.find(self.down.0, self.down.1);
                self.open_folder(&id, r);
            }
            (_, Hit::Widget(index)) => {
                if let Some((_, r)) = self.widget_hit(self.down.0, self.down.1) {
                    self.open_widget(index, r, self.down.1);
                }
            }
            (_, Hit::Home(id) | Hit::Dock(id) | Hit::Drawer(id)) => self.launch(&id),
            (_, Hit::Search) if !self.opened() => {
                self.sheet.go(self.h as f32, 0.0);
                self.want_keys = true;
            }
            (_, Hit::Search) => {
                let bar = self.drawer_search_bar(0);
                let clear = Rect::new(bar.x + bar.w - bar.h, bar.y, bar.h, bar.h);
                if clear.has(self.down.0, self.down.1) {
                    self.clear_query();
                }
                self.show_keys(Typing::Search);
            }
            // The bar at the bottom has nothing else to do here.
            (_, Hit::Nothing) if !self.opened() && self.down.1 >= (self.h - self.nav()) as f32 => {
                self.open_recents()
            }
            _ => {}
        }
    }

    fn held(&mut self) {
        self.hide_keys(true);
        self.unlight();
        if self.down.1 >= (self.h - self.nav()) as f32 && !matches!(self.hit, Hit::Dock(_)) {
            self.grip = Grip::None;
            return self.open_recents();
        }
        let (_, r) = self.find(self.down.0, self.down.1);
        match (self.over.clone(), self.hit.clone()) {
            (Over::Folder(f, apps), Hit::Item(i)) => {
                let id = apps[i].1.clone();
                self.close_over();
                self.menu(
                    vec![
                        ("Open", "apps", Do::Open(id.clone())),
                        ("Remove from folder", "close", Do::OutOfFolder(f, id)),
                    ],
                    r,
                );
                self.grip = Grip::Dead;
            }
            (Over::None, Hit::Widget(index)) => {
                self.widget_menu(index, r);
                self.grip = Grip::Held;
            }
            (Over::None, Hit::Home(id)) => {
                let mut m = vec![];
                if !id.starts_with("folder-") {
                    m.push(("Change icon", "edit", Do::Settings("Icons")));
                }
                if !id.starts_with("folder-") && self.dock_room(&id) {
                    m.push(("Add to dock", "add", Do::ToDock(id.clone())));
                }
                m.push(("Remove from home screen", "close", Do::Remove(id)));
                self.menu(m, r);
                self.grip = Grip::Held;
            }
            (Over::None, Hit::Drawer(id)) => {
                let on_home = self.cfg.list("home").contains(&id);
                let mut m = vec![("Change icon", "edit", Do::Settings("Icons"))];
                if self.dock_room(&id) {
                    m.push(("Add to dock", "add", Do::ToDock(id.clone())));
                }
                if !on_home {
                    m.push(("Add to home screen", "home", Do::AddHome(id)));
                }
                self.menu(m, r);
                self.grip = Grip::Held;
            }
            (Over::None, Hit::Dock(id)) => {
                self.menu(
                    vec![
                        ("Change icon", "edit", Do::Settings("Icons")),
                        ("Remove from dock", "close", Do::OutOfDock(id)),
                    ],
                    r,
                );
                self.grip = Grip::Dead;
            }
            (Over::None, Hit::Nothing) if !self.opened() => {
                let at = Rect::new(self.down.0 as i32, self.down.1 as i32, 1, 1);
                self.menu(
                    vec![
                        ("Wallpaper and style", "palette", Do::Settings("Colour")),
                        ("Home settings", "settings", Do::Settings("Home")),
                        ("Widgets", "grid_view", Do::WidgetPicker),
                        ("All apps", "apps", Do::AllApps),
                        ("Recent apps", "view_list", Do::Recent),
                    ],
                    at,
                );
                self.grip = Grip::Dead;
            }
            _ => self.grip = Grip::Dead,
        }
    }

    fn dropped(&mut self, cancel: bool, x: f32, y: f32) {
        // While it is still carried: the empty page at the end only exists until then.
        let at = self
            .place_at(x, y)
            .filter(|p| !cancel && !self.widget_occupied(*p));
        let Some(id) = self.carried.take() else {
            return;
        };
        self.over = Over::None;
        if let Some(to) = at {
            let mut places = self.placed.clone();
            let old = places.iter().find(|p| p.0 == id).map(|p| p.1);
            if let Some(i) = places.iter().position(|p| p.1 == to && p.0 != id) {
                let c = self.cell(to);
                let (cx, cy) = (
                    c.x as f32 + c.w as f32 / 2.0,
                    (self.d.pages.y + self.icon_top(c) + self.d.icon / 2) as f32,
                );
                // On the middle of another icon: into a folder. Beside it: they change places.
                if !id.starts_with("folder-") && (x - cx).hypot(y - cy) < self.d.icon as f32 * 0.45
                {
                    let under = places[i].0.clone();
                    self.cfg.set_places(&places);
                    self.cfg.into_folder(&id, &under);
                    return self.rearranged();
                }
                if let Some(o) = old {
                    places[i].1 = o;
                }
            }
            if let Some(p) = places.iter_mut().find(|p| p.0 == id) {
                p.1 = to;
            }
            // Close the gap when a page in the middle is empty now.
            let mut used: Vec<usize> = places.iter().map(|p| p.1.page).collect();
            used.sort();
            used.dedup();
            for p in &mut places {
                if self.widgets.layout.is_empty() {
                    p.1.page = used.iter().position(|u| *u == p.1.page).unwrap_or(0);
                }
            }
            self.cfg.set_places(&places);
        }
        self.rearranged();
    }

    fn to_letter(&mut self, y: f32) {
        let (top, len) = (self.d.head as f32, (self.h - self.d.head) as f32);
        let part = ((y - top) / len).clamp(0.0, 0.999);
        let Some(&(c, at)) = self
            .letters
            .get((part * self.letters.len() as f32) as usize)
        else {
            return;
        };
        if self.letter != Some(c) {
            self.letter = Some(c);
            self.roll.v = 0.0;
            self.roll.to = Some((at as f32).min(self.roll.max));
            self.draw_thumb();
        }
    }

    // --- time ------------------------------------------------------------

    /// Moves everything on to `t`. True while something is still moving.
    pub fn tick(&mut self, t: f64, dt: f32) -> bool {
        self.clock = t;
        self.timepiece_tick(t);
        self.widget_turn_page(t);
        if self.grip == Grip::Pressed && t - self.since > HOLD {
            self.held();
        }
        if self.grip == Grip::Carry && t - self.edge > 0.6 {
            // Holding an icon at the edge turns the page.
            let w = self.w as f32;
            let to = self.page_now() as f32 + if self.last.0 < w / 2.0 { -1.0 } else { 1.0 };
            if (0.0..self.total() as f32).contains(&to) && !self.sheet.moving() {
                self.page.go(to * w, 0.0);
                self.draw_dots();
            }
            self.edge = t;
        }
        let was = (self.page.moving(), self.sheet.moving());
        if self.sheet.x < self.h as f32 {
            self.corners(false);
        }
        self.page.step(dt);
        self.sheet.step(dt);
        // The arrow flattens while the app list comes up from below, and springs back when it goes.
        let bend = 1.0 - (self.sheet.x / (self.h as f32 * 0.12)).clamp(0.0, 1.0);
        if (self.caret.to - bend).abs() > 0.01 {
            self.caret.go(bend, self.caret.v);
        }
        self.caret.step(dt);
        self.draw_caret();
        self.zoom.step(dt);
        if self.grip != Grip::List {
            self.roll.step(dt);
        }
        // Work that had to wait until nothing moves.
        if was.0 && !self.page.moving() {
            let (p, n) = (self.page_now(), self.window());
            let near = p == self.first && p > 0 || p + 1 == self.first + n && p + 1 < self.total();
            if near && n < self.total() {
                self.draw_pages();
            }
        }
        if was.1 && !self.sheet.moving() && self.sheet.x == 0.0 {
            (self.roll.x, self.roll.v, self.roll.to) = (0.0, 0.0, None);
            if self.stamped {
                self.draw_sheet();
            }
        }
        if self.sheet.x == self.h as f32 {
            self.corners(true);
        }
        if std::mem::take(&mut self.want_keys) {
            if self.sheet.x == self.h as f32 {
                self.show_keys(Typing::Search);
            } else {
                self.want_keys = self.sheet.to > 0.0;
            }
        }
        if self.sheet.x == 0.0 && !self.sheet.moving() {
            self.clear_query();
        }
        self.shade.open.step(dt);
        let others = self.keys_tick(dt) | self.window_tick(dt) | self.shade.open.moving();
        let others = self.settings_tick(dt)
            | self.host_tick(dt)
            | self.lock_tick(dt)
            | self.recents_tick(dt)
            | self.level_tick()
            | others;
        let above = self.window.is_some()
            || self.over != Over::None
            || self.shade.open.x > 0.0
            || self.level_put().is_some();
        let flat = above && !self.page.moving() && self.grip != Grip::Pages && !self.opened();
        match (flat, self.flat.is_some()) {
            (true, false) => self.flatten(),
            (false, true) if above => self.unflatten(),
            // The pages layer comes back first, so that the icons never blink.
            (false, true) if self.flat_left > 0 => self.flat_left -= 1,
            (false, true) => self.unflatten(),
            _ => {}
        }
        others
            || self.flat.is_some() && !flat
            || self.page.moving()
            || self.sheet.moving()
            || self.caret.moving()
            || self.zoom.moving()
            || self.roll.moving()
            || matches!(self.grip, Grip::Pressed | Grip::Carry)
    }

    pub fn home(&mut self) {
        self.cancel_widget_edit();
        self.close_recents();
        self.close_over();
        self.hide_keys(true);
        self.shade.open.jump(0.0);
        if self.opened() {
            self.sheet.go(0.0, 0.0);
        } else {
            self.page.go(0.0, 0.0);
            self.draw_dots();
        }
    }

    /// The wallpaper's colour at a place on the screen.
    fn wall_at(&self, x: i32, y: i32) -> u32 {
        let (w, h) = (self.wall.w, self.wall.h);
        let i = (y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize;
        self.wall
            .px
            .get(i)
            .map_or(self.theme.surface, |p| p & 0xff_ffff)
    }

    /// "Mon, 14 Dec".
    pub(crate) fn short_date(&self) -> String {
        let cut = |s: &str| s.chars().take(3).collect::<String>();
        let (n, month) = self.date.1.split_once(' ').unwrap_or((&self.date.1, ""));
        format!("{}, {n} {}", cut(&self.date.0), cut(month))
            .trim()
            .to_owned()
    }

    pub fn set_time(&mut self, time: &str, day: &str, date: &str) {
        self.activity();
        if self.refresh_widgets() {
            self.draw_pages();
        }
        if self.now != time || self.date.0 != day {
            (self.now, self.date) = (time.into(), (day.into(), date.into()));
            self.status_changed();
            self.remind();
        }
    }
    /// How fast the network goes, for the status bar.
    pub fn set_speed(&mut self, bytes: f64) {
        let shown = |v: Option<f64>| v.map(speed);
        if shown(self.net_speed) != shown(Some(bytes)) {
            self.status_changed();
        }
        self.net_speed = Some(bytes);
    }

    pub fn set_status(&mut self, battery: Option<(u8, bool)>, wifi: bool) {
        if (self.battery, self.wifi) != (battery, wifi) {
            (self.battery, self.wifi) = (battery, wifi);
            self.power_changed();
            self.status_changed();
        }
    }
    fn status_changed(&mut self) {
        self.recents_status();
        self.draw_status();
        if !self.stamped {
            self.draw_head(0);
            self.drew(Id::Sheet, Rect::new(0, 0, self.w, self.d.head));
        }
        self.draw_frame();
        self.shade_changed();
        self.lock_changed();
    }
    /// For finding faults.
    pub fn state(&self) -> String {
        format!(
            "{:?} {:?} {:?} page {} sheet {} over {} shade {} keys {} app {:?}",
            self.mode,
            self.grip,
            self.hit,
            self.page.x,
            self.sheet.x,
            self.over != Over::None,
            self.shade.open.x,
            self.keys.up.x,
            self.front()
        )
    }
    pub fn actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }

    // --- the picture -----------------------------------------------------

    /// What is on the screen now, bottom to top, never more than three.
    pub fn scene(&mut self) -> Vec<Put> {
        let (w, h) = (self.w, self.h);
        if self.lock.menu {
            let all = Rect::new(0, 0, w, h);
            return vec![Put {
                id: Id::Cover,
                from: all,
                to: all,
            }];
        }
        let up = self.keys.up.x.round() as i32;
        let keys = (up > 0).then_some(Put {
            id: Id::Keys,
            from: Rect::new(0, 0, w, up),
            to: Rect::new(0, h - up, w, up),
        });
        if let Some(lock) = self.lock_put() {
            if lock.from.y == 0 {
                return [Some(lock), keys.or_else(|| self.level_put())]
                    .into_iter()
                    .flatten()
                    .collect();
            }
            // On its way up: what comes out below it.
            let mut out = self.scene_below(None);
            out.truncate(2);
            out.push(lock);
            return out;
        }
        if self.desk.on && self.window.is_none() {
            let all = Rect::new(0, 0, w, h);
            return std::iter::once(Put {
                id: Id::App,
                from: all,
                to: all,
            })
            .chain(self.level_put())
            .collect();
        }
        if self.recents.on {
            return self.recents_scene();
        }
        self.scene_below(keys)
    }

    fn scene_below(&mut self, keys: Option<Put>) -> Vec<Put> {
        let (w, h) = (self.w, self.h);
        let shade = self.shade_put();
        let level = if shade.is_none() {
            self.level_put()
        } else {
            None
        };
        if self.settled() {
            let all = Rect::new(0, 0, w, h);
            let app = Put {
                id: Id::App,
                from: all,
                to: all,
            };
            if let Some(list) = self.settings_list().or_else(|| self.host_list()) {
                let top = shade.or(level).or(keys).or_else(|| self.host_fab());
                return [Some(app), Some(list), top].into_iter().flatten().collect();
            }
            let keys = keys.or_else(|| self.host_fab());
            return [Some(app), keys, shade.or(level)]
                .into_iter()
                .flatten()
                .collect();
        }
        let mut out = self.home_scene();
        if self.window.is_some() {
            // A card with round corners: only what fills its place may be below it.
            out.retain(|p| self.solid(p.id));
            out.truncate(2);
            out.extend(self.window_put());
            return out;
        }
        if let Some(top) = shade.or(keys) {
            out.retain(|p| !matches!(p.id, Id::Thumb | Id::Over));
            out.truncate(2);
            out.push(top);
        }
        if let Some(l) = level
            && !out.iter().any(|p| matches!(p.id, Id::Pages | Id::Over))
        {
            out.retain(|p| p.id != Id::Thumb);
            // The upper two layers may not overlap unless one is solid.
            let clear = out
                .last()
                .is_none_or(|p| self.solid(p.id) || p.to.clip(&l.to).empty());
            if out.len() < 3 && clear {
                out.push(l);
            }
        }
        out
    }

    /// Whether nothing shines through this layer. The display must know: see the top of this file.
    pub fn solid(&self, id: Id) -> bool {
        self.layers[id as usize].opaque && !(id == Id::App && self.moves())
            || id == Id::Sheet && self.square && self.sheet.x >= self.h as f32 && !self.blurs()
    }

    fn home_scene(&mut self) -> Vec<Put> {
        let (w, h) = (self.w, self.h);
        let up = self.sheet.x.round() as i32;
        let mut out = Vec::with_capacity(3);
        let full = up >= h;
        let over = self.over != Over::None;
        let blur = self.blurs() && up > 0;
        if up == 0 {
            self.behind_ok = false;
        } else if blur && !self.behind_ok {
            self.snap_behind();
        }
        if full {
            // The list fills the screen: what is below needn't be there at all.
            let y = self.roll.x.round() as i32;
            let head = self.d.head;
            if blur {
                out.push(Put {
                    id: Id::Behind,
                    from: Rect::new(0, h, w, h),
                    to: Rect::new(0, 0, w, h),
                });
            }
            if y == 0 {
                out.push(Put {
                    id: Id::Sheet,
                    from: Rect::new(0, 0, w, h),
                    to: Rect::new(0, 0, w, h),
                });
            } else {
                // Pulled past an end: the picture stays and the edge shows the list's own colour.
                let y0 = y.clamp(0, self.roll.max as i32);
                let far = (h - head) / 3;
                let shift = (y0 - y).clamp(-far, far);
                let (a, b) = (shift.max(0), shift.min(0));
                out.push(Put {
                    id: Id::Sheet,
                    from: Rect::new(0, y0 + head - b.min(0), w, h - head - a + b),
                    to: Rect::new(0, head + a, w, h - head - a + b),
                });
                out.push(Put {
                    id: Id::Sheet,
                    from: Rect::new(0, 0, w, head),
                    to: Rect::new(0, 0, w, head),
                });
            }
            if !over && self.roll.max > 0.0 && out.len() < 3 {
                let t = self.layers[Id::Thumb as usize].s.bounds();
                let part = (self.roll.x / self.roll.max).clamp(0.0, 1.0);
                let y = head + (part * (h - head - t.h) as f32) as i32;
                out.push(Put {
                    id: Id::Thumb,
                    from: t,
                    to: Rect::new(w - t.w, y, t.w, t.h),
                });
            }
        } else {
            out.push(Put {
                id: Id::Base,
                from: Rect::new(0, 0, w, h),
                to: Rect::new(0, 0, w, h),
            });
            let x = self.page.x.round() as i32 - self.first as i32 * w;
            let room = (h - up - self.d.pages.y).clamp(0, self.d.pages.h);
            let from = Rect::new(
                x,
                0,
                w,
                if (over
                    || self.window.is_some()
                    || self.shade.open.x > 0.0
                    || self.level_put().is_some())
                    && self.flat.is_some()
                {
                    0
                } else {
                    room
                },
            );
            let seen = from.clip(&self.layers[Id::Pages as usize].s.bounds());
            if !seen.empty() {
                out.push(Put {
                    id: Id::Pages,
                    from: seen,
                    to: Rect::new(seen.x - x, self.d.pages.y, seen.w, seen.h),
                });
            }
            if blur && !over {
                // The home screen as taken, sharp above the list and blurred under it.
                out.clear();
                if up < h {
                    out.push(Put {
                        id: Id::Behind,
                        from: Rect::new(0, 0, w, h - up),
                        to: Rect::new(0, 0, w, h - up),
                    });
                }
                out.push(Put {
                    id: Id::Behind,
                    from: Rect::new(0, 2 * h - up, w, up),
                    to: Rect::new(0, h - up, w, up),
                });
            }
            if up > 0 && out.len() + (over as usize) < 3 {
                let at = self.roll.x.round().clamp(0.0, self.roll.max) as i32;
                if at > 0 && !self.stamped {
                    // Closing from the middle of the list: its top goes along with it.
                    self.draw_head(at);
                    self.stamped = true;
                    self.drew(Id::Sheet, Rect::new(0, at, w, self.d.head));
                }
                out.push(Put {
                    id: Id::Sheet,
                    from: Rect::new(0, at, w, up),
                    to: Rect::new(0, h - up, w, up),
                });
            }
        }
        if over {
            let o = self.over_at;
            let z = self.zoom.x;
            let at = |p: i32, size: i32, c: f32| (c + (p as f32 - c) * z, size as f32 * z);
            let ((x, w0), (y, h0)) = (
                at(o.x, o.w, self.over_from.0),
                at(o.y, o.h, self.over_from.1),
            );
            let to = if z == 1.0 {
                o
            } else {
                Rect::new(x as i32, y as i32, w0 as i32, h0 as i32)
            };
            let all = Rect::new(0, 0, o.w, o.h);
            if to.w == o.w {
                let c = to.clip(&Rect::new(0, 0, w, h));
                if !c.empty() {
                    out.push(Put {
                        id: Id::Over,
                        from: Rect::new(c.x - to.x, c.y - to.y, c.w, c.h),
                        to: c,
                    });
                }
            } else {
                out.push(Put {
                    id: Id::Over,
                    from: all,
                    to,
                });
            }
            // The app list needs two layers when it is scrolled, and the menu is the third.
        }
        out
    }

    /// Puts the layers together without any hardware.
    pub fn compose(&mut self, on: &mut Surface) {
        let scene = self.scene();
        self.compose_scene(on, &scene);
    }

    pub fn compose_scene(&self, on: &mut Surface, scene: &[Put]) {
        if scene
            .first()
            .is_none_or(|p| !self.solid(p.id) || p.to != on.bounds())
        {
            on.clear(on.bounds(), 0xff00_0000);
        }
        for p in scene {
            let l = &self.layers[p.id as usize].s;
            if self.solid(p.id)
                && self.layers[p.id as usize].opaque
                && p.from.w == p.to.w
                && p.from.h == p.to.h
                && p.to.clip(&on.bounds()) == p.to
                && p.from.clip(&l.bounds()) == p.from
            {
                for dy in 0..p.to.h {
                    let i = ((p.from.y + dy) * l.w + p.from.x) as usize;
                    let o = ((p.to.y + dy) * on.w + p.to.x) as usize;
                    on.px[o..o + p.to.w as usize].copy_from_slice(&l.px[i..i + p.to.w as usize]);
                }
                continue;
            }
            if (p.from.w, p.from.h) == (p.to.w, p.to.h) {
                on.draw(l, p.from, p.to.x, p.to.y, 1.0);
            } else {
                on.stretch(l, p.from, p.to);
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/launcher.rs"]
mod tests;

/// A speed as the status bar shows it: a number, and its unit below.
fn speed(bytes: f64) -> (String, String) {
    let k = bytes / 1024.0;
    if k < 1000.0 {
        (format!("{}", k.round()), "KB/s".into())
    } else if k < 10.0 * 1024.0 {
        (format!("{:.1}", k / 1024.0), "MB/s".into())
    } else {
        (format!("{}", (k / 1024.0).round()), "MB/s".into())
    }
}
