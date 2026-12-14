// SPDX-License-Identifier: AGPL-3.0-or-later
//! The device's switches, sound and network, and notifications from other programs. Everything here may take
//! long, so it happens on threads of its own and the results come back through a channel.

use crate::launcher::{Change, Leave, Note, System};
use crate::services::line::{Heard, Order};
use std::collections::HashMap;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

pub enum Report {
    System(System),
    Note(Note),
    NoteGone(u32),
    Phone(Heard),
    CanSleep(bool),
    Media(Option<crate::launcher::Media>),
    Finger(crate::services::finger::Verdict),
    /// Going to sleep, or back and whether a button did that.
    Sleeps(bool, bool),
}

/// Sends a report and wakes up the main loop.
#[derive(Clone)]
struct Out(Sender<Report>, std::sync::Arc<UnixStream>);
impl Out {
    fn send(&self, r: Report) {
        if self.0.send(r).is_ok() {
            let _ = (&*self.1).write(&[1]); // full means it is awake anyway
        }
    }
}

pub struct Device {
    changes: Sender<Change>,
    pub reports: Receiver<Report>,
    pub wake: UnixStream,
    light: Option<(PathBuf, f32)>,
    bus: Option<zbus::blocking::Connection>,
    pub phone: Sender<Order>,
    pub sounds: Sender<crate::services::sounds::Ask>,
    pub players: Option<std::sync::Arc<crate::services::media::Players>>,
    scan: Option<crate::services::finger::Job>,
    out: Out,
}

fn run(argv: &[&str]) -> String {
    let o = Command::new(argv[0])
        .args(&argv[1..])
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    o.ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}
fn read(p: &Path) -> String {
    std::fs::read_to_string(p)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// A program of its own, that nobody waits for.
pub fn start(argv: &[String]) {
    let Some((p, rest)) = argv.split_first() else {
        return;
    };
    match Command::new(p)
        .args(rest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(mut c) => drop(std::thread::spawn(move || c.wait())),
        Err(e) => eprintln!("{p}: {e}"),
    }
}
pub fn open_file(p: &Path) {
    start(&["xdg-open".into(), p.to_string_lossy().into_owned()]);
}

/// "Volume: 0.40 [MUTED]" as `wpctl` prints it.
fn volume(text: &str) -> Option<f32> {
    let mut w = text.strip_prefix("Volume:")?.split_whitespace();
    let v: f32 = w.next()?.parse().ok()?;
    Some(if w.next().is_some() { 0.0 } else { v.min(1.0) })
}

/// The network in use, from `nmcli -t -f IN-USE,SSID device wifi list`.
fn network(text: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix("*:"))
        .unwrap_or("")
        .replace("\\:", ":")
        .replace("\\\\", "\\")
}

/// The light beside the camera, where we may switch it.
fn torch() -> Option<PathBuf> {
    let all = std::fs::read_dir("/sys/class/leds")
        .ok()?
        .flatten()
        .map(|e| e.path());
    let name = |p: &PathBuf| {
        p.file_name().is_some_and(|n| {
            n.to_string_lossy().contains("torch") || n.to_string_lossy().contains("flash")
        })
    };
    all.filter(name).min().filter(|p| {
        std::fs::File::options()
            .write(true)
            .open(p.join("brightness"))
            .is_ok()
    })
}

fn look() -> System {
    let has_wifi = std::fs::read_dir("/sys/class/net")
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| e.path().join("phy80211").exists());
    let wifi = has_wifi
        .then(|| run(&["nmcli", "-t", "-f", "WIFI", "radio"]))
        .filter(|s| !s.is_empty())
        .map(|s| s.trim() == "enabled");
    let bt = run(&["bluetoothctl", "show"]);
    let blocked = run(&["rfkill", "-rn", "-o", "SOFT"]);
    System {
        wifi,
        network: if wifi == Some(true) {
            network(&run(&[
                "nmcli",
                "-t",
                "-f",
                "IN-USE,SSID",
                "device",
                "wifi",
                "list",
                "--rescan",
                "no",
            ]))
        } else {
            String::new()
        },
        bluetooth: bt
            .contains("Controller")
            .then(|| bt.contains("Powered: yes")),
        airplane: (!blocked.trim().is_empty())
            .then(|| blocked.split_whitespace().all(|b| b == "blocked")),
        can_sleep: false,
        torch: torch().map(|t| !matches!(read(&t.join("brightness")).as_str(), "" | "0")),
        brightness: None,
        volume: volume(&run(&["wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@"])),
    }
}

