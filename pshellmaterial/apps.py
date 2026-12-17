"""Bundled apps and installed .desktop entries."""
import configparser
import os
import shlex
import shutil
from pathlib import Path

BUNDLED = [
    {"id": "calendar", "name": "Calendar", "glyph": "event", "color": "#1a73e8", "qml": "Apps/Calendar.qml"},
    {"id": "calculator", "name": "Calculator", "glyph": "calculate", "color": "#3c7d3f", "qml": "Apps/Calculator.qml"},
    {"id": "clock", "name": "Clock", "glyph": "schedule", "color": "#3f51b5", "qml": "Apps/Clock.qml"},
    {"id": "files", "name": "Files", "glyph": "folder", "color": "#1a73e8", "qml": "Apps/Files.qml"},
    {"id": "gallery", "name": "Gallery", "glyph": "image", "color": "#0b57d0", "qml": "Apps/Gallery.qml"},
    {"id": "notes", "name": "Notes", "glyph": "notes", "color": "#e37400", "qml": "Apps/Notes.qml"},
    {"id": "phone", "name": "Phone", "glyph": "call", "color": "#188038", "qml": "Apps/Phone.qml"},
    {"id": "messages", "name": "Messages", "glyph": "chat", "color": "#1a73e8", "qml": "Apps/Messages.qml"},
    {"id": "settings", "name": "Settings", "glyph": "settings", "color": "#5f6368", "qml": "Apps/Settings.qml"},
]

# First match wins, most specific first.
GLYPHS = [("Telephony", "call"), ("InstantMessaging", "chat"), ("Chat", "chat"), ("Email", "mail"),
          ("WebBrowser", "language"), ("TerminalEmulator", "terminal"), ("FileManager", "folder"),
          ("Calculator", "calculate"), ("Clock", "schedule"), ("TextEditor", "notes"),
          ("Settings", "settings"), ("Photography", "image"), ("Graphics", "image"),
          ("Audio", "music_note"), ("Music", "music_note"), ("Network", "language")]


def _glyph(categories):
    return next((g for c, g in GLYPHS if c in categories), "apps")


def parse_desktop(path, desktop="", lang=""):
    """Return an app dict, or None when the entry should not be shown."""
    cp = configparser.RawConfigParser(strict=False, delimiters=("=",), comment_prefixes=("#",))
    cp.optionxform = str
    try:
        cp.read(path, encoding="utf-8")
        e = cp["Desktop Entry"]
    except (configparser.Error, KeyError, UnicodeDecodeError, OSError):
        return None

    def items(key):
        return [x for x in e.get(key, "").split(";") if x]

    def true(key):
        return e.get(key, "false").strip().lower() == "true"
    if e.get("Type") != "Application" or true("NoDisplay") or true("Hidden") or true("Terminal"):
        return None
    if items("OnlyShowIn") and desktop not in items("OnlyShowIn") or desktop in items("NotShowIn"):
        return None
    if e.get("TryExec") and not shutil.which(e["TryExec"]):
        return None
    try:
        # Field codes (%U, %f ...) stand for files we are not passing; %% is a literal %.
        argv = [a.replace("%%", "%") for a in shlex.split(e.get("Exec", ""))
                if not (len(a) == 2 and a[0] == "%" and a != "%%")]
    except ValueError:
        return None
    name = e.get(f"Name[{lang}]") or e.get(f"Name[{lang.split('_')[0]}]") or e.get("Name")
    if not argv or not name:
        return None
    return {"id": Path(path).stem, "name": name, "icon": e.get("Icon", ""), "glyph": _glyph(items("Categories")),
            "color": "", "argv": argv, "wmclass": e.get("StartupWMClass", "")}


def folders():
    """Where .desktop files live, most important first."""
    data = [os.environ.get("XDG_DATA_HOME") or str(Path.home() / ".local/share")]
    data += (os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share").split(":")
    for flatpak in (Path.home() / ".local/share/flatpak/exports/share", Path("/var/lib/flatpak/exports/share")):
        if str(flatpak) not in data:
            data.append(str(flatpak))
    return [Path(d) / "applications" for d in data]


def installed(desktop=""):
    lang = (os.environ.get("LC_MESSAGES") or os.environ.get("LANG") or "").split(".")[0]
    seen, out = set(), []
    for root in folders():
        for f in sorted(root.rglob("*.desktop")) if root.is_dir() else []:
            if f.stem not in seen:       # earlier directories override later ones
                seen.add(f.stem)
                app = parse_desktop(f, desktop, lang)
                if app:
                    out.append(app)
    return out
