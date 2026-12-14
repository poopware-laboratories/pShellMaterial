# How it works

The goal: LineageOS's launcher, Trebuchet, as smooth as the hardware allows, on phones and tablets with
Linux. The Xoom (Tegra 2, 1 GB, no usable GPU) is the slowest device we care about.

## Drawing

Here the screen is made of **layers**, such as the wallpaper, the icons and a sheet above them, of which at
most three show at a time. A layer is drawn once, and after that an animation only changes where it is.

- Where the display controller has planes, as on the Xoom, each layer is one: the hardware blends and moves
  them without the CPU.
- Elsewhere the CPU puts the same layers together.

So opening the app list, turning a page and scrolling must not draw anything. `Launcher::redraws` counts
what was drawn, and a test keeps it at zero for those three.

Measured on the Xoom (`pshellmaterial --demo`, 1280x800, 60 Hz): 60.0 fps with no late frame and 0.11 ms of
work per frame, in 22 MB. With the CPU putting the layers together: 17 fps.

## Parts

| File | |
|---|---|
| `surface.rs`, `text.rs`, `icons.rs` | pixels, text, glyphs and the icons of apps |
| `theme.rs`, `theming.rs` | Material 3 colours from a seed, and the same for GTK and Qt apps |
| `motion.rs` | springs, flings and touch speed |
| `config.rs` | every setting and its default, in one JSON file |
| `launcher.rs`, `launcher/` | everything the shell does, without knowing about any hardware |
| `native/` | the toolkit of the built-in apps, and the apps |
| `wl.rs` | the Wayland server for other apps |
| `kms.rs`, `touch.rs` | the real screen, touchscreen, keyboard and buttons |
| `system.rs`, `wifi.rs`, `modem.rs`, `line.rs`, `media.rs`, `finger.rs` | system services, over D-Bus |
| `lock.rs`, `greetd.rs`, `people.rs` | who may unlock, logging in, accounts |

`launcher.rs` takes fingers, time and news, and gives back `Action`s for `kms.rs` to carry out. That is why
the tests, and `--picture`, run on any computer.

## Built-in apps

They run inside the shell. An app describes what it shows as a `View`: a title and a list of rows, cells,
switches and fields. The toolkit lays that out, draws it, scrolls it and reports taps. Anything slow goes
through `cx.work(...)`, on a thread, and comes back through `App::done`. A crash on such a thread doesn't end
the shell.

## Limits

- The shell opens the display and input devices itself, so it needs a seat of its own, and an account in the
  groups `video` and `input`.
- The screen keeps the orientation it starts with.
- The timer runs while the shell does. It doesn't wake a sleeping device.
- `packaging/build.sh armhf` relies on Rust's plain ARMv7 target. Flags that name the processor produce
  instructions a Tegra 2 doesn't have.

## Pictures

    pshell --size 1440x3040 --app-picture files out.png --hand "tap 300,900; wait 1"

`--hand` plays steps first: `tap`, `hold`, `drag`, `type`, `show APP`, `recents`, `lock`, `button`, `ring`,
`sms`, `note`, `music`, `wait`.
