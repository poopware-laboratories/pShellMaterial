#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Writes packaging/licences.txt: the notices of everything that ends up inside the program.

    tools/licences.py           write it
    tools/licences.py --check   fail if it is out of date, or a library's licence does not fit the AGPL
"""
import glob
import json
import os
import re
import subprocess
import sys
import textwrap

TARGETS = ["aarch64-unknown-linux-musl", "armv7-unknown-linux-musleabihf", "x86_64-unknown-linux-musl"]
# What may be part of an AGPL-3.0-or-later program. Where a library offers a choice, the first one here is taken.
# MPL-2.0 fits too, as its section 3.3 allows, where a library isn't marked "Incompatible With Secondary Licenses".
FINE = ["MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "Zlib", "0BSD", "Unlicense", "Unicode-3.0", "MPL-2.0"]
OUT = os.path.join(os.path.dirname(__file__), "../packaging/licences.txt")
MIT = """Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""
OURS = ["pshell-kit"]
BY_HAND = [("Material Symbols, the glyphs inside pshell-kit", "Apache-2.0", "Copyright Google LLC\n\nhttps://github.com/google/material-design-icons, under the Apache License 2.0: see LICENSES/Apache-2.0.txt."),
           ("The Rust standard library", "MIT", "Copyright (c) The Rust Project Contributors\n\n" + MIT),
           ("musl, the C library of the static builds", "MIT", "Copyright © 2005-2020 Rich Felker, et al.\n\n" + MIT)]


# Their descriptions, with the notice inside, become part of the program. Of wayland-protocols, those src/screen/wl.rs uses.
PROTOCOLS = [("The Wayland protocol", "MIT", "wayland-server", "wayland.xml"),
             ("Wayland's xdg-shell", "MIT", "wayland-protocols", "protocols/stable/xdg-shell/xdg-shell.xml"),
             ("Wayland's xdg-decoration", "MIT", "wayland-protocols", "protocols/unstable/xdg-decoration/xdg-decoration-unstable-v1.xml"),
             ("Wayland's text-input, version 3", "HPND-sell-variant", "wayland-protocols", "protocols/unstable/text-input/text-input-unstable-v3.xml"),
             ("Wayland's text-input, version 2", "HPND-sell-variant", None, "data/protocols/text-input-unstable-v2.xml")]


def libraries():
    """Everything the program is linked with. Build tools and what only tests use stay out."""
    found = {}
    for target in TARGETS:
        data = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target]))
        nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
        all_ = {p["id"]: p for p in data["packages"]}
        todo, seen = [data["resolve"]["root"]], set()
        while todo:
            i = todo.pop()
            if i in seen:
                continue
            seen.add(i)
            for d in nodes[i]["deps"]:
                macro = any("proc-macro" in t["kind"] for t in all_[d["pkg"]]["targets"])
                if not macro and any(k["kind"] is None for k in d["dep_kinds"]):
                    todo.append(d["pkg"])
        # Ours, under the program's own licence: pshell-kit and the apps that come with the shell.
        found.update((i, all_[i]) for i in seen if i != data["resolve"]["root"] and all_[i]["name"] not in OURS)
    return sorted(found.values(), key=lambda p: (p["name"], p["version"]))


def choose(expression):
    """The licences we use something under: one of every "OR", all of every "AND"."""
    parts = []
    for part in re.split(r"\s+AND\s+", expression.replace("/", " OR ")):
        offers = [o.strip("() ") for o in re.split(r"\s+OR\s+", part)]
        best = next((f for f in FINE if f in offers), None)
        if best is None:
            sys.exit(f"Not known to fit the AGPL: {expression}")
        parts.append(best)
    return parts


def text(package, licences):
    folder = os.path.dirname(package["manifest_path"])
    files = sorted(f for f in glob.glob(folder + "/*") + glob.glob(folder + "/LICENSES/*") if os.path.isfile(f) and re.search("LICEN[SC]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE", os.path.basename(f).upper()))
    out = []
    for lic in licences:
        word = lic.split("-")[0].upper()
        named = [f for f in files if word in os.path.basename(f).upper()]
        out += named or [f for f in files if not re.search("APACHE|MIT|ZLIB|BSD|UNICODE", os.path.basename(f).upper())] or files[:1]
    out += [f for f in files if re.search("NOTICE|COPYRIGHT", os.path.basename(f).upper())]
    if not out:
        # Some libraries name their licence without its text: then the licence's own text, from here.
        given = {"MIT": MIT, "MPL-2.0": open(os.path.join(os.path.dirname(__file__), "..", "LICENSES", "MPL-2.0.txt"), encoding="utf-8").read().strip()}
        if len(licences) != 1 or licences[0] not in given:
            sys.exit(f"{package['name']} ships no licence text")
        return "Copyright (c) " + ", ".join(re.sub(r"\s*<.*?>", "", a) for a in package["authors"]) + "\n\n" + given[licences[0]]
    texts = [open(f, encoding="utf-8").read().replace("\r", "").strip() for f in dict.fromkeys(out)]
    return "\n\n".join("\n".join(line.rstrip() for line in t.split("\n")) for t in texts)


def main():
    same = {}
    all_ = libraries()
    for p in all_:
        used = choose(p["license"])
        same.setdefault((" and ".join(used), text(p, used)), []).append(f"{p['name']} {p['version']}")
    for name, lic, notice in BY_HAND:
        same.setdefault((lic, notice), []).append(name)
    where = {p["name"]: os.path.dirname(p["manifest_path"]) for p in all_}
    where[None] = os.path.join(os.path.dirname(__file__), "..")
    for name, lic, package, file in PROTOCOLS:
        xml = open(os.path.join(where[package], file), encoding="utf-8").read()
        notice = textwrap.dedent(re.search(r"<copyright>\n(.*?)\s*</copyright>", xml, re.S)[1])
        same.setdefault((lic, notice), []).append(name)
    out = ["pShellMaterial is free software under the AGPL, version 3 or later. Its program also contains", "the libraries below, each under its own licence. Written by tools/licences.py."]
    for (lic, notice), names in sorted(same.items(), key=lambda s: s[1][0].lower()):
        out += ["", "=" * 80, *names, f"Used under: {lic}", "-" * 80, notice]
    new = "\n".join(out) + "\n"
    if "--check" not in sys.argv:
        open(OUT, "w", encoding="utf-8").write(new)
    elif not os.path.exists(OUT) or open(OUT, encoding="utf-8").read() != new:
        sys.exit("packaging/licences.txt is out of date: run tools/licences.py")


main()