impl Device {
    pub fn new() -> std::io::Result<Device> {
        let (wake, other) = UnixStream::pair()?;
        wake.set_nonblocking(true)?;
        other.set_nonblocking(true)?;
        let (send, reports) = channel();
        let out = Out(send, other.into());
        let (changes, todo) = channel::<Change>();
        let mine = out.clone();
        std::thread::spawn(move || {
            while let Ok(first) = todo.recv() {
                // Only the last of each kind counts: a finger on a slider sends many.
                let mut all = vec![first];
                all.extend(todo.try_iter());
                let kind = std::mem::discriminant::<Change>;
                let last: Vec<Change> = all
                    .iter()
                    .enumerate()
                    .filter(|(i, c)| !all[i + 1..].iter().any(|d| kind(d) == kind(c)))
                    .map(|c| *c.1)
                    .collect();
                let on = |v| if v { "on" } else { "off" };
                let mut ask = false;
                for c in last {
                    match c {
                        Change::Wifi(v) => drop(run(&["nmcli", "radio", "wifi", on(v)])),
                        Change::Bluetooth(v) => drop(run(&["bluetoothctl", "power", on(v)])),
                        Change::Airplane(v) => {
                            drop(run(&["rfkill", if v { "block" } else { "unblock" }, "all"]))
                        }
                        Change::Volume(v) => {
                            run(&[
                                "wpctl",
                                "set-volume",
                                "@DEFAULT_AUDIO_SINK@",
                                &format!("{v:.2}"),
                            ]);
                            run(&[
                                "wpctl",
                                "set-mute",
                                "@DEFAULT_AUDIO_SINK@",
                                if v > 0.0 { "0" } else { "1" },
                            ]);
                            continue;
                        }
                        Change::Torch(v) => {
                            if let Some(t) = torch() {
                                let _ = std::fs::write(
                                    t.join("brightness"),
                                    if v {
                                        read(&t.join("max_brightness"))
                                    } else {
                                        "0".into()
                                    },
                                );
                            }
                        }
                        Change::Brightness(_) => continue,
                        Change::Refresh => {}
                    }
                    ask = true;
                }
                if ask {
                    mine.send(Report::System(look()));
                }
            }
        });
        let light = std::fs::read_dir("/sys/class/backlight")
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .min();
        let light = light.and_then(|l| {
            Some((
                l.join("brightness"),
                read(&l.join("max_brightness"))
                    .parse::<f32>()
                    .ok()
                    .filter(|m| *m > 0.0)?,
            ))
        });
        let tell = std::sync::Mutex::new(out.clone());
        let phone = crate::services::modem::start(move |h| {
            drop(tell.lock().map(|t| t.send(Report::Phone(h))))
        });
        let mine = out.clone();
        std::thread::spawn(move || {
            if let Err(e) = logind(mine) {
                eprintln!("no sleep or power button handling: {e}");
            }
        });
        let mine = out.clone();
        let players = crate::services::media::Players::new(move |m| mine.send(Report::Media(m)))
            .map_err(|e| eprintln!("no media controls: {e}"))
            .ok();
        let sounds = crate::services::sounds::start();
        let bus = listen(out.clone())
            .map_err(|e| eprintln!("notifications from apps are off: {e}"))
            .ok();
        Ok(Device {
            changes,
            reports,
            wake,
            light,
            bus,
            phone,
            sounds,
            players,
            scan: None,
            out,
        })
    }

    pub fn change(&self, c: Change) {
        if let (Change::Brightness(v), Some((file, max))) = (c, &self.light) {
            // Right here: it is one small write, and the screen should follow the finger.
            if let Err(e) = std::fs::write(
                file,
                format!("{}", (max * v.max(0.02)).round().max(1.0) as u32),
            ) {
                eprintln!("brightness: {e}");
            }
            return;
        }
        let _ = self.changes.send(c);
    }

