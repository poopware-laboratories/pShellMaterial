#!/bin/sh
# Sets the version everywhere: packaging/bump.sh 26.12.1 (year, month, patch; the patch restarts at 0
# each month). Then commit, tag v26.12.1 and push the tag to release.
set -eu
cd "$(dirname "$0")/.."
case $1 in [0-9]*.[0-9]*.[0-9]*) ;; *) echo "Give a version such as 26.12.1"; exit 1 ;; esac
edit() { sed "$1" "$2" >"$2.new" && cat "$2.new" >"$2" && rm "$2.new"; }
edit "s/^VERSION = .*/VERSION = \"$1\"/" pshellmaterial/brand.py
edit "s/^pkgver=.*/pkgver=$1/" packaging/arch/PKGBUILD
edit "s/^pkgver=.*/pkgver=$1/" packaging/alpine/APKBUILD
edit "s/^\(Version: *\).*/\1$1/" packaging/rpm/pshellmaterial.spec
edit "s/^  version = .*/  version = \"$1\";/" packaging/nix/package.nix
