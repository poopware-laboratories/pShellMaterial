// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Wayland server: where apps draw. One app fills the screen at a time, with its dialogs and menus on top.
//!
//! Apps draw into shared memory. What changed is copied into the launcher's `App` layer, and nothing else is.

use crate::apps::App;
use crate::draw::surface::{Rect, Surface};
use crate::launcher::{Key, Touch, key_for};
use std::collections::HashMap;
use std::os::fd::{AsFd, AsRawFd, OwnedFd, RawFd};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use wayland_protocols::wp::text_input::zv3::server::{
    zwp_text_input_manager_v3::{self, ZwpTextInputManagerV3},
    zwp_text_input_v3::{self, ZwpTextInputV3},
};
use wayland_protocols::xdg::decoration::zv1::server::{
    zxdg_decoration_manager_v1::{self, ZxdgDecorationManagerV1},
    zxdg_toplevel_decoration_v1::{self, ZxdgToplevelDecorationV1},
};
use wayland_protocols::xdg::shell::server::{
    xdg_popup::{self, XdgPopup},
    xdg_positioner::{self, Anchor, Gravity, XdgPositioner},
    xdg_surface::{self, XdgSurface},
    xdg_toplevel::{self, XdgToplevel},
    xdg_wm_base::{self, XdgWmBase},
};
use wayland_server::backend::{ClientData, ClientId, ObjectId};
use wayland_server::protocol::{
    wl_buffer::WlBuffer,
    wl_callback::WlCallback,
    wl_compositor::{self, WlCompositor},
    wl_data_device::{self, WlDataDevice},
    wl_data_device_manager::{self, WlDataDeviceManager},
    wl_data_offer::{self, WlDataOffer},
    wl_data_source::{self, WlDataSource},
    wl_keyboard::{self, WlKeyboard},
    wl_output::{self, WlOutput},
    wl_pointer::{self, WlPointer},
    wl_region::WlRegion,
    wl_seat::{self, WlSeat},
    wl_shm::{self, WlShm},
    wl_shm_pool::{self, WlShmPool},
    wl_subcompositor::{self, WlSubcompositor},
    wl_subsurface::{self, WlSubsurface},
    wl_surface::{self, WlSurface},
    wl_touch::{self, WlTouch},
};
use wayland_server::{
    Client, DataInit, Dispatch, Display, DisplayHandle, GlobalDispatch, ListeningSocket, New,
    Resource, WEnum,
};

/// The second version of the text field protocol. Qt's apps say nothing useful in the third one when a field
/// goes away, and here they ask for the keyboard and send it away themselves.
#[allow(
    dead_code,
    non_camel_case_types,
    unused,
    non_upper_case_globals,
    missing_docs,
    clippy::all
)]
mod text2 {
    use wayland_server;
    use wayland_server::protocol::*;
    pub mod __interfaces {
        use wayland_server::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("data/protocols/text-input-unstable-v2.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_server_code!("data/protocols/text-input-unstable-v2.xml");
}
use text2::{
    zwp_text_input_manager_v2::{self, ZwpTextInputManagerV2},
    zwp_text_input_v2::{self, ZwpTextInputV2},
};

// --- memory shared with apps --------------------------------------------

/// Read only, and never read past the file's end: an app may shrink it at any time.
struct Pool {
    fd: OwnedFd,
    map: Mutex<(usize, usize)>, // address and length
}

impl Pool {
    fn new(fd: OwnedFd, size: usize) -> Option<Pool> {
        let p = Pool {
            fd,
            map: Mutex::new((0, 0)),
        };
        p.remap(size).then_some(p)
    }
    fn remap(&self, size: usize) -> bool {
        // SAFETY: a new read-only mapping of a file we own a handle of; the kernel chooses the address.
        let at = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                size,
                libc::PROT_READ,
                libc::MAP_SHARED,
                self.fd.as_raw_fd(),
                0,
            )
        };
        if size == 0 || at == libc::MAP_FAILED {
            return false;
        }
        let Ok(mut m) = self.map.lock() else {
            return false;
        };
        let old = std::mem::replace(&mut *m, (at as usize, size));
        unmap(old);
        true
    }
    fn with(&self, f: impl FnOnce(&[u8])) {
        // SAFETY: zero is a valid value for every field of this plain struct.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: the kernel fills in the one struct given.
        if unsafe { libc::fstat(self.fd.as_raw_fd(), &mut st) } != 0 {
            return;
        }
        let Ok(m) = self.map.lock() else { return };
        let len = m.1.min(st.st_size.max(0) as usize);
        if m.0 != 0 && len > 0 {
            // SAFETY: mapped for at least this long, and the lock keeps the mapping while `f` runs.
            f(unsafe { std::slice::from_raw_parts(m.0 as *const u8, len) });
        }
    }
}

fn unmap((at, len): (usize, usize)) {
    if at != 0 {
        // SAFETY: exactly what mmap gave us, and nobody uses it any more.
        unsafe { libc::munmap(at as *mut _, len) };
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        if let Ok(m) = self.map.lock() {
            unmap(*m);
        }
    }
}

pub struct Picture {
    pool: Arc<Pool>,
    offset: usize,
    w: i32,
    h: i32,
    stride: usize,
    alpha: bool,
}

impl Picture {
    /// Copies `area` of the screen out of this picture, whose top left corner is at `x`, `y` there.
    fn blit(&self, on: &mut Surface, area: Rect, x: i32, y: i32) {
        let r = area
            .clip(&Rect::new(x, y, self.w, self.h))
            .clip(&on.bounds());
        if r.empty() {
            return;
        }
        self.pool.with(|data| {
            for row in r.y..r.y + r.h {
                let from = self.offset + (row - y) as usize * self.stride + (r.x - x) as usize * 4;
                let Some(src) = data.get(from..from + r.w as usize * 4) else {
                    return;
                };
                let at = (row * on.w + r.x) as usize;
                let out = &mut on.px[at..at + r.w as usize];
                for (o, s) in out.iter_mut().zip(src.as_chunks::<4>().0) {
                    let c = u32::from_le_bytes(*s);
                    let a = if self.alpha { c >> 24 } else { 255 };
                    *o = match a {
                        255 => c | 0xff00_0000,
                        0 => *o,
                        _ => {
                            // Already multiplied with its opacity.
                            let k = 256 - a - (a >> 7);
                            let under = *o;
                            let rb = ((under & 0xff_00ff) * k >> 8) & 0xff_00ff;
                            let g = ((under >> 8 & 0xff) * k >> 8) << 8;
                            0xff00_0000 | ((c & 0xff_ffff).wrapping_add(rb | g) & 0xff_ffff)
                        }
                    };
                }
            }
        });
    }
}

// --- what apps have made ------------------------------------------------

#[derive(Default)]
struct Pending {
    buffer: Option<Option<WlBuffer>>,
    damage: Vec<Rect>,
    frames: Vec<WlCallback>,
    scale: Option<i32>,
    geometry: Option<Rect>,
}

#[derive(Clone, PartialEq)]
enum Role {
    None,
    Window {
        xdg: XdgSurface,
        top: XdgToplevel,
        parent: Option<ObjectId>,
        title: String,
        configured: bool,
    },
    Popup {
        xdg: XdgSurface,
        popup: XdgPopup,
        parent: Option<ObjectId>,
        at: Rect,
        configured: bool,
    },
    Part {
        parent: ObjectId,
        at: (i32, i32),
    },
}

struct Surf {
    res: WlSurface,
    role: Role,
    pending: Pending,
    buffer: Option<WlBuffer>,
    frames: Vec<WlCallback>,
    scale: i32,
    /// The part that counts as the window. The rest is shadow.
    geometry: Option<Rect>,
    parts: Vec<ObjectId>,
    task: u32,
}

impl Surf {
    /// In the units apps use.
    fn size(&self) -> (i32, i32) {
        let Some(p) = self.buffer.as_ref().and_then(|b| b.data::<Picture>()) else {
            return (0, 0);
        };
        (p.w / self.scale, p.h / self.scale)
    }
    fn window(&self) -> Rect {
        let (w, h) = self.size();
        self.geometry
            .map(|g| g.clip(&Rect::new(0, 0, w, h)))
            .filter(|g| !g.empty())
            .unwrap_or(Rect::new(0, 0, w, h))
    }
    fn is_window(&self) -> bool {
        matches!(self.role, Role::Window { .. })
    }
}

/// The variable that tells which app a program belongs to.
const MARK: &str = "PSHELL_APP";

/// One running app, with all its windows.
struct Task {
    id: u32,
    app: String,
    pid: i32,
    child: Option<Child>,
    ours: bool,  // we started it
    shown: bool, // has drawn something
    /// Desktop mode: where its content is, in the screen's pixels.
    rect: Rect,
    min: bool,
    max: bool,
}

use crate::launcher::Win;

#[derive(Debug)]
pub enum News {
    /// This app has something to show.
    Ready(String),
    /// Its last window closed, or it ended.
    Gone(String),
    /// A text field wants the keyboard, or no longer.
    Keys(bool),
}

#[derive(Default, Clone)]
struct Positioner {
    size: (i32, i32),
    anchor: Rect,
    edge: u32,
    gravity: u32,
    offset: (i32, i32),
}

#[derive(Clone, PartialEq)]
enum Field {
    V2(ZwpTextInputV2),
    V3(ZwpTextInputV3),
}

