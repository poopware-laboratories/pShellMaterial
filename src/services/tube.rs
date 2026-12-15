// SPDX-License-Identifier: AGPL-3.0-or-later
//! Videos from YouTube, through an Invidious or Piped server that the person chooses: no account
//! and no key. `curl` fetches, so the shell needs no web library of its own.

use std::process::{Command, Stdio};
use std::sync::Mutex;

use serde_json::Value;

/// One video found.
#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub author: String,
    pub seconds: u64,
    /// A small picture of it, 320 by 180.
    pub thumb: String,
}

/// One video, as its page shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub title: String,
    pub author: String,
    pub description: String,
    pub views: u64,
    pub seconds: u64,
    /// Picture and sound together, for a video player.
    pub video: Option<String>,
    /// The sound alone, AAC, for Music.
    pub audio: Option<String>,
}

static SERVER: Mutex<String> = Mutex::new(String::new());

/// The server to ask, as Settings has it: "https://…", with or without a slash at the end.
pub fn set_server(s: &str) {
    if let Ok(mut v) = SERVER.lock() {
        *v = s.trim().trim_end_matches('/').to_string();
    }
}
fn server() -> Result<String, String> {
    let s = SERVER.lock().map(|s| s.clone()).unwrap_or_default();
    if s.starts_with("https://") || s.starts_with("http://") {
        Ok(s)
    } else {
        Err("Choose an Invidious or Piped server first.".into())
    }
}

fn get(url: &str) -> Result<Value, String> {
    let o = Command::new("curl")
        // Not -f: a refusal comes with an error status, and its reason is in the body.
        .args([
            "-sSL",
            "--max-time",
            "20",
            "-H",
            "Accept: application/json",
            url,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "curl is needed to reach the server.".to_string())?;
    if !o.status.success() {
        return Err("The server didn't answer.".into());
    }
    // A web page instead, such as one asking to prove one is a person: not a server for apps.
    serde_json::from_slice(&o.stdout)
        .map_err(|_| "The server didn't answer as Invidious or Piped would.".into())
}

/// For a web address: letters and digits as they are, the rest as %XX.
fn escape(q: &str) -> String {
    q.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn search(q: &str) -> Result<Vec<Video>, String> {
    let s = server()?;
    let q = escape(q.trim());
    // Invidious first, then Piped: the same server answers only one of them.
    match get(&format!("{s}/api/v1/search?q={q}&type=video")) {
        Ok(v) if v.is_array() => Ok(invidious_list(&v, &s)),
        _ => get(&format!("{s}/search?q={q}&filter=videos")).map(|v| piped_list(&v)),
    }
}

/// Where the sound of a video can be downloaded: AAC in MP4, which the player decodes.
pub fn audio(id: &str) -> Result<String, String> {
    details(id)?
        .audio
        .ok_or_else(|| "This video has no sound that can be played here.".into())
}

/// A video's page: what it is, and where its picture and sound are.
pub fn details(id: &str) -> Result<Details, String> {
    let s = server()?;
    let v = match get(&format!("{s}/api/v1/videos/{}?local=true", escape(id))) {
        Ok(v) if v["adaptiveFormats"].is_array() => v,
        _ => get(&format!("{s}/streams/{}", escape(id)))?,
    };
    if let Some(e) = v["error"].as_str() {
        return Err(refused(e));
    }
    Ok(if v["adaptiveFormats"].is_array() {
        Details {
            title: v["title"].as_str().unwrap_or("").into(),
            author: v["author"].as_str().unwrap_or("").into(),
            description: v["description"].as_str().unwrap_or("").trim().into(),
            views: v["viewCount"].as_u64().unwrap_or(0),
            seconds: v["lengthSeconds"].as_u64().unwrap_or(0),
            video: invidious_video(&v, &s),
            audio: invidious_audio(&v, &s),
        }
    } else {
        Details {
            title: v["title"].as_str().unwrap_or("").into(),
            author: v["uploader"].as_str().unwrap_or("").into(),
            description: plain(v["description"].as_str().unwrap_or("")),
            views: v["views"].as_i64().unwrap_or(0).max(0) as u64,
            seconds: v["duration"].as_i64().unwrap_or(0).max(0) as u64,
            video: piped_video(&v),
            audio: piped_audio(&v),
        }
    })
}

/// A web address the server gave, which may be on the server itself.
fn whole(url: &str, server: &str) -> String {
    if url.starts_with('/') {
        format!("{server}{url}")
    } else {
        url.into()
    }
}

/// The number in "720p", to find the sharpest.
fn lines(q: &str) -> u64 {
    q.chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}

/// Picture and sound in one MP4: what any video player plays.
fn invidious_video(v: &Value, server: &str) -> Option<String> {
    let best = v["formatStreams"].as_array()?.iter().max_by_key(|f| {
        lines(
            f["qualityLabel"]
                .as_str()
                .or(f["resolution"].as_str())
                .unwrap_or(""),
        )
    })?;
    Some(whole(best["url"].as_str()?, server))
}

fn piped_video(v: &Value) -> Option<String> {
    v["videoStreams"]
        .as_array()?
        .iter()
        .filter(|f| f["videoOnly"] == false)
        .max_by_key(|f| lines(f["quality"].as_str().unwrap_or("")))?["url"]
        .as_str()
        .map(String::from)
}

/// Piped's description is a web page's text: its lines, without the tags.
fn plain(html: &str) -> String {
    let html = html.replace("<br>", "\n").replace("<br/>", "\n");
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .into()
}

/// What a server's refusal means for the person: YouTube often turns servers away for a while.
fn refused(e: &str) -> String {
    let e = e.to_lowercase();
    if e.contains("bot") || e.contains("sign in") || e.contains("login") {
        "YouTube turned this server away for now. Another server may work.".into()
    } else if e.contains("unavailable") || e.contains("private") {
        "This video isn't available.".into()
    } else {
        "The server couldn't get this video.".into()
    }
}

fn invidious_list(v: &Value, server: &str) -> Vec<Video> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["type"].as_str().unwrap_or("video") == "video")
        .filter_map(|x| {
            Some(Video {
                id: x["videoId"].as_str()?.into(),
                title: x["title"].as_str()?.into(),
                author: x["author"].as_str().unwrap_or("").into(),
                seconds: x["lengthSeconds"].as_u64().unwrap_or(0),
                thumb: x["videoThumbnails"]
                    .as_array()
                    .and_then(|l| l.iter().find(|t| t["quality"] == "medium"))
                    .and_then(|t| t["url"].as_str())
                    .map(|u| whole(u, server))
                    .unwrap_or_default(),
            })
        })
        .collect()
}

