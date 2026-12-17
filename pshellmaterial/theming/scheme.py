"""Material 3 colour roles from one seed colour."""
from . import hct

# role: (palette, light tone, dark tone)
ROLES = {
    "primary": ("p", 40, 80), "onPrimary": ("p", 100, 20),
    "primaryContainer": ("p", 90, 30), "onPrimaryContainer": ("p", 30, 90),
    "inversePrimary": ("p", 80, 40),
    "secondary": ("s", 40, 80), "onSecondary": ("s", 100, 20),
    "secondaryContainer": ("s", 90, 30), "onSecondaryContainer": ("s", 30, 90),
    "tertiary": ("t", 40, 80), "onTertiary": ("t", 100, 20),
    "tertiaryContainer": ("t", 90, 30), "onTertiaryContainer": ("t", 30, 90),
    "error": ("e", 40, 80), "onError": ("e", 100, 20),
    "errorContainer": ("e", 90, 30), "onErrorContainer": ("e", 30, 90),
    "surface": ("n", 98, 6), "surfaceDim": ("n", 87, 6), "surfaceBright": ("n", 98, 24),
    "surfaceContainerLowest": ("n", 100, 4), "surfaceContainerLow": ("n", 96, 10),
    "surfaceContainer": ("n", 94, 12), "surfaceContainerHigh": ("n", 92, 17),
    "surfaceContainerHighest": ("n", 90, 22),
    "onSurface": ("n", 10, 90), "onSurfaceVariant": ("v", 30, 80),
    "outline": ("v", 50, 60), "outlineVariant": ("v", 80, 30),
    "inverseSurface": ("n", 20, 90), "inverseOnSurface": ("n", 95, 20),
}


# style: palette -> (hue shift, chroma). Figures follow Material's dynamic colour variants.
STYLES = {
    "tonal": {"p": (0, 36), "s": (0, 16), "t": (60, 24), "n": (0, 6), "v": (0, 8)},
    "vibrant": {"p": (0, 200), "s": (15, 24), "t": (30, 32), "n": (0, 10), "v": (0, 12)},
    "expressive": {"p": (240, 40), "s": (0, 24), "t": (0, 32), "n": (15, 8), "v": (15, 12)},
    "neutral": {"p": (0, 12), "s": (0, 8), "t": (0, 16), "n": (0, 2), "v": (0, 2)},
    "mono": {"p": (0, 0), "s": (0, 0), "t": (0, 0), "n": (0, 0), "v": (0, 0)},
}


def build(seed, dark=False, style="tonal"):
    hue, _, _ = hct.from_hex(seed)
    pal = {k: ((hue + shift) % 360, chroma) for k, (shift, chroma) in STYLES[style].items()}
    pal["e"] = (25, 84)
    return {role: hct.to_hex(*pal[p], d if dark else l) for role, (p, l, d) in ROLES.items()}


def contrast(a, b):
    def lum(c):
        return hct.y_from_tone(hct.from_hex(c)[2])
    x, y = sorted((lum(a), lum(b)))
    return (y + 5) / (x + 5)


def ink_on(pixels):
    """Whether "light" or "dark" text reads better on a picture."""
    mean = sum(0.2126 * r + 0.7152 * g + 0.0722 * b for r, g, b in pixels) / max(1, len(pixels))
    return "dark" if mean > 150 else "light"


def seed_from_pixels(pixels):
    """Pick a seed from (r, g, b) samples: the hue with most colourful coverage."""
    bins, best = {}, {}
    for r, g, b in pixels:
        h, c, t = hct.from_hex("#%02x%02x%02x" % (r, g, b))
        if c < 12 or not 12 < t < 95:
            continue
        k = int(h // 15)
        bins[k] = bins.get(k, 0) + min(c, 60)
        if c > best.get(k, (0, ""))[0]:
            best[k] = (c, "#%02x%02x%02x" % (r, g, b))
    if not bins:
        return "#4285f4"
    k = max(bins, key=lambda i: bins[i] + 0.5 * (bins.get((i - 1) % 24, 0) + bins.get((i + 1) % 24, 0)))
    return best[k][1]
