"""Every setting, its default, and the file they live in.

The shell and the Settings app are separate processes on a phone; they share
this file and reload it when the other one writes."""
import json
import re

DEFAULTS = {
    # colour
    "seed": "#4285f4", "style": "tonal", "dark": False, "wallpaper": "bloom", "wallpaperInk": "", "themeApps": True,
    # display
    "fontScale": 1.0, "animScale": 1.0, "effects": "auto", "screenTimeout": 60, "sleepAfter": 0, "powerSleeps": False, "tapToWake": False, "autoRotate": True,
    # home
    "columns": 4, "rows": 4, "drawerColumns": 5, "desktop": "auto", "windowMode": "auto", "labels": True, "showSearch": True, "showGlance": True,
    "home": ["calculator", "clock", "files", "notes", "settings"], "dock": ["phone", "messages", "firefox-esr", "org.mozilla.firefox", "firefox", "poopterm"],
    "homeAt": {},           # app id: its page, column and row, for icons moved by hand
    "folders": {},          # folder-N on the home screen: its name and apps
    # icons
    "themedIcons": True, "iconSize": 56, "iconShape": "circle", "cropIcons": True,
    "iconPack": "", "iconTheme": "", "icons": {},
    # status bar
    "cutout": "none", "cutX": 0.5, "cutY": 8.0, "cutW": 24.0, "cutH": 24.0, "cutOutline": False,
    "statusPad": 20, "clockPos": "left", "clock24": True, "clockSeconds": False, "batteryStyle": "pill",
    "island": True,
    "showMobile": True, "showSpeed": False, "showNotifIcons": True,
    # notifications
    "headsUp": True, "dnd": False, "sounds": True, "soundTheme": "", "muted": [], "notifiers": [],
    # quick settings, gestures, lock screen
    "tiles": ["wifi", "mobile", "bluetooth", "dnd", "torch", "airplane", "dark", "themed", "rotate"],
    "pill": True, "backEdge": "both", "lockOnStart": True, "lockNotes": True, "fpSpot": False, "fpSpotY": 0.8,
    # keyboard
    "kbdBack": "glass", "kbdPicture": "", "kbdOpacity": 0.45, "kbdOver": True, "kbdAuto": True, "kbdHeight": 1.0, "kbdBorders": True, "kbdPopup": True, "kbdHaptics": True,
    # terminal
    "termAuto": False, "termColors": True, "termSize": 13.0, "termKeys": True,
    # a page another app asked Settings to open
    "settingsPage": "",
    # language for apps and dates, such as pt_PT.UTF-8; empty follows the system
    "language": "",
    # False only while the first-start setup is still to be done; see first_start()
    "setupDone": True,
}
CHOICES = {
    "effects": {"auto", "full", "reduced"}, "kbdBack": {"solid", "glass", "picture"}, "desktop": {"auto", "on", "off"}, "windowMode": {"auto", "full", "float"},
    "style": {"tonal", "vibrant", "expressive", "neutral", "mono"},
    "iconShape": {"circle", "squircle", "rounded", "square", "cookie"},
    "cutout": {"none", "hole", "notch", "drop"}, "clockPos": {"left", "center", "right"},
    "batteryStyle": {"pill", "percent", "icon"}, "backEdge": {"both", "left", "right", "off"},
}
RANGES = {"fontScale": (0.8, 1.5), "animScale": (0.0, 2.0), "columns": (3, 6), "rows": (3, 7), "drawerColumns": (3, 7), "iconSize": (40, 76),
          "cutX": (0.0, 1.0), "cutY": (0.0, 60.0), "cutW": (8.0, 300.0), "cutH": (8.0, 80.0), "statusPad": (4, 60),
          "screenTimeout": (0, 1800), "sleepAfter": (0, 3600), "fpSpotY": (0.5, 0.95), "termSize": (9.0, 24.0), "kbdOpacity": (0.1, 1.0), "kbdHeight": (0.8, 1.3)}


def coerce(key, value):
    """Value in the type and range the setting needs, or None if it makes no sense."""
    d = DEFAULTS.get(key)
    if d is None:
        return None
    if isinstance(d, bool):
        return value if isinstance(value, bool) else None
    if isinstance(d, (int, float)):
        if isinstance(value, bool) or not isinstance(value, (int, float)) or value != value:
            return None
        lo, hi = RANGES[key]
        return type(d)(round(min(hi, max(lo, value))) if isinstance(d, int) else min(hi, max(lo, value)))
    if isinstance(d, list):
        return list(value) if isinstance(value, (list, tuple)) and all(isinstance(x, str) for x in value) else None
    if isinstance(d, dict):
        return dict(value) if isinstance(value, dict) and all(isinstance(x, dict) for x in value.values()) else None
    if not isinstance(value, str) or value not in CHOICES.get(key, {value}):
        return None
    if key == "language":
        return value if re.fullmatch(r"([a-z]{2,3}(_[A-Z]{2})?(\.(UTF|utf)-?8)?(@[a-z]+)?)?", value) else None
    if key == "seed":
        return value.lower() if re.fullmatch(r"#[0-9a-fA-F]{6}", value) else None
    return value


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(text)
    tmp.replace(path)


def load(path):
    """Saved settings over the defaults; anything broken falls back to its default."""
    cfg = json.loads(json.dumps(DEFAULTS))
    try:
        saved = json.loads(path.read_text())
    except (OSError, ValueError):
        return cfg
    if isinstance(saved, dict):
        for k, v in saved.items():
            v = coerce(k, v)
            if v is not None:
                cfg[k] = v
    return cfg


def save(path, cfg):
    write(path, json.dumps(cfg, indent=2, ensure_ascii=False))


def first_start(state, skip=False):
    """Ask for the setup when nobody used the shell here before. Whoever did has settings, or at least one of the other files."""
    path = state / "settings.json"
    used = any((state / f).exists() for f in ("settings.json", "terminal.toml", "lock.json", "apps"))
    cfg = load(path)
    if skip and (not used or not cfg["setupDone"]):
        save(path, dict(cfg, setupDone=True))
    elif not used:
        save(path, dict(cfg, setupDone=False))
