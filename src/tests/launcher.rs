// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use std::path::Path;

struct Hand {
    l: Launcher,
    t: f64,
}

fn launcher(w: i32, h: i32, extra: usize, set: &[(&str, serde_json::Value)]) -> Hand {
    let mut c = Config::load(Path::new("/nonexistent"));
    // As on the Xoom, unless a test asks for blur.
    c.all.insert("blur".into(), false.into());
    for (k, v) in set {
        c.all.insert((*k).into(), v.clone());
    }
    let mut apps = crate::apps::all(false);
    for i in 0..extra {
        apps.push(App {
            id: format!("x{i}"),
            name: format!("{}pp {i}", (b'A' + (i % 26) as u8) as char),
            glyph: "apps".into(),
            color: Some(0x336699),
            ..Default::default()
        });
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    Hand {
        l: Launcher::new(w, h, 1.0, c, apps).unwrap(),
        t: 1.0,
    }
}

impl Hand {
    /// Also checks what the hardware needs of every frame.
    fn wait(&mut self, s: f64) {
        for _ in 0..(s * 60.0) as i32 {
            self.t += 1.0 / 60.0;
            self.l.tick(self.t, 1.0 / 60.0);
            let scene = self.l.scene();
            assert!(scene.len() <= 3, "{scene:?}");
            // The first Tegras add up the upper two layers where both are. Allowed only while an icon is carried.
            if let [_, a, b] = scene[..] {
                assert!(
                    a.to.clip(&b.to).empty()
                        || self.l.solid(a.id)
                        || self.l.solid(b.id)
                        || self.l.carried.is_some()
                        // Phones that blur have planes that mix properly.
                        || self.l.blurs(),
                    "{scene:?}"
                );
            }
            let screen = Rect::new(0, 0, self.l.w, self.l.h);
            for p in &scene {
                let b = self.l.layers[p.id as usize].s.bounds();
                assert!(
                    !p.from.empty() && p.from.clip(&b) == p.from,
                    "{p:?} outside {b:?}"
                );
                if p.from.w == p.to.w {
                    assert!(p.to.clip(&screen) == p.to, "{p:?}");
                }
                assert!(b.w <= MAX_SIDE && b.h <= MAX_SIDE);
            }
        }
    }
    fn down(&mut self, x: f32, y: f32) {
        self.l.touch(Touch::Down, x, y, self.t);
    }
    fn to(&mut self, (x0, y0): (f32, f32), (x, y): (f32, f32), s: f64) {
        let n = (s * 60.0) as i32;
        for i in 1..=n {
            let k = i as f32 / n as f32;
            self.wait(1.01 / 60.0);
            self.l
                .touch(Touch::Move, x0 + (x - x0) * k, y0 + (y - y0) * k, self.t);
        }
    }
    fn up(&mut self, x: f32, y: f32) {
        self.l.touch(Touch::Up, x, y, self.t);
    }
    fn swipe(&mut self, a: (f32, f32), b: (f32, f32)) {
        self.down(a.0, a.1);
        self.to(a, b, 0.15);
        self.up(b.0, b.1);
    }
    fn tap(&mut self, x: f32, y: f32) {
        self.down(x, y);
        self.wait(0.05);
        self.up(x, y);
    }
    /// The middle of an icon on the current page.
    fn icon(&self, id: &str) -> (f32, f32) {
        let p = self.l.placed.iter().find(|p| p.0 == id).unwrap().1;
        let c = self.l.cell(p);
        (
            c.x as f32 + c.w as f32 / 2.0,
            (self.l.d.pages.y + self.l.icon_top(c) + self.l.d.icon / 2) as f32,
        )
    }
    /// What was opened. The app is gone again right away.
    fn launched(&mut self) -> Vec<String> {
        let native = self
            .l
            .front()
            .and_then(|id| id.strip_prefix('@'))
            .map(String::from);
        self.l.window = None;
        self.l
            .actions()
            .into_iter()
            .filter_map(|a| {
                if let Action::Launch(a) = a {
                    Some(a.id)
                } else {
                    None
                }
            })
            .chain(native)
            .collect()
    }
    fn two_pages(&mut self) {
        self.l.cfg.set_places(&[(
            "notes".into(),
            Place {
                page: 1,
                column: 0,
                row: 0,
            },
        )]);
        self.l.reload();
    }
}

#[test]
fn moving_draws_nothing() {
    for (w, h) in [(1280, 800), (412, 892)] {
        let mut a = launcher(w, h, 90, &[]);
        a.two_pages();
        a.wait(0.2);
        let (w, h) = (w as f32, h as f32);
        let n = a.l.redraws;
        // The app list: up with the finger, a long scroll, and back down from its top.
        a.swipe((w / 2.0, h * 0.55), (w / 2.0, h * 0.1));
        a.wait(1.0);
        assert_eq!(a.l.sheet.x, h);
        a.swipe((2.0, h * 0.8), (2.0, h * 0.3));
        a.wait(3.0);
        assert!(a.l.roll.x > 200.0);
        a.l.roll.to = Some(0.0);
        a.wait(1.0);
        a.swipe((2.0, h * 0.3), (2.0, h * 0.9));
        a.wait(1.0);
        assert_eq!(a.l.sheet.x, 0.0);
        // Except the list's own status bar, when it arrives and when it leaves, and the small arrow above the
        // dock as it bends.
        assert!(
            a.l.redraws - n <= 2 * 28 * w as u64 + 40 * 32 * 16,
            "something was drawn while it only had to move"
        );
        let n = a.l.redraws;
        // Turning the page only draws the dots.
        a.swipe((w * 0.8, h * 0.4), (w * 0.2, h * 0.4));
        a.wait(1.0);
        assert_eq!(a.l.page.x, w);
        assert!(a.l.redraws - n <= 2 * 12 * w as u64, "{}", a.l.redraws - n);
    }
}

#[test]
fn taps_open_apps() {
    let mut a = launcher(1280, 800, 0, &[]);
    let (x, y) = a.icon("clock");
    a.tap(x, y);
    assert_eq!(a.launched(), ["clock"]);
    let r = a.l.dock_cell(0);
    a.tap(r.middle().0, r.middle().1);
    assert_eq!(a.launched(), ["phone"]);
    // A finger that slides off the icon opens nothing.
    a.swipe((x, y), (x + 60.0, y));
    a.wait(0.8);
    assert!(a.launched().is_empty());
    let r = a.l.d.search;
    a.tap(r.middle().0, r.middle().1);
    a.wait(1.0);
    let r = a.l.slot(0);
    a.tap(r.middle().0, r.middle().1);
    assert_eq!(a.launched(), ["calculator"]);
}

#[test]
fn icons_move_into_folders_and_pages() {
    let mut a = launcher(1280, 800, 0, &[]);
    let (from, to) = (a.icon("notes"), a.icon("files"));
    a.down(from.0, from.1);
    a.wait(0.6);
    assert!(matches!(a.l.over, Over::Menu(_)));
    a.to(from, to, 0.5);
    a.up(to.0, to.1);
    assert_eq!(a.l.cfg.folder("folder-1").unwrap().1, ["files", "notes"]);
    assert!(a.l.actions().iter().any(|x| matches!(x, Action::Save(_))));
    // Tapping it opens it, and tapping an app in it starts that app.
    let f = a.icon("folder-1");
    a.tap(f.0, f.1);
    a.wait(0.5);
    let Over::Folder(_, apps) = a.l.over.clone() else {
        panic!("{:?}", a.l.over)
    };
    let (x, y) = apps[1].0.middle();
    a.tap(x + a.l.over_at.x as f32, y + a.l.over_at.y as f32);
    assert_eq!(a.launched(), ["notes"]);
    // Held at the edge it goes to a new page.
    let from = a.icon("clock");
    a.down(from.0, from.1);
    a.wait(0.6);
    a.to(from, (1275.0, 300.0), 0.5);
    a.wait(1.0);
    a.to((1275.0, 300.0), (500.0, 300.0), 0.3);
    a.up(500.0, 300.0);
    a.wait(1.0);
    assert_eq!(
        (a.l.pages, a.l.cfg.place("clock").unwrap().page, a.l.page.x),
        (2, 1, 1280.0)
    );
}

#[test]
fn closing_from_the_middle_of_the_list() {
    let mut a = launcher(412, 892, 90, &[]);
    a.swipe((200.0, 500.0), (200.0, 100.0));
    a.wait(1.0);
    a.swipe((200.0, 700.0), (200.0, 300.0));
    a.wait(3.0);
    a.l.home();
    a.wait(1.5);
    assert_eq!((a.l.sheet.x, a.l.roll.x, a.l.stamped), (0.0, 0.0, false));
}

#[test]
fn many_pages_and_apps() {
    let home: Vec<String> = (0..280).map(|i| format!("x{i}")).collect();
    let mut a = launcher(1280, 800, 600, &[("home", serde_json::json!(home))]);
    assert!(a.l.pages > 5);
    for i in 1..a.l.pages {
        a.swipe((1200.0, 300.0), (200.0, 300.0));
        a.wait(1.2);
        assert_eq!(a.l.page_now(), i);
        assert!(a.l.first <= i && i < a.l.first + a.l.window());
    }
    let r = a.l.slot(a.l.apps.len() - 1);
    assert!(r.y + r.h <= a.l.layers[Id::Sheet as usize].s.h);
}

/// Anything a hand can do, in any order, must not break it.
#[test]
fn random_touches() {
    let mut seed = 7u32;
    let mut r = move |n: i32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((seed >> 8) % n as u32) as i32
    };
    for (w, h) in [(1280, 800), (412, 892)] {
        let mut a = launcher(w, h, 70, &[]);
        a.two_pages();
        for _ in 0..500 {
            let p = (r(w) as f32, r(h) as f32);
            match r(6) {
                0 => a.tap(p.0, p.1),
                1 => a.l.home(),
                n => {
                    let q = (r(w) as f32, r(h) as f32);
                    a.down(p.0, p.1);
                    if n > 3 {
                        a.wait(0.5);
                    }
                    a.to(p, q, 0.1 + r(5) as f64 * 0.1);
                    if r(5) == 0 {
                        a.l.touch(Touch::Cancel, q.0, q.1, a.t)
                    } else {
                        a.up(q.0, q.1)
                    }
                }
            }
            a.wait(r(8) as f64 * 0.05);
        }
        let mut ids = a.l.placed.iter().map(|p| p.0.clone()).collect::<Vec<_>>();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}

#[test]
fn menu_hides_no_icons() {
    // The picture with a menu open is the picture without it, outside the menu.
    let mut a = launcher(1280, 800, 0, &[]);
    a.wait(0.1);
    let shot = |a: &mut Hand| {
        let mut s = Surface::new(1280, 800);
        a.l.compose(&mut s);
        s
    };
    let before = shot(&mut a);
    a.down(900.0, 200.0);
    a.wait(1.0);
    assert!(a.l.flat.is_some());
    let menu = a.l.over_at;
    let with = shot(&mut a);
    a.up(900.0, 200.0);
    let same = |x: &Surface, y: &Surface, but: Rect| {
        (0..x.px.len() as i32)
            .filter(|i| !but.has((i % 1280) as f32, (i / 1280) as f32))
            .all(|i| {
                [0, 8, 16].iter().all(|s| {
                    ((x.px[i as usize] >> s & 255) as i32 - (y.px[i as usize] >> s & 255) as i32)
                        .abs()
                        <= 3
                })
            })
    };
    assert!(same(&before, &with, menu));
    a.tap(20.0, 200.0);
    a.wait(0.5);
    assert!(a.l.flat.is_none() && a.l.over == Over::None);
    assert!(same(&before, &shot(&mut a), Rect::default()));
}

#[test]
fn swiping_up_right_after_sideways() {
    let mut a = launcher(1280, 800, 0, &[]);
    a.swipe((900.0, 300.0), (400.0, 300.0));
    a.wait(0.03);
    assert!(a.l.page.moving());
    a.swipe((900.0, 780.0), (900.0, 200.0));
    a.wait(1.5);
    assert!(a.l.opened() && a.l.page.x % 1280.0 == 0.0);
}

impl Hand {
    fn press(&mut self, x: f32, y: f32) {
        self.l.finger(Touch::Down, 0, x, y, self.t);
        self.wait(0.05);
        self.l.finger(Touch::Up, 0, x, y, self.t);
        self.wait(0.02);
    }
    fn pull(&mut self, a: (f32, f32), b: (f32, f32)) {
        self.l.finger(Touch::Down, 0, a.0, a.1, self.t);
        for i in 1..=10 {
            self.wait(1.01 / 60.0);
            let k = i as f32 / 10.0;
            self.l.finger(
                Touch::Move,
                0,
                a.0 + (b.0 - a.0) * k,
                a.1 + (b.1 - a.1) * k,
                self.t,
            );
        }
        self.l.finger(Touch::Up, 0, b.0, b.1, self.t);
    }
    fn write(&mut self, text: &str) {
        for c in text.chars() {
            let r = self
                .l
                .keys
                .list
                .iter()
                .find(|k| k.1 == Key::Char(c))
                .unwrap()
                .0;
            let (x, y) = r.middle();
            self.press(x, y + self.l.h as f32 - self.l.keys.up.x);
        }
    }
}

#[test]
fn searching() {
    for (w, h) in [(1280, 800), (412, 892)] {
        let mut a = launcher(w, h, 0, &[]);
        a.wait(0.1);
        let (x, y) = a.l.d.search.middle();
        a.press(x, y);
        a.wait(1.5);
        assert!(a.l.opened() && a.l.keys.to == Typing::Search);
        let all = a.l.listed.len();
        a.write("cal");
        assert_eq!(a.l.query, "cal");
        let found: Vec<_> = a.l.listed.iter().map(|i| a.l.apps[*i].id.clone()).collect();
        assert_eq!(found, ["calculator", "calendar"]);
        // The second one is where it is drawn.
        let r = a.l.slot(1);
        a.press(r.middle().0, r.middle().1);
        a.wait(1.5);
        assert_eq!(a.launched(), ["calendar"]);
        a.wait(0.1);
        assert!(a.l.query.is_empty() && a.l.listed.len() == all && !a.l.opened());
        // Enter takes the first, and backspace takes a letter back.
        a.press(x, y);
        a.wait(1.5);
        a.write("calx");
        assert!(a.l.listed.is_empty());
        for k in [Key::Back, Key::Enter] {
            let (x, y) = a.l.keys.list.iter().find(|i| i.1 == k).unwrap().0.middle();
            a.press(x, y + a.l.h as f32 - a.l.keys.up.x);
        }
        assert_eq!(a.launched(), ["calculator"]);
    }
}

#[test]
fn shade() {
    for (w, h) in [(1280, 800), (412, 892)] {
        let mut a = launcher(w, h, 0, &[]);
        a.l.set_system(System {
            wifi: Some(true),
            brightness: Some(0.5),
            volume: Some(0.2),
            ..Default::default()
        });
        a.l.note(Note {
            id: 7,
            app: "Mail".into(),
            from: String::new(),
            title: "Hello".into(),
            body: "There".into(),
            opens: false,
            urgent: false,
        });
        a.wait(0.1);
        a.l.actions();
        // From the status bar, and from the middle of the wallpaper.
        for y in [5.0, 250.0] {
            a.pull((w as f32 * 0.6, y), (w as f32 * 0.6, y + 400.0));
            a.wait(1.0);
            assert_eq!(a.l.shade.open.x, 1.0);
            a.pull((w as f32 * 0.7, 500.0), (w as f32 * 0.7, 100.0));
            a.wait(1.0);
            assert_eq!(a.l.shade.open.x, 0.0);
        }
        a.pull((200.0, 5.0), (200.0, 500.0));
        a.wait(1.0);
        let at = a.l.shade_put().unwrap().to;
        let hit = |a: &Hand, i: usize| {
            let m = a.l.shade.hits[i].0.middle();
            (m.0 + at.x as f32, m.1 + at.y as f32)
        };
        let wifi = hit(&a, 1);
        a.press(wifi.0, wifi.1);
        assert!(a.l.actions().contains(&Action::Change(Change::Wifi(false))));
        assert_eq!(a.l.system.wifi, Some(false));
        let note = hit(&a, a.l.shade.hits.len() - 1);
        a.pull(note, (note.0 - 150.0, note.1));
        assert!(a.l.shade.notes.is_empty() && a.l.actions().contains(&Action::NoteGone(7)));
    }
}

#[test]
fn an_app_comes_and_goes() {
    let mut a = launcher(1280, 800, 1, &[]);
    a.l.launch("x0");
    assert!(matches!(a.l.actions()[..], [Action::Launch(_)]));
    a.l.window_ready("x0");
    a.wait(1.0);
    assert!(a.l.settled());
    // Two fingers reach it, the edges and the bars don't.
    a.l.finger(Touch::Down, 0, 600.0, 300.0, a.t);
    a.l.finger(Touch::Down, 1, 700.0, 300.0, a.t);
    a.l.finger(Touch::Up, 1, 700.0, 300.0, a.t);
    a.l.finger(Touch::Up, 0, 600.0, 300.0, a.t);
    assert_eq!(a.l.actions().len(), 4);
    a.pull((3.0, 300.0), (120.0, 300.0));
    assert_eq!(a.l.actions(), [Action::Back]);
    let full = a.l.app_area();
    a.press(1250.0, 790.0);
    a.wait(1.0);
    assert!(a.l.app_area().h < full.h);
    a.write("a");
    assert_eq!(a.l.actions(), [Action::Type(Key::Char('a'))]);
    a.pull((600.0, 798.0), (600.0, 400.0));
    a.wait(1.0);
    assert!(a.l.front().is_none() && a.l.actions() == [Action::Home]);
    assert_eq!(a.l.scene().len(), 2);
}

#[test]
fn random_fingers() {
    let mut seed = 12345u64;
    let mut rnd = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let mut a = launcher(1280, 800, 40, &[]);
    let (mut opened, mut pulled, mut typed) = (0, 0, 0);
    for i in 0..4000 {
        let id = rnd(3) as i32;
        let what = [
            Touch::Down,
            Touch::Move,
            Touch::Move,
            Touch::Up,
            Touch::Cancel,
        ][rnd(5) as usize];
        let y = if rnd(4) == 0 {
            [2.0, 795.0][rnd(2) as usize]
        } else {
            rnd(800) as f32
        };
        if rnd(3) == 0 {
            a.press(rnd(1280) as f32, y);
        }
        a.l.finger(what, id, rnd(1280) as f32, y, a.t);
        a.wait(rnd(8) as f64 * 0.05);
        // When an app has the keyboard, a key now and then: random places rarely land on one.
        if a.l.keys.to == Typing::App && a.l.keys.up.x >= a.l.keys_height() as f32 {
            let writes: Vec<_> =
                a.l.keys
                    .list
                    .iter()
                    .filter(|k| matches!(k.1, Key::Char(_)))
                    .map(|k| k.0)
                    .collect();
            let r = writes[rnd(writes.len() as u64) as usize];
            let top = a.l.h as f32 - a.l.keys.up.x;
            a.press(
                r.x as f32 + r.w as f32 / 2.0,
                top + r.y as f32 + r.h as f32 / 2.0,
            );
        }
        if i % 97 == 0
            && let Some(id) = a.l.front().map(String::from)
        {
            a.l.window_gone(&id);
        }
        for x in a.l.actions() {
            match x {
                Action::Launch(_) => opened += 1,
                Action::Type(_) => typed += 1,
                Action::Change(_) => pulled += 1,
                _ => {}
            }
        }
    }
    assert!(
        opened > 1 && pulled > 5 && typed > 0,
        "{opened} {pulled} {typed}"
    );
}

#[test]
fn volume_buttons() {
    let mut a = launcher(1280, 800, 0, &[]);
    a.l.set_system(System {
        volume: Some(0.5),
        ..Default::default()
    });
    a.wait(0.1);
    a.l.volume_button(1, a.t);
    a.wait(0.1);
    a.l.volume_button(0, a.t);
    a.wait(0.2);
    assert_eq!(a.l.system.volume, Some(9.0 / 15.0));
    assert_eq!(a.l.scene().last().unwrap().id, Id::Level);
    // Held down it goes on to silence.
    a.l.volume_button(-1, a.t);
    a.wait(3.0);
    a.l.volume_button(0, a.t);
    assert_eq!(a.l.system.volume, Some(0.0));
    a.wait(2.0);
    assert_eq!(a.l.scene().last().unwrap().id, Id::Pages);
}

#[test]
fn two_quick_swipes_home() {
    let mut a = launcher(1280, 800, 0, &[]);
    let (x, y) = a.icon("clock");
    a.press(x, y);
    a.l.window_ready("clock");
    a.wait(1.0);
    for _ in 0..2 {
        a.pull((600.0, 790.0), (560.0, 500.0));
        a.wait(0.15);
    }
    assert!(a.l.front().is_none());
}

#[test]
fn native_settings_and_deep_links() {
    use settings::Control::*;
    let mut a = launcher(412, 892, 0, &[]);
    for page in [
        "Network",
        "Colour",
        "Icons",
        "Home",
        "Display",
        "StatusBar",
        "Notifications",
        "Security",
        "QuickSettings",
        "About",
        "Users",
        "Language",
        "Keys",
        "Android",
        "Terminal",
        "Gestures",
    ] {
        a.l.launch("settings");
        a.wait(1.);
        assert_eq!(a.l.front(), Some(settings::PANEL));
        assert!(
            a.l.actions()
                .iter()
                .all(|x| !matches!(x, Action::Launch(_)))
        );
        let (x, y) =
            a.l.panel
                .hits
                .iter()
                .find(|h| h.1 == Page(page))
                .unwrap()
                .0
                .middle();
        // Rows low in the list need it scrolled up first.
        let roll = (y - 400.).clamp(0., a.l.panel.roll.max);
        a.l.panel.roll.x = roll;
        a.press(x, y - roll);
        a.wait(1.);
        assert_eq!(a.l.front(), Some("@prefs"), "{page}");
        a.pull((1., 300.), (200., 300.));
        a.wait(1.);
        assert_eq!(a.l.front(), Some(settings::PANEL));
    }
}

#[test]
fn settings_phone_scroll_and_search() {
    use settings::Control::*;
    for (w, h) in [(360, 800), (412, 892), (800, 360)] {
        let mut a = launcher(w, h, 0, &[]);
        a.l.open_settings();
        a.wait(1.);
        assert_eq!(a.l.front(), Some(settings::PANEL));
        a.l.actions();
        let before = a.l.redraws;
        a.pull((150., h as f32 - 60.), (150., 120.));
        a.wait(2.);
        assert_eq!(a.l.redraws, before);
        assert!(a.l.settings_list().unwrap().from.y > 0);
        let (x, y) =
            a.l.panel
                .hits
                .iter()
                .find(|h| h.1 == Find)
                .unwrap()
                .0
                .middle();
        a.press(x, y);
        a.wait(0.6);
        a.write("battery");
        assert!(a.l.panel.hits.iter().any(|h| h.1 == Page("StatusBar")));
        let (x, y) =
            a.l.panel
                .hits
                .iter()
                .find(|h| h.1 == Page("StatusBar"))
                .unwrap()
                .0
                .middle();
        a.press(x, y);
        assert_eq!(a.l.keys.to, Typing::Nobody);
        a.wait(1.);
        assert_eq!(a.l.front(), Some("@prefs"));
    }
}

#[test]
fn panel_density_and_battery() {
    for (w, h, k) in [
        (720, 1600, 2.),
        (1080, 2400, 3.),
        (1440, 3120, 4.),
        (2400, 1080, 3.),
    ] {
        let mut c = Config::load(Path::new("/nonexistent"));
        c.all.insert("fontScale".into(), 1.5.into());
        let mut l = Launcher::new(w, h, k, c, crate::apps::all(false)).unwrap();
        l.open_settings();
        for i in 0..60 {
            l.tick(i as f64 / 60., 1. / 60.);
        }
        for p in l.scene() {
            let s = &l.layers[p.id as usize].s;
            assert_eq!(p.from.clip(&s.bounds()), p.from);
            assert!(s.h <= MAX_SIDE, "{w} {h} {}", s.h);
        }
        let mut samples = vec![];
        for (n, ch) in [
            (10, false),
            (25, false),
            (76, false),
            (76, true),
            (100, true),
        ] {
            let g = l.battery_icon(n, ch, 0xff202124);
            assert!(g.h < l.d.status);
            assert!(!samples.contains(&g.px));
            samples.push(g.px);
        }
    }
}

#[test]
fn panel_damage_and_cancel() {
    use settings::Control::*;
    let mut a = launcher(412, 892, 0, &[]);
    a.l.set_system(System {
        volume: Some(0.3),
        ..Default::default()
    });
    a.l.launch("settings");
    a.wait(1.);
    a.l.actions();
    a.l.layers[Id::App as usize].damage.clear();
    // The account card: a finger that is called off opens nothing, one that lifts opens Users.
    let &(r, _) =
        a.l.panel
            .hits
            .iter()
            .find(|h| h.1 == Page("Users"))
            .unwrap();
    let (x, y) = r.middle();
    for event in [Touch::Down, Touch::Cancel] {
        a.l.finger(event, 1, x, y, a.t);
    }
    a.wait(1.);
    assert_eq!(a.l.front(), Some(settings::PANEL));
    for event in [Touch::Down, Touch::Up] {
        a.l.finger(event, 1, x, y, a.t);
    }
    a.wait(1.);
    assert_eq!(a.l.front(), Some("@prefs"));
}

#[test]
fn calculator_buttons_only_redraw_changed_regions() {
    for (w, h) in [(360, 800), (800, 360), (1280, 800)] {
        let mut a = launcher(w, h, 0, &[]);
        a.l.launch("calculator");
        a.wait(1.);
        assert_eq!(a.l.front(), Some(calculator::ID));
        assert_eq!(a.l.actions(), [Action::Home]);
        let before = a.l.redraws;
        for i in [13, 15, 14, 19] {
            let (x, y) = a.l.calc.test_key(i);
            a.press(x, y);
        }
        assert_eq!(a.l.calc.test_value(), "5");
        assert!(a.l.redraws - before < (w * h * 4) as u64);
    }
}

#[test]
fn timer_survives_home_and_fires_once() {
    let mut a = launcher(360, 800, 0, &[]);
    a.l.launch("clock");
    a.wait(1.);
    a.press(180., 738.);
    a.press(90., 685.);
    a.pull((180., 797.), (180., 390.));
    a.wait(1.);
    assert!(a.l.front().is_none());
    a.l.tick(a.t + 302., 0.016);
    a.l.tick(a.t + 303., 0.016);
    assert_eq!(
        a.l.shade
            .notes
            .iter()
            .filter(|n| n.title == "Timer finished")
            .count(),
        1
    );
}

#[test]
fn expressive_battery_states() {
    let mut l = Launcher::new(
        1080,
        2400,
        3.,
        Config::load(Path::new("/nonexistent")),
        crate::apps::all(false),
    )
    .unwrap();
    let mut sheet = Surface::new(1060, 276);
    for (row, ink, back) in [(0, 0x1a1b20, 0xfff7f8ff), (1, 0xf1f2f7, 0xff191b22)] {
        sheet.clear(Rect::new(0, row * 138, 1060, 138), back);
        for (col, (n, charging)) in [
            (12, false),
            (28, false),
            (63, false),
            (76, true),
            (100, false),
        ]
        .into_iter()
        .enumerate()
        {
            let icon = l.battery_icon(n, charging, ink);
            assert_eq!(icon.h, 48);
            sheet.draw(
                &icon,
                icon.bounds(),
                col as i32 * 200 + 130 - icon.w / 2,
                row * 138 + 45,
                1.,
            );
        }
    }
    if let Ok(path) = std::env::var("PSHELL_BATTERY_PREVIEW") {
        sheet.save(&path).unwrap()
    }
}

/// Nothing may be drawn where the camera is: not on the home screen, not above an app, not in the panel.
#[test]
fn every_notch_stays_clear() {
    let mut bad = vec![];
    for (w, h, k) in [
        (720, 1600, 2.0),
        (1080, 2280, 3.0),
        (1080, 2400, 3.0),
        (1440, 3040, 4.0),
        (1170, 2532, 3.0),
        (1280, 800, 1.0),
    ] {
        for (i, (name, ..)) in cutout::PHONES.iter().enumerate().skip(1) {
            for clock in ["left", "center", "right"] {
                for battery in ["pill", "percent"] {
                    let mut c = Config::load(Path::new("/nonexistent"));
                    cutout::choose(&mut c, i);
                    for (key, v) in [("clockPos", clock), ("batteryStyle", battery)] {
                        c.all.insert(key.into(), v.into());
                    }
                    c.all.insert("clockSeconds".into(), true.into());
                    let mut l = Launcher::new(w, h, k, c, crate::apps::all(false)).unwrap();
                    l.set_time("23:58:58", "Wednesday", "23 September");
                    l.set_status(Some((100, true)), true);
                    l.note(Note {
                        id: 1,
                        app: "A".into(),
                        from: String::new(),
                        title: "B".into(),
                        body: "C".into(),
                        opens: false,
                        urgent: false,
                    });
                    let cut = l.d.cut.unwrap();
                    let r = Rect::new(cut.x as i32, cut.y as i32, cut.w as i32, cut.h as i32)
                        .clip(&Rect::new(0, 0, w, h));
                    let mut look = |what: &str, s: &Surface, plain: &dyn Fn(i32, i32) -> u32| {
                        let n = (r.y..(r.y + r.h).min(s.h))
                            .flat_map(|y| (r.x..r.x + r.w).map(move |x| (x, y)))
                            .filter(|&(x, y)| s.at(x, y) != plain(x, y))
                            .count();
                        if n > 0 {
                            bad.push(format!(
                                "{name} {w}x{h} {what} clock {clock} battery {battery}: {n} pixels"
                            ));
                        }
                    };
                    let wall = l.wall_under.clone().unwrap();
                    look("home", &l.layers[0].s, &|x, y| wall.at(x, y));
                    l.launch("calculator");
                    let back = 0xff00_0000 | l.theme.surface;
                    look("app", &l.layers[Id::App as usize].s, &|_, _| back);
                    if !l.shade_wide() {
                        l.draw_shade();
                        let back = 0xff00_0000 | l.theme.container;
                        look("panel", &l.layers[Id::Shade as usize].s, &|_, _| back);
                    }
                    assert!(
                        l.app_area().y >= r.y + r.h,
                        "{name}: apps start below the camera"
                    );
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} of them:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_call_comes_over_everything() {
    use crate::services::line::{Heard, State};
    for first in ["", "notes", "x0", "settings"] {
        let mut a = launcher(412, 869, 1, &[]);
        if !first.is_empty() {
            a.l.launch(first);
            a.l.window_ready(first);
            a.wait(1.0);
        }
        a.l.hear(Heard::Modem(true));
        a.l.hear(Heard::Call {
            number: "123".into(),
            incoming: true,
            state: State::Incoming,
        });
        a.wait(1.0);
        assert_eq!(a.l.front(), Some("@call"), "over {first:?}");
        assert!(a.l.settled() && a.l.scene().len() >= 2);
        // Home and back to the call with its icon or notification is up to the user; it goes on.
        a.l.hear(Heard::State(State::Ended));
        a.wait(1.0);
        assert!(a.l.front().is_none());
        assert_eq!(a.l.shade.notes[0].title, "Missed call");
    }
}

/// Every screen of every app of our own, with random fingers.
#[test]
fn random_fingers_in_our_apps() {
    let mut seed = 99u64;
    let mut rnd = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    for (w, h) in [(412, 869), (1280, 800), (869, 412)] {
        for id in [
            "files", "gallery", "notes", "calendar", "phone", "messages", "call",
        ] {
            let mut a = launcher(w, h, 0, &[("fontScale", 1.3.into())]);
            a.l.line.hear(crate::services::line::Heard::Modem(true));
            a.l.show(id, "");
            a.wait(1.0);
            assert_eq!(a.l.front().map(|f| &f[1..]), Some(id));
            for _ in 0..250 {
                let (x, y) = (
                    30.0 + rnd(w as u64 - 60) as f32,
                    30.0 + rnd(h as u64 - 70) as f32,
                );
                match rnd(6) {
                    0 => a.pull(
                        (x, y),
                        (
                            x,
                            (y + rnd(400) as f32 - 200.0).clamp(30.0, h as f32 - 40.0),
                        ),
                    ),
                    1 => a.pull((x, y), (30.0 + rnd(w as u64 - 60) as f32, y)),
                    2 => {
                        a.l.typed(Key::Char("aé 1\n".chars().nth(rnd(4) as usize).unwrap()))
                    }
                    3 => a.l.typed([Key::Back, Key::Enter][rnd(2) as usize]),
                    _ => a.press(x, y),
                }
                a.wait(0.05);
                a.l.actions();
                if a.l.front().is_none() {
                    a.l.show(id, "");
                }
            }
        }
    }
}

/// A shell with a PIN of 1234, in a folder of its own.
fn pinned(name: &str, w: i32, h: i32) -> (Hand, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("pshell-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    crate::users::lock::Vault::load(&d)
        .change("", crate::users::lock::Method::Pin, "1234")
        .unwrap();
    let l = Launcher::new(
        w,
        h,
        1.0,
        Config::load(&d.join("settings.json")),
        crate::apps::all(false),
    )
    .unwrap();
    (Hand { l, t: 1.0 }, d)
}
impl Hand {
    fn pin(&mut self, digits: &str) {
        let (w, h) = (self.l.w as f32, self.l.h as f32);
        self.pull((w / 2.0, h * 0.9), (w / 2.0, h * 0.5));
        for c in digits.chars().chain(['>']) {
            let r = self.l.lock.hits[match c {
                '0' => 10,
                '>' => 11,
                c => c as usize - '1' as usize,
            }]
            .0;
            self.press((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32);
        }
        while self.l.lock.busy.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.wait(0.02);
        }
        self.wait(1.0);
    }
}

#[test]
fn locking() {
    for (w, h) in [(412, 869), (1280, 800), (720, 1280)] {
        let (mut a, d) = pinned(&format!("lock{w}"), w, h);
        a.l.launch("notes");
        a.l.lock_at_start();
        a.wait(1.0);
        let only = |a: &mut Hand| a.l.scene().iter().all(|p| p.id == Id::Lock);
        assert!(only(&mut a));
        // Nothing gets past it: not the panel, not home, not the app.
        a.pull((w as f32 / 2.0, 3.0), (w as f32 / 2.0, h as f32 * 0.8));
        a.pull((w as f32 / 2.0, h as f32 - 3.0), (w as f32 / 2.0, 100.0));
        a.l.typed(Key::Char('x'));
        a.wait(1.0);
        assert!(only(&mut a) && a.l.shade.open.x == 0.0 && a.l.front() == Some("@notes"));
        a.pull(
            (w as f32 / 2.0, h as f32 * 0.3),
            (w as f32 / 2.0, h as f32 * 0.6),
        );
        a.pin("1235");
        assert!(a.l.lock.on && a.l.lock.hint == "Wrong PIN. Try again.");
        a.l.lock_now();
        a.pin("1234");
        assert!(!a.l.lock.on && a.l.scene()[0].id == Id::App);
        assert_eq!(a.l.layers[Id::Lock as usize].s.w, 1);
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn calls_while_locked() {
    use crate::services::line::{Heard, State};
    let (mut a, d) = pinned("lockcall", 412, 869);
    a.l.lock_now();
    a.l.hear(Heard::Modem(true));
    a.l.hear(Heard::Call {
        number: "123".into(),
        incoming: true,
        state: State::Incoming,
    });
    let seen = |a: &mut Hand| a.l.scene().into_iter().map(|p| p.id).collect::<Vec<_>>();
    for _ in 0..60 {
        a.wait(0.02);
        assert!(
            !seen(&mut a).contains(&Id::Pages),
            "home shows behind the call"
        );
    }
    assert!(seen(&mut a).contains(&Id::App));
    a.pull((200.0, 3.0), (200.0, 700.0));
    assert!(a.l.shade.open.x == 0.0);
    a.l.hear(Heard::State(State::Ended));
    for _ in 0..60 {
        a.wait(0.02);
        assert!(!seen(&mut a).contains(&Id::Pages));
    }
    assert!(a.l.lock.on && seen(&mut a) == [Id::Lock]);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_power_button() {
    let mut a = launcher(
        412,
        869,
        0,
        &[("screenTimeout", 5.into()), ("powerSleeps", true.into())],
    );
    a.l.set_can_sleep(true);
    a.wait(1.0);
    a.l.actions();
    let click = |a: &mut Hand, s: f64| {
        a.l.power_button(true, a.t);
        a.wait(s);
        a.l.power_button(false, a.t);
    };
    a.wait(6.0);
    assert!(
        a.l.is_dark() && a.l.actions().contains(&Action::Screen(false)),
        "goes off by itself"
    );
    a.press(200.0, 400.0);
    assert!(a.l.is_dark());
    click(&mut a, 0.1);
    assert!(
        !a.l.is_dark() && a.l.lock.on,
        "the press that wakes doesn't turn it off again"
    );
    a.pull((200.0, 800.0), (200.0, 100.0));
    a.wait(1.0);
    assert!(!a.l.lock.on, "without a PIN a swipe is enough");
    a.l.actions();
    click(&mut a, 0.1);
    a.wait(1.0);
    assert_eq!(a.l.actions(), [Action::Screen(false)]);
    for on in [true, false, true, false] {
        click(&mut a, 0.1);
        a.wait(1.4);
        let turned: Vec<_> =
            a.l.actions()
                .into_iter()
                .filter(|a| !matches!(a, Action::Scan(_)))
                .collect();
        assert_eq!(
            turned,
            [Action::Screen(on)],
            "every press counts until it falls asleep"
        );
    }
    a.wait(5.0);
    assert_eq!(a.l.actions(), [Action::Leave(Leave::Sleep)]);
    a.l.sleeps(true, false);
    a.l.sleeps(false, true);
    assert!(!a.l.is_dark());
    for _ in 0..3 {
        click(&mut a, 0.1);
        a.wait(0.1);
        assert!(!a.l.is_dark(), "those presses belong to waking up");
    }
    a.wait(6.0);
    a.l.set_screen(true);
    a.l.actions();
    click(&mut a, 0.8);
    assert!(a.l.lock.menu && !a.l.is_dark());
    let off = a.l.lock.choices.last().unwrap().0;
    let at = ((off.x + 20) as f32, (off.y + 20) as f32);
    a.press(at.0, at.1);
    assert!(
        a.l.lock.menu && !a.l.actions().contains(&Action::Leave(Leave::Off)),
        "asks first"
    );
    a.press(at.0, at.1);
    assert!(!a.l.lock.menu && a.l.actions().contains(&Action::Leave(Leave::Off)));
}

/// Opens every page of Settings at several sizes and taps about everywhere.
#[test]
fn every_settings_page() {
    for (w, h) in [(412, 869), (1280, 800), (800, 360)] {
        let d = std::env::temp_dir().join(format!("pshell-pages{w}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for page in crate::native::PREFS {
            let mut l = Launcher::new(
                w,
                h,
                1.0,
                Config::load(&d.join("settings.json")),
                crate::apps::all(false),
            )
            .unwrap();
            l.set_system(System {
                wifi: Some(true),
                bluetooth: Some(false),
                airplane: Some(false),
                volume: Some(0.5),
                brightness: Some(0.5),
                can_sleep: true,
                ..Default::default()
            });
            let mut a = Hand { l, t: 1.0 };
            a.l.show("prefs", page);
            a.wait(1.0);
            assert_eq!(a.l.front(), Some("@prefs"));
            let mut n = 7u32;
            for _ in 0..60 {
                n = n.wrapping_mul(1103515245).wrapping_add(12345);
                let (x, y) = ((n >> 8) as i32 % w, 80 + (n >> 4) as i32 % (h - 130));
                if n >> 20 & 7 == 0 {
                    a.pull((x as f32, y as f32), (x as f32, (y - 150).max(60) as f32))
                } else {
                    a.press(x as f32, y as f32)
                }
                a.wait(0.05);
                a.l.scene();
                a.l.actions();
            }
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn things_that_pop_up() {
    let mut a = launcher(412, 869, 1, &[]);
    a.wait(1.0);
    a.l.actions();
    let note = |id, title: &str, urgent| Note {
        id,
        app: "Mail".into(),
        from: "x0".into(),
        title: title.into(),
        body: "Hello".into(),
        opens: true,
        urgent,
    };
    a.l.note(note(1, "One", false));
    assert!(
        a.l.actions()
            .contains(&Action::Sound("message-new-instant", true))
    );
    assert_eq!(a.l.cfg.list("notifiers"), ["Mail"]);
    a.wait(0.2);
    let seen = |a: &mut Hand| a.l.scene().iter().any(|p| p.id == Id::Level);
    assert!(seen(&mut a));
    a.wait(6.0);
    assert!(!seen(&mut a));
    a.l.note(note(1, "One", false));
    assert!(!seen(&mut a), "the same again says nothing new");
    a.l.note(note(2, "Two", false));
    a.wait(0.2);
    a.pull((200.0, 60.0), (350.0, 60.0));
    assert!(
        !seen(&mut a) && a.l.shade.notes.len() == 2,
        "wiped away, but still in the list"
    );
    a.l.note(note(3, "Three", false));
    a.wait(0.2);
    a.press(200.0, 60.0);
    assert!(
        a.l.shade.notes.len() == 2 && a.l.front() == Some("x0"),
        "a tap opens it"
    );
    a.l.window_gone("x0");
    a.wait(1.0);
    assert!(a.l.front().is_none());
    a.l.cfg.all.insert("dnd".into(), true.into());
    a.l.actions();
    a.l.note(note(4, "Four", false));
    assert!(!seen(&mut a) && !a.l.actions().iter().any(|x| matches!(x, Action::Sound(..))));
    a.l.note(note(5, "Five", true));
    a.wait(0.1);
    assert!(seen(&mut a));
    a.l.cfg
        .all
        .insert("muted".into(), serde_json::json!(["Mail"]));
    let n = a.l.shade.notes.len();
    a.l.note(note(6, "Six", true));
    assert_eq!(a.l.shade.notes.len(), n);
}

#[test]
fn music_and_the_battery() {
    let mut a = launcher(
        412,
        869,
        1,
        &[
            ("cutout", "hole".into()),
            ("cutX", 0.871.into()),
            ("cutY", 6.3.into()),
            ("cutW", 68.0.into()),
            ("cutH", 28.0.into()),
        ],
    );
    a.l.set_media(Some(Media {
        title: "A long song title that goes on".into(),
        artist: "Somebody".into(),
        playing: true,
        art: None,
    }));
    a.wait(1.0);
    let c = a.l.pop.chip;
    let cut = a.l.d.cut.unwrap();
    assert!(c.w > 40 && ((c.x + c.w) as f32) < cut.x, "{c:?} {cut:?}");
    a.press((c.x + c.w / 2) as f32, 10.0);
    a.wait(1.0);
    assert_eq!(a.l.shade.open.x, 1.0);
    a.l.actions();
    let at = a.l.shade_at();
    let r =
        a.l.shade
            .hits
            .iter()
            .find(|h| h.1 == shade::Item::Media("PlayPause"))
            .unwrap()
            .0;
    a.press((at.x + r.x + 20) as f32, (at.y + r.y + 20) as f32);
    assert_eq!(a.l.actions(), [Action::Play("PlayPause")]);
    a.l.set_status(Some((50, false)), true);
    a.l.set_status(Some((50, true)), true);
    assert!(a.l.actions().contains(&Action::Sound("power-plug", true)));
    a.l.set_status(Some((14, false)), true);
    a.l.set_status(Some((13, false)), true);
    assert_eq!(
        a.l.shade
            .notes
            .iter()
            .filter(|n| n.app == "Battery")
            .count(),
        1
    );
}

#[test]
fn unlocking_with_a_finger() {
    use crate::services::finger::Verdict;
    let (mut a, d) = pinned("finger", 412, 869);
    a.l.finger_said(Verdict::Match);
    a.l.lock_now();
    a.wait(0.5);
    assert!(a.l.actions().contains(&Action::Scan(true)));
    a.l.finger_said(Verdict::No);
    a.wait(0.2);
    assert!(a.l.lock.on);
    a.wait(1.0);
    assert!(a.l.actions().contains(&Action::Scan(true)));
    a.l.finger_said(Verdict::Match);
    a.wait(1.0);
    assert!(!a.l.lock.on);
    a.l.lock_now();
    for _ in 0..5 {
        a.wait(1.0);
        a.l.finger_said(Verdict::No);
    }
    a.wait(5.0);
    a.l.finger_said(Verdict::Match);
    a.wait(1.0);
    assert!(a.l.lock.on, "after five wrong ones only the PIN helps");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn recent_apps() {
    for (w, h) in [(412, 869), (1280, 800)] {
        let mut a = launcher(w, h, 3, &[]);
        let (wf, hf) = (w as f32, h as f32);
        let up_and_hold = |a: &mut Hand| {
            a.l.finger(Touch::Down, 1, wf / 2.0, hf - 2.0, a.t);
            for i in 1..=10 {
                a.wait(0.016);
                a.l.finger(Touch::Move, 1, wf / 2.0, hf - 2.0 - 20.0 * i as f32, a.t);
            }
            a.wait(0.5);
            a.l.finger(Touch::Up, 1, wf / 2.0, hf - 202.0, a.t);
            a.wait(0.8);
        };
        up_and_hold(&mut a);
        assert!(a.l.recents.on && a.l.recents.list.is_empty());
        a.press(wf / 2.0, hf / 2.0);
        assert!(!a.l.recents.on);
        for id in ["notes", "x0", "x1"] {
            a.l.launch(id);
            a.l.window_ready(id);
            a.wait(1.0);
        }
        a.l.actions();
        up_and_hold(&mut a);
        a.l.hard_key(1, 1);
        assert!(!a.l.recents.on);
        a.wait(0.3);
        up_and_hold(&mut a);
        let ids = |a: &Hand| {
            a.l.recents
                .list
                .iter()
                .map(|r| r.0.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&a), ["@notes", "x0", "x1"]);
        assert!(
            a.l.front().is_none()
                && a.l
                    .scene()
                    .iter()
                    .all(|p| matches!(p.id, Id::Cover | Id::List))
        );
        for p in a.l.scene() {
            let s = &a.l.layers[p.id as usize].s;
            assert_eq!(p.from.clip(&s.bounds()), p.from);
        }
        // Up and away ends the one in the middle, which is the latest.
        a.l.actions();
        a.pull((wf / 2.0, hf / 2.0), (wf / 2.0, hf * 0.15));
        a.wait(0.5);
        assert_eq!(a.l.actions(), [Action::Close("x1".into())]);
        assert_eq!(ids(&a), ["@notes", "x0"]);
        // Sideways to the first, and open it.
        a.pull((wf * 0.3, hf / 2.0), (wf * 0.9, hf / 2.0));
        a.wait(1.0);
        a.press(wf / 2.0, hf / 2.0);
        a.wait(1.0);
        assert!(a.l.front() == Some("@notes") && !a.l.recents.on);
        a.l.window_gone("x0");
        assert_eq!(ids(&a), ["@notes"]);
    }
}

#[test]
fn the_login_screen_stays() {
    for (w, h) in [(412, 869), (1280, 800)] {
        let mut a = launcher(w, h, 3, &[]);
        let (wf, hf) = (w as f32, h as f32);
        a.l.greet(
            ["ana", "rui"]
                .map(|n| crate::users::people::Person {
                    name: n.into(),
                    full: n.into(),
                    me: false,
                })
                .to_vec(),
        );
        a.wait(0.5);
        // Nothing gets past it: not swipes, not the panel, not locking again.
        a.pull((wf / 2.0, hf - 2.0), (wf / 2.0, hf * 0.2));
        a.pull((wf / 2.0, hf * 0.2), (wf / 2.0, hf * 0.95));
        a.pull((wf / 2.0, 2.0), (wf / 2.0, hf * 0.9));
        a.l.lock_now();
        a.wait(1.0);
        assert!(a.l.locked() && a.l.front().is_none() && a.l.shade.open.x < 0.01);
        assert!(
            !a.l.actions()
                .iter()
                .any(|x| matches!(x, Action::Leave(_) | Action::Open(..)))
        );
    }
}

#[test]
fn the_first_setup_ends() {
    for (w, h) in [(412, 869), (360, 640), (1280, 800)] {
        let mut a = launcher(w, h, 3, &[("setupDone", false.into())]);
        a.l.show("setup", "");
        a.wait(1.0);
        let next = (w as f32 - 50.0, h as f32 - a.l.nav() as f32 - 36.0);
        // Six steps: there is no Wi-Fi here to ask about.
        for _ in 0..6 {
            assert_eq!(a.l.front(), Some("@setup"));
            a.press(next.0, next.1);
            a.wait(1.0);
        }
        assert!(a.l.front().is_none() && a.l.cfg.on("setupDone"), "{w}x{h}");
    }
}

#[test]
fn first_setup_can_be_skipped_and_run_again() {
    let mut a = launcher(360, 640, 0, &[("setupDone", false.into())]);
    a.l.show("setup", "");
    a.wait(1.0);
    a.press(55.0, (a.l.h - a.l.nav() - 36) as f32);
    a.wait(1.0);
    assert!(a.l.front().is_none() && a.l.cfg.on("setupDone"));
    assert!(a.l.actions().contains(&Action::Save(vec!["setupDone"])));
    a.l.show("setup", "");
    a.wait(0.8);
    assert_eq!(a.l.front(), Some("@setup"));
    assert!(!a.l.can_screenshot());
}

#[test]
fn the_drawer_searches_with_a_physical_keyboard() {
    let mut a = launcher(412, 840, 0, &[]);
    a.swipe((200.0, 610.0), (200.0, 120.0));
    a.wait(1.0);
    assert!(a.l.opened());
    assert_eq!(a.l.keys.to, Typing::Nobody);
    for key in [46, 30, 38] {
        a.l.hard_key(key, 1);
        a.l.hard_key(key, 0);
    }
    assert_eq!(a.l.query, "cal");
    assert_eq!(a.l.keys.to, Typing::Nobody);
    a.l.hard_key(1, 1);
    assert!(a.l.opened() && a.l.query.is_empty());
    for key in [50, 22, 31, 28] {
        a.l.hard_key(key, 1);
    }
    assert_eq!(a.launched(), ["music"]);
}

#[test]
fn screenshot_shortcuts_respect_the_lock_and_open_gallery() {
    let mut a = launcher(412, 840, 0, &[]);
    for state in [1, 2, 0] {
        a.l.hard_key(99, state);
    }
    assert_eq!(a.l.actions(), [Action::Screenshot]);

    a.l.power_button(true, a.t);
    a.wait(1.5);
    let choice =
        a.l.lock
            .choices
            .iter()
            .find(|(_, what)| *what == super::locker::MenuChoice::Screenshot)
            .unwrap()
            .0;
    let (x, y) = choice.middle();
    a.l.finger(Touch::Up, 0, x, y, a.t);
    assert!(!a.l.lock.menu && a.l.actions().contains(&Action::Screenshot));
    let mut original = Surface::new(a.l.w, a.l.h);
    a.l.compose(&mut original);
    let shot = crate::screen::screenshot::frame(&mut a.l);
    assert!(shot.px == original.px);

    a.l.screenshot_finished(Ok("/test/Screenshot.png".into()));
    a.wait(0.2);
    assert!(a.l.scene().iter().any(|p| p.id == Id::Level));
    a.l.open_note(super::shade::SCREENSHOT_NOTE);
    a.wait(1.0);
    assert_eq!(a.l.front(), Some("@gallery"));

    a.l.set_screen(false);
    a.l.actions();
    a.l.hard_key(210, 1);
    assert!(a.l.is_dark() && a.l.actions().is_empty());
    a.l.lock_now();
    a.l.set_screen(true);
    a.l.actions();
    a.l.hard_key(99, 1);
    assert!(a.l.actions().is_empty());
}

#[test]
fn a_real_keyboard() {
    let mut a = launcher(1280, 800, 3, &[]);
    let press = |a: &mut Hand, codes: &[u16]| {
        for &c in codes {
            a.l.hard_key(c, 1);
            a.l.hard_key(c, 0);
        }
        a.wait(0.8);
    };
    // Into a search field, with Shift and Caps Lock, which leaves digits alone.
    let (x, y) = a.l.d.search.middle();
    a.press(x, y);
    a.wait(1.5);
    a.l.hard_key(42, 1);
    press(&mut a, &[30]);
    a.l.hard_key(42, 0);
    press(&mut a, &[48, 58, 46, 3, 58, 57, 32, 14]);
    assert_eq!(a.l.query, "AbC2 ");
    // The app in front gets its keys raw, and the key with the logo goes home.
    a.l.launch("x1");
    a.l.window_ready("x1");
    a.wait(1.0);
    a.l.actions();
    press(&mut a, &[30]);
    assert_eq!(a.l.actions(), [Action::Key(30, 1), Action::Key(30, 0)]);
    press(&mut a, &[125]);
    a.wait(0.6);
    assert!(a.l.front().is_none());
    // Escape goes back, and out.
    a.l.show("notes", "");
    a.wait(1.0);
    press(&mut a, &[1]);
    assert!(a.l.front().is_none());
    a.l.lock_now();
    a.wait(0.3);
    press(&mut a, &[57]);
    assert!(!a.l.locked());
    for c in "aZ 1!\\|`~?".chars() {
        let (code, shift) = keys::key_for(c).unwrap();
        a.l.show_keys(Typing::Search);
        a.l.query.clear();
        if shift {
            a.l.hard_key(42, 1)
        }
        a.l.hard_key(code as u16, 1);
        a.l.hard_key(42, 0);
        assert_eq!(a.l.query, c.to_string());
    }
}

#[test]
fn home_and_recents_from_the_app_list() {
    let mut a = launcher(1280, 800, 60, &[]);
    for hold in [false, true] {
        a.pull((640.0, 600.0), (640.0, 150.0));
        a.wait(1.0);
        assert!(a.l.opened());
        a.l.finger(Touch::Down, 1, 640.0, 798.0, a.t);
        for i in 1..=10 {
            a.wait(0.016);
            a.l.finger(Touch::Move, 1, 640.0, 798.0 - 20.0 * i as f32, a.t);
        }
        if hold {
            a.wait(0.5);
        }
        a.l.finger(Touch::Up, 1, 640.0, 598.0, a.t);
        a.wait(1.0);
        assert!(!a.l.opened() && a.l.recents.on == hold);
    }
}

#[test]
fn an_app_goes_back_into_its_icon() {
    for (w, h) in [(412, 869), (869, 412), (1280, 800)] {
        let mut a = launcher(w, h, 3, &[]);
        let (wf, hf) = (w as f32, h as f32);
        let (x, y) = a.icon("calculator");
        a.l.launch("calculator");
        a.wait(1.0);
        let before = a.l.layers[Id::App as usize].s.px.clone();
        // A short pull that stops: it comes back, with its corners.
        a.down(wf / 2.0, hf - 2.0);
        a.to((wf / 2.0, hf - 2.0), (wf / 2.0, hf - 42.0), 0.2);
        assert!(a.l.moves() && !a.l.solid(Id::App));
        a.wait(0.1);
        a.up(wf / 2.0, hf - 42.0);
        a.wait(1.0);
        assert!(
            a.l.settled() && !a.l.moves() && a.l.layers[Id::App as usize].s.px == before,
            "{w}x{h}"
        );
        // A flick: smaller and smaller, and onto the icon.
        a.swipe((wf / 2.0, hf - 2.0), (wf / 2.0, hf * 0.6));
        let mut last = w;
        let mut end = Rect::default();
        for _ in 0..90 {
            a.wait(1.01 / 60.0);
            let Some(p) =
                a.l.scene()
                    .into_iter()
                    .find(|p| matches!(p.id, Id::App | Id::Mini))
            else {
                break;
            };
            assert!(p.to.w <= last + 1, "{p:?} after {last}");
            (last, end) = (p.to.w, p.to);
        }
        assert!(a.l.front().is_none(), "{w}x{h}");
        let (ex, ey) = end.middle();
        assert!(
            (ex - x).hypot(ey - y) < 4.0 && (end.w - a.l.d.icon).abs() < 8,
            "{end:?} for {x},{y}"
        );
    }
}

#[test]
fn along_the_pill_to_the_last_app() {
    let mut a = launcher(1280, 800, 3, &[]);
    for id in ["notes", "clock"] {
        a.l.launch(id);
        a.wait(1.0);
    }
    a.swipe((500.0, 798.0), (900.0, 790.0));
    a.wait(1.0);
    assert!(a.l.front() == Some("@notes") && a.l.settled() && !a.l.recents.on);
    // Holding the pill shows them all, and a tap only says how it works.
    a.tap(640.0, 790.0);
    a.wait(0.1);
    assert!(a.l.popped().is_some() && a.l.settled());
    a.down(640.0, 790.0);
    a.wait(0.6);
    assert!(a.l.recents.on);
}

#[test]
fn the_device_is_turned() {
    for (w, h) in [(412, 869), (1280, 800)] {
        let shape = if w < h { "hole" } else { "notch" };
        let mut a = launcher(
            w,
            h,
            40,
            &[
                ("cutout", shape.into()),
                ("cutX", 0.871.into()),
                ("cutW", 68.0.into()),
            ],
        );
        a.l.set_rotates();
        let depth = cutout::depth(&a.l.cfg, w, h);
        assert_eq!(depth > 0, shape == "notch");
        for id in ["", "calculator", "clock", "settings", "notes", "x3"] {
            if !id.is_empty() {
                a.l.launch(id);
                a.l.window_ready(id);
                a.wait(1.0);
            }
            for n in 0..4 {
                assert!(a.l.calm());
                let side = n % 2 == 1;
                let (nw, nh) = if side { (h - depth, w) } else { (w, h) };
                a.l.resize(nw, nh, n);
                assert_eq!((a.l.w, a.l.h, a.l.d.cut.is_none()), (nw, nh, side));
                // The hole of an S10+ is in the corner beside the clock then, or far away at the bottom.
                if side && depth == 0 {
                    let b = a.l.d.bar;
                    assert_eq!(
                        (b.left.0 > 34, b.right.1 == nw - 20),
                        (n == 1, true),
                        "{b:?}"
                    );
                }
                a.wait(0.5);
                let mut s = Surface::new(nw, nh);
                a.l.compose(&mut s);
                for i in 0..LAYERS {
                    a.l.layers[i].damage.clear();
                }
                let front =
                    a.l.front()
                        .map(|f| f.trim_start_matches('@').to_owned())
                        .unwrap_or_default();
                assert!(front == id || id == "settings", "{front} for {id}");
                // Everything is still where a finger finds it.
                assert!(
                    a.l.placed
                        .iter()
                        .all(|p| a.l.cell(p.1).h >= a.l.d.icon && p.1.row < a.l.d.rows as usize)
                );
            }
            a.l.home();
            a.swipe(
                (a.l.w as f32 / 2.0, a.l.h as f32 - 2.0),
                (a.l.w as f32 / 2.0, a.l.h as f32 * 0.5),
            );
            a.wait(1.5);
            a.l.home();
            a.wait(1.0);
        }
    }
}

#[test]
fn recents_from_home() {
    for (w, h) in [(412, 869), (869, 412), (1280, 800)] {
        let mut a = launcher(w, h, 10, &[]);
        a.l.launch("notes");
        a.l.window_ready("notes");
        a.wait(1.0);
        a.l.home();
        a.wait(1.5);
        let (x, dock) = (w as f32 / 2.0, a.l.d.dock.y as f32 + 4.0);
        for (from, hold) in [(h as f32 - 2.0, true), (dock, true), (dock, false)] {
            a.l.finger(Touch::Down, 1, x, from, a.t);
            for i in 1..=10 {
                a.wait(1.01 / 60.0);
                a.l.finger(Touch::Move, 1, x, from - 20.0 * i as f32, a.t);
            }
            if hold {
                a.wait(0.4);
            }
            a.l.finger(Touch::Up, 1, x, from - 200.0, a.t);
            a.wait(1.0);
            assert_eq!(
                (a.l.recents.on, a.l.opened()),
                (hold, !hold),
                "{w}x{h} from {from}"
            );
            if hold {
                assert_eq!(a.l.recents.list.len(), 1);
            }
            a.l.home();
            a.wait(1.0);
        }
        a.press(x, h as f32 - 8.0);
        a.wait(0.5);
        assert!(a.l.recents.on, "a tap on the bar");
    }
}

#[test]
fn the_dock_takes_and_gives_back_apps() {
    let mut a = launcher(1080, 2280, 6, &[]);
    a.wait(1.0);
    let before = a.l.dock();
    assert!(a.l.dock_room("x0"));
    a.l.run(Do::ToDock("x0".into()));
    a.wait(1.0);
    assert_eq!(a.l.dock().last().map(String::as_str), Some("x0"));
    assert!(a.l.actions().contains(&Action::Save(vec!["dock"])));
    assert!(!a.l.dock_room("x0"));
    a.l.run(Do::OutOfDock("x0".into()));
    a.wait(1.0);
    assert_eq!(a.l.dock(), before);
}

#[test]
fn blur_is_taken_once_for_each_opening() {
    for (w, h) in [(1280, 800), (412, 892)] {
        let mut a = launcher(w, h, 90, &[("blur", true.into())]);
        a.wait(0.2);
        let (wf, hf) = (w as f32, h as f32);
        let n = a.l.redraws;
        a.swipe((wf / 2.0, hf * 0.55), (wf / 2.0, hf * 0.1));
        a.wait(1.0);
        assert_eq!(a.l.sheet.x, hf);
        assert!(!a.l.solid(Id::Sheet), "the list lets the blur through");
        a.swipe((2.0, hf * 0.8), (2.0, hf * 0.3));
        a.wait(3.0);
        a.l.roll.to = Some(0.0);
        a.wait(1.0);
        a.swipe((2.0, hf * 0.3), (2.0, hf * 0.9));
        a.wait(1.0);
        assert_eq!(a.l.sheet.x, 0.0);
        // The home screen and its blurred copy, once, besides what moving draws without blur.
        let most = 2 * (w * h) as u64 + 2 * 28 * w as u64 + 40 * 32 * 16;
        assert!(a.l.redraws - n <= most, "{} > {most}", a.l.redraws - n);
    }
}

#[test]
fn tablet_settings_show_the_list_beside_the_page() {
    let mut a = launcher(1280, 800, 0, &[]);
    a.l.launch("settings");
    a.wait(1.);
    assert_eq!(a.l.front(), Some("@prefs"));
    let at = a.l.host_at().unwrap();
    let v = a.l.hosts.all[at].side_view;
    assert!(
        a.l.hosts.all[at].side_pic.h > v.h,
        "the list is taller than the screen, so it scrolls"
    );
    let x = v.x as f32 + v.w as f32 / 2.0;
    let (from, to) = ((v.y + v.h * 3 / 4) as f32, (v.y + v.h / 2) as f32);
    a.l.finger(Touch::Down, 1, x, from, a.t);
    for i in 1..=10 {
        a.wait(1.0 / 60.0);
        let y = from + (to - from) * i as f32 / 10.0;
        a.l.finger(Touch::Move, 1, x, y, a.t);
    }
    a.l.finger(Touch::Up, 1, x, to, a.t);
    // Let go while moving, it glides on.
    let flung = a.l.hosts.all[at].side_y;
    a.wait(1.);
    let h = &a.l.hosts.all[at];
    assert!(h.side_y > flung, "{} {flung}", h.side_y);
    // Test scene motion on a static page. About refreshes when its device probes return.
    let n = crate::launcher::settings::PAGES
        .iter()
        .position(|p| p.0 == "Gestures")
        .unwrap();
    let r = h
        .side_hits
        .iter()
        .find(|hit| matches!(hit.what, pshell_kit::pen::What::Tap((_, i)) if i == n as i64))
        .unwrap()
        .r;
    let y = (r.y + v.y) as f32 - h.side_y + r.h as f32 / 2.0;
    a.press(x, y);
    // The new page slides in from the right, and only moves to get there.
    let n = a.l.redraws;
    let put = a.l.host_list().unwrap();
    assert!(put.to.x > a.l.hosts.all[at].viewport.x, "{put:?}");
    a.wait(1.);
    assert!(a.l.redraws - n < 1000, "{}", a.l.redraws - n);
    assert_eq!(a.l.host_list().unwrap().to.x, a.l.hosts.all[at].viewport.x);
    let h = &a.l.hosts.all[at];
    assert_eq!(h.view.title, "Settings");
    assert!(
        matches!(&h.view.body[0], crate::native::Item::Text { text, .. } if text == "Gestures"),
        "the page beside it changed"
    );
    assert!(!h.view.back, "the list is there instead of a way back");
}

#[test]
fn holding_a_letter_offers_its_accents() {
    let mut a = launcher(412, 892, 0, &[]);
    // In the app list, whose search is kept only while it is open.
    a.swipe((206.0, 892.0 * 0.55), (206.0, 892.0 * 0.1));
    a.wait(1.);
    a.l.show_keys(Typing::Search);
    a.wait(1.);
    let top = a.l.h as f32 - a.l.keys.up.x;
    let at = |a: &Hand, c: char| {
        let r =
            a.l.keys
                .list
                .iter()
                .find(|k| k.1 == Key::Char(c))
                .unwrap()
                .0;
        (
            r.x as f32 + r.w as f32 / 2.0,
            top + r.y as f32 + r.h as f32 / 2.0,
        )
    };
    // A quick tap is still the letter itself.
    let (x, y) = at(&a, 'e');
    a.press(x, y);
    assert_eq!(a.l.query, "e");
    // Held, it shows é first; sliding along picks è.
    a.l.finger(Touch::Down, 0, x, y, a.t);
    a.wait(0.6);
    let boxes = a.l.keys.alts.as_ref().expect("the accents show").2.clone();
    let b = boxes[2];
    let (bx, by) = (b.x as f32 + b.w as f32 / 2.0, top + b.y as f32 + 4.0);
    a.l.finger(Touch::Move, 0, bx, by, a.t);
    a.l.finger(Touch::Up, 0, bx, by, a.t);
    a.wait(0.1);
    assert_eq!(a.l.query, "eè");
    assert!(a.l.keys.alts.is_none());
}

#[test]
fn the_keyboard_has_a_page_of_emoji() {
    let mut a = launcher(412, 892, 0, &[]);
    a.swipe((206.0, 892.0 * 0.55), (206.0, 892.0 * 0.1));
    a.wait(1.);
    a.l.show_keys(Typing::Search);
    a.wait(1.);
    let found = a.l.keys.list.iter().any(|k| k.1 == Key::Emoji);
    // Only where an emoji font is installed, as Noto Color Emoji.
    assert_eq!(found, a.l.text.has_emoji());
    if !found {
        return;
    }
    let top = a.l.h as f32 - a.l.keys.up.x;
    let tap = |a: &mut Hand, k: Key| {
        let r = a.l.keys.list.iter().find(|x| x.1 == k).unwrap().0;
        a.press(
            r.x as f32 + r.w as f32 / 2.0,
            top + r.y as f32 + r.h as f32 / 2.0,
        );
    };
    tap(&mut a, Key::Emoji);
    tap(&mut a, Key::Char('😀'));
    tap(&mut a, Key::Symbols);
    tap(&mut a, Key::Char('a'));
    assert_eq!(a.l.query, "😀a");
}

#[test]
fn the_keyboard_frost_follows_what_is_behind_it() {
    let mut a = launcher(412, 892, 0, &[("blur", true.into())]);
    a.l.launch("notes");
    a.wait(1.);
    a.l.show_keys(Typing::Native);
    a.wait(1.);
    assert!(a.l.keys_back.is_some());
    let first = a.l.frost_at;
    // The app keeps drawing under it for two seconds.
    let low = Rect::new(0, a.l.h - 50, a.l.w, 40);
    let mut taken = 0;
    let mut last = first;
    for _ in 0..120 {
        a.l.drew(Id::App, low);
        a.wait(1.0 / 60.0);
        if a.l.frost_at != last {
            (taken, last) = (taken + 1, a.l.frost_at);
        }
    }
    assert!((2..=5).contains(&taken), "{taken}");
}

#[test]
fn keyboard_layouts_and_kinds_of_emoji() {
    let mut a = launcher(412, 892, 0, &[("kbdLayout", "azerty".into())]);
    a.swipe((206.0, 892.0 * 0.55), (206.0, 892.0 * 0.1));
    a.wait(1.);
    a.l.show_keys(Typing::Search);
    a.wait(1.);
    let first: String =
        a.l.keys
            .list
            .iter()
            .filter_map(|k| match k.1 {
                Key::Char(c) => Some(c),
                _ => None,
            })
            .take(10)
            .collect();
    assert_eq!(first, "azertyuiop");
    // Holding "a" gives its number first, then its accents.
    let top = a.l.h as f32 - a.l.keys.up.x;
    let r =
        a.l.keys
            .list
            .iter()
            .find(|x| x.1 == Key::Char('a'))
            .unwrap()
            .0;
    let (x, y) = (
        r.x as f32 + r.w as f32 / 2.0,
        top + r.y as f32 + r.h as f32 / 2.0,
    );
    a.l.finger(Touch::Down, 7, x, y, a.t);
    a.wait(0.6);
    a.l.finger(Touch::Up, 7, x, y, a.t);
    a.wait(0.2);
    assert_eq!(a.l.query, "1");
    if !a.l.text.has_emoji() {
        return;
    }
    let tap = |a: &mut Hand, k: Key| {
        let r = a.l.keys.list.iter().find(|x| x.1 == k).unwrap().0;
        a.press(
            r.x as f32 + r.w as f32 / 2.0,
            top + r.y as f32 + r.h as f32 / 2.0,
        );
    };
    tap(&mut a, Key::Emoji);
    tap(&mut a, Key::Kind(2));
    tap(&mut a, Key::Char('🐶'));
    assert_eq!(a.l.query, "1🐶");
}

#[test]
fn the_status_bar_shows_what_is_chosen() {
    let mut a = launcher(412, 892, 0, &[("netSpeed", true.into())]);
    a.l.set_time("14:35", "Tuesday", "15 December");
    a.wait(0.2);
    let before = a.l.redraws;
    // The speed shown changes only when its rounded number does.
    a.l.set_speed(356_000.0);
    a.wait(0.2);
    let drawn = a.l.redraws;
    assert!(drawn > before);
    a.l.set_speed(356_100.0);
    a.wait(0.2);
    assert_eq!(a.l.redraws, drawn);
    assert_eq!(super::speed(356_000.0), ("348".into(), "KB/s".into()));
    assert_eq!(super::speed(5.5 * 1048576.0), ("5.5".into(), "MB/s".into()));
}

#[test]
fn lock_screen_shortcuts_want_a_hold() {
    let mut a = launcher(412, 892, 0, &[("lockRight", "dnd".into())]);
    a.l.lock_now();
    a.wait(1.);
    let r =
        a.l.lock
            .hits
            .iter()
            .find(|h| h.1 == super::locker::Press::Corner(1))
            .expect("the shortcut is shown")
            .0;
    let (x, y) = (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0);
    // Brushed: nothing, but a word on how.
    a.press(x, y);
    assert!(!a.l.cfg.on("dnd"));
    assert_eq!(a.l.lock.hint, "Hold to use");
    a.l.finger(Touch::Down, 3, x, y, a.t);
    a.wait(0.5);
    a.l.finger(Touch::Up, 3, x, y, a.t);
    a.wait(0.1);
    assert!(a.l.cfg.on("dnd"));
}

#[test]
fn widgets_can_be_added_moved_resized_and_restored() {
    let dir = crate::native::storage::home().join("widget-session");
    let file = dir.join("settings.json");
    std::fs::create_dir_all(&dir).unwrap();
    let make = |w, h| {
        let mut cfg = Config::load(&file);
        cfg.all.insert("blur".into(), false.into());
        Hand {
            l: Launcher::new(w, h, 1.0, cfg, crate::apps::all(false)).unwrap(),
            t: 1.0,
        }
    };
    let mut a = make(412, 840);
    let hold = |a: &mut Hand, point: (f32, f32)| {
        a.l.finger(Touch::Down, 0, point.0, point.1, a.t);
        a.wait(0.55);
        a.l.finger(Touch::Up, 0, point.0, point.1, a.t);
        a.wait(0.4);
    };
    let choose = |a: &mut Hand, choice: Do| {
        let Over::Menu(rows) = &a.l.over else {
            panic!("menu is missing")
        };
        let (r, _) = rows.iter().find(|(_, what)| *what == choice).unwrap();
        let (x, y) = r.middle();
        a.press(x + a.l.over_at.x as f32, y + a.l.over_at.y as f32);
        a.wait(0.5);
    };
    let cell = |a: &Hand, column, row| {
        let (x, y) =
            a.l.cell(Place {
                page: a.l.page_now(),
                column,
                row,
            })
            .middle();
        (x, y + a.l.d.pages.y as f32)
    };
    let wallpaper = (27.0, (a.l.d.status + 30) as f32);
    hold(&mut a, wallpaper);
    choose(&mut a, Do::WidgetPicker);
    choose(&mut a, Do::AddWidget(widgets::Kind::Clock));
    assert_eq!(a.l.widgets.layout[0].kind, widgets::Kind::Clock);
    let clock_at = cell(&a, 0, 0);
    hold(&mut a, clock_at);
    choose(&mut a, Do::EditWidget(0, widgets::EditKind::Move));
    let to = cell(&a, 1, 0);
    a.press(to.0, to.1);
    assert_eq!(a.l.widgets.layout[0].place.column, 1);
    hold(&mut a, to);
    choose(&mut a, Do::EditWidget(0, widgets::EditKind::Resize));
    let corner = cell(&a, 3, 0);
    a.press(corner.0, corner.1);
    assert_eq!(a.l.widgets.layout[0].width, 3);

    hold(&mut a, wallpaper);
    choose(&mut a, Do::WidgetPicker);
    choose(&mut a, Do::AddWidget(widgets::Kind::Agenda));
    assert_eq!(a.l.widgets.layout[1].kind, widgets::Kind::Agenda);
    let event = crate::native::agenda::Event {
        id: 1,
        title: "Dentist".into(),
        date: crate::native::agenda::now().date() + chrono::TimeDelta::days(1),
        time: None,
        minutes: 60,
        repeat: String::new(),
        remind: -1,
    };
    std::fs::create_dir_all(dir.join("apps")).unwrap();
    std::fs::write(
        dir.join("apps/calendar.json"),
        crate::native::agenda::write(&[event]),
    )
    .unwrap();
    a.l.set_time("10:30", "Thursday", "17 December");
    let agenda = a.l.widgets.layout[1];
    let (x, y) = cell(&a, agenda.place.column, agenda.place.row);
    let (_, r) = a.l.widget_hit(x, y).unwrap();
    a.press(x, (r.y + 36) as f32);
    a.wait(0.8);
    assert_eq!(a.l.front(), Some("@calendar"));
    assert_eq!(a.l.hosts.all[a.l.host_at().unwrap()].view.title, "Event");
    let saved = a.l.cfg.all["widgets"].clone();
    let portrait = a.l.widgets.layout.clone();
    for action in a.l.actions() {
        crate::act(&a.l, action, false);
    }
    drop(a);
    let mut a = make(412, 840);
    assert_eq!(a.l.widgets.layout, portrait);

    a.l.resize(840, 412, 1);
    a.wait(0.5);
    assert_eq!(a.l.cfg.all["widgets"], saved);
    for widget in &a.l.widgets.layout {
        assert!(widget.place.column + widget.width <= a.l.d.cols as usize);
        assert!(widget.place.row + widget.height <= a.l.d.rows as usize);
        assert!(!a.l.placed.iter().any(|(_, p)| widget.covers(*p)));
    }
    drop(a);
    let mut a = make(840, 412);
    a.l.resize(840, 412, 1);
    assert_eq!(a.l.cfg.all["widgets"], saved);
    a.l.resize(412, 840, 0);
    assert_eq!(a.l.widgets.layout, portrait);
    std::fs::remove_dir_all(dir).unwrap();
}
