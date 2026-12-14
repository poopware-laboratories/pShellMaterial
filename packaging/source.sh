#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Writes the source archive the Arch and Alpine recipes expect, from this checkout: source.sh FOLDER
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
top=$(mktemp -d); trap 'rm -rf "$top"' EXIT
mkdir "$top/pShellMaterial-$version"
cp -r LICENSE LICENSES README.md Cargo.toml Cargo.lock data packaging protocols session src docs tools tests "$top/pShellMaterial-$version/"
tar czf "$1/pshellmaterial-$version.tar.gz" -C "$top" "pShellMaterial-$version"