impl Field {
    fn id(&self) -> ObjectId {
        match self {
            Field::V2(t) => t.id(),
            Field::V3(t) => t.id(),
        }
    }
    fn enter(&self, serial: u32, s: &WlSurface) {
        match self {
            Field::V2(t) => t.enter(serial, s),
            Field::V3(t) => t.enter(s),
        }
    }
    fn leave(&self, serial: u32, s: &WlSurface) {
        match self {
            Field::V2(t) => t.leave(serial, s),
            Field::V3(t) => t.leave(s),
        }
    }
}

struct TextInput {
    res: Field,
    enabled: bool,
    wanted: Option<bool>,
    commits: u32,
}

pub struct State {
    dh: DisplayHandle,
    k: i32,
    size: (i32, i32),
    outputs: Vec<WlOutput>,
    /// Where apps are on the screen, in its pixels.
    area: Rect,
    surfs: HashMap<ObjectId, Surf>,
    order: Vec<ObjectId>, // windows and popups, bottom to top
    tasks: Vec<Task>,
    next: u32,
    front: Option<u32>,
    focus: Option<ObjectId>,
    damage: Vec<Rect>,
    news: Vec<News>,
    serial: u32,
    keyboards: Vec<WlKeyboard>,
    touches: Vec<WlTouch>,
    texts: Vec<TextInput>,
    devices: Vec<WlDataDevice>,
    clipboard: Option<WlDataSource>,
    fingers: HashMap<i32, (ObjectId, (f32, f32))>,
    keymap: Option<(OwnedFd, u32)>,
    /// Keys like Shift that are down on a real keyboard, and Caps Lock.
    mods: (u32, u32),
    /// Several windows at once, each with its own place, instead of one app on the whole screen.
    desktop: bool,
    /// The height of the strip the shell draws above each window, in pixels.
    bar: i32,
    pointers: Vec<WlPointer>,
    /// The surface the pointer is over, and where the pointer is.
    over: Option<ObjectId>,
    pos: (f32, f32),
}

struct Visitor;
impl ClientData for Visitor {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: wayland_server::backend::DisconnectReason) {}
}

/// The whole US layout, put together by the app's own keyboard library from the files every system has.
const KEYMAP: &str = "xkb_keymap {\n xkb_keycodes { include \"evdev+aliases(qwerty)\" };\n xkb_types { include \"complete\" };\n xkb_compat { include \"complete\" };\n xkb_symbols { include \"pc+us+inet(evdev)\" };\n};\n";
const KEY_BACK: u32 = 158;
const SHIFT: u32 = 42;

fn keymap() -> Option<(OwnedFd, u32)> {
    use std::io::Write;
    use std::os::fd::FromRawFd;
    // SAFETY: the name is a C string, and the result is checked before it is used.
    let fd = unsafe { libc::memfd_create(c"keymap".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return None;
    }
    // SAFETY: a new descriptor that nothing else owns.
    let mut f = unsafe { std::fs::File::from_raw_fd(fd) };
    f.write_all(KEYMAP.as_bytes()).ok()?;
    f.write_all(&[0]).ok()?;
    Some((f.into(), KEYMAP.len() as u32 + 1))
}

/// The key that makes this character on a US keyboard, and whether with shift.
fn now() -> u32 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: the kernel fills in the one struct given.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    (t.tv_sec as u64 * 1000 + t.tv_nsec as u64 / 1_000_000) as u32
}

fn parent_of(pid: i32) -> Option<i32> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    s.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

// --- the server ---------------------------------------------------------

pub struct Server {
    display: Display<State>,
    socket: ListeningSocket,
    pub name: String,
    pub s: State,
}

impl Server {
    pub fn new(w: i32, h: i32, scale: f32, area: Rect) -> Result<Server, String> {
        let display = Display::<State>::new().map_err(|e| format!("Wayland: {e}"))?;
        let socket =
            ListeningSocket::bind_auto("pshell", 0..32).map_err(|e| format!("Wayland: {e}"))?;
        let name = socket
            .socket_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let dh = display.handle();
        dh.create_global::<State, WlCompositor, ()>(5, ());
        dh.create_global::<State, WlSubcompositor, ()>(1, ());
        dh.create_global::<State, WlShm, ()>(1, ());
        dh.create_global::<State, WlOutput, ()>(4, ());
        dh.create_global::<State, WlSeat, ()>(7, ());
        dh.create_global::<State, WlDataDeviceManager, ()>(3, ());
        dh.create_global::<State, XdgWmBase, ()>(3, ());
        dh.create_global::<State, ZxdgDecorationManagerV1, ()>(1, ());
        dh.create_global::<State, ZwpTextInputManagerV3, ()>(1, ());
        dh.create_global::<State, ZwpTextInputManagerV2, ()>(1, ());
        let s = State {
            dh,
            k: scale.round().max(1.0) as i32,
            size: (w, h),
            outputs: vec![],
            area,
            surfs: HashMap::new(),
            order: vec![],
            tasks: vec![],
            next: 1,
            front: None,
            focus: None,
            damage: vec![],
            news: vec![],
            serial: 1,
            keyboards: vec![],
            touches: vec![],
            texts: vec![],
            devices: vec![],
            clipboard: None,
            fingers: HashMap::new(),
            keymap: keymap(),
            mods: (0, 0),
            desktop: false,
            bar: 0,
            pointers: vec![],
            over: None,
            pos: (0.0, 0.0),
        };
        Ok(Server {
            display,
            socket,
            name,
            s,
        })
    }

    pub fn fds(&mut self) -> [RawFd; 2] {
        [
            self.socket.as_raw_fd(),
            self.display.backend().poll_fd().as_raw_fd(),
        ]
    }

    pub fn read(&mut self) {
        while let Ok(Some(stream)) = self.socket.accept() {
            if let Err(e) = self
                .display
                .handle()
                .insert_client(stream, Arc::new(Visitor))
            {
                eprintln!("an app could not connect: {e}");
            }
        }
        if let Err(e) = self.display.dispatch_clients(&mut self.s) {
            eprintln!("Wayland: {e}");
        }
    }
    pub fn flush(&mut self) {
        if let Err(e) = self.display.flush_clients() {
            eprintln!("Wayland: {e}");
        }
    }

    /// Brings an app to the front, and starts it if it doesn't run yet.
    pub fn open(&mut self, a: &App) -> std::io::Result<()> {
        if let Some(t) = self.s.tasks.iter().find(|t| t.app == a.id) {
            let (id, shown) = (t.id, t.shown);
            self.s.set_front(Some(id));
            if shown {
                self.s.news.push(News::Ready(a.id.clone()));
            }
            return Ok(());
        }
        self.s.make_room();
        let mut c = Command::new(&a.argv[0]);
        c.args(&a.argv[1..]).stdin(Stdio::null());
        for (k, v) in [
            ("WAYLAND_DISPLAY", self.name.as_str()),
            ("QT_QPA_PLATFORM", "wayland"),
            ("GDK_BACKEND", "wayland"),
            ("MOZ_ENABLE_WAYLAND", "1"),
            ("ELECTRON_OZONE_PLATFORM_HINT", "wayland"),
            ("XDG_SESSION_TYPE", "wayland"),
            ("XDG_CURRENT_DESKTOP", "pShellMaterial"),
            ("QT_WAYLAND_TEXT_INPUT_PROTOCOL", "zwp_text_input_v2"),
            ("QT_WAYLAND_DISABLE_WINDOWDECORATION", "1"),
        ] {
            c.env(k, v);
        }
        c.env(MARK, &a.id);
        c.envs(a.env.iter().map(|(k, v)| (*k, v.as_str())));
        for k in ["DISPLAY", "QT_IM_MODULE", "QT_IM_MODULES", "GTK_IM_MODULE"] {
            c.env_remove(k);
        }
        if let Ok(h) = std::env::var("HOME") {
            c.current_dir(h);
        }
        {
            use std::os::unix::process::CommandExt;
            c.process_group(0);
        }
        let child = c.spawn()?;
        let rect = self.s.next_rect();
        let id = self.s.next;
        self.s.next += 1;
        self.s.tasks.push(Task {
            id,
            app: a.id.clone(),
            pid: child.id() as i32,
            child: Some(child),
            ours: true,
            shown: false,
            rect,
            min: false,
            max: false,
        });
        self.s.set_front(Some(id));
        Ok(())
    }
}

impl State {
    pub fn news(&mut self) -> Vec<News> {
        // Apps that ended without ever showing a window, or after their last one.
        let mut gone = vec![];
        for t in &mut self.tasks {
            if let Some(c) = &mut t.child
                && let Ok(Some(_)) = c.try_wait()
            {
                t.child = None;
            }
            // Some, such as Firefox on its first start, go on in a new process.
            // SAFETY: signal 0 only asks whether the group has anybody in it.
            if t.child.is_none() && !t.shown && t.ours && unsafe { libc::kill(-t.pid, 0) } != 0 {
                gone.push(t.id);
            }
        }
        for id in gone {
            self.task_gone(id);
        }
        std::mem::take(&mut self.news)
    }

    fn task_gone(&mut self, id: u32) {
        if let Some(i) = self.tasks.iter().position(|t| t.id == id) {
            let mut t = self.tasks.remove(i);
            if self.front == Some(id) {
                self.set_front(None);
            }
            self.news.push(News::Gone(t.app.clone()));
            if let Some(mut c) = t.child.take() {
                // It has no window any more but may still be busy ending.
                std::thread::spawn(move || c.wait());
            }
        }
    }