fn piped_list(v: &Value) -> Vec<Video> {
    v["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let id = x["url"].as_str()?.split("v=").nth(1)?.to_string();
            Some(Video {
                id,
                title: x["title"].as_str()?.into(),
                author: x["uploaderName"].as_str().unwrap_or("").into(),
                seconds: x["duration"].as_i64().unwrap_or(0).max(0) as u64,
                thumb: x["thumbnail"].as_str().unwrap_or("").into(),
            })
        })
        .collect()
}

/// The best AAC sound. With `local=true` the server passes it on itself, so its address may start
/// with "/".
fn invidious_audio(v: &Value, server: &str) -> Option<String> {
    let best = v["adaptiveFormats"]
        .as_array()?
        .iter()
        .filter(|f| {
            f["type"]
                .as_str()
                .is_some_and(|t| t.starts_with("audio/mp4"))
        })
        .max_by_key(|f| {
            f["bitrate"]
                .as_u64()
                .or_else(|| f["bitrate"].as_str().and_then(|b| b.parse().ok()))
                .unwrap_or(0)
        })?;
    let url = best["url"].as_str()?;
    Some(if url.starts_with('/') {
        format!("{server}{url}")
    } else {
        url.into()
    })
}

fn piped_audio(v: &Value) -> Option<String> {
    v["audioStreams"]
        .as_array()?
        .iter()
        .filter(|f| {
            f["mimeType"]
                .as_str()
                .is_some_and(|t| t.starts_with("audio/mp4"))
        })
        .max_by_key(|f| f["bitrate"].as_u64().unwrap_or(0))?["url"]
        .as_str()
        .map(String::from)
}

/// "3:07", or "1:02:03".
pub fn length(s: u64) -> String {
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn invidious_and_piped_answers() {
        let i = json!([
            {"type": "video", "videoId": "abc", "title": "A song", "author": "Band", "lengthSeconds": 187},
            {"type": "channel", "author": "Band"}
        ]);
        let l = invidious_list(&i, "https://inv.example");
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].id.as_str(), l[0].seconds), ("abc", 187));
        let p = json!({"items": [{"url": "/watch?v=xyz", "title": "B", "uploaderName": "C", "duration": 61}]});
        assert_eq!(piped_list(&p)[0].id, "xyz");
        let v = json!({"adaptiveFormats": [
            {"type": "audio/webm; codecs=\"opus\"", "bitrate": "160000", "url": "/opus"},
            {"type": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": "128000", "url": "/latest_version?id=abc&itag=140"},
            {"type": "audio/mp4; codecs=\"mp4a.40.5\"", "bitrate": "48000", "url": "/low"}
        ]});
        assert_eq!(
            invidious_audio(&v, "https://inv.example").as_deref(),
            Some("https://inv.example/latest_version?id=abc&itag=140")
        );
        let p = json!({"audioStreams": [{"mimeType": "audio/mp4", "bitrate": 130000, "url": "https://x/a"}]});
        assert_eq!(piped_audio(&p).as_deref(), Some("https://x/a"));
        assert_eq!(escape("a b&c"), "a%20b%26c");
        let v = json!({"adaptiveFormats": [], "title": "T", "formatStreams": [
            {"qualityLabel": "360p", "url": "/low"}, {"qualityLabel": "720p", "url": "/high"}]});
        assert_eq!(
            invidious_video(&v, "https://i").as_deref(),
            Some("https://i/high")
        );
        let p = json!({"videoStreams": [
            {"videoOnly": true, "quality": "1080p", "url": "a"}, {"videoOnly": false, "quality": "360p", "url": "b"}]});
        assert_eq!(piped_video(&p).as_deref(), Some("b"));
        assert_eq!(
            plain("One &amp; two<br>three <a href=\"x\">link</a>"),
            "One & two\nthree link"
        );
        assert!(
            refused("SignInConfirmNotBotException: Sign in to confirm").contains("Another server")
        );
        assert_eq!(
            (length(187), length(3723)),
            ("3:07".into(), "1:02:03".into())
        );
        set_server("ftp://nope");
        assert!(search("x").is_err());
    }
}
