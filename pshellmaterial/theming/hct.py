"""HCT colour space (CAM16 hue + chroma, CIE L* tone), standard library only.

Same definition as Google's material-color-utilities: a colour is identified by
hue, chroma and tone, and chroma is reduced until the colour fits in sRGB.
"""
import math
from functools import lru_cache

_RGB2XYZ = ((0.41233895, 0.35762064, 0.18051042),
            (0.2126, 0.7152, 0.0722),
            (0.01932141, 0.11916382, 0.95034478))
_XYZ2CAM = ((0.401288, 0.650173, -0.051461),
            (-0.250268, 1.204414, 0.045854),
            (-0.002079, 0.048952, 0.953127))


def _inv(m):
    (a, b, c), (d, e, f), (g, h, i) = m
    det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
    return (((e * i - f * h) / det, (c * h - b * i) / det, (b * f - c * e) / det),
            ((f * g - d * i) / det, (a * i - c * g) / det, (c * d - a * f) / det),
            ((d * h - e * g) / det, (b * g - a * h) / det, (a * e - b * d) / det))


def _mul(m, v):
    return tuple(r[0] * v[0] + r[1] * v[1] + r[2] * v[2] for r in m)


_XYZ2RGB, _CAM2XYZ = _inv(_RGB2XYZ), _inv(_XYZ2CAM)


def y_from_tone(t):
    f = (t + 16) / 116
    return 100 * (f ** 3 if f ** 3 > 216 / 24389 else (116 * f - 16) / (24389 / 27))


def tone_from_y(y):
    y /= 100
    f = y ** (1 / 3) if y > 216 / 24389 else (24389 / 27 * y + 16) / 116
    return 116 * f - 16


# Standard viewing conditions.
_LA = 200 / math.pi * y_from_tone(50) / 100
_C, _NC = 0.69, 1.0
_k = 1 / (5 * _LA + 1)
_FL = _k ** 4 * _LA + 0.1 * (1 - _k ** 4) ** 2 * (5 * _LA) ** (1 / 3)
_N = y_from_tone(50) / 100
_Z = 1.48 + math.sqrt(_N)
_NBB = 0.725 / _N ** 0.2
_D = min(1.0, max(0.0, 1 - (1 / 3.6) * math.exp((-_LA - 42) / 92)))
_RGBD = tuple(_D * (100 / w) + 1 - _D for w in _mul(_XYZ2CAM, (95.047, 100, 108.883)))
_CF = (1.64 - 0.29 ** _N) ** 0.73


def _adapt(x):
    f = (_FL * abs(x) / 100) ** 0.42
    return math.copysign(400 * f / (f + 27.13), x)


def _unadapt(x):
    base = max(0.0, 27.13 * abs(x) / (400 - abs(x)))
    return math.copysign(100 / _FL * base ** (1 / 0.42), x)


_w = [_adapt(d * w) for d, w in zip(_RGBD, _mul(_XYZ2CAM, (95.047, 100, 108.883)))]
_AW = (2 * _w[0] + _w[1] + 0.05 * _w[2]) * _NBB


def _p1(hue):
    hp = hue + 360 if hue < 20.14 else hue
    return 50000 / 13 * 0.25 * (math.cos(math.radians(hp) + 2) + 3.8) * _NC * _NBB


def _to_linear(c):
    c /= 255
    return 100 * (c / 12.92 if c <= 0.040449936 else ((c + 0.055) / 1.055) ** 2.4)


def _to_srgb(c):
    c = min(1.0, max(0.0, c / 100))
    return round(255 * (c * 12.92 if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055))


def parse(hexstr):
    h = hexstr.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def from_hex(hexstr):
    """'#rrggbb' -> (hue, chroma, tone)"""
    xyz = _mul(_RGB2XYZ, [_to_linear(c) for c in parse(hexstr)])
    r, g, b = (_adapt(d * v) for d, v in zip(_RGBD, _mul(_XYZ2CAM, xyz)))
    ca, cb = (11 * r - 12 * g + b) / 11, (r + g - 2 * b) / 9
    u, p2 = (20 * r + 20 * g + 21 * b) / 20, (40 * r + 20 * g + b) / 20
    hue = math.degrees(math.atan2(cb, ca)) % 360
    j = 100 * max(0.0, p2 * _NBB / _AW) ** (_C * _Z)
    t = _p1(hue) * math.hypot(ca, cb) / (u + 0.305)
    return hue, t ** 0.9 * _CF * math.sqrt(j / 100), tone_from_y(xyz[1])


def _linear(hue, chroma, j):
    if j <= 0:
        return 0.0, 0.0, 0.0
    t = (chroma / math.sqrt(j / 100) / _CF) ** (1 / 0.9)
    p2 = _AW * (j / 100) ** (1 / _C / _Z) / _NBB
    hs, hc = math.sin(math.radians(hue)), math.cos(math.radians(hue))
    gamma = 23 * (p2 + 0.305) * t / (23 * _p1(hue) + 11 * t * hc + 108 * t * hs)
    a, b = gamma * hc, gamma * hs
    cam = ((460 * p2 + 451 * a + 288 * b) / 1403,
           (460 * p2 - 891 * a - 261 * b) / 1403,
           (460 * p2 - 220 * a - 6300 * b) / 1403)
    return _mul(_XYZ2RGB, _mul(_CAM2XYZ, [_unadapt(max(-399, min(399, v))) / d
                                          for v, d in zip(cam, _RGBD)]))


def _solve(hue, chroma, y):
    """Find J giving luminance y; return linear rgb, or None when out of gamut."""
    lo, hi = 0.0, 100.0
    for _ in range(26):
        mid = (lo + hi) / 2
        rgb = _linear(hue, chroma, mid)
        if 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2] < y:
            lo = mid
        else:
            hi = mid
    ok = all(-0.02 <= c <= 100.02 for c in rgb) and \
        abs(0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2] - y) < 0.1
    return rgb if ok else None


@lru_cache(maxsize=2048)
def to_hex(hue, chroma, tone):
    if tone <= 0:
        return "#000000"
    if tone >= 100:
        return "#ffffff"
    y = y_from_tone(tone)
    rgb = _solve(hue, chroma, y)
    if rgb is None:
        lo, hi, rgb = 0.0, chroma, (y, y, y)
        for _ in range(14):
            mid = (lo + hi) / 2
            got = _solve(hue, mid, y)
            if got:
                lo, rgb = mid, got
            else:
                hi = mid
    return "#%02x%02x%02x" % tuple(_to_srgb(c) for c in rgb)