    /// Before another app starts: when memory is short, the one that was away longest is asked to close.
    fn make_room(&mut self) {
        let free = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|m| {
                m.lines().find_map(|l| {
                    l.strip_prefix("MemAvailable:")?
                        .split_whitespace()
                        .next()?
                        .parse::<u64>()
                        .ok()
                })
            })
            .unwrap_or(u64::MAX);
        if free > 220_000 {
            return;
        }
        if let Some(id) = self
            .tasks
            .iter()
            .find(|t| Some(t.id) != self.front)
            .map(|t| t.id)
        {
            self.close(id);
        }
    }
    pub fn close_app(&mut self, app: &str) {
        if let Some(id) = self.tasks.iter().find(|t| t.app == app).map(|t| t.id) {
            self.close(id);
        }
    }
    fn close(&mut self, task: u32) {
        for s in self.surfs.values().filter(|s| s.task == task) {
            if let Role::Window { top, .. } = &s.role {
                top.close();
            }
        }
    }

    pub fn front_app(&self) -> Option<&str> {
        self.tasks
            .iter()
            .find(|t| Some(t.id) == self.front)
            .map(|t| t.app.as_str())
    }

    pub fn go_home(&mut self) {
        self.set_front(None);
    }

    fn set_front(&mut self, task: Option<u32>) {
        self.fingers_away();
        self.front = task;
        // The list is in the order of use.
        if let Some(i) = task.and_then(|t| self.tasks.iter().position(|x| x.id == t)) {
            let mut t = self.tasks.remove(i);
            t.min = false;
            self.tasks.push(t);
        }
        self.over = None;
        self.damage = vec![self.area];
        self.refocus();
    }

    /// Where apps may draw has changed: the keyboard came or went.
    pub fn set_area(&mut self, a: Rect) {
        if a == self.area {
            return;
        }
        self.area = a;
        self.damage = vec![a];
        let ids: Vec<ObjectId> = self
            .surfs
            .iter()
            .filter(|s| s.1.is_window() && (self.desktop || Some(s.1.task) == self.front))
            .map(|s| s.0.clone())
            .collect();
        for id in ids {
            self.configure(&id);
        }
    }

    // --- desktop mode ----

    /// Turns the desktop on or off. `bar` is the height of the frame's top strip, in pixels.
    pub fn set_desktop(&mut self, on: bool, bar: i32) {
        if on == self.desktop && bar == self.bar {
            return;
        }
        self.desktop = on;
        self.bar = bar;
        let area = self.area;
        for i in 0..self.tasks.len() {
            let r = self.next_rect_at(i);
            self.tasks[i].rect = r;
        }
        self.damage = vec![area];
        self.over = None;
        let ids: Vec<ObjectId> = self
            .surfs
            .iter()
            .filter(|s| s.1.is_window())
            .map(|s| s.0.clone())
            .collect();
        for id in ids {
            self.configure(&id);
        }
        self.refocus();
    }


    /// Where the next window opens: a little lower and further right than the one before.
    fn next_rect(&self) -> Rect {
        self.next_rect_at(self.tasks.len())
    }
    fn next_rect_at(&self, n: usize) -> Rect {
        let (a, k) = (self.area, self.k);
        let step = (n % 8) as i32 * 28 * k;
        let (w, h) = (a.w * 2 / 3, (a.h - self.bar) * 2 / 3);
        let x = (a.x + a.w / 8 + step).min(a.x + a.w - w).max(a.x);
        let y = (a.y + self.bar + a.h / 16 + step).min(a.y + a.h - h).max(a.y + self.bar);
        Rect::new(x, y, w, h)
    }

    /// Whether a task's windows are on the screen.
    fn visible(&self, task: u32) -> bool {
        if self.desktop {
            self.tasks.iter().any(|t| t.id == task && !t.min)
        } else {
            Some(task) == self.front
        }
    }

    /// Where a task's content goes.
    fn box_of(&self, task: u32) -> Rect {
        if !self.desktop {
            return self.area;
        }
        match self.tasks.iter().find(|t| t.id == task) {
            Some(t) if t.max => Rect::new(
                self.area.x,
                self.area.y + self.bar,
                self.area.w,
                self.area.h - self.bar,
            ),
            Some(t) => t.rect,
            None => self.area,
        }
    }

    /// The windows of the desktop, bottom to top.
    pub fn windows(&self) -> Vec<Win> {
        self.tasks
            .iter()
            .filter(|t| t.shown)
            .map(|t| Win {
                task: t.id,
                app: t.app.clone(),
                title: self
                    .order
                    .iter()
                    .filter_map(|o| self.surfs.get(o))
                    .find_map(|s| match &s.role {
                        Role::Window {
                            title,
                            parent: None,
                            ..
                        } if s.task == t.id && !title.is_empty() => Some(title.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| t.app.clone()),
                rect: self.box_of(t.id),
                max: t.max,
                min: t.min,
                front: Some(t.id) == self.front,
            })
            .collect()
    }

    pub fn raise(&mut self, task: u32) {
        if self.tasks.iter().any(|t| t.id == task) && self.front != Some(task) {
            self.set_front(Some(task));
        } else if let Some(t) = self.tasks.iter_mut().find(|t| t.id == task)
            && t.min
        {
            self.set_front(Some(task));
        }
    }

    pub fn minimize(&mut self, task: u32) {
        let Some(t) = self.tasks.iter_mut().find(|t| t.id == task) else {
            return;
        };
        t.min = true;
        self.damage = vec![self.area];
        if self.front == Some(task) {
            // The next one down comes forward.
            let next = self
                .tasks
                .iter()
                .rev()
                .find(|t| t.id != task && t.shown && !t.min)
                .map(|t| t.id);
            self.set_front(next);
            // set_front puts it on the top of the list, which is right; the minimised one stays below.
            if next.is_none() {
                self.front = None;
                self.refocus();
            }
        }
    }

    pub fn toggle_max(&mut self, task: u32) {
        if let Some(t) = self.tasks.iter_mut().find(|t| t.id == task) {
            t.max = !t.max;
        }
        self.settle(task);
    }

    /// Moves a window, and gives it a new size when the size changed.
    pub fn place_task(&mut self, task: u32, r: Rect) {
        let Some(t) = self.tasks.iter_mut().find(|t| t.id == task) else {
            return;
        };
        let size_changed = (t.rect.w, t.rect.h) != (r.w, r.h);
        let old = t.rect;
        t.rect = r;
        t.max = false;
        self.damage.extend([old, r]);
        if size_changed {
            self.settle(task);
        }
    }

    pub fn close_task(&mut self, task: u32) {
        self.close(task);
    }

    /// Tells a task's windows how big they are now, and draws them again.
    fn settle(&mut self, task: u32) {
        self.damage = vec![self.area];
        let ids: Vec<ObjectId> = self
            .surfs
            .iter()
            .filter(|s| s.1.is_window() && s.1.task == task)
            .map(|s| s.0.clone())
            .collect();
        for id in ids {
            self.configure(&id);
        }
    }

    /// The device was turned.
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = (w, h);
        self.outputs.retain(|o| o.is_alive());
        for o in &self.outputs {
            self.describe(o);
        }
    }
    fn describe(&self, o: &WlOutput) {
        let (w, h) = self.size;
        // About 150 dots an inch per step of scale, which is what one dp is.
        let mm = |v: i32| v * 254 / (1600 * self.k);
        o.geometry(
            0,
            0,
            mm(w),
            mm(h),
            wl_output::Subpixel::Unknown,
            "pShellMaterial".into(),
            "screen".into(),
            wl_output::Transform::Normal,
        );
        o.mode(
            wl_output::Mode::Current | wl_output::Mode::Preferred,
            w,
            h,
            60_000,
        );
        if o.version() >= 2 {
            o.scale(self.k);
        }
        if o.version() >= 4 {
            o.name("screen".into());
        }
        if o.version() >= 2 {
            o.done();
        }
    }

    fn serial(&mut self) -> u32 {
        self.serial = self.serial.wrapping_add(1);
        self.serial
    }

    /// The window that gets keys: the topmost one of the app in front.
    fn refocus(&mut self) {
        let top = self
            .order
            .iter()
            .rev()
            .find(|id| {
                self.surfs.get(id).is_some_and(|s| {
                    s.is_window() && Some(s.task) == self.front && s.buffer.is_some()
                })
            })
            .cloned();
        if top == self.focus {
            return;
        }
        let serial = self.serial();
        if let Some(s) = self.focus.take().and_then(|o| self.surfs.get(&o)) {
            for k in self
                .keyboards
                .iter()
                .filter(|k| k.id().same_client_as(&s.res.id()))
            {
                k.leave(serial, &s.res);
            }
            for t in self
                .texts
                .iter_mut()
                .filter(|t| t.res.id().same_client_as(&s.res.id()))
            {
                t.enabled = false;
                t.res.leave(serial, &s.res);
            }
        }
        self.focus = top;
        self.news.push(News::Keys(false));
        if let Some(s) = self.focus.as_ref().and_then(|o| self.surfs.get(o)) {
            for k in self
                .keyboards
                .iter()
                .filter(|k| k.id().same_client_as(&s.res.id()))
            {
                k.enter(serial, &s.res, vec![]);
                k.modifiers(serial, 0, 0, 0, 0);
            }
            for t in self
                .texts
                .iter()
                .filter(|t| t.res.id().same_client_as(&s.res.id()))
            {
                t.res.enter(serial, &s.res);
            }
        }
        self.offer_clipboard();
    }

    fn offer_clipboard(&self) {
        let Some(f) = self.focus.as_ref().and_then(|o| self.surfs.get(o)) else {
            return;
        };
        for d in self
            .devices
            .iter()
            .filter(|d| d.id().same_client_as(&f.res.id()))
        {
            let Some(src) = self.clipboard.as_ref().filter(|s| s.is_alive()) else {
                d.selection(None);
                continue;
            };
            let Some(c) = d.client() else { continue };
            if let Ok(o) = c.create_resource::<WlDataOffer, WlDataSource, State>(
                &self.dh,
                d.version(),
                src.clone(),
            ) {
                d.data_offer(&o);
                for m in src
                    .data::<Mutex<Vec<String>>>()
                    .and_then(|m| m.lock().ok())
                    .iter()
                    .flat_map(|m| m.iter())
                {
                    o.offer(m.clone());
                }
                d.selection(Some(&o));
            }
        }
    }

    // --- where things are ----

    /// The screen position of a surface's own corner, in pixels.
    fn place(&self, id: &ObjectId, deep: u8) -> (i32, i32) {
        let Some(s) = self.surfs.get(id).filter(|_| deep < 16) else {
            return (self.area.x, self.area.y);
        };
        let (k, g, a) = (self.k, s.window(), self.box_of(s.task));
        match &s.role {
            Role::Window {
                parent: Some(_), ..
            } => {
                // A dialog, in the middle.
                (
                    a.x + ((a.w - g.w * k) / 2).max(0) - g.x * k,
                    a.y + ((a.h - g.h * k) / 2).max(0) - g.y * k,
                )
            }
            Role::Popup {
                parent: Some(p),
                at,
                ..
            } => {
                let (x, y) = self.place(p, deep + 1);
                let pg = self.surfs.get(p).map(|p| p.window()).unwrap_or_default();
                (x + (pg.x + at.x - g.x) * k, y + (pg.y + at.y - g.y) * k)
            }
            Role::Part { parent, at } => {
                let (x, y) = self.place(parent, deep + 1);
                (x + at.0 * k, y + at.1 * k)
            }
            _ => (a.x - g.x * k, a.y - g.y * k),
        }
    }

    /// Everything the app in front shows, bottom to top.
    fn stack(&self) -> Vec<ObjectId> {
        let mut out = vec![];
        fn with_parts(s: &State, id: &ObjectId, out: &mut Vec<ObjectId>, deep: u8) {
            out.push(id.clone());
            if let Some(x) = s.surfs.get(id).filter(|_| deep < 16) {
                for p in &x.parts {
                    with_parts(s, p, out, deep + 1);
                }
            }
        }
        let tasks: Vec<u32> = if self.desktop {
            self.tasks
                .iter()
                .filter(|t| t.shown && !t.min)
                .map(|t| t.id)
                .collect()
        } else {
            self.front.into_iter().collect()
        };
        for task in tasks {
            for id in &self.order {
                if self.surfs.get(id).is_some_and(|s| s.task == task) {
                    with_parts(self, id, &mut out, 0);
                }
            }
        }
        out
    }

    /// The frame around it was drawn again, and with it the app's place.
    pub fn all_again(&mut self) {
        self.damage = vec![self.area];
    }

    pub fn dirty(&self) -> bool {
        !self.damage.is_empty()
            && self
                .tasks
                .iter()
                .any(|t| (self.desktop && !t.min || Some(t.id) == self.front) && t.shown)
    }

    /// Draws what changed, and says where that was.
    pub fn draw(&mut self, on: &mut Surface, back: u32) -> Vec<Rect> {
        let mut damage: Vec<Rect> = vec![];
        for d in std::mem::take(&mut self.damage) {
            let d = d.clip(&self.area);
            if !d.empty() && !damage.iter().any(|o| o.clip(&d) == d) {
                damage.retain(|o| o.clip(&d) != *o);
                damage.push(d);
            }
        }
        if damage.len() > 12 {
            let (x, y) = (
                damage.iter().map(|d| d.x).min().unwrap_or(0),
                damage.iter().map(|d| d.y).min().unwrap_or(0),
            );
            let (r, b) = (
                damage.iter().map(|d| d.x + d.w).max().unwrap_or(0),
                damage.iter().map(|d| d.y + d.h).max().unwrap_or(0),
            );
            damage = vec![Rect::new(x, y, r - x, b - y)];
        }
        let stack: Vec<(ObjectId, (i32, i32))> = self
            .stack()
            .into_iter()
            .map(|id| {
                let p = self.place(&id, 0);
                (id, p)
            })
            .collect();
        for &d in &damage {
            // Nothing below a picture that covers all of it without letting anything through needs drawing.
            let full = stack.iter().rposition(|(id, (x, y))| {
                self.surfs.get(id).is_some_and(|s| {
                    s.scale == self.k
                        && s.buffer
                            .as_ref()
                            .and_then(|b| b.data::<Picture>())
                            .is_some_and(|p| !p.alpha && Rect::new(*x, *y, p.w, p.h).clip(&d) == d)
                })
            });
            if full.is_none() {
                on.clear(d, back);
            }
            for (id, (x, y)) in &stack[full.unwrap_or(0)..] {
                self.blit_surf(on, d, id, *x, *y);
            }
        }
        damage
    }

    /// One surface, cut to `d`.
    fn blit_surf(&self, on: &mut Surface, d: Rect, id: &ObjectId, x: i32, y: i32) {
        let Some(s) = self.surfs.get(id) else {
            return;
        };
        let Some(p) = s.buffer.as_ref().and_then(|b| b.data::<Picture>()) else {
            return;
        };
        if s.scale == self.k {
            p.blit(on, d, x, y);
        } else {
            let mut own = Surface::new(p.w, p.h);
            let all = own.bounds();
            p.blit(&mut own, all, 0, 0);
            let big = own.resized(p.w * self.k / s.scale, p.h * self.k / s.scale);
            let part = Rect::new(d.x - x, d.y - y, d.w, d.h).clip(&big.bounds());
            on.draw(&big, part, x + part.x, y + part.y, 1.0);
        }
    }

    /// What changed on the screen since last asked.
    pub fn take_damage(&mut self) -> Vec<Rect> {
        std::mem::take(&mut self.damage)
    }

    /// Desktop mode: all of one app's windows, bottom to top, cut to `d`.
    pub fn draw_task(&self, on: &mut Surface, d: Rect, task: u32) {
        for id in self
            .stack()
            .into_iter()
            .filter(|id| self.surfs.get(id).is_some_and(|s| s.task == task))
        {
            let (x, y) = self.place(&id, 0);
            self.blit_surf(on, d, &id, x, y);
        }
    }

    /// Whether an app waits to be told that it may draw again.
    pub fn waiting(&self) -> bool {
        self.surfs
            .values()
            .any(|s| self.visible(s.task) && !s.frames.is_empty())
    }
    pub fn frames_done(&mut self) {
        let t = now();
        let shown: Vec<u32> = self
            .tasks
            .iter()
            .map(|t| t.id)
            .filter(|t| self.visible(*t))
            .collect();
        for s in self.surfs.values_mut().filter(|s| shown.contains(&s.task)) {
            for f in s.frames.drain(..) {
                f.done(t);
            }
        }
    }

    // --- fingers and keys ----

    fn under(&self, x: f32, y: f32) -> Option<(ObjectId, (f32, f32))> {
        let k = self.k as f32;
        self.stack().into_iter().rev().find_map(|id| {
            let s = self.surfs.get(&id)?;
            let (px, py) = self.place(&id, 0);
            let (lx, ly) = ((x - px as f32) / k, (y - py as f32) / k);
            let (w, h) = s.size();
            let r = if s.geometry.is_some() {
                s.window()
            } else {
                Rect::new(0, 0, w, h)
            };
            r.has(lx, ly).then_some((id, (px as f32, py as f32)))
        })
    }

    pub fn finger(&mut self, what: Touch, id: i32, x: f32, y: f32) {
        let k = self.k as f64;
        let (time, serial) = (now(), self.serial());
        if what == Touch::Down {
            let hit = self.under(x, y);
            // Beside an open menu: it closes, and nothing else happens.
            let menu = self
                .order
                .iter()
                .rev()
                .find(|o| {
                    self.surfs.get(o).is_some_and(|s| {
                        matches!(s.role, Role::Popup { .. }) && Some(s.task) == self.front
                    })
                })
                .cloned();
            if let Some(m) = menu
                && hit.as_ref().is_none_or(|h| !self.belongs(&h.0, &m))
            {
                if let Some(Surf {
                    role: Role::Popup { popup, .. },
                    ..
                }) = self.surfs.get(&m)
                {
                    popup.popup_done();
                }
                return;
            }
            let Some(h) = hit else { return };
            self.fingers.insert(id, h);
        }
        let Some((on, at)) = self.fingers.get(&id).cloned() else {
            return;
        };
        let Some(s) = self.surfs.get(&on) else { return };
        let (lx, ly) = ((x - at.0) as f64 / k, (y - at.1) as f64 / k);
        for t in self
            .touches
            .iter()
            .filter(|t| t.id().same_client_as(&s.res.id()))
        {
            match what {
                Touch::Down => t.down(serial, time, &s.res, id, lx, ly),
                Touch::Move => t.motion(time, id, lx, ly),
                Touch::Up => t.up(serial, time, id),
                Touch::Cancel => t.cancel(),
            }
            if what != Touch::Cancel {
                t.frame();
            }
        }
        match what {
            Touch::Up => drop(self.fingers.remove(&id)),
            Touch::Cancel => self.fingers.clear(),
            _ => {}
        }
    }

    // --- the pointer ----

    /// The pointer is at x, y on the screen. Apps under it are told; over the shell's own parts nobody is.
    pub fn pointer_to(&mut self, x: f32, y: f32) {
        self.pos = (x, y);
        let Some((id, at)) = self.under(x, y) else {
            return self.pointer_away();
        };
        let k = self.k as f64;
        let (lx, ly) = ((x - at.0) as f64 / k, (y - at.1) as f64 / k);
        let fresh = self.over.as_ref() != Some(&id);
        if fresh {
            self.pointer_away();
        }
        let (time, serial) = (now(), self.serial());
        let Some(s) = self.surfs.get(&id) else { return };
        for p in self
            .pointers
            .iter()
            .filter(|p| p.id().same_client_as(&s.res.id()))
        {
            if fresh {
                p.enter(serial, &s.res, lx, ly);
            } else {
                p.motion(time, lx, ly);
            }
            if p.version() >= 5 {
                p.frame();
            }
        }
        self.over = Some(id);
    }

    /// The pointer is over nothing of any app.
    pub fn pointer_away(&mut self) {
        let Some(id) = self.over.take() else { return };
        let serial = self.serial();
        let Some(s) = self.surfs.get(&id) else { return };
        for p in self
            .pointers
            .iter()
            .filter(|p| p.id().same_client_as(&s.res.id()))
        {
            p.leave(serial, &s.res);
            if p.version() >= 5 {
                p.frame();
            }
        }
    }

    /// A button of the mouse, by its kernel code. The window it is over comes to the front first.
    pub fn pointer_button(&mut self, button: u32, down: bool) {
        if down
            && self.desktop
            && let Some(task) = self
                .over
                .as_ref()
                .and_then(|o| self.surfs.get(o))
                .map(|s| s.task)
            && Some(task) != self.front
        {
            self.raise(task);
            let (x, y) = self.pos;
            self.pointer_to(x, y);
        }
        let serial = self.serial();
        let Some(s) = self.over.as_ref().and_then(|o| self.surfs.get(o)) else {
            return;
        };
        let time = now();
        let state = if down {
            wl_pointer::ButtonState::Pressed
        } else {
            wl_pointer::ButtonState::Released
        };
        for p in self
            .pointers
            .iter()
            .filter(|p| p.id().same_client_as(&s.res.id()))
        {
            p.button(serial, time, button, state);
            if p.version() >= 5 {
                p.frame();
            }
        }
    }

    /// The wheel: steps down (positive) or up, and sideways.
    pub fn pointer_wheel(&mut self, down: f32, right: f32) {
        let Some(s) = self.over.as_ref().and_then(|o| self.surfs.get(o)) else {
            return;
        };
        let time = now();
        for p in self
            .pointers
            .iter()
            .filter(|p| p.id().same_client_as(&s.res.id()))
        {
            for (axis, v) in [
                (wl_pointer::Axis::VerticalScroll, down),
                (wl_pointer::Axis::HorizontalScroll, right),
            ] {
                if v != 0.0 {
                    p.axis(time, axis, v as f64 * 10.0);
                }
            }
            if p.version() >= 5 {
                p.frame();
            }
        }
    }

    fn fingers_away(&mut self) {
        if let Some(&id) = self.fingers.keys().next() {
            self.finger(Touch::Cancel, id, 0.0, 0.0);
        }
    }

    /// Whether a surface is part of a menu, or of one opened from it.
    fn belongs(&self, id: &ObjectId, menu: &ObjectId) -> bool {
        let mut at = id.clone();
        for _ in 0..16 {
            if at == *menu
                || matches!(
                    self.surfs.get(&at).map(|s| &s.role),
                    Some(Role::Popup { .. })
                )
            {
                return true;
            }
            match self.surfs.get(&at).map(|s| &s.role) {
                Some(Role::Part { parent, .. }) => at = parent.clone(),
                _ => return false,
            }
        }
        false
    }

    fn press(&mut self, code: u32, shift: bool) {
        let Some(f) = self
            .focus
            .as_ref()
            .and_then(|o| self.surfs.get(o))
            .map(|s| s.res.id())
        else {
            return;
        };
        let t = now();
        let mods = shift as u32;
        for (what, down) in [(0, true), (1, true), (1, false), (0, false)] {
            let serial = self.serial();
            for k in self.keyboards.iter().filter(|k| k.id().same_client_as(&f)) {
                let state = if down {
                    wl_keyboard::KeyState::Pressed
                } else {
                    wl_keyboard::KeyState::Released
                };
                if what == 1 {
                    k.key(serial, t, code, state);
                } else if shift {
                    k.key(serial, t, SHIFT, state);
                    k.modifiers(serial, if down { mods } else { 0 }, 0, 0, 0);
                }
            }
        }
    }

    /// A key of a real keyboard, as it is.
    pub fn hard_key(&mut self, code: u16, v: i32) {
        let bit = match code {
            42 | 54 => 1,
            29 | 97 => 4,
            56 => 8,
            125 | 126 => 64,
            100 => 128,
            _ => 0,
        };
        if v == 1 && code == 58 {
            self.mods.1 ^= 2;
        }
        if v == 1 {
            self.mods.0 |= bit
        } else if v == 0 {
            self.mods.0 &= !bit
        }
        if v > 1 {
            return; // apps repeat keys themselves
        }
        let Some(f) = self
            .focus
            .as_ref()
            .and_then(|o| self.surfs.get(o))
            .map(|s| s.res.id())
        else {
            return;
        };
        let (t, mods) = (now(), self.mods);
        let serial = self.serial();
        for k in self.keyboards.iter().filter(|k| k.id().same_client_as(&f)) {
            k.key(
                serial,
                t,
                code as u32,
                if v == 1 {
                    wl_keyboard::KeyState::Pressed
                } else {
                    wl_keyboard::KeyState::Released
                },
            );
            if bit != 0 || code == 58 {
                k.modifiers(serial, mods.0, 0, mods.1, 0);
            }
        }
    }

    pub fn back(&mut self) {
        self.press(KEY_BACK, false);
    }

    pub fn typed(&mut self, k: Key) {
        match k {
            Key::Back => self.press(14, false),
            Key::Enter => self.press(28, false),
            Key::Char(c) => {
                let f = self
                    .focus
                    .as_ref()
                    .and_then(|o| self.surfs.get(o))
                    .map(|s| s.res.id());
                if let Some(t) = self
                    .texts
                    .iter()
                    .find(|t| t.enabled && f.as_ref().is_some_and(|f| t.res.id().same_client_as(f)))
                {
                    match &t.res {
                        Field::V2(x) => x.commit_string(c.to_string()),
                        Field::V3(x) => {
                            x.commit_string(Some(c.to_string()));
                            x.done(t.commits);
                        }
                    }
                } else if let Some((code, shift)) = key_for(c) {
                    self.press(code, shift);
                }
            }
            _ => {}
        }
    }

    // --- windows ----

    /// Which app a connection belongs to: the one we started, or a child of it.
    fn task_of(&mut self, c: &Client) -> u32 {
        let pid = c.get_credentials(&self.dh).map(|c| c.pid).unwrap_or(0);
        let mut at = Some(pid);
        for _ in 0..8 {
            let Some(p) = at.filter(|p| *p > 1) else {
                break;
            };
            if let Some(t) = self.tasks.iter().find(|t| t.pid == p) {
                return t.id;
            }
            at = parent_of(p);
        }
        // Or it lost its parents: what we start carries a mark, and passes it on.
        let app = std::fs::read(format!("/proc/{pid}/environ"))
            .ok()
            .and_then(|e| {
                let mark = e
                    .split(|b| *b == 0)
                    .find_map(|v| v.strip_prefix(MARK.as_bytes())?.strip_prefix(b"="))?;
                String::from_utf8(mark.to_vec()).ok()
            });
        if let Some(t) = self.tasks.iter().find(|t| Some(&t.app) == app.as_ref()) {
            return t.id;
        }
        // Started by something else. It gets a place of its own, but doesn't push itself to the front.
        let rect = self.next_rect();
        let id = self.next;
        self.next += 1;
        self.tasks.insert(
            0,
            Task {
                id,
                app: app.unwrap_or_else(|| format!("pid-{pid}")),
                pid,
                child: None,
                ours: false,
                shown: false,
                rect,
                min: false,
                max: false,
            },
        );
        id
    }

    fn configure(&mut self, id: &ObjectId) {
        let serial = self.serial();
        let task = self.surfs.get(id).map(|s| s.task);
        let (k, a) = (self.k, task.map_or(self.area, |t| self.box_of(t)));
        let (desktop, front, max) = (
            self.desktop,
            task.is_some() && task == self.front,
            task.is_some_and(|t| self.tasks.iter().any(|x| x.id == t && x.max)),
        );
        let Some(Surf {
            role:
                Role::Window {
                    xdg,
                    top,
                    parent,
                    configured,
                    ..
                },
            ..
        }) = self.surfs.get_mut(id)
        else {
            return;
        };
        let states = |l: &[xdg_toplevel::State]| {
            l.iter()
                .flat_map(|s| (*s as u32).to_ne_bytes())
                .collect::<Vec<u8>>()
        };
        if parent.is_some() {
            top.configure(0, 0, states(&[xdg_toplevel::State::Activated]));
        } else {
            let mut st = vec![];
            if !desktop || max {
                st.push(xdg_toplevel::State::Maximized);
            }
            if !desktop || front {
                st.push(xdg_toplevel::State::Activated);
            }
            top.configure(a.w / k, a.h / k, states(&st));
        }
        xdg.configure(serial);
        *configured = true;
    }

    fn all_of(&self, id: &ObjectId) -> Rect {
        let (x, y) = self.place(id, 0);
        let (w, h) = self.surfs.get(id).map_or((0, 0), |s| s.size());
        Rect::new(x, y, w * self.k, h * self.k)
    }

    fn commit(&mut self, id: &ObjectId) {
        let before = self.all_of(id);
        let Some(s) = self.surfs.get_mut(id) else {
            return;
        };
        let p = std::mem::take(&mut s.pending);
        s.frames.extend(p.frames);
        if let Some(k) = p.scale {
            s.scale = k.max(1);
        }
        if p.geometry.is_some() {
            s.geometry = p.geometry;
        }
        let had = s.buffer.is_some();
        if let Some(b) = p.buffer {
            let old = std::mem::replace(&mut s.buffer, b);
            if let Some(o) = old.filter(|o| Some(o) != s.buffer.as_ref()) {
                o.release();
            }
        }
        let (has, task, scale, top) = (s.buffer.is_some(), s.task, s.scale, s.role != Role::None);
        let fresh = match &s.role {
            Role::Window { configured, .. } | Role::Popup { configured, .. } => !configured && !has,
            _ => false,
        };
        if fresh {
            if let Role::Popup {
                xdg,
                popup,
                at,
                configured,
                ..
            } = &mut s.role
            {
                let (xdg, popup, at) = (xdg.clone(), popup.clone(), *at);
                *configured = true;
                popup.configure(at.x, at.y, at.w, at.h);
                xdg.configure(self.serial());
            } else {
                self.configure(id);
            }
            return;
        }
        if !top {
            return;
        }
        let after = self.all_of(id);
        if Some(task) == self.front {
            if had != has || before != after {
                self.damage.extend([before, after]);
            } else if has {
                let k = self.k;
                for d in p.damage {
                    // From the picture's own pixels to the screen's.
                    let (x, y) = (d.x.max(0) * k / scale, d.y.max(0) * k / scale);
                    let (w, h) = (
                        (d.w.min(1 << 14) * k + scale - 1) / scale,
                        (d.h.min(1 << 14) * k + scale - 1) / scale,
                    );
                    self.damage
                        .push(Rect::new(after.x + x, after.y + y, w, h).clip(&after));
                }
            }
        }
        if had != has && self.surfs.get(id).is_some_and(|s| s.is_window()) {
            if has {
                let front = self.front;
                if let Some(t) = self.tasks.iter_mut().find(|t| t.id == task)
                    && !std::mem::replace(&mut t.shown, true)
                {
                    let app = t.app.clone();
                    if front == Some(task) {
                        self.damage = vec![self.area];
                    }
                    self.news.push(News::Ready(app));
                }
            }
            self.refocus();
        }
    }

    fn forget(&mut self, id: &ObjectId) {
        let r = self.all_of(id);
        let Some(s) = self.surfs.remove(id) else {
            return;
        };
        self.order.retain(|o| o != id);
        if let Some(b) = &s.buffer {
            b.release();
        }
        for x in self.surfs.values_mut() {
            x.parts.retain(|p| p != id);
        }
        self.fingers.retain(|_, f| f.0 != *id);
        if Some(s.task) == self.front {
            self.damage.push(r);
        }
        self.after_window(s.task);
    }

    /// A window closed: was it the app's last?
    fn after_window(&mut self, task: u32) {
        if self
            .focus
            .as_ref()
            .is_some_and(|f| self.surfs.get(f).is_none_or(|s| !s.is_window()))
        {
            self.focus = None;
        }
        self.refocus();
        if self.tasks.iter().any(|t| t.id == task && t.shown)
            && !self.surfs.values().any(|s| s.task == task && s.is_window())
        {
            self.task_gone(task);
        }
    }

    /// Where a menu goes: beside its anchor, and moved back onto the screen when it doesn't fit.
    fn popup_at(&self, parent: &ObjectId, p: &Positioner) -> Rect {
        let (a, g) = (p.anchor, p.gravity);
        let left = |e: u32| matches!(e, 3 | 5 | 6);
        let right = |e: u32| matches!(e, 4 | 7 | 8);
        let up = |e: u32| matches!(e, 1 | 5 | 7);
        let down = |e: u32| matches!(e, 2 | 6 | 8);
        let x = if left(p.edge) {
            a.x
        } else if right(p.edge) {
            a.x + a.w
        } else {
            a.x + a.w / 2
        };
        let y = if up(p.edge) {
            a.y
        } else if down(p.edge) {
            a.y + a.h
        } else {
            a.y + a.h / 2
        };
        let x = if left(g) {
            x - p.size.0
        } else if right(g) {
            x
        } else {
            x - p.size.0 / 2
        } + p.offset.0;
        let y = if up(g) {
            y - p.size.1
        } else if down(g) {
            y
        } else {
            y - p.size.1 / 2
        } + p.offset.1;
        let (px, py) = self.place(parent, 0);
        let pg = self
            .surfs
            .get(parent)
            .map(|p| p.window())
            .unwrap_or_default();
        let k = self.k;
        let (ox, oy) = ((px - self.area.x) / k + pg.x, (py - self.area.y) / k + pg.y);
        let (w, h) = (self.area.w / k, self.area.h / k);
        let x = (x + ox).min(w - p.size.0).max(0) - ox;
        let y = (y + oy).min(h - p.size.1).max(0) - oy;
        Rect::new(x, y, p.size.0, p.size.1)
    }
}

