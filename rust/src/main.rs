#![recursion_limit="256"]
mod apps;
mod config;
mod icons;
#[cfg(target_os = "linux")]
mod kms;
mod launcher;
mod motion;
mod surface;
#[cfg(target_os = "linux")]
mod system;
mod text;
mod theme;
#[cfg(target_os = "linux")]
mod touch;
#[cfg(target_os = "linux")]
mod wl;

use launcher::{Action, Launcher, Touch};
use std::path::PathBuf;

const HELP: &str = "pshell: a Trebuchet-like shell (so far: its launcher)

  --state DIR        folder with settings.json
  --scale N          pixels per dp (automatic on high-density phone displays)
  --picture FILE     draw the home screen into a PNG and stop; more pictures show the app list and a menu
  --open-settings    open Settings at startup
  --settings-picture FILE   render and time the native overview offscreen
  --app-picture ID FILE     render settings, calculator or clock
  --size WxH         size of that picture (default 1280x800)
  --seconds N        stop after this long (on a real screen)
  --demo             move by itself and measure the frames
  --dry              don't save changes";

pub struct Options {
    pub state: PathBuf,
    pub scale: f32,
    pub open_settings: bool,
    pub settings_picture: bool,
    pub native: String,
    pub picture: Option<String>,
    pub size: (i32, i32),
    pub seconds: Option<f64>,
    pub demo: bool,
    pub dry: bool,
}

impl Options {
    pub fn display_scale(&self,w:i32,h:i32)->f32 {
        if self.scale>0. { return self.scale; }
        let short=w.min(h);
        if w.max(h)*10>=short*17 && short>=640 {
            ((short as f32/380.).round()).clamp(2.,4.)
        } else {1.}
    }
}

fn options() -> Result<Options, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let state = std::env::var("XDG_STATE_HOME").unwrap_or(format!("{home}/.local/state"));
    let mut o = Options { state: PathBuf::from(state).join("pshellmaterial"), scale: 0.0, picture: None, settings_picture: false, native: "settings".into(), open_settings: false, size: (1280, 800), seconds: None, demo: false, dry: false };
    let mut a = std::env::args().skip(1);
    while let Some(k) = a.next() {
        let mut v = || a.next().ok_or(format!("{k} needs a value"));
        match k.as_str() {
            "--state" => o.state = v()?.into(),
            "--scale" => o.scale = v()?.parse().ok().filter(|s| (0.5..=6.0).contains(s)).ok_or("--scale must be between 0.5 and 6")?,
            "--open-settings" => o.open_settings = true,
            "--app-picture" => {
                o.native = v()?;
                if !matches!(o.native.as_str(),"settings"|"clock"|"calculator"){return Err("Unknown native app".into());}
                o.settings_picture = true;
                o.picture = Some(v()?);
            }
            "--settings-picture" => {o.settings_picture = true; o.picture = Some(v()?);},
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
pub fn clock(h24: bool, seconds: bool) -> (String, String, String) {
    // The same picture every time, to compare checksums of the screen.
    if std::env::var_os("PSHELL_STILL").is_some() {
        return ("12:00".into(), "Monday".into(), "1 January".into());
    }
    let n = chrono::Local::now();
    (n.format(match (h24,seconds){(true,true)=>"%H:%M:%S",(false,true)=>"%-I:%M:%S",(true,false)=>"%H:%M",_=>"%-I:%M"}).to_string(), n.format("%A").to_string(), n.format("%-d %B").to_string())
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
    shot(l, "-apps.png", 1.0, &mut t)?;
    l.show_keys(launcher::Typing::Search);
    shot(l, "-search.png", 1.0, &mut t)?;
    l.home();
    l.set_system(launcher::System { wifi: Some(true), network: "Example".into(), bluetooth: Some(false), airplane: None, brightness: Some(0.6), volume: Some(0.35) });
    for i in 1..4 {
        l.note(launcher::Note { id: i, app: "Messages".into(), from: String::new(), title: "Ana".into(), body: "See you at eight?".into(), opens: false });
    }
    l.touch(Touch::Down, w * 0.5, 2.0, t);
    l.touch(Touch::Move, w * 0.5, 60.0, t);
    l.touch(Touch::Move, w * 0.5, h, t + 0.1);
    l.touch(Touch::Up, w * 0.5, h, t + 0.5);
    t += 0.5;
    shot(l, "-shade.png", 1.0, &mut t)
}

fn run() -> Result<(), String> {
    let o = options()?;
    let cfg = config::Config::load(&o.state.join("settings.json"));
    let apps = apps::all(true);
    if let Some(f) = &o.picture {
        let mut l = Launcher::new(o.size.0, o.size.1, o.display_scale(o.size.0,o.size.1), cfg, apps)?;
        let (t, d, m) = clock(l.cfg.on("clock24"),l.cfg.on("clockSeconds"));
        l.set_time(&t, &d, &m);
        l.set_status(Some((76, true)), true);
        if o.settings_picture {
            l.set_system(launcher::System { brightness: Some(0.65), volume: Some(0.42), ..Default::default() });
            let start = std::time::Instant::now();
            l.launch(&o.native);
            if !l.front().is_some_and(|id|id.starts_with('@')) {return Err("Native layout unavailable at this size".into());}
            eprintln!("{} draw (shell already initialized): {:?}", o.native,start.elapsed());
            for i in 1..=60 {l.tick(1.0+i as f64/60., 1./60.);}
            let mut s = surface::Surface::new(l.w,l.h);
            l.compose(&mut s);
            return s.save(f).map_err(|e| e.to_string());
        }
        return pictures(&mut l, f);
    }
    #[cfg(target_os = "linux")]
    return kms::run(&o, cfg, apps);
    #[cfg(not(target_os = "linux"))]
    Err(format!("Only Linux has a screen to run on. Try --picture FILE.\n\n{HELP}"))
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
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
