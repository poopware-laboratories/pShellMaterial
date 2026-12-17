// SPDX-License-Identifier: AGPL-3.0-or-later
//! Flick: YouTube through an Invidious or Piped server, the one Music uses. It finds and shows
//! videos; a video player such as mpv plays them, and Music plays their sound alone.
use super::*;
use crate::services::player::{self, From, Song};
use crate::services::tube::{self, Details, Video};
use std::collections::HashMap;
use std::path::PathBuf;

const OPEN: u16 = 1;
const WATCH: u16 = 2;
const LISTEN: u16 = 3;
const SAVE: u16 = 4;
const SERVER_AGAIN: u16 = 5;
const DIRECT: u16 = 6;
const BROWSER: u16 = 7;

const SEARCH: u16 = 1;
const SERVER: u16 = 2;

/// Side of the small pictures in the list, in pixels.
const SMALL: u32 = 160;

struct Found(u64, Result<Vec<Video>, String>);
struct Page(String, Result<Details, String>);
struct Thumb(String, Option<Surface>);

#[derive(Default)]
pub struct Flick {
    query: String,
    found: Option<Result<Vec<Video>, String>>,
    searching: bool,
    search_id: u64,
    /// The video shown, and its page once the server sent it.
    open: Option<usize>,
    page: Option<Result<Details, String>>,
    thumbs: HashMap<String, Option<Pic>>,
    loading: bool,
    server: String,
    changing: bool,
}

/// The video players that take a web address, the first one installed.
fn video_player() -> Option<&'static str> {
    let path = std::env::var_os("PATH")?;
    ["mpv", "celluloid", "vlc", "gst-play-1.0", "ffplay"]
        .into_iter()
        .find(|p| std::env::split_paths(&path).any(|d| d.join(p).is_file()))
}

/// What a player is started with: mpv shows the video's name instead of its address.
fn watch(player: &str, url: &str, title: &str) -> Vec<String> {
    match player {
        "mpv" => vec![
            "mpv".into(),
            format!("--force-media-title={title}"),
            "--".into(),
            url.into(),
        ],
        "ffplay" => vec!["ffplay".into(), "-autoexit".into(), url.into()],
        p => vec![p.into(), url.into()],
    }
}

fn thumbs_dir() -> PathBuf {
    player::cache().with_file_name("thumbs")
}

fn web_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// "1.2 million views", as people say it.
fn views(n: u64) -> String {
    match n {
        0 => String::new(),
        1 => "1 view".into(),
        n if n < 1000 => format!("{n} views"),
        n if n < 1_000_000 => format!("{} thousand views", n / 1000),
        n if n < 10_000_000 => format!("{:.1} million views", n as f64 / 1e6),
        n if n < 1_000_000_000 => format!("{} million views", n / 1_000_000),
        n => format!("{:.1} billion views", n as f64 / 1e9),
    }
}

impl Flick {
    fn configured(cx: &Cx) -> String {
        if cx.cfg.on("flickDirect") {
            tube::DIRECT.into()
        } else {
            cx.cfg.str("musicServer").into()
        }
    }

    fn list(&self) -> &[Video] {
        match &self.found {
            Some(Ok(l)) => l,
            _ => &[],
        }
    }

    fn server_page(&self, body: &mut Vec<Item>) {
        body.push(Item::text(
            "Flick finds videos on YouTube through an Invidious or Piped server, without an account. \
             Enter an API address you trust, or use Direct YouTube with yt-dlp. Direct mode sends your requests to YouTube.",
        ));
        body.push(Item::Field {
            id: SERVER,
            hint: "https://…".into(),
            text: if self.server == tube::DIRECT {
                String::new()
            } else {
                self.server.clone()
            },
            secret: false,
            lines: 1,
            digits: false,
        });
        body.push(Item::Buttons(vec![
            ("Use server".into(), Look::Tonal, (SAVE, 0)),
            ("Direct YouTube".into(), Look::Filled, (DIRECT, 0)),
        ]));
    }