// --- the protocol -------------------------------------------------------

macro_rules! bind {
    ($($i:ty),*) => { $(impl GlobalDispatch<$i, ()> for State {
        fn bind(_: &mut State, _: &DisplayHandle, _: &Client, new: New<$i>, _: &(), init: &mut DataInit<'_, State>) {
            init.init(new, ());
        }
    })* };
}
bind!(
    WlCompositor,
    WlSubcompositor,
    WlDataDeviceManager,
    XdgWmBase,
    ZxdgDecorationManagerV1,
    ZwpTextInputManagerV3,
    ZwpTextInputManagerV2
);

/// For objects whose requests need no answer.
macro_rules! ignore {
    ($($i:ty, $d:ty);*) => { $(impl Dispatch<$i, $d> for State {
        fn request(_: &mut State, _: &Client, _: &$i, _: <$i as Resource>::Request, _: &$d, _: &DisplayHandle, _: &mut DataInit<'_, State>) {}
    })* };
}
ignore!(WlRegion, (); WlCallback, (); WlBuffer, Picture; WlOutput, ());

impl GlobalDispatch<WlShm, ()> for State {
    fn bind(
        _: &mut State,
        _: &DisplayHandle,
        _: &Client,
        new: New<WlShm>,
        _: &(),
        init: &mut DataInit<'_, State>,
    ) {
        let s = init.init(new, ());
        s.format(wl_shm::Format::Argb8888);
        s.format(wl_shm::Format::Xrgb8888);
    }
}

impl GlobalDispatch<WlOutput, ()> for State {
    fn bind(
        st: &mut State,
        _: &DisplayHandle,
        _: &Client,
        new: New<WlOutput>,
        _: &(),
        init: &mut DataInit<'_, State>,
    ) {
        let o = init.init(new, ());
        st.describe(&o);
        st.outputs.push(o);
    }
}

impl GlobalDispatch<WlSeat, ()> for State {
    fn bind(
        _: &mut State,
        _: &DisplayHandle,
        _: &Client,
        new: New<WlSeat>,
        _: &(),
        init: &mut DataInit<'_, State>,
    ) {
        let s = init.init(new, ());
        s.capabilities(
            wl_seat::Capability::Touch
                | wl_seat::Capability::Keyboard
                | wl_seat::Capability::Pointer,
        );
        if s.version() >= 2 {
            s.name("seat0".into());
        }
    }
}

impl Dispatch<WlCompositor, ()> for State {
    fn request(
        st: &mut State,
        c: &Client,
        _: &WlCompositor,
        r: wl_compositor::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        match r {
            wl_compositor::Request::CreateSurface { id } => {
                let res = init.init(id, ());
                let _ = c;
                st.surfs.insert(
                    res.id(),
                    Surf {
                        res,
                        role: Role::None,
                        pending: Pending::default(),
                        buffer: None,
                        frames: vec![],
                        scale: 1,
                        geometry: None,
                        parts: vec![],
                        task: 0,
                    },
                );
            }
            wl_compositor::Request::CreateRegion { id } => drop(init.init(id, ())),
            _ => {}
        }
    }
}

impl Dispatch<WlSurface, ()> for State {
    fn request(
        st: &mut State,
        _: &Client,
        s: &WlSurface,
        r: wl_surface::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        let id = s.id();
        if let wl_surface::Request::Commit = r {
            return st.commit(&id);
        }
        let Some(x) = st.surfs.get_mut(&id) else {
            return;
        };
        match r {
            wl_surface::Request::Attach { buffer, .. } => x.pending.buffer = Some(buffer),
            wl_surface::Request::Damage {
                x: a,
                y: b,
                width,
                height,
            } => {
                let k = x.pending.scale.unwrap_or(x.scale).max(1);
                x.pending.damage.push(Rect::new(
                    a.saturating_mul(k),
                    b.saturating_mul(k),
                    width.saturating_mul(k),
                    height.saturating_mul(k),
                ));
            }
            wl_surface::Request::DamageBuffer {
                x: a,
                y: b,
                width,
                height,
            } => x.pending.damage.push(Rect::new(a, b, width, height)),
            wl_surface::Request::Frame { callback } => {
                let c = init.init(callback, ());
                x.pending.frames.push(c);
            }
            wl_surface::Request::SetBufferScale { scale } => x.pending.scale = Some(scale),
            _ => {}
        }
    }
    fn destroyed(st: &mut State, _: ClientId, s: &WlSurface, _: &()) {
        st.forget(&s.id());
    }
}

impl Dispatch<WlSubcompositor, ()> for State {
    fn request(
        st: &mut State,
        _: &Client,
        _: &WlSubcompositor,
        r: wl_subcompositor::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        if let wl_subcompositor::Request::GetSubsurface {
            id,
            surface,
            parent,
        } = r
        {
            let (s, p) = (surface.id(), parent.id());
            init.init(id, s.clone());
            let task = st.surfs.get(&p).map_or(0, |p| p.task);
            if let Some(x) = st.surfs.get_mut(&s) {
                (x.role, x.task) = (
                    Role::Part {
                        parent: p.clone(),
                        at: (0, 0),
                    },
                    task,
                );
            }
            if let Some(x) = st.surfs.get_mut(&p) {
                x.parts.push(s);
            }
        }
    }
}

impl Dispatch<WlSubsurface, ObjectId> for State {
    fn request(
        st: &mut State,
        _: &Client,
        _: &WlSubsurface,
        r: wl_subsurface::Request,
        id: &ObjectId,
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        match r {
            wl_subsurface::Request::SetPosition { x, y } => {
                let before = st.all_of(id);
                if let Some(Surf {
                    role: Role::Part { at, .. },
                    ..
                }) = st.surfs.get_mut(id)
                {
                    *at = (x, y);
                }
                let after = st.all_of(id);
                if st.surfs.get(id).is_some_and(|s| Some(s.task) == st.front) {
                    st.damage.extend([before, after]);
                }
            }
            wl_subsurface::Request::PlaceAbove { sibling }
            | wl_subsurface::Request::PlaceBelow { sibling } => {
                for x in st.surfs.values_mut() {
                    if let (Some(a), Some(b)) = (
                        x.parts.iter().position(|p| p == id),
                        x.parts.iter().position(|p| *p == sibling.id()),
                    ) {
                        let me = x.parts.remove(a);
                        x.parts.insert(b.min(x.parts.len()), me);
                    }
                }
            }
            _ => {}
        }
    }
    fn destroyed(st: &mut State, _: ClientId, _: &WlSubsurface, id: &ObjectId) {
        let r = st.all_of(id);
        for x in st.surfs.values_mut() {
            x.parts.retain(|p| p != id);
        }
        if let Some(s) = st.surfs.get_mut(id) {
            s.role = Role::None;
            if Some(s.task) == st.front {
                st.damage.push(r);
            }
        }
    }
}

impl Dispatch<WlShm, ()> for State {
    fn request(
        _: &mut State,
        _: &Client,
        shm: &WlShm,
        r: wl_shm::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        if let wl_shm::Request::CreatePool { id, fd, size } = r {
            match Pool::new(fd, size.max(0) as usize) {
                Some(p) => drop(init.init(id, Arc::new(p))),
                None => shm.post_error(wl_shm::Error::InvalidFd, "can't map this memory"),
            }
        }
    }
}

impl Dispatch<WlShmPool, Arc<Pool>> for State {
    fn request(
        _: &mut State,
        _: &Client,
        res: &WlShmPool,
        r: wl_shm_pool::Request,
        pool: &Arc<Pool>,
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        match r {
            wl_shm_pool::Request::CreateBuffer {
                id,
                offset,
                width,
                height,
                stride,
                format,
            } => {
                let right = offset >= 0
                    && width > 0
                    && height > 0
                    && width <= 1 << 14
                    && height <= 1 << 14
                    && stride >= width * 4;
                let alpha = format == WEnum::Value(wl_shm::Format::Argb8888);
                if !right || (!alpha && format != WEnum::Value(wl_shm::Format::Xrgb8888)) {
                    return res.post_error(
                        wl_shm::Error::InvalidStride,
                        "a picture like this can't be shown",
                    );
                }
                init.init(
                    id,
                    Picture {
                        pool: pool.clone(),
                        offset: offset as usize,
                        w: width,
                        h: height,
                        stride: stride as usize,
                        alpha,
                    },
                );
            }
            wl_shm_pool::Request::Resize { size } if !pool.remap(size.max(0) as usize) => {
                res.post_error(wl_shm::Error::InvalidFd, "can't map this memory")
            }
            _ => {}
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn request(
        st: &mut State,
        _: &Client,
        _: &WlSeat,
        r: wl_seat::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        match r {
            wl_seat::Request::GetKeyboard { id } => {
                let k = init.init(id, ());
                if let Some((fd, size)) = &st.keymap {
                    k.keymap(wl_keyboard::KeymapFormat::XkbV1, fd.as_fd(), *size);
                }
                if k.version() >= 4 {
                    k.repeat_info(25, 500);
                }
                if let Some(s) = st
                    .focus
                    .as_ref()
                    .and_then(|f| st.surfs.get(f))
                    .filter(|s| s.res.id().same_client_as(&k.id()))
                {
                    k.enter(st.serial, &s.res, vec![]);
                    k.modifiers(st.serial, 0, 0, 0, 0);
                }
                st.keyboards.push(k);
            }
            wl_seat::Request::GetTouch { id } => {
                let t = init.init(id, ());
                st.touches.push(t);
            }
            wl_seat::Request::GetPointer { id } => {
                let p = init.init(id, ());
                st.pointers.push(p);
            }
            _ => {}
        }
    }
}
impl Dispatch<WlKeyboard, ()> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &WlKeyboard,
        _: wl_keyboard::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
    }
    fn destroyed(st: &mut State, _: ClientId, k: &WlKeyboard, _: &()) {
        st.keyboards.retain(|o| o != k);
    }
}
impl Dispatch<WlPointer, ()> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &WlPointer,
        _: wl_pointer::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
    }
    fn destroyed(st: &mut State, _: ClientId, p: &WlPointer, _: &()) {
        st.pointers.retain(|o| o != p);
    }
}
impl Dispatch<WlTouch, ()> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &WlTouch,
        _: wl_touch::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
    }
    fn destroyed(st: &mut State, _: ClientId, t: &WlTouch, _: &()) {
        st.touches.retain(|o| o != t);
    }
}

