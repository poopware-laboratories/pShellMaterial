// SPDX-License-Identifier: AGPL-3.0-or-later
//! Music: the songs in ~/Music, and the sound of YouTube videos through an Invidious or Piped
//! server. The player itself is a service, so the music goes on when the app is closed.
use super::*;
use crate::services::player::{self, From, Song};
use crate::services::tube::{self, Video};
use std::path::{Path, PathBuf};

const TAB: u16 = 1;
const MINE: u16 = 2;
const FOUND: u16 = 3;
const CONTROL: u16 = 4;
const SEEK: u16 = 5;
const SAVE: u16 = 6;
const SERVER_AGAIN: u16 = 7;

const SEARCH: u16 = 1;
const SERVER: u16 = 2;

/// What the player decodes: AAC, MP3, FLAC, Vorbis and WAV.
const KINDS: [&str; 7] = ["mp3", "m4a", "aac", "flac", "ogg", "oga", "wav"];

struct Scanned(Vec<Song>);
struct Found(Result<Vec<Video>, String>);

#[derive(Default)]
pub struct Music {
    tab: u8,
    mine: Option<Vec<Song>>,
    query: String,
    found: Option<Result<Vec<Video>, String>>,
    searching: bool,
    server: String,
    /// Typing another server.
    changing: bool,
}

/// The folder for music, as the desktop names it, or ~/Music.
fn folder() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    std::fs::read_to_string(home.join(".config/user-dirs.dirs"))
        .ok()
        .and_then(|t| {
            t.lines()
                .find_map(|l| l.strip_prefix("XDG_MUSIC_DIR="))
                .map(|v| {
                    v.trim_matches('"')
                        .replace("$HOME", &home.to_string_lossy())
                })
        })
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("Music"))
}

/// Every song under a folder, a few folders deep: the folder a song is in names its artist or album.
pub fn scan(dir: &Path) -> Vec<Song> {
    fn walk(d: &Path, depth: u8, out: &mut Vec<PathBuf>) {
        let Ok(all) = std::fs::read_dir(d) else {
            return;
        };
        for e in all.flatten() {
            let p = e.path();
            if p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
            {
                continue;
            }
            if p.is_dir() && depth < 4 {
                walk(&p, depth + 1, out);
            } else if p
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| KINDS.contains(&e.to_lowercase().as_str()))
            {
                out.push(p);
            }
        }
    }
    let mut files = vec![];
    walk(dir, 0, &mut files);
    files.sort();
    files
        .into_iter()
        .map(|p| Song {
            title: p
                .file_stem()
                .map(|s| s.to_string_lossy().replace('_', " "))
                .unwrap_or_default(),
            artist: p
                .parent()
                .filter(|d| *d != dir)
                .and_then(|d| d.file_name())
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default(),
            from: From::File(p),
        })
        .collect()
}

fn song(v: &Video) -> Song {
    Song {
        title: v.title.clone(),
        artist: v.author.clone(),
        from: From::Tube(v.id.clone()),
    }
}

impl Music {
    fn playing(&self, body: &mut Vec<Item>) {
        let s = player::state();
        let Some(now) = s.song() else {
            return;
        };
        body.push(Item::Hero {
            top: if s.loading {
                "Getting it ready…"
            } else if s.playing {
                "Playing"
            } else {
                "Paused"
            }
            .into(),
            name: now.title.clone(),
            sub: now.artist.clone(),
        });
        if s.len > 0.0 {
            body.push(Item::Slide {
                glyph: "music_note",
                title: tube::length(s.pos as u64),
                shown: tube::length(s.len as u64),
                value: (s.pos / s.len) as f32,
                msg: (SEEK, 0),
            });
        }
        if !s.error.is_empty() {
            body.push(Item::text(s.error.clone()));
        }
        let cell = |glyph, look, n| Cell {
            glyph,
            look,
            msg: Some((CONTROL, n)),
            ..Default::default()
        };
        body.push(Item::Cells {
            cols: 3,
            high: 56.0,
            gap: 8.0,
            list: vec![
                cell("skip_previous", Look::Tonal, 0),
                cell(
                    if s.playing { "pause" } else { "play_arrow" },
                    Look::Filled,
                    1,
                ),
                cell("skip_next", Look::Tonal, 2),
            ],
        });
        body.push(Item::Gap(8.0));
    }

    fn mine(&self, body: &mut Vec<Item>) {
        let now = player::state();
        match &self.mine {
            None => body.push(Item::text("Looking for music…")),
            Some(l) if l.is_empty() => body.push(Item::text(format!(
                "Songs in {} show here: MP3, AAC, FLAC, Ogg and WAV.",
                folder().display()
            ))),
            Some(l) => body.extend(l.iter().enumerate().map(|(i, s)| {
                Item::Row(Row {
                    glyph: "music_note",
                    title: s.title.clone(),
                    sub: s.artist.clone(),
                    msg: Some((MINE, i as i64)),
                    on: now.song().is_some_and(|n| n.from == s.from),
                    ..Default::default()
                })
            })),
        }
    }

