<p align="center"><img src="data/logos/phone.svg" width="150" alt=""></p>
<h1 align="center">pShellMaterial</h1>
<p align="center">An Android-style Material 3 shell for Linux phones and tablets.</p>

![Home screen, app drawer, quick settings, search with the keyboard, and recent apps](docs/phone.png)

pShellMaterial runs a launcher, lock screen, quick settings, notifications and a Wayland
server in one Rust program. It includes a touch keyboard, Settings, Calculator, Clock,
Files, Gallery, Music, Flick, Notes, Calendar, Phone and Messages. Choose a seed colour or use your
wallpaper to style the shell and supported GTK and Qt apps.

The shell can run without a GPU. The [Xoom demo](docs/design.md#drawing) reached 60 fps
using display planes and 17 fps with CPU compositing.

![The home screen and Settings on a tablet](docs/tablet.png)

**This is an early version.** See [what is untested](#not-tested-yet) before you put it on
the only phone you have.

## Install

Download the package for your system and processor from the
[releases](https://github.com/poopware-laboratories/pShellMaterial/releases), or
[build from source](#build). Packages are made for ARM64 and x86-64, and Debian's also for ARMv7
hard-float, including Tegra 2 without NEON. Releases up to 26.12.0 are the older shell in Python and Qt.

The terminal, [Poopterm](https://github.com/poopware-laboratories/poopterm), comes with it: each release
has Poopterm's packages beside the shell's. Install both files together, as below.

| System | Command |
| --- | --- |
| Debian 13 or newer | `sudo apt install ./pshellmaterial_VERSION_ARCH.deb ./poopterm_VERSION_ARCH.deb` (use the actual filenames) |
| Fedora | `sudo dnf install ./pshellmaterial-*.rpm ./poopterm-*.rpm` (Poopterm's is x86-64 only) |
| Arch, Arch Linux ARM | `sudo pacman -U pshellmaterial-*.pkg.tar.* poopterm-*.pkg.tar.*`, or run `packaging/source.sh packaging/arch` then `makepkg -si` in `packaging/arch` |
| Alpine edge, postmarketOS edge | `sudo apk add --allow-untrusted ./pshellmaterial-*.apk ./poopterm-*.apk` |
| Nix | NixOS: `nixosModules.default` in the flake |
| Anything else | `cargo build --release`, then `sudo PREFIX=/usr packaging/install.sh` |

Installing doesn't start it by itself. Two more steps:

**1. Let your account use the screen and touchscreen.** The shell drives them itself:

    sudo usermod -aG video,input YOUR_NAME

**2. Start it.** Either pick **pShellMaterial** on your login screen, or have the phone start in it
at every boot. For that, install greetd (`apk add greetd`, `apt install greetd`, `pacman -S greetd`)
and put this in `/etc/greetd/config.toml`, with your user name:

    [terminal]
    vt = 7

    # Straight into the shell at boot. It opens on its lock screen, so your PIN still protects it.
    [initial_session]
    command = "pshellmaterial-session"
    user = "YOUR_NAME"

    # After logging out: the shell's own login screen.
    [default_session]
    command = "pshellmaterial --greeter --state /var/lib/pshellmaterial-greeter"
    user = "greeter"

Then switch the old login screen off, greetd on, and restart:

| System | Command |
| --- | --- |
| postmarketOS | `sudo rc-update del tinydm; sudo rc-update add greetd; sudo reboot` |
| Mobian, Debian with Phosh | `sudo systemctl disable phosh; sudo systemctl enable greetd; sudo reboot` |
| Others with systemd | `sudo systemctl disable display-manager; sudo systemctl enable greetd; sudo reboot` |

To go back, do the opposite: `greetd` off, the old one on.

### What it uses

Only D-Bus and a font (Inter, Noto Sans or DejaVu Sans) are required. The shell leaves out what
is missing:

| For | Install |
| --- | --- |
| Wi-Fi, calls, SMS | NetworkManager, ModemManager |
| Fingerprint unlock | fprintd |
| Vibration | feedbackd |
| Sounds | feedbackd, or `pw-play` (pipewire-bin) and a sound theme such as `ocean-sound-theme` |
| Music | `pw-cat` (pipewire-bin), `pacat` or `aplay`; `curl` for YouTube |
| Watching videos | mpv, or Celluloid, VLC, `gst-play-1.0` or `ffplay` |
| A volume for each app | `pactl` (pulseaudio-utils, or libpulse on Arch) |
| Emoji in colour | Noto Color Emoji |
| Several users, and a login screen | greetd |
| Firefox with its address bar at the bottom | `firefox-esr-mobile-config` (Debian) or `mobile-config-firefox` (postmarketOS, AUR) |
| Android apps | waydroid, a kernel with binder, and PulseAudio or pipewire-pulse |
| Theming Qt Widgets apps | `qt6ct` |

## Use it

| Gesture | Does |
| --- | --- |
| Swipe up on the home wallpaper | App drawer |
| Swipe up from the bottom of an app | Home |
| Swipe along the bottom bar of an app | The app before this one |
| Tap or hold the bottom bar on home | Recent apps |
| Swipe up from the dock on home or the bottom of an app and pause | Recent apps. Swipe a card up to close it |
| Pull down from the top, or on home | Quick settings and notifications |
| Swipe in from an edge, or Esc | Back |
| Hold an icon or the wallpaper | Menu: add the app to the dock or home screen, remove it, or change the wallpaper |
| Hold an icon on the home screen, then move | Move it; drop it on another for a folder |
| Press the power button | Screen off. Settings > Display can make it sleep too |
| Hold the power button | Lock, sleep, switch user, restart, power off |

On the touch keyboard, hold a letter for its accents; the top row also gives its numbers. It comes
in QWERTY, QWERTZ and AZERTY (Settings > Keyboard), and a PIN gets a number pad. With an emoji font
installed, such as Noto Color Emoji, which the packages suggest, emoji show in colour everywhere and
the keyboard has a page of them in six kinds. Real keyboards work too, with the American layout for
now. The key with the logo goes home.

**First start.** A short setup asks about Wi-Fi, colours, gestures and the lock. Every step can be
passed, and it is in Settings > About this device to run again. On tablets each step has its
picture on the left and its choices on the right. For ready-made images, set
`PSHELLMATERIAL_SKIP_SETUP=1` in `/etc/environment`.

**Wallpaper.** Settings > Wallpaper and colour lists the pictures in `~/Pictures` and
`~/Pictures/Wallpapers`. "From Gallery" opens Gallery, where any picture can be set as the wallpaper.
A picture also gives the theme its main colour; choose a seed colour after it to change that.

**Motion.** Apps return to their icons and cards to recent apps on springs that swing slightly past
and settle, as in Material 3 Expressive. The arrow above the dock flattens as the app drawer is
pulled up.

**The status bar** can show the date beside the clock and the network's speed, and hide the
Wi-Fi icon or the battery (Settings > Status bar), as QuickStar does on Samsung phones.

**The lock screen** can have its clock on the left and bigger or smaller, show notifications as
cards, as how many, or not at all, and put the torch or Do not disturb in its corners, held to use
without unlocking (Settings > Lock screen), as LockStar does.

**Music** plays the songs in your Music folder (MP3, AAC, FLAC, Ogg Vorbis and WAV) and the sound of
YouTube videos, through an Invidious or Piped server you choose, with no account. It decodes the
music itself and plays it through `pw-cat`, `pacat` or `aplay`; it keeps playing when the app is
closed, and the quick settings show it. Public servers come and go, and YouTube turns some of them
away for a while: then the app says so, and another server may work.

**Flick** searches YouTube through the same server, with pictures of each video, and shows a
video's page. "Watch" hands the video to mpv or another installed player, and "Listen in Music"
plays its sound there.

**Each app's volume.** Settings > Sound and notifications lists the apps playing sound, each with
its own slider, as Sound Assistant does on Samsung phones. It needs `pactl`, which works with
PipeWire and PulseAudio.

**Blur.** The app drawer blurs the home screen behind it, and the keyboard what is behind it: the
wallpaper during the setup and on the lock screen. When an app changes under the keyboard, the
frost follows, at most twice a second. Settings > Display > Blur turns it off. It
starts off on devices with less than 2 GB of memory or without vector instructions, such as the Xoom.

**Settings on tablets.** With room for both, the list of pages stays on the left and the page is
on the right, as on Samsung's tablets.

**Size.** High-density screens get a fitting scale by themselves. `PSHELLMATERIAL_SCALE=2` in
`/etc/environment` sets another one.

**Unlocking.** A PIN or the account password, plus fingerprints. The first unlock after starting
always needs the PIN or password. After five wrong tries there is a wait, from 30 seconds up to
an hour.

**Rotation.** On devices with a supported motion sensor, use Auto-rotate in Quick settings.
The shell fills the display when turned, and keeps a strip free only for a notch.

**Camera cutouts.** Settings > Status bar has presets for punch holes, teardrops, the Galaxy S10 and
S10+, and iPhone notches and islands. The clock, the status icons and apps keep clear of them. The
S10 sizes are the ones LineageOS uses for these phones, the others are estimates: turn on "Outline
the cutout" and move it until the line surrounds your camera.

**Terminal.** [Poopterm](https://github.com/poopware-laboratories/poopterm), with your colours.
It comes with the shell's packages. Settings > Terminal can also install a newer one for you alone, and undo that. It takes the newest release
that has a package for your processor, and needs no `dpkg`. Poopterm's releases have Debian packages
for ARM64 and ARMv7 and packages for x86-64; elsewhere, build it from its source.

**Other apps' colours.** Settings > Wallpaper and colour > "Colour other apps too" writes themes for
GTK 3, GTK 4 with libadwaita, qt5ct, qt6ct, Qt Quick and KDE apps. Files that were there are kept, and
put back when you turn it off. Apps see new colours when they next start. Flatpak apps can't see these
files unless you allow it.

## Build

Use stable Rust with edition 2024 support. For a native Linux install, run
`cargo build --release --locked` and then `sudo PREFIX=/usr packaging/install.sh`.
To cross-compile for ARM64, install the Rust target first. Building a Debian package
also requires `dpkg-deb`.

    rustup target add aarch64-unknown-linux-musl
    packaging/build.sh arm64             # one static file for a phone; also armhf and amd64
    packaging/build-deb.sh arm64         # the same as a package

For the Xoom use `armv7-unknown-linux-musleabihf` and `armhf`. To preview on a Mac,
run `cargo build --release --locked` and render without a display server.

    target/release/pshell --size 1080x2400 --picture home.png
    target/release/pshell --size 1280x800 --app-picture settings settings.png

| Folder | |
| --- | --- |
| `src/` | the shell; [docs/design.md](docs/design.md) explains how it works |
| `src/launcher/` | home, drawer, quick settings, keyboard, lock screen, recent apps |
| `src/draw/` | surfaces, fonts, icons, colour and motion |
| `src/screen/` | display, rotation, input and Wayland |
| `src/apps/` | app discovery, theming, terminal and Waydroid |
| `src/services/` | device information, Wi-Fi, calls, media and sound |
| `src/users/` | accounts, login and locking |
| `src/native/` | its apps: Settings, Files, Gallery, Music, Flick, Notes, Calendar, Phone, Messages |
| `data/` | icons, wallpapers, logos, and the stylesheets for other apps |
| `session/` | files for the login manager, greetd, PAM and udev |
| `packaging/` | Debian, Fedora, Arch, Alpine and Nix |
| `protocols/` | a Wayland protocol that other apps need |
| `tests/` | stand-ins for system services; the tests themselves are in `src/` |
| `tools/` | scripts that write the list of licences and the logos |
| `vm/` | a test machine with Arch Linux ARM, for QEMU |

### Tests

    cargo test --locked --config profile.test.opt-level=1
    tools/licences.py --check

On Linux, against a pretend modem, fingerprint reader and music player:

    dbus-run-session -- sh -c 'DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS \
      FAKES=$PWD/tests/fakes.py cargo test with_ -- --ignored --test-threads=1'

`vm/start` opens the test machine in a window and `vm/sync` puts your build into it. `vm/build.sh`
makes its disk and says at the top what it needs. In a virtual machine, a ring shows where the
pointer is and fills while you press, as there is no finger to see.

### Release

    packaging/bump.sh 26.12.3      # example for the next patch, followed by a commit and tag v26.12.3

The tag triggers package builds and publication. CI skips the install test for armhf Debian packages.

## Not tested yet

- Any phone. It runs on one tablet, the Xoom, and in Arch Linux ARM virtual machines.
- A real modem, fingerprint reader and vibration motor: only stand-ins.
- The Fedora, Arch, Alpine and Nix packages on a real device.

## Missing

- A camera app.
- X11 apps, picture messages, mobile data settings.
- Windows and a taskbar for big screens, and a mouse. Version 26.12.0, in Python and Qt, has them.
- Other languages, and more keyboard layouts.

## Licence

The shell is licensed under [AGPL-3.0-or-later](LICENSE). Google and LineageOS artwork
uses Apache-2.0 and the Fossify Notes icon uses GPL-3.0-only. The
[wallpaper credits](data/wallpapers/README.md) identify Apache-2.0, CC0 and public-domain images.

See [copyright](packaging/copyright), [licence texts](LICENSES/) and
[library and Wayland notices](packaging/licences.txt). Run `tools/licences.py` after
dependency changes and commit the updated notices. Packages install these files under
`share/doc/pshellmaterial/`, or `share/licenses/pshellmaterial/` on Arch and Fedora.