// --- copy and paste ----

impl Dispatch<WlDataDeviceManager, ()> for State {
    fn request(
        st: &mut State,
        _: &Client,
        _: &WlDataDeviceManager,
        r: wl_data_device_manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        match r {
            wl_data_device_manager::Request::CreateDataSource { id } => {
                drop(init.init(id, Mutex::new(vec![])))
            }
            wl_data_device_manager::Request::GetDataDevice { id, .. } => {
                let d = init.init(id, ());
                st.devices.push(d);
            }
            _ => {}
        }
    }
}
impl Dispatch<WlDataSource, Mutex<Vec<String>>> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &WlDataSource,
        r: wl_data_source::Request,
        types: &Mutex<Vec<String>>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        if let (wl_data_source::Request::Offer { mime_type }, Ok(mut t)) = (r, types.lock()) {
            t.push(mime_type);
        }
    }
    fn destroyed(st: &mut State, _: ClientId, s: &WlDataSource, _: &Mutex<Vec<String>>) {
        if st.clipboard.as_ref() == Some(s) {
            st.clipboard = None;
        }
    }
}
impl Dispatch<WlDataDevice, ()> for State {
    fn request(
        st: &mut State,
        _: &Client,
        d: &WlDataDevice,
        r: wl_data_device::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        if let wl_data_device::Request::SetSelection { source, .. } = r {
            // Only the app in front may change what was copied.
            if st.focus.as_ref().is_none_or(|f| !f.same_client_as(&d.id())) {
                return;
            }
            if let Some(old) = std::mem::replace(&mut st.clipboard, source)
                .filter(|o| Some(o) != st.clipboard.as_ref())
            {
                old.cancelled();
            }
            st.offer_clipboard();
        }
    }
    fn destroyed(st: &mut State, _: ClientId, d: &WlDataDevice, _: &()) {
        st.devices.retain(|o| o != d);
    }
}
impl Dispatch<WlDataOffer, WlDataSource> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &WlDataOffer,
        r: wl_data_offer::Request,
        src: &WlDataSource,
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        if let wl_data_offer::Request::Receive { mime_type, fd } = r {
            src.send(mime_type, fd.as_fd());
        }
    }
}

