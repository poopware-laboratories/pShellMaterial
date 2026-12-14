#!/bin/sh
# Draws a few screens with the installed shell, which needs no display, and fails if one can't be drawn.
set -u
out=$(mktemp -d) bad=0
try() {
	name=$1; shift
	if pshellmaterial --state "$out/state" "$@" 2>"$out/log" && [ -s "$out/$name.png" ]; then echo "ok   $name"
	else echo "FAIL $name"; tail -15 "$out/log"; bad=1; fi
}
try phone --size 1080x2400 --picture "$out/phone.png"
try tablet --size 1280x800 --picture "$out/tablet.png"
for app in settings setup calculator clock files notes calendar phone messages gallery; do
	try $app --size 1080x2400 --app-picture $app "$out/$app.png"
done
rm -rf "$out"
exit $bad
