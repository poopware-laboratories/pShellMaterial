#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Installs the shell. BIN is the program, as packaging/build.sh or cargo build --release left it.
#   BIN=target/release/pshell DESTDIR=/tmp/pkg PREFIX=/usr PAM=common-auth packaging/install.sh
# PAM names the system's own login stack: common-auth (Debian), system-auth (Arch, Fedora),
# base-auth (Alpine). Left out, it is picked from /etc/pam.d.
set -eu
src=$(cd "$(dirname "$0")/.." && pwd)
prefix=${PREFIX:-/usr/local} etc=${SYSCONFDIR:-/etc} dest=${DESTDIR:-} bin=${BIN:-$src/target/release/pshell}
share=$prefix/share
if [ -z "${PAM:-}" ]; then
	for PAM in common-auth system-auth base-auth; do [ -e "/etc/pam.d/$PAM" ] && break; done
fi
account=$PAM; [ "$PAM" = common-auth ] && account=common-account

umask 022
put() { mkdir -p "$dest$(dirname "$3")"; sed "s|@BIN@|$prefix/bin|g; s|@AUTH@|$PAM|g; s|@ACCOUNT@|$account|g" "$src/$2" >"$dest$3"; chmod "$1" "$dest$3"; }
mkdir -p "$dest$prefix/bin" "$dest$share/pshellmaterial/wallpapers"
cp "$bin" "$dest$prefix/bin/pshellmaterial"; chmod 755 "$dest$prefix/bin/pshellmaterial"
cp "$src"/data/wallpapers/*.jpg "$dest$share/pshellmaterial/wallpapers/"; chmod 644 "$dest$share"/pshellmaterial/wallpapers/*
put 755 session/pshellmaterial-session "$prefix/bin/pshellmaterial-session"
put 644 session/pshellmaterial.desktop "$share/wayland-sessions/pshellmaterial.desktop"
put 644 session/pam "$etc/pam.d/pshellmaterial"
put 644 session/90-pshellmaterial.rules "$prefix/lib/udev/rules.d/90-pshellmaterial.rules"
put 644 session/greetd.toml "$share/doc/pshellmaterial/greetd.toml"
put 644 README.md "$share/doc/pshellmaterial/README.md"
put 644 data/wallpapers/README.md "$share/doc/pshellmaterial/wallpapers.md"
put 644 packaging/copyright "$share/doc/pshellmaterial/copyright"
put 644 packaging/licences.txt "$share/doc/pshellmaterial/licences.txt"
put 644 LICENSE "$share/doc/pshellmaterial/licences/AGPL-3.0-or-later.txt"
for l in "$src"/LICENSES/*; do put 644 "LICENSES/$(basename "$l")" "$share/doc/pshellmaterial/licences/$(basename "$l")"; done
put 644 data/logos/phone.svg "$share/icons/hicolor/scalable/apps/pshellmaterial.svg"
