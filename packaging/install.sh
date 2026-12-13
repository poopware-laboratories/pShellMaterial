#!/bin/sh
# Installs the shell. Everything is Python and QML, so there is nothing to compile.
#   DESTDIR=/tmp/pkg PREFIX=/usr PAM=common-auth packaging/install.sh
# PAM names the system's own login stack: common-auth (Debian), system-auth (Arch, Fedora),
# base-auth (Alpine). Left out, it is picked from /etc/pam.d.
set -eu
src=$(cd "$(dirname "$0")/.." && pwd)
prefix=${PREFIX:-/usr/local} etc=${SYSCONFDIR:-/etc} dest=${DESTDIR:-}
share=$prefix/share/pshellmaterial
if [ -z "${PAM:-}" ]; then
	for PAM in common-auth system-auth base-auth; do [ -e "/etc/pam.d/$PAM" ] && break; done
fi
account=$PAM; [ "$PAM" = common-auth ] && account=common-account

umask 022
mkdir -p "$dest$share" "$dest$prefix/bin"
(cd "$src" && find pshellmaterial qml -type f ! -name '*.pyc' ! -name .DS_Store) | while read -r f; do
	install -d "$dest$share/$(dirname "$f")"
	install -m644 "$src/$f" "$dest$share/$f"
done
put() { install -d "$dest$(dirname "$3")"; sed "s|/usr/share/pshellmaterial|$share|g; s|@AUTH@|$PAM|g; s|@ACCOUNT@|$account|g" "$src/$2" >"$dest$3"; chmod "$1" "$dest$3"; }
put 755 session/pshellmaterial "$prefix/bin/pshellmaterial"
put 755 session/pshellmaterial-session "$prefix/bin/pshellmaterial-session"
put 644 session/pshellmaterial.desktop "$prefix/share/wayland-sessions/pshellmaterial.desktop"
put 644 session/greetd.toml "$prefix/share/doc/pshellmaterial/greetd.toml"
put 644 session/pam-pshellmaterial "$etc/pam.d/pshellmaterial"
put 644 qml/logos/phone.svg "$prefix/share/icons/hicolor/scalable/apps/pshellmaterial.svg"
put 644 README.md "$prefix/share/doc/pshellmaterial/README.md"