// --- windows and menus ----

impl Dispatch<XdgWmBase, ()> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &XdgWmBase,
        r: xdg_wm_base::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        match r {
            xdg_wm_base::Request::CreatePositioner { id } => {
                drop(init.init(id, Mutex::new(Positioner::default())))
            }
            xdg_wm_base::Request::GetXdgSurface { id, surface } => {
                drop(init.init(id, surface.id()))
            }
            _ => {}
        }
    }
}

impl Dispatch<XdgPositioner, Mutex<Positioner>> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &XdgPositioner,
        r: xdg_positioner::Request,
        p: &Mutex<Positioner>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        let Ok(mut p) = p.lock() else { return };
        match r {
            xdg_positioner::Request::SetSize { width, height } => {
                p.size = (width.clamp(1, 1 << 14), height.clamp(1, 1 << 14))
            }
            xdg_positioner::Request::SetAnchorRect {
                x,
                y,
                width,
                height,
            } => p.anchor = Rect::new(x, y, width, height),
            xdg_positioner::Request::SetAnchor { anchor } => {
                p.edge = anchor.into_result().unwrap_or(Anchor::None) as u32
            }
            xdg_positioner::Request::SetGravity { gravity } => {
                p.gravity = gravity.into_result().unwrap_or(Gravity::None) as u32
            }
            xdg_positioner::Request::SetOffset { x, y } => p.offset = (x, y),
            _ => {}
        }
    }
}

