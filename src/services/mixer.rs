// SPDX-License-Identifier: AGPL-3.0-or-later
//! Each app's own volume, as Sound Assistant on Samsung phones has it: what `pactl` lists as playing,
//! which PipeWire and PulseAudio both answer.

use std::process::{Command, Stdio};

/// One app playing sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    pub id: u32,
    pub name: String,
    /// The program, to find its icon.
    pub program: String,
    pub volume: f32,
    pub muted: bool,
}

/// What plays now, loudest first. Empty when there is no sound server.
pub fn streams() -> Vec<Stream> {
    let out = Command::new("pactl")
        .args(["-f", "json", "list", "sink-inputs"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match out {
        Ok(o) if o.status.success() => parse(&String::from_utf8_lossy(&o.stdout)),
        _ => vec![],
    }
}

/// Sets one app's volume, from 0 to 1.
pub fn set(id: u32, v: f32) {
    let pct = format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round() as u32);
    for argv in [
        vec!["set-sink-input-volume".to_string(), id.to_string(), pct],
        vec![
            "set-sink-input-mute".into(),
            id.to_string(),
            if v > 0.0 { "0" } else { "1" }.into(),
        ],
    ] {
        let _ = Command::new("pactl")
            .args(argv)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::null())
            .status();
    }
}

fn parse(json: &str) -> Vec<Stream> {
    let Ok(serde_json::Value::Array(all)) = serde_json::from_str(json) else {
        return vec![];
    };
    let mut l: Vec<Stream> = all
        .iter()
        .filter_map(|s| {
            let p = &s["properties"];
            let text = |k: &str| p[k].as_str().unwrap_or("").to_string();
            // The loudest channel: a balance to one side still plays.
            let volume = s["volume"]
                .as_object()?
                .values()
                .filter_map(|c| c["value"].as_f64())
                .fold(0.0, f64::max) as f32
                / 65536.0;
            let program = text("application.process.binary");
            let mut name = text("application.name");
            if name.is_empty() {
                name = program.clone();
            }
            // The shell's own sounds are under the main volume.
            let id = s["index"].as_u64()? as u32;
            (!name.is_empty() && program != "pshell").then(|| Stream {
                id,
                name,
                program,
                volume: volume.min(1.0),
                muted: s["mute"].as_bool().unwrap_or(false),
            })
        })
        .collect();
    // An app with several streams gets one slider for all of them.
    l.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    l.dedup_by(|b, a| a.name == b.name);
    l
}

/// The streams of the app named, to set them all.
pub fn ids_of(name: &str) -> Vec<u32> {
    let all = streams();
    all.iter()
        .filter(|s| s.name == name)
        .map(|s| s.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_pactl_says() {
        let j = r#"[
          {"index":42,"mute":false,"volume":{"front-left":{"value":32768},"front-right":{"value":39322}},
           "properties":{"application.name":"Firefox","application.process.binary":"firefox"}},
          {"index":43,"mute":true,"volume":{"mono":{"value":65536}},
           "properties":{"application.name":"Firefox","application.process.binary":"firefox"}},
          {"index":7,"mute":false,"volume":{"mono":{"value":65536}},
           "properties":{"application.process.binary":"mpv"}},
          {"index":8,"mute":false,"volume":{"mono":{"value":65536}},
           "properties":{"application.name":"pShellMaterial","application.process.binary":"pshell"}}
        ]"#;
        let l = parse(j);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].name.as_str(), l[0].id), ("Firefox", 42));
        assert!((l[0].volume - 0.6).abs() < 0.01);
        assert_eq!(l[1].name, "mpv");
        assert!(parse("not json").is_empty());
    }
}
