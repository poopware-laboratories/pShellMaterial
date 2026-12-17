// SPDX-License-Identifier: AGPL-3.0-or-later
//! Starts the shell: on the real screen, or as pictures for trying it out anywhere.
#![recursion_limit = "256"]
// What only the real screen and system services use.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod apps;
mod config;
mod draw;
mod launcher;
mod native;
mod screen;
mod services;
mod users;

use launcher::{Action, Launcher, Touch};
use std::path::PathBuf;

const HELP: &str = "pshell: an Android-style shell for Linux phones and tablets

  --state DIR        folder with settings.json
  --scale N          pixels per dp (automatic on high-density phone displays)
  --picture FILE     draw the home screen into a PNG and stop; more pictures show the app list and a menu
  --open-settings    open Settings at startup
  --skip-setup       skip first-run setup for this session
  --greeter          be the login screen, started by greetd
  --settings-picture FILE   render and time the native overview offscreen
  --app-picture ID FILE     render settings, calculator or clock
  --open WHAT        something for that app to show, such as a folder
  --hand STEPS       what to do first: tap X,Y; hold X,Y; drag X,Y,X,Y; type TEXT; lock; button S; ring NUMBER; sms NUMBER TEXT; wait S
  --size WxH         size of that picture (default 1280x800)
  --seconds N        stop after this long (on a real screen)
  --desktop          windows, a taskbar and a mouse, for big screens (also with --picture)
  --demo             move by itself and measure the frames
  --dry              don't save changes";

pub struct Options {
    pub state: PathBuf,
    pub scale: f32,
    pub open_settings: bool,
    pub skip_setup: bool,
    /// Only the login screen, started by greetd.
    pub greeter: bool,
    pub settings_picture: bool,
    pub native: String,
    pub what: String,
    pub hand: String,
    pub picture: Option<String>,
    pub size: (i32, i32),
    pub seconds: Option<f64>,
    pub demo: bool,
    pub dry: bool,
    pub desktop: bool,
}

impl Options {
    pub fn display_scale(&self, w: i32, h: i32) -> f32 {
        if self.scale > 0. {
            return self.scale;
        }
        let short = w.min(h);
        if w.max(h) * 10 >= short * 17 && short >= 640 {
            ((short as f32 / 380.).round()).clamp(2., 4.)
        } else {
            1.
        }
    }
}

fn options() -> Result<Options, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let state = std::env::var("XDG_STATE_HOME").unwrap_or(format!("{home}/.local/state"));
    let mut o = Options {
        state: PathBuf::from(state).join("pshellmaterial"),
        scale: 0.0,
        picture: None,
        settings_picture: false,
        native: "settings".into(),
        what: String::new(),
        hand: String::new(),
        open_settings: false,
        skip_setup: std::env::var_os("PSHELLMATERIAL_SKIP_SETUP")
            .is_some_and(|value| !value.is_empty() && value != "0"),
        greeter: false,
        size: (1280, 800),
        seconds: None,
        demo: false,
        dry: false,
        desktop: std::env::var_os("PSHELLMATERIAL_DESKTOP").is_some_and(|v| v == "1"),
    };
    let mut a = std::env::args().skip(1);
    while let Some(k) = a.next() {
        let mut v = || a.next().ok_or(format!("{k} needs a value"));
        match k.as_str() {
            "--state" => o.state = v()?.into(),
            "--scale" => {
                o.scale = v()?
                    .parse()
                    .ok()
                    .filter(|s| (0.5..=6.0).contains(s))
                    .ok_or("--scale must be between 0.5 and 6")?
            }
            "--open-settings" => o.open_settings = true,
            "--skip-setup" => o.skip_setup = true,
            "--greeter" => o.greeter = true,
            "--open" => o.what = v()?,
            "--hand" => o.hand = v()?,
            "--app-picture" => {
                o.native = v()?;
                o.settings_picture = true;
                o.picture = Some(v()?);
            }
            "--settings-picture" => {
                o.settings_picture = true;
                o.picture = Some(v()?);
            }
            "--picture" => o.picture = Some(v()?),
            "--size" => {
                o.size = v()?
                    .split_once('x')
                    .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    .filter(|s| s.0 >= 240 && s.1 >= 240 && s.0 <= 4096 && s.1 <= 4096)
                    .ok_or("--size must look like 1280x800")?
            }
            "--seconds" => o.seconds = Some(v()?.parse().map_err(|_| "--seconds needs a number")?),
            "--demo" => o.demo = true,
            "--dry" => o.dry = true,
            "--desktop" => o.desktop = true,
            _ => return Err(HELP.into()),
        }
    }
    Ok(o)
}

