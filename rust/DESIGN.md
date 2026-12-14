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

## Order of work

1. Launcher: home pages, dock, folders, app list, menus. *(here now)*
2. The bars, the shade, the lock screen.
3. The Wayland compositor, so that apps open in it. Until then this can't replace the Python shell.
4. The keyboard, recents, calls and messages.
5. The bundled apps, one at a time. Until then the Python ones run as ordinary apps.

The Python shell stays the one that gets installed until step 4 is done.
