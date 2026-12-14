mod apps;
mod config;
mod icons;
#[cfg(target_os = "linux")]
mod kms;
mod launcher;
mod motion;
mod surface;
mod text;
mod theme;
#[cfg(target_os = "linux")]
mod touch;

use launcher::{Action, Launcher, Touch};
use std::path::PathBuf;

const HELP: &str = "pshell: a Trebuchet-like shell (so far: its launcher)

  --state DIR        folder with settings.json
  --scale N          how many pixels one dp is (default 1)
  --picture FILE     draw the home screen into a PNG and stop; more pictures show the app list and a menu
  --size WxH         size of that picture (default 1280x800)
  --seconds N        stop after this long (on a real screen)
  --demo             move by itself and measure the frames
  --dry              don't save changes and don't start apps";

pub struct Options {
    pub state: PathBuf,
    pub scale: f32,
    pub picture: Option<String>,
    pub size: (i32, i32),
    pub seconds: Option<f64>,
    pub demo: bool,
    pub dry: bool,
}

fn options() -> Result<Options, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let state = std::env::var("XDG_STATE_HOME").unwrap_or(format!("{home}/.local/state"));
    let mut o = Options { state: PathBuf::from(state).join("pshellmaterial"), scale: 1.0, picture: None, size: (1280, 800), seconds: None, demo: false, dry: false };
    let mut a = std::env::args().skip(1);
    while let Some(k) = a.next() {
        let mut v = || a.next().ok_or(format!("{k} needs a value"));
        match k.as_str() {
            "--state" => o.state = v()?.into(),
            "--scale" => o.scale = v()?.parse().ok().filter(|s| (0.5..=6.0).contains(s)).ok_or("--scale must be between 0.5 and 6")?,
            "--picture" => o.picture = Some(v()?),
            "--size" => o.size = v()?.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).filter(|s| s.0 >= 240 && s.1 >= 240 && s.0 <= 4096 && s.1 <= 4096).ok_or("--size must look like 1280x800")?,
            "--seconds" => o.seconds = Some(v()?.parse().map_err(|_| "--seconds needs a number")?),
            "--demo" => o.demo = true,
            "--dry" => o.dry = true,
            _ => return Err(HELP.into()),
        }
    }
    Ok(o)
}

/// The time, the weekday and the date.
pub fn clock(h24: bool) -> (String, String, String) {
    // The same picture every time, to compare checksums of the screen.
    if std::env::var_os("PSHELL_STILL").is_some() {
        return ("12:00".into(), "Monday".into(), "1 January".into());
    }
    let n = chrono::Local::now();
    (n.format(if h24 { "%H:%M" } else { "%-I:%M" }).to_string(), n.format("%A").to_string(), n.format("%-d %B").to_string())
}

fn pictures(l: &mut Launcher, file: &str) -> Result<(), String> {
    let mut t = 1.0;
    let shot = |l: &mut Launcher, name: &str, wait: f32, t: &mut f64| {
        for _ in 0..(wait * 60.0) as i32 {
            *t += 1.0 / 60.0;
            l.tick(*t, 1.0 / 60.0);
        }
        let mut s = surface::Surface::new(l.w, l.h);
        l.compose(&mut s);
        s.save(&file.replace(".png", name)).map_err(|e| e.to_string())
    };
    let (w, h) = (l.w as f32, l.h as f32);
    shot(l, ".png", 0.0, &mut t)?;
    l.touch(Touch::Down, w * 0.6, h * 0.4, t);
    shot(l, "-menu.png", 1.0, &mut t)?;
    l.touch(Touch::Up, w * 0.6, h * 0.4, t);
    l.home();
    l.touch(Touch::Down, w * 0.5, h * 0.9, t);
    for i in 0..20 {
        l.touch(Touch::Move, w * 0.5, h * (0.9 - i as f32 * 0.025), t + i as f64 / 60.0);
    }
    t += 0.5;
    shot(l, "-opening.png", 0.0, &mut t)?;
    l.touch(Touch::Move, w * 0.5, h * 0.2, t);
    l.touch(Touch::Up, w * 0.5, h * 0.2, t);
    shot(l, "-apps.png", 1.0, &mut t)
}

fn run() -> Result<(), String> {
    let o = options()?;
    let cfg = config::Config::load(&o.state.join("settings.json"));
    let apps = apps::all(true);
    if let Some(f) = &o.picture {
        let mut l = Launcher::new(o.size.0, o.size.1, o.scale, cfg, apps)?;
        let (t, d, m) = clock(l.cfg.on("clock24"));
        l.set_time(&t, &d, &m);
        l.set_status(Some((76, true)), true);
        return pictures(&mut l, f);
    }
    #[cfg(target_os = "linux")]
    return kms::run(&o, cfg, apps);
    #[cfg(not(target_os = "linux"))]
    Err(format!("Only Linux has a screen to run on. Try --picture FILE.\n\n{HELP}"))
}

/// Does what the launcher asked for.
pub fn act(l: &Launcher, a: Action, dry: bool) {
    let start = |argv: &[String]| {
        if dry {
            return println!("would start {argv:?}");
        }
        let mut c = std::process::Command::new(&argv[0]);
        match c.args(&argv[1..]).stdin(std::process::Stdio::null()).spawn() {
            // Waited for in the background, so that it doesn't stay behind as a zombie.
            Ok(mut p) => drop(std::thread::spawn(move || p.wait())),
            Err(e) => eprintln!("{}: {e}", argv[0]),
        }
    };
    match a {
        Action::Launch(a) => start(&a.argv),
        Action::Settings(_) => start(&["pshellmaterial".into(), "--app".into(), "settings".into()]),
        Action::Save(_) if dry => {}
        Action::Save(keys) => {
            if let Err(e) = l.cfg.save(&keys) {
                eprintln!("could not save the home screen: {e}");
            }
        }
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
