#!/bin/sh
# Builds dist/pshellmaterial-VERSION-1.noarch.rpm. Needs rpmbuild.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^VERSION = "\(.*\)"/\1/p' pshellmaterial/brand.py)
top=$(mktemp -d); trap 'rm -rf "$top"' EXIT
mkdir -p "$top/SOURCES" "$top/pshellmaterial-$version" dist
cp -r LICENSE README.md packaging pshellmaterial qml session "$top/pshellmaterial-$version/"
tar czf "$top/SOURCES/pshellmaterial-$version.tar.gz" -C "$top" "pshellmaterial-$version"
rpmbuild -bb --define "_topdir $top" --define "_rpmdir $top/out" packaging/rpm/pshellmaterial.spec
cp "$top"/out/noarch/*.rpm dist/
