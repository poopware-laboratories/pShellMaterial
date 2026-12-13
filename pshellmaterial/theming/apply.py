"""Write the generated theme where GTK and Qt apps look for it, and undo it.

Existing files are never replaced outright: ours are separate files pulled in by
one marked line, and any config file we must edit is backed up the first time.
"""
import configparser
import io
import os
import shutil
import subprocess
from pathlib import Path

from .. import brand
from . import gtk, qt

BACKUP = f".before-{brand.ID}"
ABSENT = f".absent-before-{brand.ID}"


def _write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(text)
    tmp.replace(path)


def _remember(path):
    """Keep the user's original once, or note that there was none."""
    bak, absent = path.with_name(path.name + BACKUP), path.with_name(path.name + ABSENT)
    if bak.exists() or absent.exists():
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists():
        shutil.copy2(path, bak)
    else:
        absent.touch()


def _restore(path):
    bak, absent = path.with_name(path.name + BACKUP), path.with_name(path.name + ABSENT)
    if bak.exists():
        bak.replace(path)
    elif absent.exists():
        path.unlink(missing_ok=True)
        absent.unlink()


def _import_line(path):
    line = f'@import url("{brand.ID}.css");'
    old = path.read_text() if path.exists() else ""
    if line not in old:
        _remember(path)
        _write(path, line + "\n" + old)      # @import must come first


def _merge_ini(path, sections):
    cp = configparser.RawConfigParser(strict=False, delimiters=("=",), comment_prefixes=("#", ";"))
    cp.optionxform = str
    if path.exists():
        cp.read_string(path.read_text())
    _remember(path)
    for name, values in sections.items():
        if not cp.has_section(name):
            cp.add_section(name)
        for k, v in values.items():
            cp.set(name, k, v)
    buf = io.StringIO()
    cp.write(buf, space_around_delimiters=False)
    _write(path, buf.getvalue())


class Themer:
    def __init__(self, config=None, data=None, live=True):
        self.config = Path(config or os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
        self.data = Path(data or os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
        self.live = live      # also tell the running session (gsettings)

    @property
    def _edited(self):
        c = self.config
        return [c / "gtk-3.0/gtk.css", c / "gtk-4.0/gtk.css", c / "kdeglobals",
                c / "qt5ct/qt5ct.conf", c / "qt6ct/qt6ct.conf"]

    def env(self):
        """Variables app processes need so Qt picks the theme up."""
        return {"QT_QPA_PLATFORMTHEME": "qt6ct",
                "QT_QUICK_CONTROLS_CONF": str(self.config / brand.ID / "qtquickcontrols2.conf")}

    def apply(self, s, dark):
        c, theme = self.config, f"{brand.ID}-{'dark' if dark else 'light'}"
        _write(self.data / "themes" / theme / "gtk-3.0/gtk.css", gtk.gtk3_css(s, dark))
        _write(self.data / "themes" / theme / "index.theme",
               f"[Desktop Entry]\nType=X-GNOME-Metatheme\nName={theme}\n\n[X-GNOME-Metatheme]\nGtkTheme={theme}\n")
        # GTK 3 apps with their own colours still see ours; libadwaita only reads this file.
        _write(c / "gtk-3.0" / f"{brand.ID}.css", gtk.defines(s))
        _write(c / "gtk-4.0" / f"{brand.ID}.css", gtk.gtk4_css(s))
        _import_line(c / "gtk-3.0/gtk.css")
        _import_line(c / "gtk-4.0/gtk.css")

        for v in ("qt5ct", "qt6ct"):
            colors, sheet = c / v / "colors" / f"{brand.ID}.conf", c / v / "qss" / f"{brand.ID}.qss"
            _write(colors, qt.ct_colors(s, v == "qt6ct"))
            check = sheet.with_name(f"{brand.ID}-check.svg")
            _write(check, qt.check_svg(s))
            _write(sheet, qt.qss(s, check))
            _merge_ini(c / v / f"{v}.conf", {
                "Appearance": {"color_scheme_path": str(colors), "custom_palette": "true", "style": "Fusion"},
                "Interface": {"stylesheets": str(sheet)}})
        _merge_ini(c / "kdeglobals", qt.kdeglobals(s, brand.ID))
        _write(c / brand.ID / "qtquickcontrols2.conf", qt.quickcontrols_conf(s, dark))
        _write(c / "environment.d" / f"60-{brand.ID}.conf",
               "".join(f"{k}={v}\n" for k, v in self.env().items()))
        if self.live:
            self._gsettings("set", "gtk-theme", theme)
            self._gsettings("set", "color-scheme", "prefer-dark" if dark else "default")

    def remove(self):
        for p in self._edited:
            _restore(p)
        c = self.config
        for p in [c / "gtk-3.0" / f"{brand.ID}.css", c / "gtk-4.0" / f"{brand.ID}.css",
                  c / "environment.d" / f"60-{brand.ID}.conf", c / brand.ID / "qtquickcontrols2.conf",
                  *(c / v / d / f"{brand.ID}.{x}" for v in ("qt5ct", "qt6ct")
                    for d, x in (("colors", "conf"), ("qss", "qss"))),
                  *(c / v / "qss" / f"{brand.ID}-check.svg" for v in ("qt5ct", "qt6ct"))]:
            p.unlink(missing_ok=True)
        for m in ("light", "dark"):
            shutil.rmtree(self.data / "themes" / f"{brand.ID}-{m}", ignore_errors=True)
        if self.live:
            self._gsettings("reset", "gtk-theme")
            self._gsettings("reset", "color-scheme")

    @staticmethod
    def _gsettings(verb, key, *value):
        schema = "org.gnome.desktop.interface"
        if shutil.which("gsettings"):
            subprocess.run(["gsettings", verb, schema, key, *value], check=False, capture_output=True)
            return
        try:        # the command is a separate package on some systems
            from gi.repository import Gio
        except ImportError:
            return
        source = Gio.SettingsSchemaSource.get_default()
        if source and source.lookup(schema, True):
            s = Gio.Settings.new(schema)
            s.set_string(key, value[0]) if verb == "set" else s.reset(key)
            Gio.Settings.sync()
