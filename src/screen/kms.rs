// SPDX-License-Identifier: AGPL-3.0-or-later
//! The real screen. Each layer of the launcher becomes a plane of the display controller where that is
//! possible; where it isn't, the processor puts them together.

use crate::draw::surface::{Rect, Surface};
use crate::launcher::{Action, Change, Id, LAYERS, Launcher, Put, Touch, Typing};
use crate::screen::screenshot;
use crate::screen::touch::{self, Event};
use crate::screen::turn::{self, Spin, Turn};
use crate::screen::wl::{News, Server};
use crate::services::system::{Device, Report};
use crate::{Options, act, apps::App, clock, config::Config};
use drm::buffer::{Buffer, DrmFourcc};
use drm::control::{
    AtomicCommitFlags as Flags, Device as _, Event as Flip, PlaneType, atomic::AtomicModeReq,
    connector, crtc, dumbbuffer::DumbBuffer, framebuffer, plane, property,
};
use drm::{ClientCapability, Device as _};
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::time::Instant;

struct Card(File);
impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl drm::Device for Card {}
impl drm::control::Device for Card {}

type Props = HashMap<String, property::Handle>;

struct Plane {
    id: plane::Handle,
    props: Props,
}

struct Picture {
    buffer: DumbBuffer,
    fb: framebuffer::Handle,
    /// The same memory, with the opacity ignored.
    solid: framebuffer::Handle,
}

struct Screen {
    card: Card,
    w: i32,
    h: i32,
    crtc: crtc::Handle,
    con: connector::Handle,
    planes: Vec<Plane>,
    /// The display controller wants colours that aren't multiplied with their opacity.
    straight: bool,
    /// Layers as planes. Off when the hardware refuses.
    layered: bool,
    pictures: [Option<Picture>; LAYERS],
    whole: Vec<Picture>,
    /// A mark for a pointer on the cursor plane: its pictures when up and pressed, which one is shown,
    /// and whether the hardware took it. Phones' touchscreens need none.
    mark: Option<([DumbBuffer; 2], Option<bool>)>,
    no_mark: bool,
    /// How the picture lies on the panel.
    turn: Turn,
    /// For turning: half the size, where the display can enlarge it.
    halves: Vec<Picture>,
    can_grow: bool,
    composite: Surface,
    front: usize,
}

fn text(e: impl std::fmt::Display) -> String {
    format!("screen: {e}")
}