    /// Waits for a finger, or stops doing so.
    pub fn scan(&mut self, on: bool) {
        let out = self.out.clone();
        self.scan =
            on.then(|| crate::services::finger::verify(move |v| out.send(Report::Finger(v))));
    }

    pub fn brightness(&self) -> Option<f32> {
        let (file, max) = self.light.as_ref()?;
        Some((read(file).parse::<f32>().ok()? / max).clamp(0.0, 1.0))
    }

    /// Tells the program that its notification was opened, or is gone.
    pub fn note(&self, id: u32, opened: bool) {
        let Some(b) = &self.bus else { return };
        let r = if opened {
            b.emit_signal(None::<&str>, PATH, NAME, "ActionInvoked", &(id, "default"))
        } else {
            b.emit_signal(None::<&str>, PATH, NAME, "NotificationClosed", &(id, 2u32))
        };
        if let Err(e) = r {
            eprintln!("notifications: {e}");
        }
    }
}

// --- org.freedesktop.login1 ----------------------------------------------

const LOGIN: &str = "org.freedesktop.login1";
fn manager(b: &zbus::blocking::Connection) -> zbus::Result<zbus::blocking::Proxy<'static>> {
    zbus::blocking::Proxy::new(
        b,
        LOGIN,
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
}

/// How often a button woke the device or could have. A short press can be over before it arrives as a key.
fn presses() -> u64 {
    let names = [
        "pwrbutton",
        "pwrkey",
        "pwrctl",
        "powerkey",
        "gpio_keys",
        "gpio-keys",
    ];
    let all = std::fs::read_dir("/sys/class/wakeup")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path());
    all.filter(|p| {
        names
            .iter()
            .any(|n| read(&p.join("name")).to_lowercase().contains(n))
    })
    .filter_map(|p| read(&p.join("event_count")).parse::<u64>().ok())
    .sum()
}

fn logind(out: Out) -> zbus::Result<()> {
    let b = zbus::blocking::Connection::system()?;
    let m = manager(&b)?;
    // The shell decides what the button does. Held as long as this thread lives.
    let _mine: zbus::zvariant::OwnedFd = m.call(
        "Inhibit",
        &(
            "handle-power-key:handle-suspend-key",
            "pShellMaterial",
            "The shell handles the buttons",
            "block",
        ),
    )?;
    out.send(Report::CanSleep(
        m.call::<_, _, String>("CanSuspend", &())? == "yes",
    ));
    let mut before = 0;
    for s in m.receive_signal("PrepareForSleep")? {
        let going: bool = s.body().deserialize()?;
        if going {
            before = presses();
        }
        out.send(Report::Sleeps(going, !going && presses() > before));
    }
    Ok(())
}

pub fn leave(what: Leave) {
    let name = match what {
        Leave::Sleep => "Suspend",
        Leave::Restart => "Reboot",
        Leave::Off => "PowerOff",
        Leave::Lock | Leave::Out => return,
    };
    std::thread::spawn(move || {
        let r = zbus::blocking::Connection::system()
            .and_then(|b| manager(&b)?.call::<_, _, ()>(name, &false));
        if let Err(e) = r {
            eprintln!("{name}: {e}");
        }
    });
}

// --- org.freedesktop.Notifications --------------------------------------

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

struct Notes {
    out: Out,
    last: AtomicU32,
}