/// The time, the weekday and the date.
pub fn clock(h24: bool, seconds: bool) -> (String, String, String) {
    // The same picture every time, to compare checksums of the screen.
    if std::env::var_os("PSHELL_STILL").is_some() {
        return ("12:00".into(), "Monday".into(), "1 January".into());
    }
    let n = chrono::Local::now();
    (
        n.format(match (h24, seconds) {
            (true, true) => "%H:%M:%S",
            (false, true) => "%-I:%M:%S",
            (true, false) => "%H:%M",
            _ => "%-I:%M",
        })
        .to_string(),
        n.format("%A").to_string(),
        n.format("%-d %B").to_string(),
    )
}

/// Three pretend windows, then the start menu: how the desktop looks.
fn desktop_picture(l: &mut Launcher, file: &str) -> Result<(), String> {
    use draw::surface::Rect;
    l.set_desktop(true);
    let (bar, k) = (l.desk_bar(), l.desk_bar() / 36);
    let win = |task, app: &str, title: &str, x, y, w, h, front| launcher::Win {
        task,
        app: app.into(),
        title: title.into(),
        rect: Rect::new(x * k, y * k + bar, w * k, h * k),
        max: false,
        min: false,
        front,
    };
    l.desk_windows(vec![
        win(1, "files", "Files", 40, 40, 330, 210, false),
        win(2, "clock", "Clock", 130, 120, 260, 190, false),
        win(3, "settings", "Settings", 210, 70, 340, 240, true),
    ]);
    let colours = [0xff1e_3a5f, 0xff3b_2a4a, 0xff24_4a3a];
    let paint = |l: &mut Launcher, name: &str| -> Result<(), String> {
        l.desk_paint(&[], &mut |s, r, t| s.fill(r, colours[(t as usize - 1) % 3]));
        let mut s = draw::surface::Surface::new(l.w, l.h);
        l.compose(&mut s);
        s.save(&file.replace(".png", name)).map_err(|e| e.to_string())
    };
    l.desk_move(l.w as f32 * 0.55, l.h as f32 * 0.5);
    paint(l, ".png")?;
    let start = (24.0 * k as f32, l.h as f32 - 24.0 * k as f32);
    l.desk_move(start.0, start.1);
    l.desk_button(launcher::LEFT, true);
    l.desk_button(launcher::LEFT, false);
    paint(l, "-menu.png")
}

fn pictures(l: &mut Launcher, file: &str) -> Result<(), String> {
    let mut t = 1.0;
    let shot = |l: &mut Launcher, name: &str, wait: f32, t: &mut f64| {
        for _ in 0..(wait * 60.0) as i32 {
            *t += 1.0 / 60.0;
            l.tick(*t, 1.0 / 60.0);
        }
        let mut s = draw::surface::Surface::new(l.w, l.h);
        l.compose(&mut s);
        s.save(&file.replace(".png", name))
            .map_err(|e| e.to_string())
    };
    let (w, h) = (l.w as f32, l.h as f32);
    shot(l, ".png", 0.0, &mut t)?;
    l.touch(Touch::Down, w * 0.6, h * 0.4, t);
    shot(l, "-menu.png", 1.0, &mut t)?;
    l.touch(Touch::Up, w * 0.6, h * 0.4, t);
    l.home();
    l.touch(Touch::Down, w * 0.5, h * 0.9, t);
    for i in 0..20 {
        l.touch(
            Touch::Move,
            w * 0.5,
            h * (0.9 - i as f32 * 0.025),
            t + i as f64 / 60.0,
        );
    }
    t += 0.5;
    shot(l, "-opening.png", 0.0, &mut t)?;
    l.touch(Touch::Move, w * 0.5, h * 0.2, t);
    l.touch(Touch::Up, w * 0.5, h * 0.2, t);
    shot(l, "-apps.png", 1.0, &mut t)?;
    l.show_keys(launcher::Typing::Search);
    shot(l, "-search.png", 1.0, &mut t)?;
    l.home();
    l.set_system(launcher::System {
        torch: None,
        can_sleep: true,
        wifi: Some(true),
        network: "Example".into(),
        bluetooth: Some(false),
        airplane: None,
        brightness: Some(0.6),
        volume: Some(0.35),
    });
    for i in 1..4 {
        l.note(launcher::Note {
            id: i,
            app: "Messages".into(),
            from: String::new(),
            title: "Ana".into(),
            body: "See you at eight?".into(),
            opens: false,
            urgent: false,
        });
    }
    l.touch(Touch::Down, w * 0.5, 2.0, t);
    l.touch(Touch::Move, w * 0.5, 60.0, t);
    l.touch(Touch::Move, w * 0.5, h, t + 0.1);
    l.touch(Touch::Up, w * 0.5, h, t + 0.5);
    t += 0.5;
    shot(l, "-shade.png", 1.0, &mut t)
}