    fn tube(&self, body: &mut Vec<Item>) {
        if self.server.is_empty() || self.changing {
            body.push(Item::text(
                "Songs from YouTube come through an Invidious or Piped server, without an account. \
                 Type the address of one you trust.",
            ));
            body.push(Item::Field {
                id: SERVER,
                hint: "https://…".into(),
                text: self.server.clone(),
                secret: false,
                lines: 1,
                digits: false,
            });
            body.push(Item::Buttons(vec![(
                "Save".into(),
                Look::Filled,
                (SAVE, 0),
            )]));
            return;
        }
        body.push(Item::Field {
            id: SEARCH,
            hint: "Search YouTube".into(),
            text: self.query.clone(),
            secret: false,
            lines: 1,
            digits: false,
        });
        let now = player::state();
        match &self.found {
            _ if self.searching => body.push(Item::text("Searching…")),
            None => {}
            Some(Err(e)) => body.push(Item::text(e.clone())),
            Some(Ok(l)) if l.is_empty() => body.push(Item::text("Nothing was found.")),
            Some(Ok(l)) => body.extend(l.iter().enumerate().map(|(i, v)| {
                Item::Row(Row {
                    glyph: "play_arrow",
                    title: v.title.clone(),
                    sub: if v.seconds > 0 {
                        format!("{} · {}", v.author, tube::length(v.seconds))
                    } else {
                        v.author.clone()
                    },
                    msg: Some((FOUND, i as i64)),
                    on: now
                        .song()
                        .is_some_and(|n| n.from == From::Tube(v.id.clone())),
                    ..Default::default()
                })
            })),
        }
        body.push(Item::Buttons(vec![(
            format!("Server: {}", self.server.trim_start_matches("https://")),
            Look::Quiet,
            (SERVER_AGAIN, 0),
        )]));
    }

    fn search(&mut self, cx: &mut Cx) {
        let q = self.query.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.searching = true;
        cx.focus(None);
        cx.work(move || Found(tube::search(&q)));
    }
}

impl App for Music {
    fn opened(&mut self, _: &str, cx: &mut Cx) {
        self.server = cx.cfg.str("musicServer").to_string();
        tube::set_server(&self.server);
        cx.work(|| Scanned(scan(&folder())));
    }

    fn view(&mut self, _: &Cx) -> View {
        let mut body = vec![];
        self.playing(&mut body);
        body.push(Item::Chips {
            title: String::new(),
            list: vec![
                ("Your music".into(), self.tab == 0, (TAB, 0)),
                ("YouTube".into(), self.tab == 1, (TAB, 1)),
            ],
        });
        if self.tab == 0 {
            self.mine(&mut body);
        } else {
            self.tube(&mut body);
        }
        View {
            title: "Music".into(),
            body,
            ..Default::default()
        }
    }

    fn tap(&mut self, (kind, n): Msg, cx: &mut Cx) {
        match kind {
            TAB => {
                self.tab = n as u8;
                cx.focus(None);
            }
            MINE => {
                if let Some(l) = &self.mine {
                    player::play(l.clone(), n as usize);
                }
            }
            FOUND => {
                if let Some(Ok(l)) = &self.found {
                    player::play(l.iter().map(song).collect(), n as usize);
                }
            }
            CONTROL => {
                let s = player::state();
                match n {
                    // Back to the start first, as players do, unless it only just began.
                    0 if s.pos > 3.0 => player::seek(0.0),
                    0 => player::skip(-1),
                    1 if s.song().is_some() && !s.playing && !s.loading && s.pos == 0.0 => {
                        player::play(s.queue.clone(), s.at)
                    }
                    1 => player::pause(s.playing),
                    _ => player::skip(1),
                }
            }
            SAVE => {
                let s = self.server.trim().trim_end_matches('/').to_string();
                if !(s.starts_with("https://") || s.starts_with("http://")) {
                    return;
                }
                self.server = s.clone();
                self.changing = false;
                tube::set_server(&s);
                cx.set("musicServer", s);
                cx.focus(None);
            }
            SERVER_AGAIN => self.changing = true,
            _ => {}
        }
    }

    fn slide(&mut self, _: Msg, v: f32, up: bool, _: &mut Cx) {
        let s = player::state();
        if up && s.len > 0.0 {
            player::seek(v as f64 * s.len);
        }
    }

    fn text(&mut self, field: u16, t: String, _: &mut Cx) {
        match field {
            SEARCH => self.query = t,
            SERVER => self.server = t,
            _ => {}
        }
    }

    fn enter(&mut self, field: u16, cx: &mut Cx) {
        match field {
            SEARCH => self.search(cx),
            SERVER => self.tap((SAVE, 0), cx),
            _ => cx.focus(None),
        }
    }

    fn back(&mut self, cx: &mut Cx) -> bool {
        if self.changing {
            self.changing = false;
            self.server = cx.cfg.str("musicServer").to_string();
            return true;
        }
        false
    }

    fn done(&mut self, r: Done, _: &mut Cx) {
        if let Some(Scanned(l)) = r.downcast_ref() {
            self.mine = Some(l.clone());
        } else if let Some(Found(f)) = r.downcast_ref() {
            self.searching = false;
            self.found = Some(f.clone());
        }
    }

    // While something plays, the time moves on.
    fn every(&self) -> Option<f64> {
        // From the first song on: the player starts it a moment after the tap.
        player::started().then_some(0.5)
    }
    fn beat(&mut self, _: &mut Cx) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_songs_in_folders() {
        let d = std::env::temp_dir().join(format!("pshell-music-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Band/.hidden")).unwrap();
        for f in [
            "Band/One_song.mp3",
            "Two.FLAC",
            "cover.jpg",
            "Band/.hidden/x.mp3",
        ] {
            std::fs::write(d.join(f), b"").unwrap();
        }
        let l = scan(&d);
        let names: Vec<_> = l
            .iter()
            .map(|s| (s.title.as_str(), s.artist.as_str()))
            .collect();
        assert_eq!(names, [("One song", "Band"), ("Two", "")]);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