impl Dispatch<XdgSurface, ObjectId> for State {
    fn request(
        st: &mut State,
        c: &Client,
        xdg: &XdgSurface,
        r: xdg_surface::Request,
        id: &ObjectId,
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        match r {
            xdg_surface::Request::GetToplevel { id: new } => {
                let top = init.init(new, id.clone());
                let task = st.task_of(c);
                if let Some(s) = st.surfs.get_mut(id) {
                    s.role = Role::Window {
                        xdg: xdg.clone(),
                        top,
                        parent: None,
                        title: String::new(),
                        configured: false,
                    };
                    s.task = task;
                    st.order.push(id.clone());
                }
            }
            xdg_surface::Request::GetPopup {
                id: new,
                parent,
                positioner,
            } => {
                let popup = init.init(new, id.clone());
                let parent = parent.and_then(|p| p.data::<ObjectId>().cloned());
                let p = positioner
                    .data::<Mutex<Positioner>>()
                    .and_then(|p| p.lock().ok().map(|p| p.clone()))
                    .unwrap_or_default();
                let at = parent
                    .as_ref()
                    .map(|o| st.popup_at(o, &p))
                    .unwrap_or_default();
                let task = parent
                    .as_ref()
                    .and_then(|p| st.surfs.get(p))
                    .map_or(0, |p| p.task);
                if let Some(s) = st.surfs.get_mut(id) {
                    s.role = Role::Popup {
                        xdg: xdg.clone(),
                        popup,
                        parent,
                        at,
                        configured: false,
                    };
                    s.task = task;
                    st.order.push(id.clone());
                }
            }
            xdg_surface::Request::SetWindowGeometry {
                x,
                y,
                width,
                height,
            } => {
                if let Some(s) = st.surfs.get_mut(id) {
                    s.pending.geometry = Some(Rect::new(x, y, width, height));
                }
            }
            _ => {}
        }
    }
}

