#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Sets the version everywhere: packaging/bump.sh 26.12.1 (year, month, patch; the patch restarts at 0
# each month). Then commit, tag v26.12.1 and push the tag to release.
set -eu
cd "$(dirname "$0")/.."
case $1 in [0-9]*.[0-9]*.[0-9]*) ;; *) echo "Give a version such as 26.12.1"; exit 1 ;; esac
edit() { sed "$1" "$2" >"$2.new" && cat "$2.new" >"$2" && rm "$2.new"; }
edit "s/^version = .*/version = \"$1\"/" Cargo.toml
edit "/^name = \"pshell\"/{n;s/.*/version = \"$1\"/;}" Cargo.lock
edit "s/^pkgver=.*/pkgver=$1/" packaging/arch/PKGBUILD
edit "s/^pkgver=.*/pkgver=$1/" packaging/alpine/APKBUILD
edit "s/^  version = .*/  version = \"$1\";/" packaging/nix/package.nix
