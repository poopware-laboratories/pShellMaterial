// SPDX-License-Identifier: AGPL-3.0-or-later
//! What makes itself noticed: notifications that pop up, sounds, what is playing, and the activity in the status bar.

use super::*;
use crate::native::Pic;

#[derive(Clone, PartialEq)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub art: Option<Pic>,
}
impl std::fmt::Debug for Media {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {} {}", self.title, self.artist, self.playing)
    }
}

#[derive(Default)]
pub(super) struct Pop {
    pub(super) until: f64,
    pub(super) note: u32,
    pub(super) from: Option<(f32, f32)>,
    /// Something that goes on, its symbol, and the app for it.
    pub(super) doing: Option<(&'static str, String, &'static str)>,
    /// Where that is in the status bar.
    pub(super) chip: Rect,
    pub(super) media: Option<Media>,
    ringing: bool,
    plugged: Option<bool>,
    warned: bool,
}

impl Launcher {
    /// Names follow the freedesktop sound naming specification.
    pub(super) fn sound(&mut self, event: &'static str) {
        let loud = self.cfg.on("sounds") && (!self.cfg.on("dnd") || event == "alarm-clock-elapsed");
        self.actions.push(Action::Sound(event, loud));
    }

    /// A new notification: it makes a sound and pops up, if it may.
    pub(super) fn announce(&mut self, n: &Note) {
        let screenshot = n.id == super::shade::SCREENSHOT_NOTE;
        let quiet = self.cfg.on("dnd") && !n.urgent;
        if !quiet {
            self.sound(match n.from.as_str() {
                "clock" => "alarm-clock-elapsed",
                "messages" => "message-new-sms",
                "screenshot" => "camera-shutter",
                _ => "message-new-instant",
            });
        }
        let own = self
            .front()
            .is_some_and(|f| f.trim_start_matches('@') == n.from);
        if (!screenshot && (quiet || own || !self.cfg.on("headsUp")))
            || self.lock.on
            || self.lock.dark
            || self.shade.open.x > 0.0
        {
            return;
        }
        let k = self.k;
        let px = |v: f32| (v * k).round() as i32;
        let (w, h) = ((self.w - px(16.0)).min(px(420.0)), px(82.0));
        let mut s = Surface::new(w, h);
        let t = &self.theme;
        s.round(s.bounds(), 26.0 * k, 0xff00_0000 | t.container_high);
        let one = |t: &str| t.replace('\n', " ");
        let (x, max) = (20.0 * k, w as f32 - 40.0 * k);
        for (text, size, y, ink, weight) in [
            (&n.app, 12.0, 22.0, t.primary, Weight::Medium),
            (&n.title, 15.0, 43.0, t.text, Weight::Medium),
            (&n.body, 13.5, 63.0, t.text_dim, Weight::Regular),
        ] {
            let l = self.text.line(&one(text), size * k, weight, max);
            self.text.draw(&mut s, &l, x, y * k, 0xff00_0000 | ink);
        }
        self.layers[Id::Level as usize].set(s);
        self.shade.level_until = 0.0;
        (self.pop.until, self.pop.note) = (self.clock + if n.urgent { 15.0 } else { 5.0 }, n.id);
    }
    pub(super) fn pop_gone(&mut self, id: u32) {
        if self.pop.note == id {
            self.pop.until = 0.0;
        }
    }
    /// Over everything else that may be there at the moment.
    pub(super) fn popped(&self) -> Option<Rect> {
        let b = self.layers[Id::Level as usize].s.bounds();
        (self.pop.until > self.clock && self.shade.open.x <= 0.0 && !self.lock.on)
            .then(|| Rect::new((self.w - b.w) / 2, self.d.status + self.px(4.0), b.w, b.h))
    }
    pub(super) fn pop_touch(&mut self, what: Touch, x: f32, y: f32) {
        match what {
            Touch::Down => {
                self.pop.from = Some((x, y));
                self.pop.until = self.pop.until.max(self.clock + 3.0);
            }
            Touch::Move => {}
            _ => {
                let Some((x0, y0)) = self.pop.from.take() else {
                    return;
                };
                let far = (x - x0).hypot(y - y0) > 20.0 * self.k;
                self.pop.until = 0.0;
                if !far && what == Touch::Up && self.pop.note != 0 {
                    self.open_note(self.pop.note);
                }
            }
        }
    }

    pub fn set_media(&mut self, m: Option<Media>) {
        if self.pop.media != m {
            self.pop.media = m;
            self.activity();
            self.shade_changed();
        }
    }

    /// Looks what is going on, for the status bar. Called every second.
    pub(super) fn activity(&mut self) {
        let left = self
            .watch
            .end
            .map(|e| (e - self.clock).max(0.0).ceil() as i64);
        let clock = |s: i64| {
            if s < 3600 {
                format!("{}:{:02}", s / 60, s % 60)
            } else {
                format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
            }
        };
        let now = if !self.cfg.on("island") {
            None
        } else if let Some(c) = &self.line.call {
            (self.front() != Some("@call")).then(|| ("call", self.line.who(&c.number), "call"))
        } else if let Some(s) = left {
            (self.front() != Some(timepiece::ID)).then(|| ("timer", clock(s), "clock"))
        } else {
            self.pop
                .media
                .as_ref()
                .filter(|m| m.playing)
                .map(|m| ("music_note", m.title.clone(), ""))
        };
        if now != self.pop.doing {
            self.pop.doing = now;
            self.status_changed();
        }
        let ringing = self
            .line
            .call
            .as_ref()
            .is_some_and(|c| c.state == crate::services::line::State::Incoming);
        if ringing != self.pop.ringing {
            self.pop.ringing = ringing;
            if ringing {
                self.sound("phone-incoming-call")
            } else {
                self.actions.push(Action::Quiet("phone-incoming-call"))
            }
        }
    }
    /// A tap on the status bar.
    pub(super) fn status_tap(&mut self, x: f32, y: f32) {
        if !self.pop.chip.has(x, y) {
            return;
        }
        match self.pop.doing.as_ref().map(|d| d.2) {
            Some("") => {
                self.pull_shade(0.0);
                self.shade.open.go(1.0, 0.0);
                self.mode = Mode::Home;
            }
            Some(app) => self.show(app, ""),
            None => {}
        }
    }

    /// The charger came or went, or the battery runs low.
    pub(super) fn power_changed(&mut self) {
        let Some((level, plugged)) = self.battery else {
            return;
        };
        if self
            .pop
            .plugged
            .replace(plugged)
            .is_some_and(|p| p != plugged)
        {
            self.sound(if plugged {
                "power-plug"
            } else {
                "power-unplug"
            });
        }
        if plugged || level > 20 {
            self.pop.warned = false;
        } else if level <= 15 && !self.pop.warned {
            self.pop.warned = true;
            self.local_note(
                "Battery",
                "",
                &format!("{level}% left"),
                "Connect the charger soon",
            );
        }
    }
}
