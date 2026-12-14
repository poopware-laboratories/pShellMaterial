// SPDX-License-Identifier: AGPL-3.0-or-later
//! Clock, timer and stopwatch share one monotonic time source. No background animation.
use super::*;
use chrono::Timelike;
pub(super) const ID: &str = "@clock";

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Tab(usize),
    Adjust(i32),
    Start,
    Reset,
}
use Button::*;

pub(super) struct Clock {
    tab: usize,
    minutes: i32,
    pub(super) end: Option<f64>,
    paused: Option<f64>,
    rang: bool,
    pub(super) start: Option<f64>,
    elapsed: f64,
    hits: Vec<(Rect, Button)>,
    held: Option<(i32, Button)>,
    display: Rect,
    last: String,
    face: Surface,
}
impl Default for Clock {
    fn default() -> Self {
        Self {
            tab: 0,
            minutes: 5,
            end: None,
            paused: None,
            rang: false,
            start: None,
            elapsed: 0.,
            hits: vec![],
            held: None,
            display: Rect::default(),
            last: String::new(),
            face: Surface::default(),
        }
    }
}
fn duration(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h == 0 {
        format!("{m:02}:{s:02}")
    } else {
        format!("{h}:{m:02}:{s:02}")
    }
}
impl Clock {
    fn press(&mut self, b: Button, t: f64) {
        match b {
            Tab(i) => self.tab = i,
            Adjust(by) => {
                self.minutes = (self.minutes + by).clamp(1, 1439);
                self.rang = false
            }
            Start if self.tab == 1 => {
                self.rang = false;
                if let Some(end) = self.end.take() {
                    self.paused = Some((end - t).max(0.))
                } else {
                    self.end = Some(t + self.paused.take().unwrap_or((self.minutes * 60) as f64))
                }
            }
            Start => {
                if let Some(at) = self.start.take() {
                    self.elapsed += t - at
                } else {
                    self.start = Some(t)
                }
            }
            Reset if self.tab == 1 => {
                self.end = None;
                self.paused = None;
                self.rang = false
            }
            Reset => {
                self.elapsed = 0.;
                self.start = None
            }
        }
    }
    fn read(&self, t: f64) -> String {
        if self.tab == 1 {
            if self.rang {
                return "Time’s up".into();
            }
            let left = self
                .end
                .map(|e| e - t)
                .or(self.paused)
                .unwrap_or((self.minutes * 60) as f64);
            duration(left.ceil() as u64)
        } else {
            let ds = ((self.elapsed + self.start.map_or(0., |a| t - a)) * 10.) as u64;
            format!("{:02}:{:02}.{}", ds / 600, ds / 10 % 60, ds % 10)
        }
    }
}
impl Launcher {
    #[cfg(target_os = "linux")]
    pub fn clock_wait(&self) -> f64 {
        if self.front() == Some(ID) && self.watch.tab == 2 && self.watch.start.is_some() {
            0.1
        } else {
            self.host_wait().min(self.lock_wait())
        }
    }
    pub(super) fn timepiece_tick(&mut self, t: f64) {
        if self.watch.end.is_some_and(|e| t >= e) {
            self.watch.end = None;
            self.watch.rang = true;
            self.note(Note {
                urgent: true,
                id: u32::MAX,
                app: "Clock".into(),
                from: "clock".into(),
                title: "Timer finished".into(),
                body: duration((self.watch.minutes * 60) as u64),
                opens: false,
            });
            if self.front() == Some(ID) && self.watch.tab == 1 {
                self.draw_clock()
            }
        }
        if self.front() == Some(ID) && (self.watch.tab != 0 || self.watch.last != self.now) {
            self.clock_display(t)
        }
    }
    pub(super) fn clock_touch(&mut self, event: Touch, id: i32, x: f32, y: f32) {
        let hit = self
            .watch
            .hits
            .iter()
            .find(|(r, _)| r.has(x, y))
            .map(|&(_, b)| (id, b));
        if event == Touch::Down {
            self.watch.held = hit
        }
        if matches!(event, Touch::Cancel | Touch::Up)
            && let Some((finger, b)) = self.watch.held
            && finger == id
        {
            self.watch.held = None;
            if event == Touch::Up && hit == Some((id, b)) {
                self.watch.press(b, self.clock);
                self.draw_clock();
            }
        }
    }
    pub(super) fn draw_clock(&mut self) {
        if self.front() != Some(ID) {
            return;
        }
        let area = self.app_area();
        let k = self.k;
        let dp = |x: f32| (x * k).round() as i32;
        let watch = &mut self.watch;
        let t = &self.theme;
        let s = &mut self.layers[Id::App as usize].s;
        if (s.w, s.h) != (self.w, self.h) {
            *s = Surface::new(self.w, self.h)
        }
        s.clear(area, 0xff000000 | t.surface);
        watch.hits.clear();
        watch.last.clear();
        let w = (area.w - dp(28.)).min(dp(480.));
        let x = (area.w - w) / 2;
        let bottom = area.y + area.h - dp(64.);
        let mut button = |r: Rect, title: &str, button: Button, active: bool| {
            let (bg, fg) = if active {
                (t.primary, t.on_primary)
            } else {
                (t.container_high, t.text)
            };
            s.round(r, r.h as f32 / 2., 0xff000000 | bg);
            let size = (14. * k).min(r.w as f32 / 5.8);
            let line = self.text.line(title, size, Weight::Medium, r.w as f32);
            let (cx, cy) = r.middle();
            self.text.draw(
                s,
                &line,
                cx - line.width / 2.,
                cy + size * 0.35,
                0xff000000 | fg,
            );
            watch.hits.push((r, button));
        };
        for (i, title) in ["Clock", "Timer", "Stopwatch"].iter().enumerate() {
            button(
                Rect::new(x + i as i32 * w / 3, bottom, w / 3 - dp(3.), dp(50.)),
                title,
                Tab(i),
                watch.tab == i,
            )
        }
        let mut limit = bottom - dp(10.);
        if watch.tab != 0 {
            let running = if watch.tab == 1 {
                watch.end.is_some()
            } else {
                watch.start.is_some()
            };
            limit -= dp(58.);
            button(
                Rect::new(x, limit, w / 2 - dp(4.), dp(50.)),
                if running { "Pause" } else { "Start" },
                Start,
                true,
            );
            button(
                Rect::new(x + w / 2 + dp(4.), limit, w / 2 - dp(4.), dp(50.)),
                "Reset",
                Reset,
                false,
            );
            if watch.tab == 1 && watch.end.is_none() && watch.paused.is_none() {
                limit -= dp(56.);
                for (i, by) in [-1, 1, 5, 15].into_iter().enumerate() {
                    button(
                        Rect::new(x + i as i32 * w / 4, limit, w / 4 - dp(4.), dp(48.)),
                        &format!("{by:+} min"),
                        Adjust(by),
                        false,
                    );
                }
            }
        }
        let h = limit - area.y;
        if watch.tab == 0 {
            let d = (h - dp(118.)).min(w - dp(32.)).min(dp(330.)).max(0);
            let y = area.y + (h - d - dp(92.)) / 2;
            watch.display = Rect::new(x, y, w, d + dp(92.));
            if d > 0 {
                watch.face = icons::cookie(d, 12., 0.04, t.primary_container)
            } else {
                watch.face = Surface::default()
            }
        } else {
            let dh = h.min(dp(104.));
            watch.display = Rect::new(x, area.y + (h - dh) / 2, w, dh);
        }
        self.clock_display(self.clock);
        self.draw_frame();
        self.drew(Id::App, area);
    }
    fn clock_display(&mut self, now: f64) {
        let watch = &mut self.watch;
        let value = if watch.tab == 0 {
            self.now.clone()
        } else {
            watch.read(now)
        };
        if watch.last == value {
            return;
        }
        watch.last = value.clone();
        let r = watch.display;
        let s = &mut self.layers[Id::App as usize].s;
        let t = &self.theme;
        let k = self.k;
        s.clear(r, 0xff000000 | t.surface);
        let (cx, cy) = r.middle();
        let mut y = cy;
        if watch.tab == 0 {
            let d = watch.face.w;
            if d > 0 {
                s.draw(&watch.face, watch.face.bounds(), (self.w - d) / 2, r.y, 1.);
                let n = chrono::Local::now();
                let (hour, minute) = if std::env::var_os("PSHELL_STILL").is_some() {
                    (12, 0)
                } else {
                    (n.hour(), n.minute())
                };
                for (turn, ratio, thick, c) in [
                    (
                        (hour as f32 + minute as f32 / 60.) / 12.,
                        0.25,
                        0.055,
                        t.on_primary_container,
                    ),
                    (minute as f32 / 60., 0.36, 0.04, t.primary),
                ] {
                    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
                    let diameter = (thick * d as f32).max(2.) as i32;
                    for i in 0..(d as f32 * ratio) as i32 {
                        let x = cx + sin * i as f32;
                        let y = (r.y + d / 2) as f32 - cos * i as f32;
                        s.round(
                            Rect::new(
                                x as i32 - diameter / 2,
                                y as i32 - diameter / 2,
                                diameter,
                                diameter,
                            ),
                            diameter as f32 / 2.,
                            0xff000000 | c,
                        );
                    }
                }
            }
            y = (r.y + d) as f32 + 40. * k;
            let date = format!("{}, {}", self.date.0, self.date.1);
            let line = self.text.line(&date, 16. * k, Weight::Regular, r.w as f32);
            self.text.draw(
                s,
                &line,
                cx - line.width / 2.,
                y + 46. * k,
                0xff000000 | t.text_dim,
            );
        }
        let size = (if watch.tab == 0 { 50. } else { 72. } * k)
            .min(r.h as f32 * 0.64)
            .min(r.w as f32 / (value.len() as f32 * 0.63));
        let line = self.text.line(&value, size, Weight::Medium, r.w as f32);
        self.text.draw(
            s,
            &line,
            cx - line.width / 2.,
            y + size * 0.35,
            0xff000000 | t.primary,
        );
        self.drew(Id::App, r);
    }
}
#[test]
fn pause_resume() {
    let mut c = Clock::default();
    c.press(Tab(1), 0.);
    c.press(Start, 1.);
    c.press(Start, 21.);
    assert_eq!(c.read(80.), "04:40");
    c.press(Start, 90.);
    assert_eq!(c.read(100.), "04:30");
    c.press(Tab(2), 100.);
    c.press(Start, 100.);
    c.press(Start, 102.5);
    assert_eq!(c.read(150.), "00:02.5");
}