/// Wayland's socket and many apps need the runtime folder. A login without systemd or elogind (postmarketOS with
/// greetd, say) may leave it out: then make one that only this account can use.
#[cfg(target_os = "linux")]
fn ensure_runtime_dir() {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    if std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|d| std::path::Path::new(&d).is_dir()) {
        return;
    }
    // SAFETY: getuid only reads.
    let uid = unsafe { libc::getuid() };
    let dir = PathBuf::from(format!("/tmp/runtime-{uid}"));
    let _ = std::fs::DirBuilder::new().mode(0o700).create(&dir);
    // Someone else may have made it first: it must be a real folder of ours that nobody else can enter.
    let ours = std::fs::symlink_metadata(&dir)
        .is_ok_and(|m| m.is_dir() && m.uid() == uid && m.mode() & 0o077 == 0);
    if ours {
        // SAFETY: this runs first, before any other thread exists.
        unsafe { std::env::set_var("XDG_RUNTIME_DIR", &dir) };
    }
}

fn run() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    ensure_runtime_dir();
    let o = options()?;
    let cfg = config::Config::load(&o.state.join("settings.json"));
    let apps = apps::all(true);
    if let Some(f) = &o.picture {
        let mut l = Launcher::new(
            o.size.0,
            o.size.1,
            o.display_scale(o.size.0, o.size.1),
            cfg,
            apps,
        )?;
        let (t, d, m) = clock(l.cfg.on("clock24"), l.cfg.on("clockSeconds"));
        l.set_time(&t, &d, &m);
        l.set_status(Some((76, true)), true);
        // Shown only where the status bar is set to show it.
        l.set_speed(356_000.0);
        if o.settings_picture {
            l.set_system(launcher::System {
                wifi: Some(true),
                network: "Example".into(),
                bluetooth: Some(false),
                airplane: Some(false),
                brightness: Some(0.65),
                volume: Some(0.42),
                ..Default::default()
            });
            let start = std::time::Instant::now();
            l.show(&o.native, &o.what);
            l.set_rotates();
            if !l.front().is_some_and(|id| id.starts_with('@')) {
                return Err("Native layout unavailable at this size".into());
            }
            eprintln!(
                "{} draw (shell already initialized): {:?}",
                o.native,
                start.elapsed()
            );
            hand(&mut l, &o.hand)?;
            let mut s = draw::surface::Surface::new(l.w, l.h);
            l.compose(&mut s);
            return s.save(f).map_err(|e| e.to_string());
        }
        if o.desktop {
            return desktop_picture(&mut l, f);
        }
        return pictures(&mut l, f);
    }
    #[cfg(target_os = "linux")]
    return screen::kms::run(&o, cfg, apps);
    #[cfg(not(target_os = "linux"))]
    Err(format!(
        "Only Linux has a screen to run on. Try --picture FILE.\n\n{HELP}"
    ))
}