impl Screen {
    fn open() -> Result<Screen, String> {
        let mut last = "no screen found".to_string();
        for i in 0..4 {
            let Ok(f) = File::options()
                .read(true)
                .write(true)
                .open(format!("/dev/dri/card{i}"))
            else {
                continue;
            };
            match Self::on(Card(f)) {
                Ok(s) => return Ok(s),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    fn on(card: Card) -> Result<Screen, String> {
        card.set_client_capability(ClientCapability::UniversalPlanes, true)
            .map_err(text)?;
        card.set_client_capability(ClientCapability::Atomic, true)
            .map_err(text)?;
        let res = card.resource_handles().map_err(text)?;
        let con = res
            .connectors()
            .iter()
            .filter_map(|c| card.get_connector(*c, false).ok())
            .find(|c| c.state() == connector::State::Connected && !c.modes().is_empty())
            .ok_or("nothing is connected")?;
        let mode = con.modes()[0];
        // Stay with the controller that shows the picture now, if there is one.
        let now = con
            .current_encoder()
            .and_then(|e| card.get_encoder(e).ok())
            .and_then(|e| e.crtc());
        let crtc = now
            .or_else(|| {
                con.encoders()
                    .iter()
                    .filter_map(|e| card.get_encoder(*e).ok())
                    .flat_map(|e| res.filter_crtcs(e.possible_crtcs()))
                    .next()
            })
            .ok_or("nothing drives this screen")?;
        let named = |card: &Card,
                     set: drm::control::PropertyValueSet|
         -> Result<HashMap<String, (property::Handle, u64)>, String> {
            Ok(set
                .iter()
                .filter_map(|(&id, &v)| {
                    Some((
                        card.get_property(id).ok()?.name().to_str().ok()?.to_owned(),
                        (id, v),
                    ))
                })
                .collect())
        };
        let driver = card
            .get_driver()
            .map(|d| d.name().to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut planes = vec![];
        for id in card.plane_handles().map_err(text)? {
            let info = card.get_plane(id).map_err(text)?;
            if !res.filter_crtcs(info.possible_crtcs()).contains(&crtc) {
                continue;
            }
            let p = named(&card, card.get_properties(id).map_err(text)?)?;
            let kind = p.get("type").map_or(0, |t| t.1);
            // Real cursor planes are small. On the first Tegras the third ordinary plane only has that name.
            if kind != PlaneType::Cursor as u32 as u64 || driver == "tegra" {
                planes.push((
                    kind != PlaneType::Primary as u32 as u64,
                    Plane {
                        id,
                        props: p.into_iter().map(|(k, v)| (k, v.0)).collect(),
                    },
                ));
            }
        }
        planes.sort_by_key(|p| p.0);
        let planes: Vec<Plane> = planes.into_iter().map(|p| p.1).collect();
        if planes.is_empty() {
            return Err("the screen has no planes".into());
        }
        let (w, h) = (mode.size().0 as i32, mode.size().1 as i32);
        let layered = planes.len() >= 3 && std::env::var_os("PSHELL_NO_PLANES").is_none();
        let mut s = Screen {
            w,
            h,
            crtc,
            con: con.handle(),
            planes,
            straight: driver == "tegra",
            layered,
            card,
            pictures: Default::default(),
            mark: None,
            no_mark: driver == "tegra",
            whole: vec![],
            turn: Turn {
                n: 0,
                on: Rect::new(0, 0, w, h),
            },
            halves: vec![],
            can_grow: layered,
            composite: Surface::default(),
            front: 0,
        };
        let first = s.picture(w, h, true)?;
        s.whole.push(first);
        // Light the screen with an empty picture; everything after this only changes planes.
        let mut r = AtomicModeReq::new();
        let cp = named(&s.card, s.card.get_properties(con.handle()).map_err(text)?)?;
        let rp = named(&s.card, s.card.get_properties(crtc).map_err(text)?)?;
        let blob = s.card.create_property_blob(&mode).map_err(text)?;
        r.add_property(
            con.handle(),
            cp.get("CRTC_ID").ok_or("no CRTC_ID")?.0,
            property::Value::CRTC(Some(crtc)),
        );
        r.add_property(crtc, rp.get("MODE_ID").ok_or("no MODE_ID")?.0, blob);
        r.add_property(
            crtc,
            rp.get("ACTIVE").ok_or("no ACTIVE")?.0,
            property::Value::Boolean(true),
        );
        let all = Rect::new(0, 0, w, h);
        s.plane(&mut r, 0, Some((s.whole[0].fb, all, all)))?;
        for i in 1..s.planes.len() {
            s.plane(&mut r, i, None)?;
        }
        s.card
            .atomic_commit(Flags::ALLOW_MODESET, r)
            .map_err(|e| format!("can't take over the screen: {e}"))?;
        eprintln!(
            "{driver} {w}x{h}, {} planes, {}",
            s.planes.len(),
            if s.layered {
                "layers in hardware"
            } else {
                "layers put together by the processor"
            }
        );
        Ok(s)
    }

    /// The backlight, where there is one. Other screens are told to show nothing.
    fn light(&self, on: bool) {
        let mut any = false;
        for e in std::fs::read_dir("/sys/class/backlight")
            .into_iter()
            .flatten()
            .flatten()
        {
            any |= std::fs::write(e.path().join("bl_power"), if on { "0" } else { "4" }).is_ok();
        }
        if !any {
            let Ok(props) = self.card.get_properties(self.con) else {
                return;
            };
            for (&id, _) in props.iter() {
                if self
                    .card
                    .get_property(id)
                    .is_ok_and(|p| p.name().to_bytes() == b"DPMS")
                    && let Err(e) = self.card.set_property(self.con, id, if on { 0 } else { 3 })
                {
                    eprintln!(
                        "the screen doesn't turn {}: {e}",
                        if on { "on" } else { "off" }
                    );
                }
            }
        }
    }

    // The old cursor calls leave the cursor plane out of every atomic commit, which is what is wanted.
    #[allow(deprecated)]
    /// Shows where a mouse points: a ring, filled while pressed. On the cursor plane, which needs no
    /// layer of the shell's own and no redrawing.
    fn pointer(&mut self, x: f32, y: f32, down: bool) {
        const SIZE: i32 = 64;
        if self.no_mark {
            return;
        }
        if self.mark.is_none() {
            let make = |pressed: bool| -> io::Result<DumbBuffer> {
                let mut b = self.card.create_dumb_buffer(
                    (SIZE as u32, SIZE as u32),
                    DrmFourcc::Argb8888,
                    32,
                )?;
                let mut s = Surface::new(SIZE, SIZE);
                let c = SIZE / 2;
                let ring = |s: &mut Surface, r: i32, rgb: u32| {
                    s.round(Rect::new(c - r, c - r, 2 * r, 2 * r), r as f32, rgb)
                };
                if pressed {
                    ring(&mut s, 17, 0x5000_0000);
                    ring(&mut s, 15, 0xb0ff_ffff);
                } else {
                    ring(&mut s, 11, 0xa000_0000);
                    ring(&mut s, 9, 0xffff_ffff);
                    ring(&mut s, 6, 0xa000_0000);
                    ring(&mut s, 5, 0);
                }
                let pitch = b.pitch() as usize;
                let mut map = self.card.map_dumb_buffer(&mut b)?;
                for y in 0..SIZE as usize {
                    for x in 0..SIZE as usize {
                        let p = s.px[y * SIZE as usize + x].to_le_bytes();
                        map[y * pitch + x * 4..][..4].copy_from_slice(&p);
                    }
                }
                drop(map);
                Ok(b)
            };
            match make(false).and_then(|a| Ok([a, make(true)?])) {
                Ok(m) => self.mark = Some((m, None)),
                Err(_) => {
                    self.no_mark = true;
                    return;
                }
            }
        }
        let crtc = self.crtc;
        let Some((pics, shown)) = &mut self.mark else {
            return;
        };
        if *shown != Some(down) {
            let half = SIZE / 2;
            if self
                .card
                .set_cursor2(crtc, Some(&pics[down as usize]), (half, half))
                .is_err()
            {
                self.no_mark = true;
                return;
            }
            *shown = Some(down);
        }
        let _ = self
            .card
            .move_cursor(crtc, (x as i32 - SIZE / 2, y as i32 - SIZE / 2));
    }

    fn picture(&self, w: i32, h: i32, only_solid: bool) -> Result<Picture, String> {
        let buffer = self
            .card
            .create_dumb_buffer((w as u32, h as u32), DrmFourcc::Argb8888, 32)
            .map_err(|e| format!("no memory for a {w}x{h} layer: {e}"))?;
        let solid = self.card.add_framebuffer(&buffer, 24, 32).map_err(text)?;
        let fb = if only_solid {
            solid
        } else {
            self.card.add_framebuffer(&buffer, 32, 32).map_err(text)?
        };
        Ok(Picture { buffer, fb, solid })
    }

    fn plane(
        &self,
        r: &mut AtomicModeReq,
        i: usize,
        show: Option<(framebuffer::Handle, Rect, Rect)>,
    ) -> Result<(), String> {
        let p = &self.planes[i];
        let mut set = |k: &str, v: property::Value<'static>| {
            p.props
                .get(k)
                .map(|id| r.add_property(p.id, *id, v))
                .ok_or(format!("the screen has no {k}"))
        };
        let Some((fb, from, to)) = show else {
            set("FB_ID", property::Value::Framebuffer(None))?;
            return set("CRTC_ID", property::Value::CRTC(None));
        };
        let u = property::Value::UnsignedRange;
        set("FB_ID", property::Value::Framebuffer(Some(fb)))?;
        set("CRTC_ID", property::Value::CRTC(Some(self.crtc)))?;
        for (k, v) in [
            ("SRC_X", from.x),
            ("SRC_Y", from.y),
            ("SRC_W", from.w),
            ("SRC_H", from.h),
        ] {
            set(k, u((v as u64) << 16))?;
        }
        for (k, v) in [("CRTC_X", to.x), ("CRTC_Y", to.y)] {
            set(k, property::Value::SignedRange(v as i64))?;
        }
        for (k, v) in [("CRTC_W", to.w), ("CRTC_H", to.h)] {
            set(k, u(v as u64))?;
        }
        Ok(())
    }

    /// The part of the panel to use for a turn. Beside a camera nothing is drawn.
    fn turned(&self, n: u8, cfg: &crate::config::Settings) -> Turn {
        let d = if n % 2 == 1 {
            crate::launcher::cutout::depth(cfg, self.w, self.h)
        } else {
            0
        };
        Turn {
            n,
            on: Rect::new(0, d, self.w, self.h - d),
        }
    }

    /// Shows one moment of turning.
    fn spin(&mut self, s: &Spin) -> io::Result<()> {
        let bad = |e: String| io::Error::other(e);
        let all = Rect::new(0, 0, self.w, self.h);
        loop {
            let (w, h) = if self.can_grow {
                (self.w / 2, self.h / 2)
            } else {
                (self.w, self.h)
            };
            while self.halves.len() < 2 {
                let p = self.picture(w, h, true).map_err(bad)?;
                self.halves.push(p);
            }
            self.front ^= 1;
            if (self.composite.w, self.composite.h) != (w, h) {
                self.composite = Surface::new(w, h);
            }
            s.draw(&mut self.composite, (self.w, self.h));
            copy(
                &self.card,
                &mut self.halves[self.front],
                &self.composite,
                Rect::new(0, 0, w, h),
                false,
                None,
            )?;
            let mut r = AtomicModeReq::new();
            self.plane(
                &mut r,
                0,
                Some((self.halves[self.front].fb, Rect::new(0, 0, w, h), all)),
            )
            .map_err(bad)?;
            for i in 1..self.planes.len() {
                self.plane(&mut r, i, None).map_err(bad)?;
            }
            match self
                .card
                .atomic_commit(Flags::NONBLOCK | Flags::PAGE_FLIP_EVENT, r)
            {
                Err(e) if e.raw_os_error() != Some(libc::EBUSY) && self.can_grow => {
                    self.can_grow = false;
                    self.forget_halves().map_err(bad)?;
                }
                r => return r,
            }
        }
    }
    fn forget_halves(&mut self) -> Result<(), String> {
        for p in std::mem::take(&mut self.halves) {
            self.card.destroy_framebuffer(p.fb).map_err(text)?;
            self.card.destroy_dumb_buffer(p.buffer).map_err(text)?;
        }
        Ok(())
    }

    /// Copies what changed of a layer into the memory the display reads.
    fn upload(&mut self, l: &mut Launcher, i: usize) -> Result<(), String> {
        let layer = &mut l.layers[i];
        let t = self.turn;
        let (w, h) = if t.n % 2 == 0 {
            (layer.s.w, layer.s.h)
        } else {
            (layer.s.h, layer.s.w)
        };
        let size = (w as u32, h as u32);
        if self.pictures[i]
            .as_ref()
            .is_some_and(|p| p.buffer.size() != size)
        {
            // Not freed while it may still be on the screen: the kernel keeps it until then.
            if let Some(p) = self.pictures[i].take() {
                if p.solid != p.fb {
                    self.card.destroy_framebuffer(p.solid).map_err(text)?;
                }
                self.card.destroy_framebuffer(p.fb).map_err(text)?;
                self.card.destroy_dumb_buffer(p.buffer).map_err(text)?;
            }
        }
        if self.pictures[i].is_none() {
            self.pictures[i] = Some(self.picture(w, h, false)?);
            layer.damage = vec![layer.s.bounds()];
        }
        let Some(p) = self.pictures[i].as_mut() else {
            return Ok(());
        };
        for r in std::mem::take(&mut layer.damage) {
            copy(
                &self.card,
                p,
                &layer.s,
                r,
                self.straight && !layer.opaque,
                Some(t),
            )
            .map_err(text)?;
        }
        Ok(())
    }

    fn show(&mut self, l: &mut Launcher) -> io::Result<()> {
        let scene = l.scene();
        let flags = Flags::NONBLOCK | Flags::PAGE_FLIP_EVENT;
        let bad = |e: String| io::Error::other(e);
        if self.layered {
            for p in &scene {
                self.upload(l, p.id as usize).map_err(bad)?;
            }
            let r = self.request(l, &scene).map_err(bad)?;
            match self.card.atomic_commit(flags, r) {
                Err(e) if e.raw_os_error() == Some(libc::EBUSY) => return Err(e),
                // Some displays can't shrink a layer. Then only this is the processor's work.
                Err(_)
                    if scene
                        .iter()
                        .any(|p| (p.from.w, p.from.h) != (p.to.w, p.to.h)) => {}
                Err(e) => {
                    eprintln!(
                        "the display refused {scene:?}: {e}. The processor puts the layers together from now on."
                    );
                    self.layered = false;
                }
                Ok(()) => return Ok(()),
            }
        }
        // Allocate the second scanout buffer only when we actually need software composition.
        if self.whole.len() == 1 {
            let next = self.picture(self.w, self.h, true).map_err(bad)?;
            self.whole.push(next);
        }
        self.front ^= 1;
        let panel = Rect::new(0, 0, self.w, self.h);
        let (w, h) = self.turn.size();
        let all = Rect::new(0, 0, w, h);
        let t = Some(self.turn);
        if let [p] = scene.as_slice()
            && p.id == Id::App
            && p.from == all
            && p.to == all
        {
            copy(
                &self.card,
                &mut self.whole[self.front],
                &l.layers[Id::App as usize].s,
                all,
                false,
                t,
            )?;
        } else {
            if (self.composite.w, self.composite.h) != (w, h) {
                self.composite = Surface::new(w, h);
            }
            l.compose_scene(&mut self.composite, &scene);
            copy(
                &self.card,
                &mut self.whole[self.front],
                &self.composite,
                all,
                false,
                t,
            )?;
        }
        // Software composition always consumes the complete scene.
        if !self.layered {
            for layer in &mut l.layers {
                layer.damage.clear();
            }
        }
        let mut r = AtomicModeReq::new();
        self.plane(&mut r, 0, Some((self.whole[self.front].fb, panel, panel)))
            .map_err(bad)?;
        for i in 1..self.planes.len() {
            self.plane(&mut r, i, None).map_err(bad)?;
        }
        self.card.atomic_commit(flags, r)
    }

    fn request(&self, l: &Launcher, scene: &[Put]) -> Result<AtomicModeReq, String> {
        let mut r = AtomicModeReq::new();
        for i in 0..self.planes.len() {
            let show = scene.get(i).and_then(|p| {
                self.pictures[p.id as usize].as_ref().map(|i| {
                    let s = &l.layers[p.id as usize].s;
                    (
                        if l.solid(p.id) { i.solid } else { i.fb },
                        self.turn.inside(p.from, s.w, s.h),
                        self.turn.place(p.to),
                    )
                })
            });
            self.plane(&mut r, i, show)?;
        }
        Ok(r)
    }
}

/// With a turn, the picture is turned on the way. One that is as large as the screen then goes to its place there.
fn copy(
    card: &Card,
    p: &mut Picture,
    s: &Surface,
    r: Rect,
    straight: bool,
    t: Option<Turn>,
) -> io::Result<()> {
    let pitch = p.buffer.pitch() as usize;
    let size = p.buffer.size();
    let mut map = card.map_dumb_buffer(&mut p.buffer)?;
    if let Some(t) = t.filter(|t| t.n > 0) {
        // Only the picture of the whole screen can be larger than what goes onto it.
        let own = if t.n % 2 == 0 {
            (s.w as u32, s.h as u32)
        } else {
            (s.h as u32, s.w as u32)
        };
        let (dx, dy) = if own == size {
            (0, 0)
        } else {
            (t.on.x, t.on.y)
        };
        turn::turned(s, r, t, |x, y, px| {
            let at = (y + dy) as usize * pitch + (x + dx) as usize * 4;
            for (o, c) in map[at..at + px.len() * 4]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(px)
            {
                *o = (if straight { unmultiplied(*c) } else { *c }).to_le_bytes();
            }
        });
        return Ok(());
    }
    // The opaque app layer is already in scanout format. Avoid a scratch row
    // and a second copy for every row of every client frame.
    if cfg!(target_endian = "little") && !straight {
        let src: &[u8] = bytemuck::cast_slice(&s.px);
        let stride = s.w as usize * 4;
        let len = r.w as usize * 4;
        if len == stride && stride == pitch {
            let start = r.y as usize * stride;
            let end = start + r.h as usize * stride;
            map[start..end].copy_from_slice(&src[start..end]);
        } else {
            for y in r.y as usize..(r.y + r.h) as usize {
                let x = r.x as usize * 4;
                let (from, to) = (y * stride + x, y * pitch + x);
                map[to..to + len].copy_from_slice(&src[from..from + len]);
            }
        }
        return Ok(());
    }
    let mut line = vec![0u8; r.w as usize * 4];
    for y in r.y..r.y + r.h {
        let i = (y * s.w + r.x) as usize;
        for (o, &c) in line
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(&s.px[i..i + r.w as usize])
        {
            *o = (if straight { unmultiplied(c) } else { c }).to_le_bytes();
        }
        let at = y as usize * pitch + r.x as usize * 4;
        map[at..at + line.len()].copy_from_slice(&line);
    }
    Ok(())
}

fn unmultiplied(c: u32) -> u32 {
    let a = c >> 24;
    if a == 0 || a == 255 {
        return c;
    }
    let up = |s: u32| ((c >> s & 255) * 255 / a).min(255) << s;
    a << 24 | up(16) | up(8) | up(0)
}

fn battery() -> Option<(u8, bool)> {
    for e in std::fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let read = |f: &str| {
            std::fs::read_to_string(e.path().join(f))
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        if read("type") == "Battery" && read("scope") != "Device" {
            return Some((read("capacity").parse().ok()?, read("status") == "Charging"));
        }
    }
    None
}

/// Whether a wireless card is connected.
/// What the Music app plays, for the shade, while it has a song.
fn ours() -> Option<crate::launcher::Media> {
    use crate::services::player;
    if !player::started() {
        return None;
    }
    let s = player::state();
    let song = s.song()?;
    Some(crate::launcher::Media {
        title: song.title.clone(),
        artist: song.artist.clone(),
        playing: s.playing,
        art: None,
    })
}

/// Bytes gone in and out of every network but the loopback, since the start.
fn net_bytes() -> u64 {
    std::fs::read_to_string("/proc/net/dev")
        .unwrap_or_default()
        .lines()
        .skip(2)
        .filter_map(|l| l.split_once(':'))
        .filter(|(name, _)| name.trim() != "lo")
        .map(|(_, n)| {
            let n: Vec<u64> = n
                .split_whitespace()
                .filter_map(|x| x.parse().ok())
                .collect();
            n.first().copied().unwrap_or(0) + n.get(8).copied().unwrap_or(0)
        })
        .sum()
}

fn wifi() -> bool {
    let read = |p: std::path::PathBuf| std::fs::read_to_string(p).unwrap_or_default();
    std::fs::read_dir("/sys/class/net")
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            read(e.path().join("uevent")).contains("DEVTYPE=wlan")
                && read(e.path().join("operstate")).trim() == "up"
        })
}

/// A hand that shows everything once, to measure the frames.
struct Demo {
    steps: Vec<(f64, Touch, f32, f32)>,
    next: usize,
}

impl Demo {
    fn new(w: f32, h: f32) -> Demo {
        let mut steps = vec![];
        let mut t = 1.0;
        let mut swipe = |a: (f32, f32), b: (f32, f32), secs: f64, rest: f64| {
            steps.push((t, Touch::Down, a.0 * w, a.1 * h));
            let n = (secs * 80.0) as i32;
            for i in 1..=n {
                let k = i as f32 / n as f32;
                steps.push((
                    t + secs * k as f64,
                    Touch::Move,
                    (a.0 + (b.0 - a.0) * k) * w,
                    (a.1 + (b.1 - a.1) * k) * h,
                ));
            }
            steps.push((t + secs, Touch::Up, b.0 * w, b.1 * h));
            t += secs + rest;
        };
        for _ in 0..3 {
            swipe((0.55, 0.6), (0.55, 0.15), 0.25, 1.0); // the app list
            swipe((0.01, 0.8), (0.01, 0.35), 0.2, 1.5); // scroll
            swipe((0.01, 0.35), (0.01, 0.9), 0.15, 1.5);
            swipe((0.4, 0.04), (0.4, 0.7), 0.25, 1.0); // and down again
            swipe((0.8, 0.4), (0.3, 0.4), 0.2, 1.0); // pages
            swipe((0.3, 0.4), (0.8, 0.4), 0.2, 1.0);
            swipe((0.6, 0.4), (0.6, 0.4), 0.7, 0.8); // a menu
            swipe((0.02, 0.5), (0.02, 0.5), 0.05, 0.6);
        }
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        Demo { steps, next: 0 }
    }
}

static SHOT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
extern "C" fn shot(_: libc::c_int) {
    SHOT.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// What the desktop decided about windows and the mouse, done on the server.
fn desk_do(apps: &mut Option<Server>, acts: Vec<crate::launcher::Mouse>) {
    use crate::launcher::Mouse;
    let Some(a) = apps else { return };
    for m in acts {
        match m {
            Mouse::Raise(t) => a.s.raise(t),
            Mouse::Min(t) => a.s.minimize(t),
            Mouse::Max(t) => a.s.toggle_max(t),
            Mouse::Close(t) => a.s.close_task(t),
            Mouse::Place(t, r) => a.s.place_task(t, r),
            Mouse::Point(x, y) => a.s.pointer_to(x, y),
            Mouse::Away => a.s.pointer_away(),
            Mouse::Button(c, d) => a.s.pointer_button(c, d),
            Mouse::Wheel(d, r) => a.s.pointer_wheel(d, r),
        }
    }
}

pub fn run(o: &Options, cfg: Config, apps: Vec<App>) -> Result<(), String> {
    let mut screen = Screen::open()?;
    let scale = o.display_scale(screen.w, screen.h);
    let mut l = Launcher::new(screen.w, screen.h, scale, cfg, apps)?;
    // Windows, a taskbar and a mouse, for big screens.
    let desktop = !o.greeter && (o.desktop || l.cfg.on("desktop"));
    if desktop {
        l.set_desktop(true);
    }
    if o.greeter {
        l.greet(crate::users::people::everyone());
    } else if !o.dry {
        crate::apps::theming::follow(&l.cfg);
        if let Err(e) = crate::apps::terminal::configure(&l.cfg, l.theme()) {
            eprintln!("terminal settings: {e}");
        }
    }
    l.lock_at_start();
    let holding = std::sync::Arc::new(std::sync::atomic::AtomicU8::new(u8::MAX));
    let held = holding.clone();
    let follows = turn::watch(move |n| held.store(n, std::sync::atomic::Ordering::Relaxed));
    if follows.is_some() {
        l.set_rotates();
        // As it was left, until the sensor says more.
        let n = (l.cfg.num("turned") as u8).min(3);
        if n > 0 {
            screen.turn = screen.turned(n, &l.cfg);
            let (w, h) = screen.turn.size();
            l.resize(w, h, n);
        }
    }
    let mut spin: Option<Spin> = None;
    let mut spins = vec![];
    let mut hands = touch::devices();
    let mut device = Device::new().map_err(|e| e.to_string())?;
    if !o.open_settings || !l.open_settings() {
        device.change(Change::Refresh);
    }
    if !o.greeter && !o.open_settings && !desktop && !l.cfg.on("setupDone") && !o.skip_setup {
        l.show("setup", "");
    }
    // Nobody is logged in yet at the login screen, so nothing opens there.
    let mut apps = if o.greeter {
        None
    } else {
        Server::new(l.w, l.h, scale, l.app_area())
            .inspect_err(|e| eprintln!("apps can't open: {e}"))
            .ok()
    };
    if desktop && let Some(a) = &mut apps {
        a.s.set_desktop(true, l.desk_bar());
    }
    let file = o.state.join("settings.json");
    let written = || std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    let mut saved = written();
    let mut drawn = 0.0;
    let start = Instant::now();
    let now = || start.elapsed().as_secs_f64() + 1.0;
    let mut demo = o.demo.then(|| Demo::new(screen.w as f32, screen.h as f32));
    let (mut waiting, mut last, mut dirty) = (false, now(), true);
    let (mut minute, mut slow) = (0.0, 0.0);
    let mut net: Option<(u64, f64)> = None;
    // What other players say over MPRIS; the Music app's own player comes first.
    let mut mpris: Option<crate::launcher::Media> = None;
    let mut events = vec![];
    let mut mouse_down = false;
    let talk = std::env::var_os("PSHELL_TALK").is_some();
    // For the demo: the number of the screen's refresh at every frame while something moved.
    let (mut seen, mut steps, mut moving): (Option<u32>, Vec<u32>, bool) = (None, vec![], false);
    let mut work = vec![];
    type Shot = std::thread::JoinHandle<io::Result<std::path::PathBuf>>;
    let (mut take_shot, mut debug_shot) = (false, false);
    let mut saving: Option<(bool, Shot)> = None;
    // SIGUSR1 keeps the developer preview path in the session runtime folder.
    // SAFETY: the handler only sets a flag.
    unsafe { libc::signal(libc::SIGUSR1, shot as *const () as libc::sighandler_t) };
    loop {
        let t = now();
        debug_shot |= SHOT.swap(false, std::sync::atomic::Ordering::Relaxed);
        if saving.as_ref().is_some_and(|(_, work)| work.is_finished()) {
            let (debug, work) = saving.take().unwrap();
            let result = work
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("screenshot worker stopped")));
            if debug {
                if let Err(e) = result {
                    eprintln!("screenshot: {e}");
                }
            } else {
                l.screenshot_finished(result);
                dirty = true;
            }
        }
        if t >= minute {
            let (time, day, date) = clock(l.cfg.on("clock24"), l.cfg.on("clockSeconds"));
            l.set_time(&time, &day, &date);
            if t >= slow {
                if std::env::var_os("PSHELL_STILL").is_none() {
                    l.set_status(battery(), wifi());
                }
                slow = t + 10.0;
            }
            if written() != saved {
                // The Settings app changed something.
                saved = written();
                let new = Config::load(&file);
                let repaint = l.cfg.redraw_needed(&new);
                l.cfg = new;
                let want = !o.greeter && (o.desktop || l.cfg.on("desktop"));
                if want != l.desktop() {
                    l.set_desktop(want);
                    if let Some(a) = &mut apps {
                        a.s.set_desktop(want, l.desk_bar());
                        a.s.set_area(l.app_area());
                    }
                }
                if repaint {
                    l.reload();
                    if let Some(a) = &mut apps {
                        a.s.all_again();
                    }
                }
            }
            if crate::services::player::started() {
                l.set_media(ours().or_else(|| mpris.clone()));
            }
            if l.cfg.on("netSpeed") {
                let now = net_bytes();
                if let Some((was, at)) = net.replace((now, t)) {
                    l.set_speed(now.saturating_sub(was) as f64 / (t - at).max(0.5));
                }
            } else {
                net = None;
            }
            minute = t + 1.;
        }
        if o.seconds.is_some_and(|s| t - 1.0 > s)
            || demo
                .as_ref()
                .is_some_and(|d| d.next >= d.steps.len() && !moving)
        {
            break;
        }
        if let Some(on) = &follows {
            use std::sync::atomic::Ordering::Relaxed;
            on.store(l.cfg.on("autoRotate") && !l.is_dark(), Relaxed);
            let n = holding.load(Relaxed);
            if n < 4 && l.cfg.on("autoRotate") && spin.is_none() && !waiting && l.calm() {
                holding.store(u8::MAX, Relaxed);
                // Nobody holds a phone upside down, and its camera would be in the way.
                let n = if n == 2 && l.cfg.str("cutout") != "none" && screen.h > screen.w {
                    screen.turn.n
                } else {
                    n
                };
                if n != screen.turn.n {
                    let (from, to) = (screen.turn, screen.turned(n, &l.cfg));
                    let mut old = Surface::new(l.w, l.h);
                    l.compose(&mut old);
                    let (w, h) = to.size();
                    l.resize(w, h, n);
                    screen.turn = to;
                    for layer in &mut l.layers {
                        let b = layer.s.bounds();
                        layer.touch(b);
                    }
                    if let Some(a) = &mut apps {
                        a.s.set_size(w, h);
                    }
                    let mut new = Surface::new(w, h);
                    l.compose(&mut new);
                    if !l.is_dark() {
                        spin = Some(Spin::new(&old, &new, from, to));
                    }
                    if talk {
                        eprintln!("{t:.2} turned to {n} in {:.0} ms", (now() - t) * 1000.0);
                    }
                    l.cfg.all.insert("turned".into(), n.into());
                    (last, dirty) = (now(), true);
                }
            }
        }
        for e in events.drain(..) {
            match e {
                Event::Touch(..) if spin.is_some() => {}
                // On the desktop, a finger or a virtual machine's pointer is a mouse with one button.
                Event::Touch(what, _, x, y) if l.desktop() && !l.desk_native() => {
                    let (x, y) = screen.turn.touch(x, y);
                    let mut acts = l.desk_move(x, y);
                    match what {
                        Touch::Down => acts.extend(l.desk_button(crate::launcher::LEFT, true)),
                        Touch::Up | Touch::Cancel => {
                            acts.extend(l.desk_button(crate::launcher::LEFT, false))
                        }
                        Touch::Move => {}
                    }
                    desk_do(&mut apps, acts);
                }
                // One of the shell's own apps is open: the mouse is a finger, and a ring shows where.
                Event::Move(dx, dy) if l.desk_native() => {
                    let (x, y) = l.desk_step(dx, dy);
                    screen.pointer(x, y, mouse_down);
                    if mouse_down {
                        l.finger(Touch::Move, 0, x, y, t);
                    }
                }
                Event::Click(code, down) if l.desk_native() => {
                    if code == 0x110 {
                        let (x, y) = l.desk_cursor();
                        mouse_down = down;
                        screen.pointer(x, y, down);
                        l.finger(if down { Touch::Down } else { Touch::Up }, 0, x, y, t);
                    }
                }
                Event::Wheel(..) if l.desk_native() => continue,
                Event::Move(dx, dy) if l.desktop() => {
                    let acts = l.desk_moved_by(dx, dy);
                    desk_do(&mut apps, acts);
                }
                Event::Click(code, down) if l.desktop() => {
                    let acts = l.desk_button(code as u32, down);
                    desk_do(&mut apps, acts);
                }
                Event::Wheel(down, right) if l.desktop() => {
                    let acts = l.desk_wheel(down, right);
                    desk_do(&mut apps, acts);
                }
                Event::Move(..) | Event::Click(..) | Event::Wheel(..) => continue,
                Event::Pointer(..) if l.desktop() => continue,
                Event::Touch(what, id, x, y) => {
                    let (x, y) = screen.turn.touch(x, y);
                    if talk && what != Touch::Move {
                        eprintln!("{t:.2} {what:?} {id} {x:.0},{y:.0} {}", l.state());
                    }
                    l.finger(what, id, x, y, t);
                }
                Event::Volume(by) => l.volume_button(by, t),
                Event::Key(code, v) => l.hard_key(code, v),
                Event::Power(down) => l.power_button(down, t),
                Event::Pointer(x, y, down) => {
                    screen.pointer(x, y, down);
                    continue;
                }
            }
            dirty = true;
        }
        if let Some(d) = &mut demo {
            while let Some(&(at, what, x, y)) = d.steps.get(d.next).filter(|s| s.0 <= t) {
                l.touch(what, x, y, at.max(1.0));
                (d.next, dirty) = (d.next + 1, true);
            }
        }
        for a in l.actions() {
            match (a, &mut apps) {
                (Action::Launch(a), Some(s)) => {
                    if let Err(e) = s.open(&a) {
                        eprintln!("{}: {e}", a.argv[0]);
                        l.window_gone(&a.id);
                    }
                }
                (Action::Launch(a), None) => l.window_gone(&a.id),
                (Action::Finger(what, id, x, y), Some(s)) => s.s.finger(what, id, x, y),
                (Action::Type(k), Some(s)) => s.s.typed(k),
                (Action::Key(code, v), Some(s)) => s.s.hard_key(code, v),
                (Action::Back, Some(s)) => s.s.back(),
                (Action::Home, Some(s)) => s.s.go_home(),
                (Action::Change(c), _) => device.change(c),
                (Action::Open(p), _) => crate::services::system::open_file(&p),
                (Action::Run(a), _) => crate::services::system::start(&a),
                (Action::Close(id), Some(s)) => s.s.close_app(&id),
                (Action::Sound(e, loud), _) => drop(
                    device
                        .sounds
                        .send(crate::services::sounds::Ask::Play(e, loud)),
                ),
                (Action::Quiet(e), _) => {
                    drop(device.sounds.send(crate::services::sounds::Ask::Stop(e)))
                }
                (Action::Play(what), _) if ours().is_some() => {
                    use crate::services::player;
                    let s = player::state();
                    match what {
                        "PlayPause" => player::pause(s.playing),
                        "Next" => player::skip(1),
                        _ if s.pos > 3.0 => player::seek(0.0),
                        _ => player::skip(-1),
                    }
                }
                (Action::Play(what), _) => {
                    if let Some(p) = device.players.clone() {
                        std::thread::spawn(move || p.act(what));
                    }
                }
                (Action::Scan(on), _) => device.scan(on),
                (Action::Screen(on), _) => screen.light(on),
                // Whoever started the session shows the login screen again.
                (Action::Leave(crate::launcher::Leave::Out), _) => return Ok(()),
                (Action::Leave(w), _) => crate::services::system::leave(w),
                (Action::Phone(o), _) => drop(device.phone.send(o)),
                (Action::Screenshot, _) => take_shot = true,
                (Action::NoteOpen(n), _) => device.note(n, true),
                (Action::NoteGone(n), _) => device.note(n, false),
                (a @ Action::Save(_), _) => {
                    if !o.greeter && !o.dry {
                        if let Err(e) = crate::apps::terminal::configure(&l.cfg, l.theme()) {
                            eprintln!("terminal settings: {e}");
                        }
                        crate::apps::theming::follow(&l.cfg);
                    }
                    crate::draw::motion::set_scale(l.cfg.num("animScale"));
                    act(&l, a, o.dry);
                    saved = written();
                }
                _ => {}
            }
        }
        for r in device.reports.try_iter() {
            match r {
                Report::System(mut s) => {
                    s.brightness = device.brightness();
                    l.set_system(s);
                }
                Report::Note(n) => l.note(n),
                Report::Phone(h) => l.hear(h),
                Report::Media(m) => {
                    mpris = m;
                    l.set_media(ours().or_else(|| mpris.clone()));
                }
                Report::Finger(v) => l.finger_said(v),
                Report::CanSleep(c) => l.set_can_sleep(c),
                Report::Sleeps(going, button) => l.sleeps(going, button),
                Report::NoteGone(n) => l.note_gone(n),
            }
        }
        if let Some(s) = &mut apps {
            for n in s.s.news() {
                if talk {
                    eprintln!("{t:.2} {n:?}");
                }
                // On the desktop the windows are drawn by the server, and the keys are a real keyboard's.
                if l.desktop() {
                    continue;
                }
                match n {
                    News::Ready(a) => l.window_ready(&a),
                    News::Gone(a) => l.window_gone(&a),
                    News::Keys(true) => l.show_keys(Typing::App),
                    News::Keys(false) => l.hide_app_keys(),
                }
            }
            s.s.set_area(l.app_area());
            if !waiting && l.desktop() {
                l.desk_windows(s.s.windows());
                let damage = s.s.take_damage();
                if l
                    .desk_paint(&damage, &mut |on, r, task| s.s.draw_task(on, r, task))
                    .is_some()
                {
                    dirty = true;
                }
                if s.s.waiting() && t - drawn > 0.015 {
                    s.s.frames_done();
                    drawn = t;
                }
            } else if !waiting {
                if s.s.dirty() && s.s.front_app() == l.front() && !l.moves() {
                    let back = l.background();
                    let layer = &mut l.layers[Id::App as usize];
                    for r in s.s.draw(&mut layer.s, back) {
                        layer.touch(r);
                    }
                } else if s.s.waiting() && t - drawn > 0.015 {
                    // Nothing to show for it, but it may go on.
                    s.s.frames_done();
                    drawn = t;
                }
            }
            s.flush();
        }
        if !l.can_screenshot() {
            take_shot = false;
            debug_shot = false;
        }
        // In the dark there is nothing to draw for, only the clock goes on.
        if l.is_dark() && !waiting {
            l.tick(t, 1.0 / 60.0);
            (moving, last, dirty) = (false, t, true);
        } else if !waiting {
            let begin = Instant::now();
            let was = moving;
            let moved = (t - last).min(0.1) as f32;
            moving = l.tick(t, if was { moved } else { 1.0 / 60.0 });
            last = t;
            if saving.is_none() && spin.is_none() && (take_shot || debug_shot) {
                let debug = !take_shot;
                if debug {
                    debug_shot = false;
                } else {
                    take_shot = false;
                }
                if l.can_screenshot() {
                    let image = screenshot::frame(&mut l);
                    match std::thread::Builder::new()
                        .name(crate::native::WORK.into())
                        .spawn(move || screenshot::save(&image, debug))
                    {
                        Ok(work) => saving = Some((debug, work)),
                        Err(e) if debug => eprintln!("screenshot: {e}"),
                        Err(e) => l.screenshot_finished(Err(e)),
                    }
                }
            }
            if let Some(s) = &mut spin {
                s.step(
                    if was { moved } else { 1.0 / 60.0 },
                    crate::draw::motion::scale(),
                );
                match screen.spin(s) {
                    Ok(()) => waiting = true,
                    Err(e) if e.raw_os_error() == Some(libc::EBUSY) => {}
                    Err(e) => return Err(text(e)),
                }
                moving = true;
                spins.push(begin.elapsed().as_secs_f64() * 1000.0);
                if s.done() {
                    if talk {
                        eprintln!(
                            "{} frames of turning, {:.1} ms each, {:.1} at most",
                            spins.len(),
                            spins.iter().sum::<f64>() / spins.len() as f64,
                            spins.iter().fold(0.0, |a: f64, b| a.max(*b))
                        );
                    }
                    spins.clear();
                    (spin, dirty) = (None, true);
                }
            } else if moving || was || dirty || l.layers.iter().any(|x| !x.damage.is_empty()) {
                match screen.show(&mut l) {
                    Ok(()) => waiting = true,
                    Err(e) if e.raw_os_error() == Some(libc::EBUSY) => {}
                    Err(e) => return Err(text(e)),
                }
                dirty = false;
                if moving && (talk || demo.is_some()) {
                    work.push(begin.elapsed().as_secs_f64() * 1000.0);
                } else {
                    seen = None;
                }
                if screen.layered && !moving {
                    // Nothing to hurry for: have the hidden layers ready as well.
                    for i in 0..LAYERS {
                        if l.layers[i].s.w > 1 {
                            screen.upload(&mut l, i)?;
                        }
                    }
                }
            }
        }
        let mut fds: Vec<libc::pollfd> = std::iter::once(screen.card.0.as_raw_fd())
            .chain(hands.iter().map(|d| d.file.as_raw_fd()))
            .chain([device.wake.as_raw_fd()])
            .chain(apps.iter_mut().flat_map(|a| a.fds()))
            .map(|fd| libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        let next = demo
            .as_ref()
            .and_then(|d| d.steps.get(d.next))
            .map_or(f64::MAX, |s| s.0);
        let rest = if waiting {
            100.0
        } else if moving {
            4.0
        } else if saving.is_some() || apps.as_ref().is_some_and(|a| a.s.waiting()) {
            16.0
        } else {
            ((minute.min(next) - now()) * 1000.0).clamp(1.0, 1000.0 * l.clock_wait())
        };
        // SAFETY: the list outlives the call and its length is right.
        unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, rest as i32) };
        if fds[0].revents & libc::POLLIN != 0 {
            for e in screen.card.receive_events().map_err(text)? {
                if let Flip::PageFlip(f) = e {
                    waiting = false;
                    if let Some(a) = &mut apps {
                        a.s.frames_done();
                        drawn = now();
                    }
                    if moving && (talk || demo.is_some()) {
                        if let Some(s) = seen {
                            steps.push(f.frame.wrapping_sub(s));
                        }
                        seen = Some(f.frame);
                    }
                }
            }
        }
        let rest = &fds[1 + hands.len()..];
        if rest[0].revents != 0 {
            use std::io::Read;
            let mut b = [0; 64];
            while (&device.wake).read(&mut b).is_ok_and(|n| n == b.len()) {}
        }
        if let Some(a) = apps
            .as_mut()
            .filter(|_| rest[1..].iter().any(|p| p.revents != 0))
        {
            a.read();
        }
        for (d, p) in hands.iter_mut().zip(&fds[1..]) {
            if p.revents & libc::POLLIN != 0 {
                d.read(screen.w, screen.h, &mut events);
            }
        }
    }
    screen.light(true);
    if !steps.is_empty() {
        work.sort_by(f64::total_cmp);
        let (n, all) = (steps.len(), steps.iter().sum::<u32>());
        let late = steps.iter().filter(|s| **s > 1).count();
        let mut c = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: the kernel fills in the one struct given.
        unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut c) };
        let cpu = c.tv_sec as f64 + c.tv_nsec as f64 / 1e9;
        println!(
            "{n} frames in {all} refreshes of the screen: {:.1} of 60 fps, {late} late, worst {} refreshes",
            60.0 * n as f64 / all as f64,
            steps.iter().max().unwrap_or(&0)
        );
        println!(
            "work per frame: {:.2} ms usually, {:.2} ms at worst; {cpu:.1} s of processor time in {:.1} s",
            work[work.len() / 2],
            work[work.len() - 1],
            now() - 1.0
        );
        println!(
            "{}",
            std::fs::read_to_string("/proc/self/status")
                .unwrap_or_default()
                .lines()
                .filter(|l| l.starts_with("VmRSS") || l.starts_with("RssAnon"))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    Ok(())
}
