// SPDX-License-Identifier: AGPL-3.0-or-later
//! Plays music: decodes it here, with symphonia, and hands the sound to `pw-cat`, `pacat` or
//! `aplay`, so the shell links to no sound library. It lives on after the Music app is closed.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

/// Where a song comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum From {
    File(PathBuf),
    /// A video's sound, by its id, found through a server when it is its turn.
    Tube(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub from: From,
}

/// What the player is doing, for the app and the shade.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub queue: Vec<Song>,
    pub at: usize,
    pub playing: bool,
    /// Fetching or opening the song.
    pub loading: bool,
    pub pos: f64,
    pub len: f64,
    pub error: String,
}
impl State {
    pub fn song(&self) -> Option<&Song> {
        self.queue.get(self.at)
    }
}

enum Do {
    Play(Vec<Song>, usize),
    Pause(bool),
    Seek(f64),
    Skip(i32),
    Stop,
}

struct Player {
    state: Arc<Mutex<State>>,
    send: Sender<Do>,
}

fn player() -> &'static Player {
    static P: OnceLock<Player> = OnceLock::new();
    P.get_or_init(|| {
        let state = Arc::new(Mutex::new(State::default()));
        let (send, todo) = channel();
        let s = state.clone();
        std::thread::Builder::new()
            .name("player".into())
            .spawn(move || run(s, todo))
            .expect("a thread");
        Player { state, send }
    })
}

pub fn state() -> State {
    player().state.lock().map(|s| s.clone()).unwrap_or_default()
}
pub fn play(queue: Vec<Song>, at: usize) {
    let _ = player().send.send(Do::Play(queue, at));
}
pub fn pause(paused: bool) {
    let _ = player().send.send(Do::Pause(paused));
}
pub fn seek(to: f64) {
    let _ = player().send.send(Do::Seek(to));
}
pub fn skip(by: i32) {
    let _ = player().send.send(Do::Skip(by));
}

/// Whether anything was ever started, without starting the player to find out.
pub fn started() -> bool {
    PLAYED.load(std::sync::atomic::Ordering::Relaxed)
}
static PLAYED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Where songs from the web are kept, so the next time is quick.
pub fn cache() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cache")))
        .unwrap_or_else(|| "/tmp".into());
    base.join("pshellmaterial/music")
}

fn set(s: &Mutex<State>, f: impl FnOnce(&mut State)) {
    if let Ok(mut s) = s.lock() {
        f(&mut s);
    }
}

/// The player's thread: one song at a time, listening for what to do between pieces of sound.
fn run(state: Arc<Mutex<State>>, todo: Receiver<Do>) {
    let mut next: Option<Do> = None;
    loop {
        let Some(d) = next.take().or_else(|| todo.recv().ok()) else {
            return;
        };
        match d {
            Do::Play(q, at) => {
                PLAYED.store(true, std::sync::atomic::Ordering::Relaxed);
                set(&state, |s| {
                    (s.queue, s.at) = (q, at);
                });
            }
            Do::Skip(by) => set(&state, |s| {
                s.at = (s.at as i64 + by as i64).clamp(0, s.queue.len().max(1) as i64 - 1) as usize
            }),
            Do::Stop => {
                set(&state, |s| *s = State::default());
                continue;
            }
            // Only while a song plays.
            Do::Pause(_) | Do::Seek(_) => continue,
        }
        // Songs, one after another, until the queue ends or something else is asked.
        loop {
            let Some(song) = state.lock().ok().and_then(|s| s.song().cloned()) else {
                break;
            };
            set(&state, |s| {
                (s.loading, s.playing, s.pos, s.len, s.error) =
                    (true, true, 0.0, 0.0, String::new())
            });
            let end = match fetch(&song.from) {
                Ok(file) => one(&file, &state, &todo),
                Err(e) => Err(e),
            };
            match end {
                Ok(None) => {
                    // Over: the next in the queue, or stop at the end.
                    let more = state
                        .lock()
                        .map(|mut s| {
                            s.at += 1;
                            s.at < s.queue.len()
                        })
                        .unwrap_or(false);
                    if !more {
                        set(&state, |s| {
                            s.at = s.queue.len().saturating_sub(1);
                            (s.playing, s.loading, s.pos) = (false, false, 0.0);
                        });
                        break;
                    }
                }
                Ok(Some(d)) => {
                    next = Some(d);
                    break;
                }
                Err(e) => {
                    set(&state, |s| {
                        (s.playing, s.loading, s.error) = (false, false, e);
                    });
                    break;
                }
            }
        }
    }
}

/// The song as a file here: downloaded first when it comes from the web.
fn fetch(from: &From) -> Result<PathBuf, String> {
    match from {
        From::File(p) => Ok(p.clone()),
        From::Tube(id) => {
            let dir = cache();
            let file = dir.join(format!("{}.m4a", id.replace(['/', '.'], "_")));
            if file.exists() {
                return Ok(file);
            }
            let url = super::tube::audio(id)?;
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let part = file.with_extension("part");
            let ok = Command::new("curl")
                .args(["-fsSL", "--max-time", "600", "-o"])
                .arg(&part)
                .arg(&url)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !ok {
                let _ = std::fs::remove_file(&part);
                return Err("The song couldn't be downloaded.".into());
            }
            std::fs::rename(&part, &file).map_err(|e| e.to_string())?;
            Ok(file)
        }
    }
}

