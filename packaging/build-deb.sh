#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Builds dist/pshellmaterial_VERSION_ARCH.deb: packaging/build-deb.sh [arm64 | armhf | amd64]
# Needs Rust and dpkg-deb. BIN= takes a program that is already built.
set -eu
cd "$(dirname "$0")/.."
arch=${1:-$(dpkg --print-architecture)}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
BIN=${BIN:-$(packaging/build.sh "$arch")}; export BIN
root=$(mktemp -d); trap 'rm -rf "$root"' EXIT
chmod 755 "$root"
DESTDIR=$root PREFIX=/usr PAM=common-auth packaging/install.sh
mkdir "$root/DEBIAN"
cat >"$root/DEBIAN/control" <<C
Package: pshellmaterial
Version: $version
Architecture: $arch
Maintainer: Poopware Laboratories <poopware-laboratories@users.noreply.github.com>
Section: x11
Priority: optional
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Homepage: https://github.com/poopware-laboratories/pShellMaterial
Depends: dbus, fonts-inter | fonts-noto-core | fonts-dejavu-core, hicolor-icon-theme
Recommends: poopterm, network-manager, modemmanager, greetd, fprintd, qt6ct, libglib2.0-bin, fonts-inter, fonts-noto-color-emoji, pulseaudio-utils, pipewire-pulse, pipewire-bin, ocean-sound-theme
Suggests: mpv, waydroid, feedbackd, firefox-esr, firefox-esr-mobile-config
Description: Android-style Material 3 shell for Linux phones and tablets
 Home screen, app drawer, quick settings, recent apps, lock screen, on-screen
 keyboard, phone, messages and other apps of its own, for touchscreens. It
 draws without a GPU, and gives GTK and Qt apps the same colours.
C
echo /etc/pam.d/pshellmaterial >"$root/DEBIAN/conffiles"
mkdir -p dist
dpkg-deb --root-owner-group -Zxz --build "$root" "dist/pshellmaterial_${version}_$arch.deb"
