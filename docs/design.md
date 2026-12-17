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

| Source directory | Responsibility |
|---|---|
| `src/draw/` | Surfaces, text, icons, Material colours and motion |
| `src/apps/` | App discovery, GTK and Qt themes, terminal and Waydroid |
| `src/launcher/` | Gestures, panels, recent apps, calculator and clock |
| `src/native/` | Built-in app toolkit, setup, settings and other apps |
| `src/screen/` | Display planes, rotation, touch, keyboard, buttons and Wayland |
| `src/services/` | Device information and D-Bus services |
| `src/users/` | Unlocking, login and accounts |

`src/config.rs` defines settings and defaults. `src/launcher/mod.rs` takes input and time
and returns actions for `src/screen/kms.rs`. This separation lets the tests and
`--picture` run without display hardware.

## Rotation

The kernel's accelerometer (IIO) says which way is up. Layers are turned once, when they are copied to the
display, so a sideways shell moves as smoothly as an upright one. The processor draws only the moment of
turning. Without a sensor, `PSHELL_TURN=FILE` reads the quarter turns, 0 to 3, from a file.

Upright, the status bar goes around a camera cutout. Sideways, only a deep one, such as a notch, gets a strip
of the screen to itself.

## Built-in apps

They run inside the shell. An app describes what it shows as a `View`: a title and a list of rows, cells,
switches and fields. The toolkit lays that out, draws it, scrolls it and reports taps. Anything slow goes
through `cx.work(...)`, on a thread, and comes back through `App::done`. A crash on such a thread doesn't end
the shell.

## Limits

- The shell opens the display and input devices itself, so it needs a seat of its own, and an account in the
  groups `video` and `input`.
- Automatic rotation requires a supported motion sensor.
- The timer runs while the shell does. It doesn't wake a sleeping device.
- `packaging/build.sh armhf` relies on Rust's plain ARMv7 target. Flags that name the processor produce
  instructions a Tegra 2 doesn't have.

## Screenshots

The power menu and Print Screen capture the compositor's current scene in its logical orientation.
They use the same layers as scanout, including Wayland app buffers. Only a capture needs to compose
the layers on the CPU when scanout normally uses hardware planes. A background worker encodes and
saves the PNG. Completed images are available through Gallery, including from the capture notification.

For development, `SIGUSR1` writes the latest capture to `$XDG_RUNTIME_DIR/pshell.png`
in an unlocked session outside setup.

## Pictures

    pshell --size 1440x3040 --app-picture files out.png --hand "tap 300,900; wait 1"

`--hand` plays steps first: `tap`, `hold`, `drag`, `type`, `show APP`, `recents`, `lock`, `button`, `ring`,
`sms`, `note`, `music`, `wait`.
