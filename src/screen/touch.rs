// SPDX-License-Identifier: AGPL-3.0-or-later
//! Touchscreens, buttons and keyboards, straight from the kernel. The pointer of a virtual machine counts as a finger.

use crate::launcher::Touch;
use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const EV_REL: u16 = 2;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_HWHEEL: u16 = 6;
const REL_WHEEL: u16 = 8;
const SLOT: u16 = 0x2f;
const X: u16 = 0x35;
const Y: u16 = 0x36;
const FINGER: u16 = 0x39;
const PEN_X: u16 = 0;
const PEN_Y: u16 = 1;
const KEY_A: usize = 30;
const BUTTON: u16 = 0x110;
const ON_PAD: usize = 0x145;
const TOUCHING: u16 = 0x14a;
const KEY_POWER: u16 = 116;
const KEY_QUIETER: u16 = 114;
const KEY_LOUDER: u16 = 115;
/// The kernel's event: two machine words of time, then type, code and value.
const WORDS: usize = 2 * size_of::<usize>();
const SIZE: usize = WORDS + 8;

pub struct Device {
    pub file: File,
    range: Option<[(i32, i32); 2]>,
    keyboard: bool,
    /// One pointer instead of fingers.
    pointer: bool,
    /// A mouse: it moves by steps, and has buttons and a wheel.
    mouse: bool,
    rel: (i32, i32),
    wheel: (i32, i32),
    slot: usize,
    fingers: [Finger; 10],
}

#[derive(Clone, Copy, Default)]
struct Finger {
    at: (i32, i32),
    down: bool,
    was: bool,
    moved: bool,
}

#[derive(Debug, PartialEq)]
pub enum Event {
    /// What, which finger, and where.
    Touch(Touch, i32, f32, f32),
    /// The power button, and whether it went down.
    Power(bool),
    /// A volume button: -1 or 1 while it is held, then 0.
    Volume(i32),
    /// A key of a real keyboard: its code, and 0 for up, 1 for down, 2 while it repeats.
    Key(u16, i32),
    /// A mouse moved by this much.
    Move(f32, f32),
    /// A button of a mouse, by its kernel code, and whether it went down.
    Click(u16, bool),
    /// The wheel: steps down and to the right.
    Wheel(f32, f32),
    /// Where a mouse or a virtual machine's pointer is on the panel, and whether it is pressed, to show it.
    Pointer(f32, f32, bool),
}

fn range(f: &File, axis: u16) -> Option<(i32, i32)> {
    let mut v = [0i32; 6]; // value, minimum, maximum, fuzz, flat, resolution
    // EVIOCGABS(axis): read a struct input_absinfo.
    let ask =
        2u32 << 30 | (size_of_val(&v) as u32) << 16 | (b'E' as u32) << 8 | (0x40 + axis as u32);
    // SAFETY: the kernel writes one input_absinfo, which is these six numbers.
    let ok = unsafe { libc::ioctl(f.as_raw_fd(), ask as _, v.as_mut_ptr()) } >= 0;
    (ok && v[2] > v[1]).then_some((v[1], v[2]))
}

/// The keys and buttons a device has, as bits.
fn keys(f: &File) -> [u8; 96] {
    let mut v = [0u8; 96];
    // EVIOCGBIT(EV_KEY).
    let ask = 2u32 << 30 | (v.len() as u32) << 16 | (b'E' as u32) << 8 | (0x20 + EV_KEY as u32);
    // SAFETY: the kernel writes at most the length given.
    unsafe { libc::ioctl(f.as_raw_fd(), ask as _, v.as_mut_ptr()) };
    v
}

