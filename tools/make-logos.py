# SPDX-License-Identifier: AGPL-3.0-or-later
"""Draws the logo for every kind of device: python3 tools/make-logos.py
The phone is the project's logo; the shell shows the one that matches the device it runs on."""
import math
from pathlib import Path

BACK, INK, SHEET = "#d8e2ff", "#445e91", "#f5b8e6"
LOGOS = Path(__file__).resolve().parent.parent / "data/logos"


def rect(x, y, w, h, r, fill):
    return f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}" rx="{r:g}" fill="{fill}"/>'


def dot(x, y, r, fill):
    return f'<circle cx="{x:g}" cy="{y:g}" r="{r:g}" fill="{fill}"/>'


def badge():
    points = []
    for i in range(240):
        t = 2 * math.pi * i / 240
        r = 234 * (1 + .04 * math.cos(12 * t))
        points.append(f"{256 + r * math.sin(t):.1f} {256 - r * math.cos(t):.1f}")
    return f'<path fill="{BACK}" d="M{"L".join(points)}Z"/>'


def drawer(x, y, w, h, r, columns, rows=2):
    """The app drawer: a sheet with a handle and round and square icons."""
    out = [rect(x, y, w, h, r, SHEET), rect(x + w / 2 - 22, y + 15, 44, 9, 4.5, INK)]
    gapx, gapy = w / (columns + .35), 52
    top = y + 30 + (h - 30 - gapy * (rows - 1)) / 2
    for row in range(rows):
        for col in range(columns):
            cx, cy = x + w / 2 + (col - (columns - 1) / 2) * gapx, top + row * gapy
            out.append(dot(cx, cy, 17, INK) if (row + col) % 2 == 0 else rect(cx - 17, cy - 17, 34, 34, 11, INK))
    return "".join(out)


SHAPES = {
    "phone": rect(161, 86, 190, 340, 48, INK) + dot(256, 126, 14, BACK) + drawer(177, 230, 158, 180, 34, 2),
    "tablet": rect(104, 136, 304, 240, 38, INK) + dot(256, 155, 7, BACK) + drawer(150, 196, 212, 166, 30, 3),
    "laptop": rect(116, 132, 280, 204, 30, INK) + dot(256, 149, 6, BACK) + drawer(156, 176, 200, 146, 26, 3)
              + rect(80, 350, 352, 34, 17, INK) + rect(222, 350, 68, 12, 6, BACK),
    "desktop": rect(96, 112, 320, 220, 32, INK) + drawer(152, 152, 208, 148, 26, 3)
               + rect(236, 324, 40, 50, 0, INK) + rect(176, 366, 160, 32, 16, INK),
}

if __name__ == "__main__":
    LOGOS.mkdir(parents=True, exist_ok=True)
    for name, shape in SHAPES.items():
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><title>pShellMaterial</title>{badge()}{shape}</svg>\n'
        (LOGOS / f"{name}.svg").write_text(svg)