impl State {
    /// The app took a window or menu away but may still use its surface.
    fn unrole(&mut self, id: &ObjectId) {
        let r = self.all_of(id);
        self.order.retain(|o| o != id);
        let Some(s) = self.surfs.get_mut(id) else {
            return;
        };
        s.role = Role::None;
        let task = s.task;
        if Some(task) == self.front {
            self.damage.push(r);
        }
        self.after_window(task);
    }
}

impl Dispatch<XdgToplevel, ObjectId> for State {
    fn request(
        st: &mut State,
        _: &Client,
        _: &XdgToplevel,
        r: xdg_toplevel::Request,
        id: &ObjectId,
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        match r {
            xdg_toplevel::Request::SetParent { parent: p } => {
                let p = p.and_then(|p| p.data::<ObjectId>().cloned());
                if let Some(Surf {
                    role: Role::Window { parent, .. },
                    ..
                }) = st.surfs.get_mut(id)
                {
                    *parent = p.filter(|p| p != id);
                }
            }
            xdg_toplevel::Request::SetTitle { title: t } => {
                if let Some(Surf {
                    role: Role::Window { title, .. },
                    ..
                }) = st.surfs.get_mut(id)
                {
                    *title = t;
                }
            }
            // Apps fill the screen already; they only need an answer.
            xdg_toplevel::Request::SetMaximized
            | xdg_toplevel::Request::UnsetMaximized
            | xdg_toplevel::Request::SetFullscreen { .. }
            | xdg_toplevel::Request::UnsetFullscreen => {
                if matches!(
                    st.surfs.get(id).map(|s| &s.role),
                    Some(Role::Window {
                        configured: true,
                        ..
                    })
                ) {
                    st.configure(id);
                }
            }
            _ => {}
        }
    }
    fn destroyed(st: &mut State, _: ClientId, _: &XdgToplevel, id: &ObjectId) {
        st.unrole(id);
    }
}

impl Dispatch<XdgPopup, ObjectId> for State {
    fn request(
        st: &mut State,
        _: &Client,
        _: &XdgPopup,
        r: xdg_popup::Request,
        id: &ObjectId,
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        if let xdg_popup::Request::Reposition { positioner, token } = r {
            let p = positioner
                .data::<Mutex<Positioner>>()
                .and_then(|p| p.lock().ok().map(|p| p.clone()))
                .unwrap_or_default();
            let Some(Surf {
                role: Role::Popup {
                    parent: Some(o), ..
                },
                ..
            }) = st.surfs.get(id)
            else {
                return;
            };
            let (new, before, serial) = (st.popup_at(o, &p), st.all_of(id), st.serial);
            if let Some(Surf {
                role: Role::Popup { at, popup, xdg, .. },
                ..
            }) = st.surfs.get_mut(id)
            {
                *at = new;
                popup.repositioned(token);
                popup.configure(new.x, new.y, new.w, new.h);
                xdg.configure(serial);
            }
            let after = st.all_of(id);
            st.damage.extend([before, after]);
        }
    }
    fn destroyed(st: &mut State, _: ClientId, _: &XdgPopup, id: &ObjectId) {
        st.unrole(id);
    }
}

impl Dispatch<ZxdgDecorationManagerV1, ()> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &ZxdgDecorationManagerV1,
        r: zxdg_decoration_manager_v1::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        if let zxdg_decoration_manager_v1::Request::GetToplevelDecoration { id, .. } = r {
            init.init(id, ())
                .configure(zxdg_toplevel_decoration_v1::Mode::ServerSide);
        }
    }
}
impl Dispatch<ZxdgToplevelDecorationV1, ()> for State {
    fn request(
        _: &mut State,
        _: &Client,
        d: &ZxdgToplevelDecorationV1,
        r: zxdg_toplevel_decoration_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        if !matches!(r, zxdg_toplevel_decoration_v1::Request::Destroy) {
            d.configure(zxdg_toplevel_decoration_v1::Mode::ServerSide);
        }
    }
}

// --- text fields ----

impl Dispatch<ZwpTextInputManagerV3, ()> for State {
    fn request(
        st: &mut State,
        _: &Client,
        _: &ZwpTextInputManagerV3,
        r: zwp_text_input_manager_v3::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        if let zwp_text_input_manager_v3::Request::GetTextInput { id, .. } = r {
            let res = init.init(id, ());
            if let Some(s) = st
                .focus
                .as_ref()
                .and_then(|f| st.surfs.get(f))
                .filter(|s| s.res.id().same_client_as(&res.id()))
            {
                res.enter(&s.res);
            }
            st.texts.push(TextInput {
                res: Field::V3(res),
                enabled: false,
                wanted: None,
                commits: 0,
            });
        }
    }
}
impl Dispatch<ZwpTextInputV3, ()> for State {
    fn request(
        st: &mut State,
        _: &Client,
        res: &ZwpTextInputV3,
        r: zwp_text_input_v3::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        let focused = st
            .focus
            .as_ref()
            .is_some_and(|f| f.same_client_as(&res.id()));
        let Some(t) = st.texts.iter_mut().find(|t| t.res.id() == res.id()) else {
            return;
        };
        match r {
            zwp_text_input_v3::Request::Enable => t.wanted = Some(true),
            zwp_text_input_v3::Request::Disable => t.wanted = Some(false),
            zwp_text_input_v3::Request::Commit => {
                t.commits = t.commits.wrapping_add(1);
                if let Some(on) = t.wanted.take() {
                    t.enabled = on;
                    if focused {
                        st.news.push(News::Keys(on));
                    }
                }
            }
            _ => {}
        }
    }
    fn destroyed(st: &mut State, _: ClientId, res: &ZwpTextInputV3, _: &()) {
        st.texts.retain(|t| t.res.id() != res.id());
    }
}

impl Dispatch<ZwpTextInputManagerV2, ()> for State {
    fn request(
        st: &mut State,
        _: &Client,
        _: &ZwpTextInputManagerV2,
        r: zwp_text_input_manager_v2::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        if let zwp_text_input_manager_v2::Request::GetTextInput { id, .. } = r {
            let res = init.init(id, ());
            if let Some(s) = st
                .focus
                .as_ref()
                .and_then(|f| st.surfs.get(f))
                .filter(|s| s.res.id().same_client_as(&res.id()))
            {
                res.enter(st.serial, &s.res);
            }
            st.texts.push(TextInput {
                res: Field::V2(res),
                enabled: false,
                wanted: None,
                commits: 0,
            });
        }
    }
}
impl Dispatch<ZwpTextInputV2, ()> for State {
    fn request(
        st: &mut State,
        _: &Client,
        res: &ZwpTextInputV2,
        r: zwp_text_input_v2::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        use zwp_text_input_v2::{InputPanelVisibility, Request};
        let focused = st
            .focus
            .as_ref()
            .is_some_and(|f| f.same_client_as(&res.id()));
        let Some(t) = st.texts.iter_mut().find(|t| t.res.id() == res.id()) else {
            return;
        };
        let mut keys = |on: bool| {
            if focused {
                st.news.push(News::Keys(on));
            }
            let state = if on {
                InputPanelVisibility::Visible
            } else {
                InputPanelVisibility::Hidden
            };
            // Where it is doesn't matter to apps: they get a smaller window instead.
            res.input_panel_state(state, 0, 0, 0, 0);
        };
        match r {
            Request::Enable { .. } => t.enabled = true,
            Request::Disable { .. } => {
                t.enabled = false;
                keys(false);
            }
            Request::ShowInputPanel => keys(true),
            Request::HideInputPanel => keys(false),
            _ => {}
        }
    }
    fn destroyed(st: &mut State, _: ClientId, res: &ZwpTextInputV2, _: &()) {
        st.texts.retain(|t| t.res.id() != res.id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(
            (key_for('a'), key_for('A'), key_for('?'), key_for(' ')),
            (
                Some((30, false)),
                Some((30, true)),
                Some((53, true)),
                Some((57, false))
            )
        );
        assert_eq!(
            (key_for('m'), key_for('`'), key_for('\\'), key_for('é')),
            (
                Some((50, false)),
                Some((41, false)),
                Some((43, false)),
                None
            )
        );
    }
}
