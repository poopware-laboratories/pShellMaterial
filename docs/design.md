# The shell in Rust

The goal: LineageOS's launcher, Trebuchet, as smooth as the hardware allows, on phones and tablets with
Linux. The Xoom (Tegra 2, 1 GB, no usable GPU) is the slowest device we care about.

## Drawing

Drawing every pixel of every frame is what made the Qt version slow. Here the screen is made of at most
three **layers**: the wallpaper, the icons, and a sheet above them. A layer is drawn once, and after that
an animation only changes where it is.

- On the Xoom each layer is a plane of the display controller, which blends and moves them without the CPU.
- Elsewhere the same layers are put together by the CPU, and later by a GPU.

So opening the app list, turning a page and scrolling must not draw anything. `Launcher::redraws` counts
what was drawn, and a test keeps it at zero for those three.

Measured on the Xoom (`pshell --demo`, 1280x800, 60 Hz): 60.0 fps with no late frame and 0.11 ms of work per frame,
in 22 MB. The same demo with the processor putting the layers together: 17 fps.

## Parts

| File | |
|---|---|
| `surface.rs` | pixels: filling, blending, shapes, shadows, 16-bit output |
| `text.rs` | shaping and drawing text |
| `icons.rs` | Material glyphs and the icons of installed apps |
| `theme.rs` | Material 3 colours from a seed (a port of `theming/`) |
| `config.rs`, `apps.rs` | the same settings file and the same apps as the Python shell |
| `motion.rs` | springs, flings and touch speed |
| `launcher.rs` | what the home screen does, without knowing about any hardware |
| `kms.rs`, `touch.rs` | the real screen and touchscreen (Linux) |

The program needs no C library besides the kernel: one file that can be copied to a device.

## Phone and tablet builds

The launcher, app drawer, keyboard, shade, Wayland server, Calculator, Clock and
Settings overview are in Rust. This is a test session. Power exits it. Keep
the installed Python session for lock screen, suspend and recovery. Use the
existing Python clients for other apps.

Run `cargo test --offline` with cached dependencies. Build on the host using
`./build-armv7.sh` for the Xoom or `./build-arm64.sh` for AArch64 Linux. The
ARMv7 disassembly scan counts two high-register instructions in the toolchain's
libunwind saveVFPv3 and restoreVFPv3 helpers. The tested Xoom paths ran. Avoid
Cortex-A9 target flags that generate NEON code for this tablet.

The shell needs an active Linux seat, atomic KMS, kernel input events, fonts,
and a user runtime directory. Qt apps and system controls also need their
existing installation and session services. These binaries are not Android APKs.
Tall phone panels select an integer scale automatically. Use `--scale 2` or
`--scale 3` to override it. Screen orientation follows the KMS mode at launch.
Phone checks cover rendered layouts and synthetic touch sequences, without a
physical handset.

## Native controls

At 280 by 310 dp or above, the three built-in apps share the opaque app layer.
Settings uses two columns from 880 dp. A long list uses a cached scrolling plane.
The software fallback reuses its composite surface and can copy a single opaque
app directly. Search uses the shell keyboard. Tap a value to cycle its choices.
The status bar supports the numbered battery, icon only and percentage.
Clock includes timer and stopwatch. Timer completion adds a local notification
while the shell runs. It does not wake a suspended device or survive a restart.

Twelve Settings categories include native controls or information. More settings
continues into the QML client. Security, Users, Language and Android open there
directly. Both clients must use the same state directory for settingsPage requests.
In --dry mode the shell skips saving these requests. Install matching client
sources with the shell for full functionality. Some options in the legacy client
only take effect in the Python session.

## Offscreen checks

    pshell --size 1080x2400 --app-picture settings phone.png
    pshell --size 800x360 --app-picture calculator landscape.png
    pshell --size 1280x800 --app-picture clock clock.png

The displayed hardware values are simulated. Timings measure building the first
app surface after shell initialization, excluding display transfer, animation
and PNG compression. Run `PYTHONPATH=. python3 tests/drive_settings.py` at the
project root to check the QML destinations with temporary state.
