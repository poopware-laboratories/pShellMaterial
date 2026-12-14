// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a person sees the first time: a few steps, each stored as soon as it is chosen. Nothing is required.

use super::*;

const NEXT: u16 = 100;
const BACK: u16 = 101;
/// The page of Settings it shows, title, and what it is about.
const STEPS: [(&str, &str, &str); 6] = [
    (
        "",
        "Welcome",
        "A few questions, then your device is ready. It takes about a minute.",
    ),
    (
        "Network",
        "Connect to Wi-Fi",
        "For apps and updates. You can also do this later.",
    ),
    (
        "Colour",
        "Make it yours",
        "Other apps follow the colours you pick here.",
    ),
    (
        "Gestures",
        "Getting around",
        "Flick up from the bottom to go home. Swipe up and stop for recent apps. Swipe from an edge to go back. Swipe up on the home screen for all apps.",
    ),
    (
        "Security",
        "Protect your device",
        "A PIN or password keeps others out when the screen is off.",
    ),
    (
        "",
        "You're all set",
        "Hold an app to move it. Pull down from the top for notifications and quick settings. Everything here can be changed in Settings.",
    ),
];

#[derive(Default)]
pub struct Setup {
    step: usize,
    page: prefs::Prefs,
}
impl Setup {
    fn go(&mut self, to: usize, cx: &mut Cx) {
        self.step = to;
        cx.focus(None);
        cx.out.push(Out::Top);
        if !STEPS[to].0.is_empty() {
            self.page.opened(STEPS[to].0, cx);
        }
    }
}
impl App for Setup {
    fn opened(&mut self, _: &str, cx: &mut Cx) {
        self.go(0, cx);
    }
    fn view(&mut self, cx: &Cx) -> View {
        let (page, title, about) = STEPS[self.step];
        let last = self.step + 1 == STEPS.len();
        let mut v = if page.is_empty() {
            View::default()
        } else {
            self.page.view(cx)
        };
        let mut body = vec![];
        if page.is_empty() {
            body.extend([
                Item::Gap(if cx.size.1 > 500.0 { 90.0 } else { 10.0 }),
                Item::Cells {
                    cols: 1,
                    high: 120.0,
                    gap: 0.0,
                    list: vec![Cell {
                        glyph: if last { "check" } else { "smartphone" },
                        ..Default::default()
                    }],
                },
            ]);
            body.push(Item::Text {
                text: title.into(),
                size: 34.0,
                dim: false,
                middle: true,
            });
            body.push(Item::Text {
                text: about.into(),
                size: 16.0,
                dim: true,
                middle: true,
            });
        } else {
            body.push(Item::text(about));
            body.append(&mut v.body);
        }
        let mut foot = vec![];
        if self.step > 0 {
            foot.push(("Back".into(), Look::Quiet, (BACK, 0)));
        }
        foot.push((
            if self.step == 0 {
                "Start"
            } else if last {
                "Finish"
            } else {
                "Next"
            }
            .into(),
            Look::Filled,
            (NEXT, 0),
        ));
        View {
            title: if page.is_empty() {
                String::new()
            } else {
                title.into()
            },
            back: false,
            body,
            foot,
            ..v
        }
    }
    fn tap(&mut self, m: Msg, cx: &mut Cx) {
        match m.0 {
            NEXT if self.step + 1 == STEPS.len() => {
                cx.set("setupDone", true);
                cx.close();
            }
            NEXT => {
                // Nothing to connect with: no question about it.
                let skip = self.step == 0 && cx.sys.wifi.is_none();
                self.go(self.step + 1 + skip as usize, cx);
            }
            BACK => {
                self.back(cx);
            }
            _ => self.page.tap(m, cx),
        }
    }
    fn back(&mut self, cx: &mut Cx) -> bool {
        if self.page.asking() {
            return self.page.back(cx);
        }
        let skip = self.step == 2 && cx.sys.wifi.is_none();
        self.go(self.step.saturating_sub(1 + skip as usize), cx);
        true
    }
    fn slide(&mut self, m: Msg, v: f32, up: bool, cx: &mut Cx) {
        self.page.slide(m, v, up, cx);
    }
    fn text(&mut self, f: u16, t: String, cx: &mut Cx) {
        self.page.text(f, t, cx);
    }
    fn enter(&mut self, f: u16, cx: &mut Cx) {
        self.page.enter(f, cx);
    }
    fn done(&mut self, r: Done, cx: &mut Cx) {
        self.page.done(r, cx);
    }
    fn left(&mut self, cx: &mut Cx) {
        self.page.left(cx);
    }
    fn every(&self) -> Option<f64> {
        if STEPS[self.step].0.is_empty() {
            None
        } else {
            self.page.every()
        }
    }
    fn beat(&mut self, cx: &mut Cx) {
        self.page.beat(cx);
    }
}
