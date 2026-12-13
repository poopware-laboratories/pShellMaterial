#!/bin/sh
# Builds dist/pshellmaterial-VERSION-r0.apk and tries it. Run it as root in a throwaway Alpine:
#   docker run --rm -v "$PWD:/w" -w /w alpine:edge sh packaging/build-apk.sh
set -eu
apk add -q alpine-sdk
adduser -D builder; addgroup builder abuild
su builder -c 'abuild-keygen -an -q'
install -m644 /home/builder/.abuild/*.pub /etc/apk/keys/
mkdir -p /home/builder/pkg/pshellmaterial /var/cache/distfiles; chmod 777 /var/cache/distfiles
packaging/source.sh /var/cache/distfiles; chmod 644 /var/cache/distfiles/*
cp packaging/alpine/APKBUILD /home/builder/pkg/pshellmaterial/; chown -R builder /home/builder
su builder -c 'cd ~/pkg/pshellmaterial && abuild checksum && abuild -d -P ~/out'
mkdir -p dist; find /home/builder/out -name 'pshellmaterial-[0-9]*.apk' -exec cp {} dist/ \;
apk add -q --allow-untrusted dist/pshellmaterial-*.apk mesa-dri-gallium font-dejavu
packaging/smoke.sh
