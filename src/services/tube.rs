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
    /// The sound alone, AAC.
    pub audio: Option<String>,
}

pub const DIRECT: &str = "direct";

static SERVER: Mutex<String> = Mutex::new(String::new());

/// The server to ask, as Settings has it: "https://…", with or without a slash at the end.
pub fn set_server(s: &str) {
    if let Ok(mut v) = SERVER.lock() {
        *v = s.trim().trim_end_matches('/').to_string();
    }
}
fn server() -> Result<String, String> {
    let s = SERVER.lock().map(|s| s.clone()).unwrap_or_default();
    if s == DIRECT || s.starts_with("https://") || s.starts_with("http://") {
        Ok(s)
    } else {
        Err("Choose an Invidious or Piped server first.".into())
    }
}

fn get(url: &str) -> Result<Value, String> {
    let o = Command::new("curl")
        .args([
            "-sSL",
            "--max-time",
            "12",
            "--connect-timeout",
            "5",
            "--write-out",
            "\n%{http_code}",
            "--proto",
            "=http,https",
            "--proto-redir",
            "=http,https",
            "-H",
            "Accept: application/json",
            url,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "curl is needed to reach the server.".to_string())?;
    if !o.status.success() {
        let reason = match o.status.code() {
            Some(6) => "The server name could not be resolved.",
            Some(28) => "The server timed out.",
            _ => "The server could not be reached.",
        };
        return Err(reason.into());
    }
    response(&o.stdout)
}

fn response(output: &[u8]) -> Result<Value, String> {
    let offset = output
        .iter()
        .rposition(|b| *b == b'\n')
        .ok_or_else(|| "The server did not provide an HTTP status.".to_string())?;
    let (body, status) = (&output[..offset], &output[offset + 1..]);
    let code = std::str::from_utf8(status)
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| "The server returned an invalid HTTP status.".to_string())?;
    if !(200..300).contains(&code) {
        return Err(format!("The server returned HTTP {code}."));
    }
    let value: Value = serde_json::from_slice(body)
        .map_err(|_| "The server returned a page instead of API data.".to_string())?;
    if let Some(error) = value["error"]
        .as_str()
        .or_else(|| value["message"].as_str())
    {
        return Err(refused(error));
    }
    Ok(value)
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
    search_at(&server()?, q)
}

pub fn search_at(s: &str, q: &str) -> Result<Vec<Video>, String> {
    if s == DIRECT {
        let value = yt_dlp(&format!("ytsearch20:{}", q.trim()), true)?;
        return Ok(direct_list(&value));
    }
    let q = escape(q.trim());
    let invidious = get(&format!("{s}/api/v1/search?q={q}&type=video"));
    if let Ok(v) = &invidious
        && v.is_array()
    {
        return Ok(invidious_list(v, s));
    }
    let piped = get(&format!("{s}/search?q={q}&filter=videos"));
    if let Ok(v) = &piped
        && v["items"].is_array()
    {
        return Ok(piped_list(v));
    }
    Err(provider_errors(invidious, piped))
}

fn provider_errors(invidious: Result<Value, String>, piped: Result<Value, String>) -> String {
    let reason = |result: Result<Value, String>| {
        result
            .err()
            .unwrap_or_else(|| "Unexpected API data.".into())
    };
    format!("Invidious: {} Piped: {}", reason(invidious), reason(piped))
}

/// Where the sound of a video can be downloaded: AAC in MP4, which the player decodes.
pub fn audio(id: &str) -> Result<String, String> {
    details_at(&server()?, id)?
        .audio
        .ok_or_else(|| "This video has no sound that can be played here.".into())
}

