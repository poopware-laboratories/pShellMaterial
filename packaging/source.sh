#!/bin/sh
# Writes the source archive the Arch and Alpine recipes expect, from this checkout: source.sh FOLDER
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^VERSION = "\(.*\)"/\1/p' pshellmaterial/brand.py)
top=$(mktemp -d); trap 'rm -rf "$top"' EXIT
mkdir "$top/pShellMaterial-$version"
cp -r LICENSE README.md packaging pshellmaterial qml session "$top/pShellMaterial-$version/"
tar czf "$1/pshellmaterial-$version.tar.gz" -C "$top" "pShellMaterial-$version"
