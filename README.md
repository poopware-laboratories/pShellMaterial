<p align="center"><img src="data/logos/phone.svg" width="150" alt=""></p>
<h1 align="center">pShellMaterial</h1>
<p align="center">An Android-style Material 3 shell for Linux phones and tablets.</p>
<p align="center">
  <a href="docs/install.md"><b>Install guide</b></a> ·
  <a href="https://github.com/poopware-laboratories/pShellMaterial/releases/latest">Download</a> ·
  <a href="docs/install.md#what-it-cant-do-yet">Limitations</a> ·
  <a href="docs/design.md">How it works</a>
</p>

![Home screen, app drawer, quick settings, search with the keyboard, and recent apps](docs/phone.png)

pShellMaterial puts a home screen, app drawer, lock screen, quick settings, notifications, a touch
keyboard and its own apps on a Linux phone, in one small Rust program that is also its Wayland
server. It needs no graphics chip: on a 2011 Motorola Xoom it runs at 60 fps.

![The home screen and Settings on a tablet](docs/tablet.png)

> **Early version.** It has run on one tablet and in virtual machines, not yet on a phone. See
> [what it can't do yet](docs/install.md#what-it-cant-do-yet).

## Install

**[Follow the install guide](docs/install.md).** It covers downloading, installing, starting the
shell at every boot, going back, and fixing common problems.

In short: download `pshellmaterial` and `poopterm` for your system from the
[releases](https://github.com/poopware-laboratories/pShellMaterial/releases/latest), install both,
add yourself to the `video` and `input` groups, and start it with greetd. Packages exist for:

| System | 64-bit ARM | 32-bit ARM | x86-64 |
| --- | :---: | :---: | :---: |
| Debian 13, Mobian | ✓ | ✓ | ✓ |
| postmarketOS edge, Alpine edge | ✓ | build it | ✓ |
| Arch, Arch Linux ARM | build it | build it | ✓ |
| Fedora | ✓ (Poopterm: build it) | – | ✓ |
| NixOS (flake) | ✓ | – | ✓ |

Releases up to 26.12.0 are the older shell in Python and Qt, kept on the [python-shell](https://github.com/poopware-laboratories/pShellMaterial/tree/python-shell) branch.

## What's in it

**The shell:** home screen with folders and a dock, app drawer with search, recent apps, quick
settings, notifications, a lock screen with PIN, password and fingerprint, a first-start setup, and
several users with their own login screen.

**Apps:** Settings, Phone, Messages, Files, Gallery, Music, Flick (YouTube), Notes, Calendar,
Calculator, Clock, and [Poopterm](https://github.com/poopware-laboratories/poopterm), the terminal.
Flick is built into the shell. Choose an Invidious or Piped API, or select **Direct YouTube** in
Flick with `yt-dlp` installed. Direct mode sends search and playback requests to YouTube.

Other Linux apps run beside them, and Android apps through Waydroid. On big screens, **desktop mode**
(Settings > Display) gives windows, a taskbar and a mouse.

**Your colours everywhere:** pick a colour or let the wallpaper choose it. GTK, libadwaita, Qt and
KDE apps can follow it too.

**Made for small, slow devices:** it drives the display itself, moves layers with the display
hardware where it can, blurs only where memory allows, and leaves out what isn't installed.

### Gestures

| Gesture | Does |
| --- | --- |
| Swipe up on the home screen | App drawer |
| Swipe up from the bottom of an app | Home |
| Swipe up from the bottom and pause | Recent apps; swipe a card up to close it |
| Swipe along the bottom bar | The app before this one |
| Pull down from the top | Quick settings and notifications |
| Swipe in from a side, or Esc | Back |
| Hold an icon or the wallpaper | Home settings, widgets and icon actions |
| Hold an icon on home, then move | Move it; drop it on another for a folder |
| Press the power button | Screen off |
| Hold the power button | Screenshot, lock, sleep, switch user, restart, power off |
| Press Print Screen | Take a screenshot |

Screenshots go to **Pictures/Screenshots** (using your configured Pictures folder). Tap the saved
notification to open that image in Gallery. Capture is available in an unlocked session after leaving setup.

### Home widgets

Hold the wallpaper, choose **Widgets**, then select **Clock** or **Calendar Agenda**. Hold a
widget to move, resize or remove it. Drag it by its body to move it, or choose **Resize** and
drag or tap the new bottom-right cell. Hold a moving widget by a side of the screen to change
pages. A highlighted rectangle shows a valid destination. Tap outside the grid to cancel.

The Clock opens the Clock app. The Agenda shows events from the built-in Calendar and opens
the selected event on tap. Positions and sizes are saved per user. If rotation temporarily
leaves less room, the widgets fit the available grid and recover their saved layout when you
rotate back.

### Settings worth knowing

- **Status bar:** date, network speed, and camera cutout presets (punch holes, notches, islands).
- **Lock screen:** clock position and size, notification style, shortcuts in its corners.
- **Sound:** a volume for each app (needs `pactl`).
- **Display > Blur:** off by default below 2 GB of memory.
- **Keyboard:** QWERTY, QWERTZ or AZERTY; hold a key for accents and numbers; an emoji page.
- **Terminal:** install a newer Poopterm for yourself, and undo it.
- `PSHELLMATERIAL_SCALE=2` in `/etc/environment` overrides the automatic size;
  `--skip-setup` or `PSHELLMATERIAL_SKIP_SETUP=1` skips first-start setup for the session.
  You can also skip from the Welcome screen or run setup again from **Settings > About this device**.

### What it uses

Only D-Bus and a font (Inter, Noto Sans or DejaVu Sans) are required. Everything else is optional,
and the shell hides what's missing:

| For | Install |
| --- | --- |
| Wi-Fi, calls, SMS | NetworkManager, ModemManager |
| Fingerprint unlock | fprintd |
| Vibration and sounds | feedbackd, or `pw-play` and a sound theme |
| Music | `pw-cat`, `pacat` or `aplay`; `curl` for YouTube |
| Videos | mpv, Celluloid, VLC, `gst-play-1.0` or `ffplay` |
| A volume for each app | `pactl` |
| Emoji in colour | Noto Color Emoji |
| Several users and a login screen | greetd |
| Firefox with its address bar at the bottom | `firefox-esr-mobile-config` or `mobile-config-firefox` |
| Android apps | Waydroid, a kernel with binder, and PipeWire or PulseAudio |
| Theming Qt Widgets apps | `qt6ct` |

## For developers

    cargo build --release --locked
    cargo test --locked --config profile.test.opt-level=1
    tools/licences.py --check

Preview without a phone, on Linux or a Mac:

    target/release/pshell --size 1080x2400 --picture home.png
    target/release/pshell --size 1280x800 --app-picture settings settings.png

Cross-compile one static file, or a Debian package:

    rustup target add aarch64-unknown-linux-musl
    packaging/build.sh arm64          # also armhf and amd64
    packaging/build-deb.sh arm64

Tests against a pretend modem, fingerprint reader and music player, on Linux:

    dbus-run-session -- sh -c 'DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS \
      FAKES=$PWD/tests/fakes.py cargo test with_ -- --ignored --test-threads=1'

`vm/start` opens an Arch Linux ARM test machine in QEMU and `vm/sync` puts your build in it;
`vm/build.sh` makes its disk.

To release, run `packaging/bump.sh 26.12.4` (the next version), commit, and push the tag
`v26.12.4`. CI builds every package and publishes them.

| Folder | Holds |
| --- | --- |
| `src/launcher/` | home, drawer, quick settings, keyboard, lock screen, recent apps |
| `src/native/` | the built-in apps |
| `src/screen/` | display, rotation, input and the Wayland server |
| `src/services/` | Wi-Fi, calls, media, sound and device information |
| `src/users/` | accounts, login and locking |
| `src/apps/` | finding apps, theming them, the terminal and Waydroid |
| `src/draw/` | icons; the rest of the drawing is in [pshell-kit](https://github.com/poopware-laboratories/pshell-kit) |
| `data/` | icons, wallpapers, logos, theme files, and a Wayland protocol |
| `session/` | files for greetd, PAM, udev and login screens |
| `packaging/` | Debian, Fedora, Arch, Alpine and Nix packages |
| `docs/` | the install guide, how it works, and pictures |
| `tests/`, `tools/`, `vm/` | test stand-ins, licence and logo scripts, the test machine |

## Licence

[AGPL-3.0-or-later](LICENSE). Google and LineageOS artwork is Apache-2.0, the Fossify Notes icon
GPL-3.0-only, and the [wallpapers](data/wallpapers/README.md) Apache-2.0, CC0 or public domain. See
[copyright](packaging/copyright), the [licence texts](LICENSES/) and the
[library notices](packaging/licences.txt); run `tools/licences.py` after changing dependencies.