    fn video_page(&self, v: &Video) -> View {
        let mut body = vec![Item::Text {
            text: v.title.clone(),
            size: 22.0,
            dim: false,
            middle: false,
        }];
        match &self.page {
            None => body.push(Item::text("Loading…")),
            Some(Err(e)) => body.push(Item::text(e.clone())),
            Some(Ok(d)) => {
                let line = [
                    d.author.clone(),
                    views(d.views),
                    if d.seconds > 0 {
                        tube::length(d.seconds)
                    } else {
                        String::new()
                    },
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
                body.push(Item::Text {
                    text: line,
                    size: 15.0,
                    dim: true,
                    middle: false,
                });
                body.push(Item::Gap(8.0));
                let mut buttons = vec![];
                let player = video_player();
                if d.video.is_some() && player.is_some() {
                    buttons.push(("Watch".into(), Look::Filled, (WATCH, 0)));
                }
                if d.audio.is_some() {
                    if self.server == tube::DIRECT && player.is_some() {
                        buttons.push(("Listen".into(), Look::Tonal, (LISTEN, 0)));
                    } else if self.server != tube::DIRECT {
                        buttons.push(("Listen in Music".into(), Look::Tonal, (LISTEN, 0)));
                    }
                }
                body.push(Item::Buttons(buttons));
                if player.is_none() {
                    body.push(Item::text(
                        "To watch or listen, install a player such as mpv.",
                    ));
                }
                if !d.description.is_empty() {
                    body.push(Item::Head("About".into()));
                    body.push(Item::Text {
                        text: d.description.chars().take(3000).collect(),
                        size: 15.0,
                        dim: false,
                        middle: false,
                    });
                }
            }
        }
        if tube::youtube_url(&v.id).is_some() {
            body.push(Item::Buttons(vec![(
                "Open in browser".into(),
                Look::Quiet,
                (BROWSER, 0),
            )]));
        }
        View {
            back: true,
            body,
            ..Default::default()
        }
    }

    fn search(&mut self, cx: &mut Cx) {
        let q = self.query.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.searching = true;
        self.search_id = self.search_id.wrapping_add(1);
        let request = self.search_id;
        cx.focus(None);
        let source = self.server.clone();
        cx.work(move || Found(request, tube::search_at(&source, &q)));
    }

    /// The next small picture that is wanted and not there yet, one at a time.
    fn more_thumbs(&mut self, wanted: Vec<Video>, cx: &mut Cx) {
        if self.loading {
            return;
        }
        let Some(v) = wanted
            .into_iter()
            .find(|v| !v.thumb.is_empty() && !self.thumbs.contains_key(&v.id))
        else {
            return;
        };
        self.loading = true;
        let (id, url) = (v.id, v.thumb);
        cx.work(move || {
            if !web_url(&url) {
                return Thumb(id, None);
            }
            let dir = thumbs_dir();
            let file = dir.join(format!("{}.jpg", id.replace(['/', '.'], "_")));
            if !file.exists() {
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::process::Command::new("curl")
                    .args([
                        "-fsSL",
                        "--proto",
                        "=http,https",
                        "--proto-redir",
                        "=http,https",
                        "--max-time",
                        "15",
                        "-o",
                    ])
                    .arg(&file)
                    .arg(&url)
                    .stdin(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
            Thumb(id, pictures::square(&file, SMALL))
        });
    }
}

impl App for Flick {
    fn opened(&mut self, _: &str, cx: &mut Cx) {
        self.server = Self::configured(cx);
    }

    fn view(&mut self, _: &Cx) -> View {
        if let Some(v) = self.open.and_then(|i| self.list().get(i)) {
            return self.video_page(v);
        }
        let mut body = vec![];
        if self.server.is_empty() || self.changing {
            self.server_page(&mut body);
            return View {
                title: "Flick".into(),
                back: self.changing,
                body,
                ..Default::default()
            };
        }
        body.push(Item::Field {
            id: SEARCH,
            hint: "Search YouTube".into(),
            text: self.query.clone(),
            secret: false,
            lines: 1,
            digits: false,
        });
        match &self.found {
            _ if self.searching => body.push(Item::text("Searching…")),
            None => {}
            Some(Err(e)) => body.push(Item::text(e.clone())),
            Some(Ok(l)) if l.is_empty() => body.push(Item::text("Nothing was found.")),
            Some(Ok(l)) => body.extend(l.iter().enumerate().map(|(i, v)| {
                Item::Row(Row {
                    glyph: "movie",
                    pic: self.thumbs.get(&v.id).cloned().flatten(),
                    title: v.title.clone(),
                    sub: if v.seconds > 0 {
                        format!("{} · {}", v.author, tube::length(v.seconds))
                    } else {
                        v.author.clone()
                    },
                    msg: Some((OPEN, i as i64)),
                    ..Default::default()
                })
            })),
        }
        body.push(Item::Buttons(vec![(
            if self.server == tube::DIRECT {
                "Source: Direct YouTube".into()
            } else {
                format!("Server: {}", self.server.trim_start_matches("https://"))
            },
            Look::Quiet,
            (SERVER_AGAIN, 0),
        )]));
        View {
            title: "Flick".into(),
            body,
            ..Default::default()
        }
    }

    fn tap(&mut self, (kind, n): Msg, cx: &mut Cx) {
        match kind {
            OPEN => {
                let Some(v) = self.list().get(n as usize).cloned() else {
                    return;
                };
                (self.open, self.page) = (Some(n as usize), None);
                cx.focus(None);
                cx.out.push(Out::Top);
                let source = self.server.clone();
                cx.work(move || Page(v.id.clone(), tube::details_at(&source, &v.id)));
            }
            LISTEN if self.server != tube::DIRECT => {
                let Some(i) = self.open else {
                    return;
                };
                let songs: Vec<Song> = self
                    .list()
                    .iter()
                    .map(|v| Song {
                        title: v.title.clone(),
                        artist: v.author.clone(),
                        from: From::Tube(v.id.clone()),
                    })
                    .collect();
                player::play(songs, i);
                cx.out.push(Out::Go("music", String::new()));
            }
            WATCH | LISTEN => {
                if let (Some(Ok(d)), Some(player)) = (&self.page, video_player())
                    && let Some(url) = if kind == WATCH { &d.video } else { &d.audio }
                    && web_url(url)
                {
                    if crate::services::player::state().playing {
                        crate::services::player::pause(true);
                    }
                    cx.out.push(Out::Run(watch(player, url, &d.title)));
                }
            }
            BROWSER => {
                if let Some(url) = self
                    .open
                    .and_then(|i| self.list().get(i))
                    .and_then(|video| tube::youtube_url(&video.id))
                {
                    cx.out.push(Out::Run(vec!["xdg-open".into(), url]));
                }
            }
            SAVE | DIRECT => {
                let s = if kind == DIRECT {
                    tube::DIRECT.into()
                } else {
                    self.server.trim().trim_end_matches('/').to_owned()
                };
                if !(s == tube::DIRECT || web_url(&s)) {
                    return;
                }
                (self.server, self.changing) = (s.clone(), false);
                let direct = s == tube::DIRECT;
                cx.set("flickDirect", direct);
                if !direct {
                    tube::set_server(&s);
                    cx.set("musicServer", s);
                }
                self.search_id = self.search_id.wrapping_add(1);
                (self.found, self.searching) = (None, false);
                self.thumbs.clear();
                self.search(cx);
                cx.focus(None);
            }
            SERVER_AGAIN => self.changing = true,
            _ => {}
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
        if self.open.take().is_some() {
            self.page = None;
            cx.out.push(Out::Top);
            return true;
        }
        if self.changing {
            self.changing = false;
            self.server = Self::configured(cx);
            return true;
        }
        false
    }

    fn seen(&mut self, items: Range<usize>, cx: &mut Cx) {
        if self.open.is_some() {
            return;
        }
        // The rows start after the search field.
        let l = self.list();
        let from = items.start.saturating_sub(1).min(l.len());
        let to = items.end.saturating_sub(1).min(l.len());
        let wanted = l[from..to].to_vec();
        self.more_thumbs(wanted, cx);
    }

    fn done(&mut self, r: Done, cx: &mut Cx) {
        if let Some(Found(id, f)) = r.downcast_ref() {
            if *id != self.search_id {
                return;
            }
            self.searching = false;
            self.found = Some(f.clone());
            self.thumbs.clear();
            let first: Vec<Video> = self.list().iter().take(8).cloned().collect();
            self.more_thumbs(first, cx);
        } else if let Some(Page(id, d)) = r.downcast_ref() {
            let shown = self.open.and_then(|i| self.list().get(i)).map(|v| &v.id);
            if shown == Some(id) {
                self.page = Some(d.clone());
            }
        } else if let Ok(t) = r.downcast::<Thumb>() {
            let Thumb(id, s) = *t;
            self.loading = false;
            self.thumbs.insert(id, s.map(|s| Pic(s.into())));
            // The rest of what is on the screen.
            let rest: Vec<Video> = self.list().to_vec();
            self.more_thumbs(rest, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_and_views() {
        assert_eq!(
            watch("mpv", "https://x/v", "A song"),
            ["mpv", "--force-media-title=A song", "--", "https://x/v"]
        );
        assert_eq!(watch("vlc", "u", "t"), ["vlc", "u"]);
        assert_eq!(views(0), "");
        assert_eq!(views(950), "950 views");
        assert_eq!(views(12_400), "12 thousand views");
        assert_eq!(views(1_234_567), "1.2 million views");
        assert_eq!(views(45_000_000), "45 million views");
    }

    #[test]
    fn a_video_page() {
        let v = Video {
            id: "abc".into(),
            title: "A song".into(),
            author: "Band".into(),
            seconds: 187,
            thumb: String::new(),
        };
        let mut a = Flick {
            page: Some(Ok(Details {
                author: "Band".into(),
                views: 1_234_567,
                seconds: 187,
                description: "Words".into(),
                video: Some("https://x/v".into()),
                audio: Some("https://x/a".into()),
                ..Default::default()
            })),
            ..Default::default()
        };
        let page = a.video_page(&v);
        assert!(page.back);
        let texts: Vec<String> = page
            .body
            .iter()
            .filter_map(|i| match i {
                Item::Text { text, .. } => Some(text.clone()),
                Item::Buttons(b) => {
                    Some(b.iter().map(|b| b.0.clone()).collect::<Vec<_>>().join("|"))
                }
                _ => None,
            })
            .collect();
        assert_eq!(texts[0], "A song");
        assert_eq!(texts[1], "Band · 1.2 million views · 3:07");
        let buttons = &texts[2];
        assert!(buttons.ends_with("Listen in Music"));
        assert_eq!(buttons.starts_with("Watch"), video_player().is_some());
        assert_eq!(texts.last().unwrap(), "Words");
        a.page = Some(Err("YouTube turned this server away for now.".into()));
        let page = a.video_page(&v);
        assert!(matches!(&page.body[1], Item::Text { text, .. } if text.starts_with("YouTube")));
    }
}
