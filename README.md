<p align="center"><img src="qml/logos/phone.svg" width="150" alt=""></p>
<h1 align="center">pShellMaterial</h1>
<p align="center">An Android-style Material 3 shell for Linux phones, tablets and desktops.</p>

![Home screen, app drawer, quick settings, keyboard and Firefox](screenshots/phone.png)

Gesture navigation, Material 3 colours from one seed colour or your wallpaper, a lock
screen, calls and messages, its own apps and on-screen keyboard, and a GTK/Qt theme that
gives other apps the same colours. On bigger screens it becomes a desktop with a taskbar
and floating windows.

**This is an early version. It has run on a Motorola Xoom tablet and in virtual machines, not on a phone yet:** see
[what is untested](#not-tested-yet).

> **Releases from 26.12.1 on, and the APT repository, are the new shell, written in Rust:** its
> README is on the [rust-shell](../../tree/rust-shell) branch. This page is the Python and QML
> version, last released as [26.12.0](https://github.com/poopware-laboratories/pShellMaterial/releases/tag/v26.12.0).

## Install

It is all Python and QML, so one package serves every processor your distribution builds
Qt for: 64-bit ARM, x86-64, and 32-bit ARM, including chips without NEON such as Tegra 2.

**Debian 13 or newer**

    echo 'deb [trusted=yes] https://poopware-laboratories.github.io/pooplabs-apt-repo/ ./' | sudo tee /etc/apt/sources.list.d/pooplabs.list
    sudo apt update && sudo apt install pshellmaterial

The repository now has the Rust shell. For this version, install the .deb from release 26.12.0
with `sudo apt install ./pshellmaterial_26.12.0_all.deb` instead.

`trusted=yes` is there because the repository is not signed yet. Its
[page](https://poopware-laboratories.github.io/pooplabs-apt-repo/) shows the signed line once it is.

**Others**, with the files from [release 26.12.0](https://github.com/poopware-laboratories/pShellMaterial/releases/tag/v26.12.0):

| System | Command |
| --- | --- |
| Fedora | `sudo dnf install ./pshellmaterial-*.noarch.rpm` |
| Arch, Arch Linux ARM | `sudo pacman -U pshellmaterial-*.pkg.tar.*`, or `makepkg -si` in `packaging/arch` |
| Alpine edge, postmarketOS edge | `sudo apk add --allow-untrusted ./pshellmaterial-*.apk` |
| Nix | `nix run github:poopware-laboratories/pShellMaterial`; NixOS: `nixosModules.default` in the flake |
| Anything else | `sudo PREFIX=/usr packaging/install.sh`, once the packages below are there |

Then choose **pShellMaterial** on your login screen. To start in it directly, or to use
its own login screen, see the greetd example in `session/greetd.toml`.
`PSHELLMATERIAL_SCALE` in `/etc/environment` sets the screen scale; it is 2 unless set.

**Use Qt 6.9 or newer.** Up to 6.8, which Debian 13 ships, Qt disconnects GTK 4 apps when
they move a menu or tooltip, and the app closes.

### What it uses

PySide6, the Qt 6 Wayland Compositor QML module, Qt Virtual Keyboard, dbus-python and
PyGObject are required. The rest is optional, and the shell leaves out what is missing:

| For | Install |
| --- | --- |
| Wi-Fi, calls, SMS, mobile data | NetworkManager, ModemManager |
| Fingerprint unlock | fprintd |
| Vibration | feedbackd |
| Sounds | feedbackd, or `pw-play` (pipewire-bin) and a sound theme such as `ocean-sound-theme` |
| Several users, and a login screen | greetd |
| Firefox with its address bar at the bottom | `firefox-esr-mobile-config` (Debian) or `mobile-config-firefox` (postmarketOS, AUR) |
| Android apps | waydroid, a kernel with binder, and PulseAudio or pipewire-pulse |
| Theming Qt Widgets apps | `qt6ct` |

## Try it without installing

In a window on any computer, with the mouse as a finger. Wi-Fi, battery and calls are
pretend ones, and your own GTK/Qt settings are left alone:

    pip install PySide6
    ./run
    ./run --size 1280x800     # the tablet and desktop layout

Or as a real Linux machine, with Arch Linux ARM in QEMU on an Apple Silicon Mac or an
arm64 Linux computer:

    vm/start                  # phone
    vm/start --tablet
    vm/ssh                    # a shell inside it
    vm/sync                   # copy your changes into it

The disk image is not in this repository. `vm/build.sh` makes it on an arm64 Linux, and
says at the top what it needs; first create a key with
`ssh-keygen -t ed25519 -N "" -f vm/id_ed25519`. The account is `phone`, password `phone`.

| Gesture | Does |
| --- | --- |
| Swipe up on home | App drawer |
| Swipe up from the pill | Home |
| Swipe up from the pill and hold | Recents |
| Swipe sideways on the pill | Previous / next app |
| Pull down from the top, or on home | Quick settings and notifications |
| Swipe in from either edge, or Esc | Back |
| Hold an icon or the wallpaper | Menu |
| Hold an icon on the home screen, then move | Move it; stay at the edge for another page, drop on an icon to swap |
| Pull the app drawer down | Close it |
| Swipe up on the taskbar (tablets) | Home; all apps when already there; hold for recents |

## First start

![The steps of the setup on a phone](screenshots/setup-phone.png)

The first time someone uses the shell it walks them through language, Wi-Fi, colours and
wallpaper, phone, tablet or desktop layout, and the screen lock. Every choice applies at
once and is in Settings too, and every step can be passed. Wi-Fi is left out on a device
without it, and fingerprints without a reader. It is asked once per user, not after an
update, and never on the login screen. Settings > About this device > "Run the setup
again" brings it back.

For ready-made images, set `PSHELLMATERIAL_SKIP_SETUP=1` in `/etc/environment`, start with
`--skip-setup`, or ship a `~/.local/state/pshellmaterial/settings.json` in `/etc/skel`.

The language is for dates, and for apps from their next start; the shell's own words are
only in English so far.

## Looks

With a working GPU the shell uses blurred glass for the app drawer, quick settings,
power menu, recents and keyboard, and springier motion. On software rendering it
falls back to solid colours. Settings > Display can force either.

On tablets and monitors (both sides at least 600 wide) there is a taskbar, and from
1100 wide apps float in windows you can move, resize, minimise and maximise.
Settings > Home screen can force or turn off both.

## Terminal

The Terminal app is [Poopterm](https://github.com/poopware-laboratories/poopterm),
unmodified, with its own tabs, menus, themes, panes and shortcuts switched off. The
shell draws Material tabs and an extra key row around it and gives it your colours,
also while it is open. It uses its own settings file, so a Poopterm you set up
yourself is not touched.

Settings > Terminal installs and updates it: from a release package when there is one
for the processor, otherwise by building the release on the device. An update only
replaces the old version after the new one has started, and can be undone.

    pshellmaterial terminal check | install | rollback | remove

## Lock screen

A PIN or the account password, plus fingerprints. The first unlock after starting
always needs the PIN or password. After five wrong tries there is a wait, from 30
seconds up to an hour.

## Status bar

Settings > Status bar has presets for punch holes, teardrops, the Galaxy S10 and
S10+, and iPhone notches and islands. The preset sizes are estimates: turn on
"Outline the cutout" and move it until the line surrounds your camera.

The optional camera island shows calls, timers, music and charging beside the camera.
The battery is green while charging, yellow from 30% and red from 15%.

Apps are laid out below the bar, never under it. The bar takes the colour at the
top of the app and turns its text light or dark to match. Full screen apps hide
the bar, but still keep clear of a cutout.

## Custom icons

- Hold an icon and choose "Change icon" to pick a symbol and colour, or a picture.
- Or drop an image named after the app into the icon folder, such as
  `notes.svg` or `org.gnome.Calculator.png`. It is picked up without a restart.
- Icon packs are folders or .zip files of such images, in `packs/` inside it.

Settings > Icons shows where the icon folder is.

## Theme other apps without the shell

    pshellmaterial theming apply '#3c7d3f' --dark
    pshellmaterial theming remove

`remove` puts back every file that was changed. Apps pick the theme up the next
time they start.

| Toolkit | How |
| --- | --- |
| GTK 3 | Own theme, selected through gsettings |
| GTK 4, libadwaita | Colours and shapes imported into `gtk-4.0/gtk.css` |
| Qt Widgets | `qt5ct` / `qt6ct` palette and stylesheet |
| Qt Quick | Material style with your colours |
| KDE apps | Colours merged into `kdeglobals` |

Flatpak apps cannot see these files unless you allow it.

## Layout

    pshellmaterial/brand.py    the name, in one place
    pshellmaterial/theming/    colours, GTK and Qt output, apply and undo
    pshellmaterial/backend.py  settings, app list, launching; what QML talks to
    pshellmaterial/config.py   every setting, its default and its limits
    pshellmaterial/system.py   Wi-Fi, mobile data, Bluetooth, torch, battery, brightness
    pshellmaterial/wifi.py     finding and joining networks through NetworkManager
    pshellmaterial/device.py   what "About this device" shows
    pshellmaterial/services.py  lock, power, sound, calls, users, terminal, Android for QML
    pshellmaterial/auth.py, fingerprint.py, users.py   who may unlock, and logging in
    pshellmaterial/phone.py    calls, messages and contacts
    pshellmaterial/terminal.py, waydroid.py
    pshellmaterial/wayland.py   keys for apps with several keyboards, such as Firefox
    pshellmaterial/notifications.py  the notification service for other apps
    pshellmaterial/sounds.py    event sounds where feedbackd is missing
    pshellmaterial/gallery.py, agenda.py, files.py, folders.py  what Gallery, Calendar, Files and home folders show
    pshellmaterial/icons.py    icon folder, packs, shapes
    qml/M3/                 Material 3 components
    qml/Shell/              home, drawer, shade, recents, lock screen, windows, taskbar
    qml/Setup/              the first-start steps; their controls are Settings' own, in qml/Apps/settings/parts
    qml/Apps/               the bundled apps and Settings
    qml/Keyboard.qml        the on-screen keyboard and its glass
    qml/Compositor.qml      the Wayland compositor (Linux only)
    session/                login manager, greetd and PAM files
    packaging/              deb, rpm, Arch, Alpine and Nix
    vm/                     the Arch Linux ARM test machine

If the Material Symbols Rounded font is installed it is used for icons;
otherwise a small built-in set of Google's Material icons (Apache 2.0) is.
The app icons are from LineageOS (Apache 2.0) and Fossify Notes (GPL 3.0), see `qml/Icons/README.md`.

Without a GPU (`QT_QUICK_BACKEND=software`) the shell keeps its animations but only moves
what has to move: no zoom, blur or dimming, and the wallpaper is painted once.

## Tests

    python3 -m unittest discover -s tests

On any computer, with real gestures and screenshots. The test's window must stay in front;
`QT_QPA_PLATFORM=offscreen` runs without one, slower and without blur:

    python3 tests/drive.py out/         # home, drawer, shade, settings
    python3 tests/drive_phone.py out/   # lock, calls, messages, keyboard, island
    python3 tests/drive_wide.py out/    # taskbar and floating windows
    python3 tests/drive_apps.py out/    # Gallery, Files and Calendar
    python3 tests/drive_setup.py out/   # the first-start setup; SIZE=1280x800 for a tablet

On Linux, the Wayland session (needs xvfb):

    python3 tests/session.py out/           # GTK and Qt apps
    python3 tests/session_phone.py out/     # pretend modem, fingerprint reader, power button
    python3 tests/session_setup.py out/     # the setup, and starting it again from Settings
    python3 tests/session_terminal.py out/  # needs the terminal installed
    python3 tests/session_apps.py out/      # Firefox
    python3 tests/session_waydroid.py out/  # needs `waydroid init` done
    python3 tests/measure.py out/           # start time, memory, idle load

## Not tested yet

It has run on real hardware, a Motorola Xoom tablet, and in virtual machines, but not on a
phone. These have only met stand-ins:

- The blurred glass on a phone's graphics chip.
- A real modem, fingerprint reader, vibration motor and suspend.
- Creating users.
- Poopterm from a release package on ARM. Its ARM packages are new, from Poopterm 26.12.2.

32-bit ARM without NEON was tested on the Xoom itself, running Debian, and in emulation on
Debian and Alpine.

## Missing

- Screen rotation, X11 apps and picture messages. The next version, being rewritten in
  Rust on the [rust-shell](../../tree/rust-shell) branch, has rotation.

## Release

Releases now come from the rust-shell branch. This version's last was 26.12.0, made with
`packaging/bump.sh`, a commit and a tag.

## Licence

AGPL-3.0-or-later. The built-in icons in `qml/M3/Icons.js` are Google's Material icons,
Apache-2.0.
