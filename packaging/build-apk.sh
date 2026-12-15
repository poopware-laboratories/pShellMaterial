#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Builds dist/pshellmaterial-VERSION-r0.apk and tries it. Run it as root in a throwaway Alpine:
#   docker run --rm -v "$PWD:/w" -w /w alpine:edge sh packaging/build-apk.sh
set -eu
apk add -q alpine-sdk cargo rustup ncurses wayland-dev libxkbcommon-dev libx11-dev
adduser -D builder; addgroup builder abuild
su builder -c 'abuild-keygen -an -q'
find /home/builder /root -name '*.rsa.pub' -exec install -m644 {} /etc/apk/keys/ \;       # its folder differs between abuild versions
mkdir -p /home/builder/pkg/pshellmaterial /var/cache/distfiles; chmod 777 /var/cache/distfiles
packaging/source.sh /var/cache/distfiles; chmod 644 /var/cache/distfiles/*
cp packaging/alpine/APKBUILD /home/builder/pkg/pshellmaterial/
# Poopterm, which comes with it, first.
mkdir -p /home/builder/pkg/poopterm; cp packaging/alpine/poopterm/APKBUILD /home/builder/pkg/poopterm/; chown -R builder /home/builder
su builder -c 'cd ~/pkg/poopterm && abuild checksum && abuild -d -P ~/out'
su builder -c 'cd ~/pkg/pshellmaterial && abuild checksum && abuild -d -P ~/out'
mkdir -p dist; find /home/builder/out \( -name 'pshellmaterial-[0-9]*.apk' -o -name 'poopterm-[0-9]*.apk' \) -exec cp {} dist/ \;
apk add -q --allow-untrusted dist/*.apk
packaging/smoke.sh