pub fn devices() -> Vec<Device> {
    let mut out = vec![];
    for e in std::fs::read_dir("/dev/input")
        .into_iter()
        .flatten()
        .flatten()
    {
        if !e.file_name().to_string_lossy().starts_with("event") {
            continue;
        }
        use std::os::unix::fs::OpenOptionsExt;
        let Ok(file) = File::options()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(e.path())
        else {
            continue;
        };
        let bits = keys(&file);
        let has = |k: usize| bits[k / 8] >> (k % 8) & 1 == 1;
        let axes = |x, y| range(&file, x).zip(range(&file, y)).map(|(x, y)| [x, y]);
        let fingers = axes(X, Y);
        let pointer =
            fingers.is_none() && (has(BUTTON as usize) || has(TOUCHING as usize)) && !has(ON_PAD);
        let range = if pointer { axes(PEN_X, PEN_Y) } else { fingers };
        // Buttons but no place on the panel: it moves by steps.
        let mouse = pointer && range.is_none();
        let pointer = pointer && !mouse;
        let keyboard = has(KEY_A);
        if keyboard {
            // Otherwise what is typed, passwords too, also goes to the text console below.
            // SAFETY: EVIOCGRAB takes a number.
            unsafe { libc::ioctl(file.as_raw_fd(), 0x4004_4590u32 as _, 1) };
        }
        out.push(Device {
            file,
            range,
            keyboard,
            pointer,
            mouse,
            rel: (0, 0),
            wheel: (0, 0),
            slot: 0,
            fingers: Default::default(),
        });
    }
    out
}

impl Device {
    pub fn read(&mut self, w: i32, h: i32, out: &mut Vec<Event>) {
        let mut b = [0u8; SIZE * 64];
        while let Ok(n) = self.file.read(&mut b) {
            if n == 0 {
                break;
            }
            for e in b[..n].as_chunks::<SIZE>().0 {
                let e = &e[WORDS..];
                let (kind, code) = (
                    u16::from_ne_bytes([e[0], e[1]]),
                    u16::from_ne_bytes([e[2], e[3]]),
                );
                self.take(
                    kind,
                    code,
                    i32::from_ne_bytes([e[4], e[5], e[6], e[7]]),
                    w,
                    h,
                    out,
                );
            }
        }
    }

