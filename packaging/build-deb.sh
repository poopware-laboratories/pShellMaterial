#!/bin/sh
# Builds dist/pshellmaterial_VERSION_all.deb. Needs only dpkg-deb.
# "all" means every processor: the Qt packages it depends on are the compiled part.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^VERSION = "\(.*\)"/\1/p' pshellmaterial/brand.py)
root=$(mktemp -d); trap 'rm -rf "$root"' EXIT
chmod 755 "$root"
DESTDIR=$root PREFIX=/usr PAM=common-auth packaging/install.sh
install -Dm644 packaging/copyright "$root/usr/share/doc/pshellmaterial/copyright"
mkdir "$root/DEBIAN"
cat >"$root/DEBIAN/control" <<C
Package: pshellmaterial
Version: $version
Architecture: all
Maintainer: Poopware Laboratories <poopware-laboratories@users.noreply.github.com>
Section: x11
Priority: optional
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Homepage: https://github.com/poopware-laboratories/pShellMaterial
Depends: hicolor-icon-theme, python3 (>= 3.11), python3-pyside6.qtcore, python3-pyside6.qtgui, python3-pyside6.qtqml,
 python3-pyside6.qtquick, python3-pyside6.qtnetwork, python3-pyside6.qtopengl, python3-pyside6.qtsvg,
 python3-dbus, python3-gi, dbus, qml6-module-qtquick, qml6-module-qtquick-window, qml6-module-qtquick-layouts,
 qml6-module-qtquick-shapes, qml6-module-qtquick-effects, qml6-module-qt-labs-folderlistmodel,
 qml6-module-qtquick-virtualkeyboard, qt6-virtualkeyboard-plugin, qml6-module-qtwayland-compositor, qt6-wayland
Recommends: polkitd, network-manager, modemmanager, greetd, fprintd, qt6ct, fonts-inter, pipewire-pulse, pipewire-bin, ocean-sound-theme
Suggests: waydroid, feedbackd, firefox-esr, firefox-esr-mobile-config
Description: Android-style Material 3 shell for Linux phones and tablets
 Home screen, app drawer, quick settings, recents, lock screen, on-screen
 keyboard, phone and messages, settings and a desktop layout for larger
 screens. Themes GTK and Qt apps with the same colours.
C
echo /etc/pam.d/pshellmaterial >"$root/DEBIAN/conffiles"
cat >"$root/DEBIAN/postinst" <<'C'
#!/bin/sh
set -e
if [ "$1" = configure ] && command -v py3compile >/dev/null; then py3compile -p pshellmaterial /usr/share/pshellmaterial || true; fi
C
cat >"$root/DEBIAN/prerm" <<'C'
#!/bin/sh
set -e
if command -v py3clean >/dev/null; then py3clean -p pshellmaterial || true; fi
find /usr/share/pshellmaterial -name __pycache__ -type d -prune -exec rm -rf {} +
C
chmod 755 "$root/DEBIAN/postinst" "$root/DEBIAN/prerm"
mkdir -p dist
dpkg-deb --root-owner-group -Zxz --build "$root" "dist/pshellmaterial_${version}_all.deb"
