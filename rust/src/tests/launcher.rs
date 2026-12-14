use super::*;
use std::path::Path;

struct Hand {
    l: Launcher,
    t: f64,
}

fn launcher(w: i32, h: i32, extra: usize, set: &[(&str, serde_json::Value)]) -> Hand {
    let mut c = Config::load(Path::new("/nonexistent"));
    for (k, v) in set {
        c.all.insert((*k).into(), v.clone());
    }
    let mut apps = crate::apps::all(false);
    for i in 0..extra {
        apps.push(App { id: format!("x{i}"), name: format!("{}pp {i}", (b'A' + (i % 26) as u8) as char), glyph: "apps".into(), color: Some(0x336699), ..Default::default() });
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    Hand { l: Launcher::new(w, h, 1.0, c, apps).unwrap(), t: 1.0 }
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
                assert!(a.to.clip(&b.to).empty() || self.l.carried.is_some(), "{scene:?}");
            }
            let screen = Rect::new(0, 0, self.l.w, self.l.h);
            for p in &scene {
                let b = self.l.layers[p.id as usize].s.bounds();
                assert!(!p.from.empty() && p.from.clip(&b) == p.from, "{p:?} outside {b:?}");
                if p.from.w == p.to.w {
                    assert!(p.to.clip(&screen) == p.to && p.from.h == p.to.h, "{p:?}");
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
            self.l.touch(Touch::Move, x0 + (x - x0) * k, y0 + (y - y0) * k, self.t);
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
        (c.x as f32 + c.w as f32 / 2.0, (self.l.d.pages.y + self.l.icon_top(c) + self.l.d.icon / 2) as f32)
    }
    fn launched(&mut self) -> Vec<String> {
        self.l.actions().into_iter().filter_map(|a| if let Action::Launch(a) = a { Some(a.id) } else { None }).collect()
    }
    fn two_pages(&mut self) {
        self.l.cfg.set_places(&[("notes".into(), Place { page: 1, column: 0, row: 0 })]);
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
        // Except the list's own status bar, when it arrives and when it leaves.
        assert!(a.l.redraws - n <= 2 * 28 * w as u64, "something was drawn while it only had to move");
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
    a.swipe((x, y), (x, y + 60.0));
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
    let Over::Folder(_, apps) = a.l.over.clone() else { panic!("{:?}", a.l.over) };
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
    assert_eq!((a.l.pages, a.l.cfg.place("clock").unwrap().page, a.l.page.x), (2, 1, 1280.0));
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
                    if r(5) == 0 { a.l.touch(Touch::Cancel, q.0, q.1, a.t) } else { a.up(q.0, q.1) }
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
    let same = |x: &Surface, y: &Surface, but: Rect| (0..x.px.len() as i32).filter(|i| !but.has((i % 1280) as f32, (i / 1280) as f32)).all(|i| {
        [0, 8, 16].iter().all(|s| ((x.px[i as usize] >> s & 255) as i32 - (y.px[i as usize] >> s & 255) as i32).abs() <= 3)
    });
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
