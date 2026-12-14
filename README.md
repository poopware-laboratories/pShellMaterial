<p align="center"><img src="data/logos/phone.svg" width="150" alt=""></p>
<h1 align="center">pShellMaterial</h1>
<p align="center">An Android-style Material 3 shell for Linux phones and tablets.</p>

![Home screen, app drawer, quick settings, search with the keyboard, and recent apps](docs/phone.png)

A home screen, notifications and quick settings, a lock screen, calls and messages, and its
own apps and on-screen keyboard, with colours from one seed colour or your wallpaper. GTK and
Qt apps get the same colours.

It is one program of a few megabytes, written in Rust, and needs no GPU. On a Motorola Xoom
from 2011 the home screen moves at 60 frames per second.

![The home screen and Settings on a tablet](docs/tablet.png)

**This is an early version.** See [what is untested](#not-tested-yet) before you put it on
the only phone you have.

## Install

There are packages for 64-bit ARM, x86-64 and 32-bit ARM, including chips without NEON such as
Tegra 2.

**Debian 13 or newer**

    echo 'deb [trusted=yes] https://poopware-laboratories.github.io/pooplabs-apt-repo/ ./' | sudo tee /etc/apt/sources.list.d/pooplabs.list
    sudo apt update && sudo apt install pshellmaterial

`trusted=yes` is there because the repository is not signed yet. Its
[page](https://poopware-laboratories.github.io/pooplabs-apt-repo/) shows the signed line once it is.

**Others**, with the files from [Releases](https://github.com/poopware-laboratories/pShellMaterial/releases):

| System | Command |
| --- | --- |
| Fedora | `sudo dnf install ./pshellmaterial-*.rpm` |
| Arch, Arch Linux ARM | `sudo pacman -U pshellmaterial-*.pkg.tar.*`, or `makepkg -si` in `packaging/arch` |
| Alpine edge, postmarketOS edge | `sudo apk add --allow-untrusted ./pshellmaterial-*.apk` |
| Nix | NixOS: `nixosModules.default` in the flake |
| Anything else | `cargo build --release`, then `sudo PREFIX=/usr packaging/install.sh` |

Then choose **pShellMaterial** on your login screen. To start in it directly, or to use its own
login screen, see the greetd example in `session/greetd.toml`. The shell reads the touchscreen
and drives the display itself, so the account needs to be in the `video` and `input` groups:

    sudo usermod -aG video,input YOUR_NAME

### What it uses

Only D-Bus and a font (Inter, Noto Sans or DejaVu Sans) are required. The shell leaves out what
is missing:

| For | Install |
| --- | --- |
| Wi-Fi, calls, SMS | NetworkManager, ModemManager |
| Fingerprint unlock | fprintd |
| Vibration | feedbackd |
| Sounds | feedbackd, or `pw-play` (pipewire-bin) and a sound theme such as `ocean-sound-theme` |
| Several users, and a login screen | greetd |
| Firefox with its address bar at the bottom | `firefox-esr-mobile-config` (Debian) or `mobile-config-firefox` (postmarketOS, AUR) |
| Android apps | waydroid, a kernel with binder, and PulseAudio or pipewire-pulse |
| Theming Qt Widgets apps | `qt6ct` |

## Use it

| Gesture | Does |
| --- | --- |
| Swipe up on home | App drawer |
| Swipe up from the pill | Home |
| Swipe up from the pill and hold | Recent apps; swipe one up to close it |
| Pull down from the top, or on home | Quick settings and notifications |
| Swipe in from an edge, or Esc | Back |
| Hold an icon or the wallpaper | Menu |
| Hold an icon on the home screen, then move | Move it; drop it on another for a folder |
| Hold the power button | Lock, sleep, switch user, restart, power off |

Keyboards work too, with the American layout for now. The key with the logo goes home.

**First start.** A short setup asks about Wi-Fi, colours, gestures and the lock. Every step can be
passed, and it is in Settings > About this device to run again. For ready-made images, set
`PSHELLMATERIAL_SKIP_SETUP=1` in `/etc/environment`.

**Size.** High-density screens get a fitting scale by themselves. `PSHELLMATERIAL_SCALE=2` in
`/etc/environment` sets another one.

**Lock screen.** A PIN or the account password, plus fingerprints. The first unlock after starting
always needs the PIN or password. After five wrong tries there is a wait, from 30 seconds up to
an hour.

**Camera cutouts.** Settings > Status bar has presets for punch holes, teardrops, the Galaxy S10 and
S10+, and iPhone notches and islands. The clock, the status icons and apps keep clear of them. The
S10 sizes are the ones LineageOS uses for these phones, the others are estimates: turn on "Outline the cutout" and move it until
the line surrounds your camera.

**Terminal.** [Poopterm](https://github.com/poopware-laboratories/poopterm), with your colours.
Settings > Terminal installs and updates it, and can undo an update.

**Other apps' colours.** Settings > Wallpaper and colour > "Colour other apps too" writes themes for
GTK 3, GTK 4 with libadwaita, qt5ct, qt6ct, Qt Quick and KDE apps. Files that were there are kept, and
put back when you turn it off. Apps see new colours when they next start. Flatpak apps can't see these
files unless you allow it.

## Build

    cargo build --release                # for this computer
    packaging/build.sh arm64             # one static file for a phone; also armhf and amd64
    packaging/build-deb.sh arm64         # the same as a package

The second one needs `rustup target add aarch64-unknown-linux-musl`, and no C compiler. Everything but
the real screen also works on a Mac, as pictures:

    target/release/pshell --size 1080x2400 --picture home.png
    target/release/pshell --size 1280x800 --app-picture settings settings.png

| Folder | |
| --- | --- |
| `src/` | the shell; [docs/design.md](docs/design.md) explains how it works |
| `src/launcher/` | home, drawer, quick settings, keyboard, lock screen, recent apps |
| `src/native/` | its apps: Settings, Files, Gallery, Notes, Calendar, Phone, Messages |
| `data/` | icons, wallpapers, logos, and the stylesheets for other apps |
| `session/` | files for the login manager, greetd, PAM and udev |
| `packaging/` | Debian, Fedora, Arch, Alpine and Nix |
| `tests/` | stand-ins for system services; the tests themselves are next to the code |
| `vm/` | a test machine with Arch Linux ARM, for QEMU |

### Tests

    cargo test

On Linux, against a pretend modem, fingerprint reader and music player:

    dbus-run-session -- sh -c 'DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS \
      FAKES=$PWD/tests/fakes.py cargo test with_ -- --ignored --test-threads=1'

`vm/start` opens the test machine in a window and `vm/sync` puts your build into it. `vm/build.sh`
makes its disk and says at the top what it needs.

### Release

    packaging/bump.sh 26.12.1      # year, month, patch; then commit, and push the tag v26.12.1

The tag builds every package, installs each one on its own system, and publishes them.

## Not tested yet

- Any phone. It runs on one tablet, the Xoom.
- A real modem, fingerprint reader, vibration motor and suspend: only stand-ins.

## Missing

- Screen rotation, X11 apps, picture messages, mobile data settings.
- Windows and a taskbar for big screens, and a mouse. Version 26.12.0, in Python and Qt, has them.
- Other keyboard layouts and languages.

## Licence

AGPL-3.0-or-later. The icons are Google's and LineageOS's (Apache-2.0), and the one of Notes is
Fossify's (GPL-3.0). [packaging/copyright](packaging/copyright) lists everything that isn't ours, and
[packaging/licences.txt](packaging/licences.txt) the libraries inside the program.
`tools/licences.py` writes that list and refuses libraries whose licence doesn't fit.