/// Texts may carry simple markup although we don't ask for it.
fn plain(t: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find('<') {
        out += &rest[..i];
        rest = &rest[i..];
        let end = rest
            .find('>')
            .filter(|e| rest[1..*e].starts_with(|c: char| c == '/' || c.is_ascii_alphabetic()));
        match end {
            Some(e) => rest = &rest[e + 1..],
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out += rest;
    [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&#39;", "'"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(out, |o, (a, b)| o.replace(a, b))
    .trim()
    .chars()
    .take(400)
    .collect()
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Notes {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        _app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<String>,
        hints: HashMap<String, zbus::zvariant::OwnedValue>,
        _expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id > 0 {
            replaces_id
        } else {
            self.last.fetch_add(1, Ordering::Relaxed) + 1
        };
        let from = hints
            .get("desktop-entry")
            .and_then(|v| <&str>::try_from(v).ok())
            .unwrap_or("")
            .trim_end_matches(".desktop")
            .to_owned();
        self.out.send(Report::Note(Note {
            id,
            app: plain(app_name),
            from,
            title: plain(summary),
            body: plain(body),
            urgent: hints.get("urgency").and_then(|v| u8::try_from(v).ok()) == Some(2),
            opens: actions.iter().step_by(2).any(|a| a == "default"),
        }));
        id
    }
    fn close_notification(&self, id: u32) {
        self.out.send(Report::NoteGone(id));
    }
    fn get_capabilities(&self) -> Vec<&str> {
        vec!["actions", "body", "persistence"]
    }
    fn get_server_information(&self) -> (&str, &str, &str, &str) {
        (
            "pShellMaterial",
            "pshellmaterial",
            env!("CARGO_PKG_VERSION"),
            "1.2",
        )
    }
}

fn listen(out: Out) -> zbus::Result<zbus::blocking::Connection> {
    zbus::blocking::connection::Builder::session()?
        .name(NAME)?
        .serve_at(
            PATH,
            Notes {
                out,
                last: AtomicU32::new(0),
            },
        )?
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_what_tools_say() {
        assert_eq!(
            (
                volume("Volume: 0.40\n"),
                volume("Volume: 0.40 [MUTED]\n"),
                volume("")
            ),
            (Some(0.4), Some(0.0), None)
        );
        assert_eq!(network(" :Other\n*:My\\:Net\n"), "My:Net");
        assert_eq!(plain("<b>3 &lt; 4</b> a < b"), "3 < 4 a < b");
    }

    /// With the pretend services of tests/fakes.py, as in modem.rs.
    #[test]
    #[ignore]
    fn with_services() {
        use crate::services::finger::Verdict;
        use std::io::BufRead;
        let mut fakes = Command::new("python3")
            .arg(std::env::var("FAKES").unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut say = fakes.stdin.take().unwrap();
        let mut out = std::io::BufReader::new(fakes.stdout.take().unwrap())
            .lines()
            .map(|l| l.unwrap());
        assert!(out.any(|l| l.contains("ready")));
        let mut d = Device::new().unwrap();
        let wait = |d: &Device, what: &dyn Fn(&Report) -> bool| {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(6);
            while let Ok(r) = d
                .reports
                .recv_timeout(end.saturating_duration_since(std::time::Instant::now()))
            {
                if what(&r) {
                    return true;
                }
            }
            false
        };
        assert!(wait(&d, &|r| matches!(r, Report::CanSleep(true))), "logind");
        writeln!(say, "play").unwrap();
        assert!(
            wait(
                &d,
                &|r| matches!(r, Report::Media(Some(m)) if m.title == "Test song" && m.artist == "Band" && m.art.is_none())
            ),
            "player"
        );
        d.players.as_ref().unwrap().act("PlayPause");
        assert!(
            wait(&d, &|r| matches!(r, Report::Media(Some(m)) if !m.playing)
                || matches!(r, Report::Media(None))),
            "pause"
        );
        assert!(crate::services::finger::count().is_some());
        d.scan(true);
        std::thread::sleep(std::time::Duration::from_millis(500));
        writeln!(say, "no-match").unwrap();
        assert!(
            wait(&d, &|r| matches!(r, Report::Finger(Verdict::No))),
            "wrong finger"
        );
        d.scan(false);
        std::thread::sleep(std::time::Duration::from_millis(300));
        d.scan(true);
        std::thread::sleep(std::time::Duration::from_millis(500));
        writeln!(say, "match").unwrap();
        assert!(
            wait(&d, &|r| matches!(r, Report::Finger(Verdict::Match))),
            "right finger"
        );
        d.sounds
            .send(crate::services::sounds::Ask::Play("power-plug", true))
            .unwrap();
        assert!(out.any(|l| l.contains("power-plug")), "feedback");
        fakes.kill().unwrap();
    }
}