    fn take(&mut self, kind: u16, code: u16, v: i32, w: i32, h: i32, out: &mut Vec<Event>) {
        match (kind, code) {
            (EV_KEY, KEY_POWER) if v < 2 => out.push(Event::Power(v == 1)),
            (EV_KEY, KEY_QUIETER | KEY_LOUDER) if v < 2 => out.push(Event::Volume(if v == 0 {
                0
            } else if code == KEY_LOUDER {
                1
            } else {
                -1
            })),
            (EV_KEY, BUTTON..=0x112) if self.mouse && v < 2 => out.push(Event::Click(code, v == 1)),
            (EV_REL, REL_X) if self.mouse => self.rel.0 += v,
            (EV_REL, REL_Y) if self.mouse => self.rel.1 += v,
            (EV_REL, REL_WHEEL) if self.mouse => self.wheel.0 -= v,
            (EV_REL, REL_HWHEEL) if self.mouse => self.wheel.1 += v,
            (EV_SYN, 0) if self.mouse => {
                let (rel, wheel) = (std::mem::take(&mut self.rel), std::mem::take(&mut self.wheel));
                if rel != (0, 0) {
                    out.push(Event::Move(rel.0 as f32, rel.1 as f32));
                }
                if wheel != (0, 0) {
                    out.push(Event::Wheel(wheel.0 as f32, wheel.1 as f32));
                }
            }
            (EV_KEY, BUTTON | TOUCHING) if self.pointer => self.fingers[0].down = v > 0,
            (EV_ABS, PEN_X) if self.pointer => {
                (self.fingers[0].at.0, self.fingers[0].moved) = (v, true)
            }
            (EV_ABS, PEN_Y) if self.pointer => {
                (self.fingers[0].at.1, self.fingers[0].moved) = (v, true)
            }
            (EV_KEY, 1..=255) if self.keyboard => out.push(Event::Key(code, v)),
            (EV_ABS, SLOT) => self.slot = v.max(0) as usize,
            (EV_ABS, FINGER | X | Y) => {
                let Some(f) = self.fingers.get_mut(self.slot) else {
                    return;
                };
                match code {
                    FINGER => f.down = v >= 0,
                    X => (f.at.0, f.moved) = (v, true),
                    _ => (f.at.1, f.moved) = (v, true),
                }
            }
            (EV_SYN, 0) => {
                let Some([x, y]) = self.range else { return };
                let map = |v: i32, r: (i32, i32), size: i32| {
                    (v - r.0) as f32 / (r.1 - r.0 + 1) as f32 * size as f32
                };
                let f = &self.fingers[0];
                if self.pointer && (f.moved || f.was != f.down) {
                    out.push(Event::Pointer(map(f.at.0, x, w), map(f.at.1, y, h), f.down));
                }
                for (i, f) in self.fingers.iter_mut().enumerate() {
                    let what = match (f.was, f.down) {
                        (false, true) => Touch::Down,
                        (true, false) => Touch::Up,
                        (true, true) if f.moved => Touch::Move,
                        _ => continue,
                    };
                    (f.was, f.moved) = (f.down, false);
                    out.push(Event::Touch(
                        what,
                        i as i32,
                        map(f.at.0, x, w),
                        map(f.at.1, y, h),
                    ));
                }
                self.fingers[0].moved = false;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_fingers() {
        let mut d = Device {
            file: File::open("/dev/null").unwrap(),
            range: Some([(0, 1023), (0, 1023)]),
            keyboard: false,
            pointer: false,
            mouse: false,
            rel: (0, 0),
            wheel: (0, 0),
            slot: 0,
            fingers: Default::default(),
        };
        let mut out = vec![];
        for (k, c, v) in [
            (3, FINGER, 5),
            (3, X, 512),
            (3, Y, 256),
            (0, 0, 0),
            (3, SLOT, 1),
            (3, FINGER, 6),
            (3, X, 1),
            (0, 0, 0),
            (3, SLOT, 0),
            (3, X, 0),
            (0, 0, 0),
            (3, FINGER, -1),
            (0, 0, 0),
            (1, KEY_POWER, 1),
        ] {
            d.take(k, c, v, 1280, 800, &mut out);
        }
        assert_eq!(
            out,
            [
                Event::Touch(Touch::Down, 0, 640.0, 200.0),
                Event::Touch(Touch::Down, 1, 1.25, 0.0),
                Event::Touch(Touch::Move, 0, 0.0, 200.0),
                Event::Touch(Touch::Up, 0, 0.0, 200.0),
                Event::Power(true)
            ]
        );
    }

    #[test]
    fn a_mouse() {
        let mut d = Device {
            file: File::open("/dev/null").unwrap(),
            range: None,
            keyboard: false,
            pointer: false,
            mouse: true,
            rel: (0, 0),
            wheel: (0, 0),
            slot: 0,
            fingers: Default::default(),
        };
        let mut out = vec![];
        for (k, c, v) in [
            (EV_REL, REL_X, 5),
            (EV_REL, REL_Y, -3),
            (EV_SYN, 0, 0),
            (EV_KEY, BUTTON, 1),
            (EV_SYN, 0, 0),
            (EV_KEY, BUTTON, 0),
            (EV_KEY, 0x111, 1),
            (EV_REL, REL_WHEEL, -1),
            (EV_SYN, 0, 0),
            (EV_SYN, 0, 0),
        ] {
            d.take(k, c, v, 1280, 800, &mut out);
        }
        assert_eq!(
            out,
            [
                Event::Move(5.0, -3.0),
                Event::Click(0x110, true),
                Event::Click(0x110, false),
                Event::Click(0x111, true),
                // The wheel turned towards the user once: one step down.
                Event::Wheel(1.0, 0.0),
            ]
        );
    }

    #[test]
    fn a_virtual_machine() {
        let mut d = Device {
            file: File::open("/dev/null").unwrap(),
            range: Some([(0, 1023), (0, 1023)]),
            keyboard: true,
            pointer: true,
            mouse: false,
            rel: (0, 0),
            wheel: (0, 0),
            slot: 0,
            fingers: Default::default(),
        };
        let mut out = vec![];
        for (k, c, v) in [
            (3, PEN_X, 512),
            (3, PEN_Y, 256),
            (0, 0, 0),
            (1, BUTTON, 1),
            (0, 0, 0),
            (1, BUTTON, 0),
            (0, 0, 0),
            (1, 30, 1),
        ] {
            d.take(k, c, v, 1280, 800, &mut out);
        }
        assert_eq!(
            out,
            [
                // Where the ring goes: moved, pressed and let go.
                Event::Pointer(640.0, 200.0, false),
                Event::Pointer(640.0, 200.0, true),
                Event::Touch(Touch::Down, 0, 640.0, 200.0),
                Event::Pointer(640.0, 200.0, false),
                Event::Touch(Touch::Up, 0, 640.0, 200.0),
                Event::Key(30, 1)
            ]
        );
    }
}
