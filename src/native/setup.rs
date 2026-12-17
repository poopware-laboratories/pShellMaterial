// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a person sees the first time: a few steps, each stored as soon as it is chosen. Nothing is required.

use super::*;

const NEXT: u16 = 100;
const BACK: u16 = 101;
const SKIP: u16 = 102;
const LANGUAGE: usize = 1;
const WIFI: usize = 2;
/// The page of Settings it shows, its symbol, title, and what it is about.
const STEPS: [(&str, &str, &str, &str); 7] = [
    (
        "",
        "logo",
        "Welcome",
        "Let's set up your device. It takes about a minute.",
    ),
    (
        "Language",
        "language",
        "App language",
        "Choose the language apps use when they start.",
    ),
    (
        "Network",
        "wifi",
        "Connect to Wi-Fi",
        "For apps and updates. You can also do this later.",
    ),
    (
        "Colour",
        "palette",
        "Make it yours",
        "Apps follow the colours you pick here.",
    ),
    (
        "Gestures",
        "smartphone",
        "Getting around",
        "How this screen should work.",
    ),
    (
        "Security",
        "lock",
        "Protect your device",
        "A PIN or password keeps others out when the screen is off.",
    ),
    ("", "check", "You're all set", "A few things worth knowing:"),
];
/// On the last step.
const TIPS: [(&str, &str, &str); 5] = [
    ("apps", "All your apps", "Swipe up on the home screen"),
    (
        "home",
        "Go home",
        "Swipe up from the bottom edge. Swipe up and stop to see open apps.",
    ),
    ("tune", "Quick settings", "Pull down from the top edge"),
    (
        "photo_camera",
        "Take a screenshot",
        "Hold the power button and choose Screenshot.",
    ),
    (
        "settings",
        "Change your mind",
        "Everything here is in Settings too",
    ),
];

#[derive(Default)]
pub struct Setup {
    step: usize,
    skipped_wifi: bool,
    page: prefs::Prefs,
}
impl Setup {
    fn finish(cx: &mut Cx) {
        cx.set("setupDone", true);
        cx.close();
    }

    fn go(&mut self, to: usize, cx: &mut Cx) {
        self.step = to;
        cx.focus(None);
        cx.out.push(Out::Top);
        if !STEPS[to].0.is_empty() {
            self.page.inside = true;
            self.page.opened(STEPS[to].0, cx);
        }
    }
}
impl App for Setup {
    fn opened(&mut self, _: &str, cx: &mut Cx) {
        self.go(0, cx);
    }
    fn view(&mut self, cx: &Cx) -> View {
        let (page, glyph, title, about) = STEPS[self.step];
        let last = self.step + 1 == STEPS.len();
        let mut v = if page.is_empty() {
            View::default()
        } else {
            self.page.view(cx)
        };
        let big = page.is_empty();
        let mut body = vec![];
        if big {
            body.push(Item::Gap(if cx.size.1 > 600.0 { 40.0 } else { 4.0 }));
        }
        body.push(Item::Art { glyph, big });
        body.push(Item::Gap(14.0));
        body.push(Item::Text {
            text: title.into(),
            size: if big { 40.0 } else { 32.0 },
            dim: false,
            middle: big,
        });
        body.push(Item::Text {
            text: about.into(),
            size: 16.0,
            dim: true,
            middle: big,
        });
        body.push(Item::Gap(12.0));
        if last {
            body.extend(TIPS.iter().map(|(g, t, a)| Item::info(g, *t, *a)));
        } else {
            body.append(&mut v.body);
        }
        // On a tablet: the picture and what the step is about on the left, its choices on the right.
        let mut side = vec![];
        if !big && cx.wide && cx.size.1 >= 520.0 {
            let at = body
                .iter()
                .position(|i| matches!(i, Item::Gap(g) if *g == 12.0))
                .unwrap_or(0);
            side = body.drain(..=at).collect();
            side.insert(0, Item::Gap(40.0));
        }
        let mut foot = vec![];
        if self.step > 0 {
            foot.push(("Back".into(), Look::Quiet, (BACK, 0)));
        } else {
            foot.push(("Skip setup".into(), Look::Quiet, (SKIP, 0)));
        }
        let next = if self.step == 0 {
            "Start"
        } else if last {
            "Finish"
        } else {
            "Next"
        };
        foot.push((next.into(), Look::Filled, (NEXT, 0)));
        View {
            title: String::new(),
            back: false,
            body,
            side_part: if side.is_empty() { 0 } else { 44 },
            side,
            foot,
            steps: (self.step as u8, STEPS.len() as u8),
            ..v
        }
    }
    fn tap(&mut self, m: Msg, cx: &mut Cx) {
        match m.0 {
            SKIP if self.step == 0 => Self::finish(cx),
            NEXT if self.step + 1 == STEPS.len() => Self::finish(cx),
            NEXT => {
                // Nothing to connect with: no question about it.
                if self.step == LANGUAGE {
                    self.skipped_wifi = cx.sys.wifi.is_none();
                }
                let skip = self.step == LANGUAGE && self.skipped_wifi;
                self.go(self.step + 1 + usize::from(skip), cx);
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
        let skip = self.step == WIFI + 1 && self.skipped_wifi;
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