/// Plays a few steps, for pictures of something further in.
fn hand(l: &mut Launcher, steps: &str) -> Result<(), String> {
    use launcher::{Key, Touch};
    let mut t = 1.0;
    let mut wait = |l: &mut Launcher, s: f64| {
        for _ in 0..(s * 60.0) as i32 {
            t += 1.0 / 60.0;
            l.tick(t, 1.0 / 60.0);
            // In real time, because threads load things meanwhile.
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        t
    };
    wait(l, 1.0);
    for step in steps.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let (what, with) = step.split_once(' ').unwrap_or((step, ""));
        let n: Vec<f32> = with
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        match (what, &n[..]) {
            ("wait", [s]) => drop(wait(l, *s as f64)),
            ("tap" | "hold", [x, y]) => {
                let t = wait(l, 0.0);
                l.finger(Touch::Down, 0, *x, *y, t);
                let t = wait(l, if what == "tap" { 0.05 } else { 0.8 });
                l.finger(Touch::Up, 0, *x, *y, t);
                wait(l, 0.6);
            }
            // Down, and it stays there: for what shows while a finger is held.
            ("press", [x, y]) => {
                let t = wait(l, 0.0);
                l.finger(Touch::Down, 0, *x, *y, t);
                wait(l, 0.8);
            }
            ("drag", [x0, y0, x, y]) => {
                let t = wait(l, 0.0);
                l.finger(Touch::Down, 0, *x0, *y0, t);
                for i in 1..=12 {
                    let t = wait(l, 1.01 / 60.0);
                    let k = i as f32 / 12.0;
                    l.finger(Touch::Move, 0, x0 + (x - x0) * k, y0 + (y - y0) * k, t);
                }
                let t = wait(l, 0.0);
                l.finger(Touch::Up, 0, *x, *y, t);
                wait(l, 1.2);
            }
            // Quick, and then only this long. Without a time the finger stays.
            ("flick", [x0, y0, x, y, rest @ ..]) => {
                let t = wait(l, 0.0);
                l.finger(Touch::Down, 0, *x0, *y0, t);
                for i in 1..=8 {
                    let t = wait(l, 1.01 / 60.0);
                    let k = i as f32 / 8.0;
                    l.finger(Touch::Move, 0, x0 + (x - x0) * k, y0 + (y - y0) * k, t);
                }
                if let Some(s) = rest.first() {
                    let t = wait(l, 0.0);
                    l.finger(Touch::Up, 0, *x, *y, t);
                    wait(l, *s as f64);
                }
            }
            ("button", [s]) => {
                let t = wait(l, 0.0);
                l.power_button(true, t);
                let t = wait(l, *s as f64);
                l.power_button(false, t);
            }
            ("music", _) => l.set_media(Some(launcher::Media {
                title: "Clair de lune".into(),
                artist: "Claude Debussy".into(),
                playing: true,
                art: None,
            })),
            ("note", _) => l.note(launcher::Note {
                id: 77,
                app: "Mail".into(),
                from: String::new(),
                title: "Anna".into(),
                body: "The photos from Saturday are here".into(),
                opens: true,
                urgent: false,
            }),
            ("clock", _) => l.set_time("14:35", "Monday", "14 December"),
            ("lock", _) => l.lock_now(),
            ("recents", _) => l.open_recents(),
            ("greet", _) => l.greet(
                ["Ana", "Rui"]
                    .map(|n| users::people::Person {
                        name: n.to_lowercase(),
                        full: n.into(),
                        me: false,
                    })
                    .to_vec(),
            ),
            ("show", _) => {
                l.show(with, "");
                wait(l, 1.0);
            }
            // As if a modem said so.
            ("ring", _) => {
                l.hear(services::line::Heard::Modem(true));
                l.hear(services::line::Heard::Call {
                    number: with.into(),
                    incoming: true,
                    state: services::line::State::Incoming,
                });
                wait(l, 0.6);
            }
            ("sms", _) => {
                let (number, text) = with.split_once(' ').unwrap_or((with, ""));
                l.hear(services::line::Heard::Sms {
                    number: number.into(),
                    text: text.into(),
                    at: services::line::now(),
                });
            }
            ("type", _) => {
                for c in with.chars() {
                    l.typed(Key::Char(c));
                }
                wait(l, 0.3);
            }
            _ => return Err(format!("{step}: not a step")),
        }
    }
    Ok(())
}

/// Saves what the launcher changed.
pub fn act(l: &Launcher, a: Action, dry: bool) {
    match a {
        Action::Save(_) if dry => {}
        Action::Save(keys) => {
            if let Err(e) = l.cfg.save(&keys) {
                eprintln!("could not save the home screen: {e}");
            }
        }
        _ => {}
    }
}

fn main() {
    // Only threads that work for an app may fail. Anything else ends the shell, so that it is started again.
    let say = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        say(p);
        if std::thread::current().name() != Some(native::WORK) {
            std::process::abort();
        }
    }));
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