/// A video's page: what it is, and where its picture and sound are.
pub fn details_at(s: &str, id: &str) -> Result<Details, String> {
    if s == DIRECT {
        let value = yt_dlp(&youtube_url(id).ok_or("Invalid YouTube video ID.")?, false)?;
        return Ok(direct_details(&value));
    }
    let invidious = get(&format!("{s}/api/v1/videos/{}?local=true", escape(id)));
    let v = match invidious {
        Ok(v) if v["adaptiveFormats"].is_array() => v,
        other => match get(&format!("{s}/streams/{}", escape(id))) {
            Ok(v) if v["videoStreams"].is_array() || v["audioStreams"].is_array() => v,
            piped => return Err(provider_errors(other, piped)),
        },
    };
    Ok(if v["adaptiveFormats"].is_array() {
        Details {
            title: v["title"].as_str().unwrap_or("").into(),
            author: v["author"].as_str().unwrap_or("").into(),
            description: v["description"].as_str().unwrap_or("").trim().into(),
            views: v["viewCount"].as_u64().unwrap_or(0),
            seconds: v["lengthSeconds"].as_u64().unwrap_or(0),
            video: invidious_video(&v, s),
            audio: invidious_audio(&v, s),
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

/// Only canonical video IDs are turned into direct YouTube URLs.
pub fn youtube_url(id: &str) -> Option<String> {
    (id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then(|| format!("https://www.youtube.com/watch?v={id}"))
}

fn yt_dlp(input: &str, search: bool) -> Result<Value, String> {
    let mut cmd = Command::new("yt-dlp");
    cmd.args([
        "--ignore-config",
        "--socket-timeout",
        "8",
        "--retries",
        "0",
        "--extractor-retries",
        "0",
        "--skip-download",
        "--dump-single-json",
    ]);
    cmd.arg(if search {
        "--flat-playlist"
    } else {
        "--no-playlist"
    });
    let result = cmd
        .args(["--", input])
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "Install yt-dlp to use Direct YouTube.".to_string())?;
    if !result.status.success() {
        let err = String::from_utf8_lossy(&result.stderr);
        if err.contains("Sign in") {
            return Err(
                "YouTube requires sign-in for this request. Open it in your browser.".into(),
            );
        }
        return Err("yt-dlp could not reach YouTube or read this video. Check the connection and yt-dlp version.".into());
    }
    serde_json::from_slice(&result.stdout)
        .map_err(|_| "yt-dlp did not return valid video data.".into())
}

fn direct_list(value: &Value) -> Vec<Video> {
    value["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = entry["id"].as_str()?;
            youtube_url(id)?;
            Some(Video {
                id: id.into(),
                title: entry["title"].as_str()?.into(),
                author: entry["channel"]
                    .as_str()
                    .or_else(|| entry["uploader"].as_str())
                    .unwrap_or("")
                    .into(),
                seconds: entry["duration"].as_f64().unwrap_or(0.0) as u64,
                thumb: entry["thumbnails"]
                    .as_array()
                    .and_then(|v| v.last())
                    .and_then(|v| v["url"].as_str())
                    .unwrap_or("")
                    .into(),
            })
        })
        .collect()
}

fn direct_details(value: &Value) -> Details {
    let formats = value["formats"].as_array().into_iter().flatten();
    let choose = |picture: bool| {
        formats.clone().rev().find_map(|format| {
            let has_picture = format["vcodec"].as_str().is_some_and(|s| s != "none");
            let has_sound = format["acodec"].as_str().is_some_and(|s| s != "none");
            let url = format["url"].as_str()?;
            (has_sound
                && has_picture == picture
                && (!picture || format["height"].as_u64().is_some_and(|h| h <= 720))
                && matches!(format["protocol"].as_str(), Some("https" | "http"))
                && (url.starts_with("https://") || url.starts_with("http://")))
            .then(|| url.to_owned())
        })
    };
    let text = |key: &str| value[key].as_str().unwrap_or("").to_owned();
    Details {
        title: text("title"),
        author: text("uploader"),
        description: text("description"),
        views: value["view_count"].as_u64().unwrap_or(0),
        seconds: value["duration"].as_f64().unwrap_or(0.0) as u64,
        video: choose(true),
        audio: choose(false),
    }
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
    fn http_errors_keep_the_status() {
        assert_eq!(
            response(b"<html>Forbidden</html>\n403").unwrap_err(),
            "The server returned HTTP 403."
        );
        assert!(response(b"<html>Challenge</html>\n200").is_err());
        assert_eq!(
            response(b"{\"items\":[]}\n200").unwrap(),
            json!({"items":[]})
        );
    }

    #[test]
    fn direct_search_and_stream_selection() {
        let results = direct_list(&json!({"entries":[
            {"id":"aqz-KE-bpKQ", "title":"Big Buck Bunny", "channel":"Blender","duration":633.1},
            {"id":"../../local", "title":"Bad ID"}
        ]}));
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].seconds, 633);
        assert_eq!(
            youtube_url(&results[0].id).unwrap(),
            "https://www.youtube.com/watch?v=aqz-KE-bpKQ"
        );
        let details = direct_details(&json!({"formats":[
            {"url":"https://test/muxed","protocol":"https","height":360,"vcodec":"avc1","acodec":"aac"},
            {"url":"https://test/audio","protocol":"https","vcodec":"none","acodec":"aac"},
            {"url":"https://test/video-only","protocol":"https","height":720,"vcodec":"avc1","acodec":"none"},
            {"url":"https://test/hls","protocol":"m3u8","height":720,"vcodec":"avc1","acodec":"aac"}
        ]}));
        assert_eq!(details.video.as_deref(), Some("https://test/muxed"));
        assert_eq!(details.audio.as_deref(), Some("https://test/audio"));
    }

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