/// The program that plays raw sound, given its rate and channels.
fn output(rate: u32, channels: usize) -> Option<Child> {
    let (r, c) = (rate.to_string(), channels.to_string());
    let tries: [Vec<String>; 3] = [
        [
            "pw-cat",
            "--playback",
            "--format",
            "s16",
            "--rate",
            &r,
            "--channels",
            &c,
            "-",
        ]
        .map(String::from)
        .to_vec(),
        [
            "pacat",
            "--raw",
            "--format=s16le",
            &format!("--rate={r}"),
            &format!("--channels={c}"),
            "--client-name=Music",
        ]
        .map(String::from)
        .to_vec(),
        ["aplay", "-q", "-f", "S16_LE", "-r", &r, "-c", &c]
            .map(String::from)
            .to_vec(),
    ];
    tries.iter().find_map(|t| {
        Command::new(&t[0])
            .args(&t[1..])
            .env("PIPEWIRE_PROPS", "{ application.name = Music }")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    })
}

/// Plays one file to its end. Gives back what was asked meanwhile that ends it.
fn one(file: &Path, state: &Mutex<State>, todo: &Receiver<Do>) -> Result<Option<Do>, String> {
    let bad = |_| "This song can't be played.".to_string();
    let f = std::fs::File::open(file).map_err(|_| "The song's file is gone.".to_string())?;
    let mss = MediaSourceStream::new(Box::new(f), Default::default());
    let mut hint = Hint::new();
    if let Some(e) = file.extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions {
                enable_gapless: true,
                ..Default::default()
            },
            &MetadataOptions::default(),
        )
        .map_err(bad)?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or("There is no sound in this file.")?
        .clone();
    let p = &track.codec_params;
    let rate = p.sample_rate.unwrap_or(44100);
    let channels = p.channels.map(|c| c.count()).unwrap_or(2);
    let len = match (p.n_frames, p.time_base) {
        (Some(n), Some(tb)) => {
            let t = tb.calc_time(n);
            t.seconds as f64 + t.frac
        }
        (Some(n), None) => n as f64 / rate as f64,
        _ => 0.0,
    };
    let mut decoder = symphonia::default::get_codecs()
        .make(p, &DecoderOptions::default())
        .map_err(bad)?;
    let mut out = output(rate, channels)
        .ok_or("No way to play sound was found: install PipeWire or PulseAudio.")?;
    let mut pipe = out.stdin.take().ok_or("No way to play sound.")?;
    set(state, |s| (s.loading, s.len) = (false, len));
    let mut played = 0u64;
    let mut paused = false;
    let mut buf: Option<SampleBuffer<i16>> = None;
    let end = loop {
        // Between pieces: what was asked.
        let asked = if paused {
            todo.recv().ok()
        } else {
            todo.try_recv().ok()
        };
        match asked {
            Some(Do::Pause(p)) => {
                paused = p;
                set(state, |s| s.playing = !p);
                continue;
            }
            Some(Do::Seek(t)) => {
                let to = SeekTo::Time {
                    time: Time::new(t as u64, t.fract()),
                    track_id: Some(track.id),
                };
                if let Ok(s) = format.seek(SeekMode::Coarse, to) {
                    decoder.reset();
                    played = s.actual_ts;
                    if let Some(tb) = p.time_base {
                        let t = tb.calc_time(s.actual_ts);
                        played = ((t.seconds as f64 + t.frac) * rate as f64) as u64;
                    }
                }
                continue;
            }
            Some(other) => break Some(other),
            None if paused => break Some(Do::Stop),
            None => {}
        }
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(_) => break None,
        };
        if packet.track_id() != track.id {
            continue;
        }
        let Ok(audio) = decoder.decode(&packet) else {
            continue;
        };
        let spec = *audio.spec();
        let b = buf.get_or_insert_with(|| SampleBuffer::new(audio.capacity() as u64, spec));
        if b.capacity() < audio.capacity() * spec.channels.count() {
            *b = SampleBuffer::new(audio.capacity() as u64, spec);
        }
        b.copy_interleaved_ref(audio);
        let bytes: Vec<u8> = b.samples().iter().flat_map(|v| v.to_le_bytes()).collect();
        // Blocks while the sound before it plays: that keeps the time.
        if pipe.write_all(&bytes).is_err() {
            let _ = out.kill();
            return Err("The sound stopped.".into());
        }
        played += (b.samples().len() / channels.max(1)) as u64;
        set(state, |s| s.pos = played as f64 / rate as f64);
    };
    drop(pipe);
    if end.is_some() {
        // Asked to stop or change: now, not after what is still buffered.
        let _ = out.kill();
    }
    let _ = out.wait();
    Ok(end)
}
