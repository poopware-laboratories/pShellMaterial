#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Draws a few screens with the installed shell, which needs no display, and fails if one can't be drawn.
set -u
out=$(mktemp -d) bad=0
shell=$(command -v pshellmaterial)
run_shell() {
	if [ -n "${PSHELL_SMOKE_RUNNER:-}" ]; then
		"$PSHELL_SMOKE_RUNNER" "$shell" "$@"
	else
		"$shell" "$@"
	fi
}
try() {
	name=$1; shift
	if run_shell --state "$out/state" "$@" 2>"$out/log" && [ -s "$out/$name.png" ]; then echo "ok   $name"
	else echo "FAIL $name"; tail -15 "$out/log"; bad=1; fi
}
prefix=$(dirname "$(dirname "$shell")")
doc="$prefix/share/licenses/pshellmaterial"
[ -d "$doc" ] || doc="$prefix/share/doc/pshellmaterial"
for file in copyright licences.txt wallpapers.md licences/AGPL-3.0-or-later.txt \
    licences/Apache-2.0.txt licences/GPL-3.0-only.txt licences/CC0-1.0.txt; do
    if [ ! -s "$doc/$file" ]; then echo "FAIL missing $doc/$file"; bad=1; fi
done
try home-phone --size 1080x2400 --picture "$out/home-phone.png"
try tablet --size 1280x800 --picture "$out/tablet.png"
for app in settings setup calculator clock files notes calendar phone messages gallery music flick; do
	try $app --size 1080x2400 --app-picture $app "$out/$app.png"
done
mkdir -p "$out/state"
cat >"$out/state/settings.json" <<'JSON'
{"widgets":[{"kind":"clock","page":0,"column":0,"row":0,"width":2,"height":1},{"kind":"agenda","page":0,"column":0,"row":1,"width":3,"height":1}]}
JSON
try widgets --size 412x840 --picture "$out/widgets.png"
rm -rf "$out"
exit $bad
