"""The `Backend` object every QML file talks to."""
import json
import os
import subprocess
import sys
import threading
import time
from datetime import date, datetime
from pathlib import Path

from PySide6.QtCore import (Property, QCoreApplication, QEvent, QFile, QDate, QDateTime, QLocale, Qt, QFileSystemWatcher, QObject, QStandardPaths, QTimer, QUrl, Signal, Slot,
                            qVersion)
from PySide6.QtGui import QKeyEvent, QFontDatabase, QGuiApplication, QIcon, QImage

from . import agenda, apps, brand, config, device, files, folders, gallery, icons, notifications, system, terminal
from .theming import scheme
from .theming.apply import Themer

QML = Path(__file__).resolve().parent.parent / "qml"
EMPTY = {"toggles": {k: {"available": False, "on": False} for k in ("wifi", "mobile", "bluetooth", "torch", "airplane")},
         "battery": -1, "charging": False, "keyboard": False, "brightness": -1.0, "mobile": dict(system.NO_MODEM),
         "wifi": {"ssid": "", "bars": 0}, "usage": {"rx": 0, "tx": 0}}


class Catcher(QObject):
    """Takes what is typed into one item and reports it as keys. The on-screen keyboard
    sends finished text, which has no room for a Ctrl."""
    def __init__(self, backend):
        super().__init__(backend)
        self.backend, self.item, self.sending = backend, None, False

    def watch(self, item):
        if self.item:
            self.item.removeEventFilter(self)
        self.item = item
        if item:
            item.installEventFilter(self)

    def eventFilter(self, _obj, e):
        if self.sending:
            return False
        if e.type() == QEvent.Type.InputMethod:
            text = e.commitString() or e.preeditString()
            if not text:
                return False
            if not e.commitString():
                QTimer.singleShot(0, QGuiApplication.inputMethod().reset)
            if text[0].isascii():
                self.backend.caught.emit(ord(text[0].upper()), text[0].isupper())
            return True
        if e.type() == QEvent.Type.KeyPress and e.key() not in (Qt.Key.Key_Control, Qt.Key.Key_Shift, Qt.Key.Key_Alt, Qt.Key.Key_AltGr, Qt.Key.Key_Meta):
            self.backend.caught.emit(int(e.key()), bool(e.modifiers() & Qt.KeyboardModifier.ShiftModifier))
            return True
        return False


class Backend(QObject):
    changed = Signal()             # settings
    caught = Signal(int, bool)     # a key for Terminal, and whether Shift was held
    appsChanged = Signal()
    systemChanged = Signal()
    speedChanged = Signal()
    deviceChanged = Signal()
    activitiesChanged = Signal()
    notified = Signal("QVariantMap")
    notificationClosed = Signal(int)
    # From worker threads; Qt queues these onto the main thread.
    _snapshot = Signal(object)
    _about = Signal(object)
    _incoming = Signal(int, object)
    _outgoing = Signal(int)

    def __init__(self, state, preview, app_id=None, socket="", nested=False, scale=1, skip_setup=False):
        super().__init__()
        self._state, self._preview, self._app_id = Path(state), preview, app_id
        self._socket, self._nested, self._scale = socket, nested, scale
        self._keyboards = None
        (self._state / "icons").mkdir(parents=True, exist_ok=True)
        if not app_id:
            config.first_start(self._state, skip_setup)
        self._gpu, self._activities = os.environ.get("PSHELLMATERIAL_GPU", ""), {}
        if not app_id:
            (self._state / "activities.json").unlink(missing_ok=True)      # nothing survives a restart
        self._cfg = config.load(self._file)
        self._system_locale = QLocale()
        self._hover = preview or nested and system.has_mouse(system.read("/proc/bus/input/devices"))
        self._use_language()
        self._scheme = self._build_scheme()
        self._system_theme = QIcon.themeName()
        if sys.platform == "linux":         # some Qt screen drivers know no icon folders
            data = [os.environ.get("XDG_DATA_HOME") or str(Path.home() / ".local/share")] + (os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share").split(":")
            known = QIcon.themeSearchPaths()
            QIcon.setThemeSearchPaths(known + [p for p in (f"{d.rstrip('/')}/icons" for d in data if d) if p not in known])
        self._library = icons.Library(self._state / "icons")
        self._revision = 0
        self._scan()

        fonts = set(QFontDatabase.families())
        self._font = next((f for f in ("Google Sans Flex", "Google Sans", "Roboto Flex", "Roboto", "Inter", "Noto Sans") if f in fonts),
                          QFontDatabase.systemFont(QFontDatabase.SystemFont.GeneralFont).family())
        self._symbols = next((f for f in ("Material Symbols Rounded", "Material Symbols Outlined") if f in fonts), "")

        sandbox = self._state / "themed-home"
        self._themer = Themer(sandbox / "config", sandbox / "data", live=False) if preview else Themer()
        self._lock = threading.Lock()
        self._apply_timer = QTimer(self, singleShot=True, interval=400)
        self._apply_timer.timeout.connect(self._apply_theme)

        self._watch = QFileSystemWatcher([str(self._state), str(self._library.root), str(self._library.root / "packs")], self)
        self._watch.directoryChanged.connect(self._files_changed)

        # Newly installed apps show up by themselves.
        self._rescan = QTimer(self, singleShot=True, interval=1500)
        self._rescan.timeout.connect(self._apps_changed)
        self._app_dirs = QFileSystemWatcher(self)
        if not preview and (dirs := [d for d in map(str, apps.folders()) if os.path.isdir(d)]):
            self._app_dirs.addPaths(dirs)
        self._app_dirs.directoryChanged.connect(lambda _: self._rescan.start())

        self._sys = system.Linux(self._state, meter=not app_id) if sys.platform == "linux" and not preview \
            else system.Preview(self._state)
        self._now, self._speed, self._device = dict(EMPTY), 0.0, []
        self._polling = threading.Lock()
        self._catcher = Catcher(self)
        self._snapshot.connect(self._got_snapshot)
        self._about.connect(self._got_about)
        self._incoming.connect(self._got_notification)
        self._outgoing.connect(self.notificationClosed)
        self._server, self._local_id = None, 1 << 30     # ids for our own notes, clear of the service's
        if not app_id:
            self._apply_timer.start()
            self._reminded = datetime.now()
            self._reminders = QTimer(self, interval=15000)
            self._reminders.timeout.connect(self._remind)
            self._reminders.start()
        if not app_id or app_id == "settings":
            self._poll = QTimer(self, interval=10000)
            self._poll.timeout.connect(self._refresh)
            self._poll.start()
            self._refresh()
        self._speed_timer = QTimer(self, interval=2000)
        self._speed_timer.timeout.connect(self._read_speed)
        self._toggle_speed()
        if not app_id and not preview:
            self._server = notifications.Server(self._incoming.emit, self._outgoing.emit, brand.VERSION)
            if not self._server.ok:
                print("Other apps' notifications are off: needs dbus-python, PyGObject and a free session bus.", file=sys.stderr)

    # --- settings --------------------------------------------------------
    @property
    def _file(self):
        return self._state / "settings.json"

    def _use_language(self):
        name = self._cfg["language"].split(".")[0].split("@")[0]
        QLocale.setDefault(QLocale(name) if name else self._system_locale)

    def _build_scheme(self):
        return scheme.build(self._cfg["seed"], self._cfg["dark"], self._cfg["style"])

    def _files_changed(self, path):
        if Path(path) != self._state:
            self._icons_changed()
            return
        self._load_activities()
        before, self._cfg = self._cfg, config.load(self._file)
        self._update(before)

    def _change(self, **values):
        before = self._cfg
        self._cfg = config.load(self._file)      # another process may have saved since
        for k, v in values.items():
            v = config.coerce(k, v)
            if v is not None:
                self._cfg[k] = v
        if self._cfg != before:
            config.save(self._file, self._cfg)
            self._update(before)

    def _update(self, before):
        diff = {k for k in self._cfg if self._cfg[k] != before[k]}
        if not diff:
            return
        if diff & {"seed", "dark", "style"}:
            self._scheme = self._build_scheme()
        if not self._app_id and diff & {"seed", "dark", "style", "themeApps", "termColors", "termSize"}:
            self._apply_timer.start()
        if diff & {"icons", "iconPack", "iconTheme", "iconShape", "cropIcons", "home", "dock", "folders"}:
            self._icons_changed()
        if "language" in diff:
            self._use_language()
        if "showSpeed" in diff:
            self._toggle_speed()
        self.changed.emit()

    @Slot(str, "QVariant")
    def set(self, key, value):
        self._change(**{key: value.toVariant() if hasattr(value, "toVariant") else value})

    @Slot("QVariantMap")
    def setAll(self, values):
        self._change(**values)

    @Slot()
    def resetSettings(self):
        """Back to defaults. App data such as notes is not touched."""
        before, self._cfg = self._cfg, json.loads(json.dumps(config.DEFAULTS))
        config.save(self._file, self._cfg)
        self._update(before)

    def _apply_theme(self):
        s, dark, on = dict(self._scheme), self._cfg["dark"], self._cfg["themeApps"]
        term, size = self._cfg["termColors"], self._cfg["termSize"]

        def work():
            with self._lock:
                try:
                    self._themer.apply(s, dark) if on else self._themer.remove()
                    terminal.write_config(self._state / "terminal.toml", terminal.palette(s, dark) if term else None, size)
                    if term:
                        terminal.recolour(terminal.palette(s, dark))
                except OSError as e:
                    print("Could not theme other apps:", e, file=sys.stderr)
        threading.Thread(target=work).start()

    cfg = Property("QVariantMap", lambda self: self._cfg, notify=changed)
    scheme = Property("QVariantMap", lambda self: self._scheme, notify=changed)
    dark = Property(bool, lambda self: self._cfg["dark"], lambda self, v: self._change(dark=v), notify=changed)

    # --- apps and icons --------------------------------------------------
    def _scan(self):
        self._apps = {a["id"]: dict(a) for a in apps.BUNDLED}
        if not self._preview and (not self._app_id or self._app_id == "settings"):
            for a in apps.installed(brand.NAME.replace(" ", "")):
                if a["id"] == "poopterm":
                    a.update(name="Terminal", icon="", color="#37474f")
                self._apps.setdefault(a["id"], a)
        self._resolve_icons()

    def _apps_changed(self):
        self._scan()
        self._revision += 1
        self.appsChanged.emit()

    def _resolve_icons(self):
        """Fill in what each app shows: `image` (a URL) or a glyph on a colour."""
        c = self._cfg
        QIcon.setThemeName(c["iconTheme"] or self._system_theme or "hicolor")      # without a desktop Qt picks none
        self._specs = {}
        for a in self._apps.values():
            pick = c["icons"].get(a["id"], {})
            found = ("", pick["file"]) if pick.get("file") and Path(pick["file"]).is_file() else \
                None if pick.get("glyph") else self._library.find(a, c["iconPack"])
            a["shownGlyph"] = pick.get("glyph") or a["glyph"]
            a["shownColor"] = pick.get("color") or a["color"]
            a["custom"] = bool(pick or found)
            a["image"] = ""
            built_in = QML / "Icons" / f"{a['id']}.svg"
            if not pick and not found and built_in.is_file():
                found = ("", str(built_in))
            if found or not a["shownColor"]:
                self._specs[a["id"]] = {"file": found, "name": a.get("icon", ""), "shape": c["iconShape"], "crop": c["cropIcons"]}
                a["image"] = f"image://appicon/{a['id']}?{self._revision}"
            a["always"] = a["custom"] and bool(found)       # shown even when themed icons are on
        self._sorted = sorted(self._apps.values(), key=lambda a: a["name"].casefold())

    def _icons_changed(self):
        self._revision += 1
        self._resolve_icons()
        self.appsChanged.emit()

    def icon_spec(self, app_id):
        return self._specs.get(app_id)

    @Slot(str, str, str)
    def setGlyphIcon(self, app_id, glyph, color):
        self._set_icon(app_id, {"glyph": glyph, "color": color})

    @Slot(str, QUrl)
    def setImageIcon(self, app_id, url):
        self._set_icon(app_id, {"file": url.toLocalFile()})

    @Slot(str)
    def clearIcon(self, app_id):
        self._set_icon(app_id, None)

    def _set_icon(self, app_id, value):
        new = {k: v for k, v in config.load(self._file)["icons"].items() if k != app_id}
        self._change(icons=dict(new, **{app_id: value}) if value else new)

    rotates = Property(bool, lambda self: bool(os.environ.get("PSHELLMATERIAL_ROTATES")), constant=True)    # the session turns the screen
    software = Property(bool, lambda self: self._gpu == "software", constant=True)
    apps = Property("QVariantList", lambda self: self._sorted, notify=appsChanged)
    home = Property("QVariantList", lambda self: folders.shown(self._cfg, self._apps), notify=appsChanged)
    dock = Property("QVariantList", lambda self: [self._apps[i] for i in self._cfg["dock"] if i in self._apps], notify=appsChanged)
    iconPacks = Property("QStringList", lambda self: self._library.packs(), notify=appsChanged)
    iconFiles = Property("QStringList", lambda self: [QUrl.fromLocalFile(f).toString() for f in self._library.user_files()], notify=appsChanged)
    iconFolder = Property(str, lambda self: str(self._library.root), constant=True)

    @Property("QStringList", constant=True)
    def iconThemes(self):
        out = set()
        for base in QIcon.themeSearchPaths():
            for f in Path(base).glob("*/index.theme"):
                if f.parent.name not in ("hicolor", "default") and "\nDirectories=" in system.read(f):
                    out.add(f.parent.name)
        return sorted(out)

    @Property("QVariantList", constant=True)
    def languages(self):
        """[{id, name}] of what is installed, in each language's own words."""
        listed = "en_GB.utf8 en_US.utf8 de_DE.utf8 es_ES.utf8 fr_FR.utf8 it_IT.utf8 nl_NL.utf8 pt_BR.utf8 pt_PT.utf8" if self._preview else system.run("locale", "-a")
        return [{"id": x, "name": self._language_name(QLocale(x.split(".")[0]))} for x in system.languages(listed)]

    @staticmethod
    def _language_name(q):
        name = q.nativeLanguageName()
        return name[:1].upper() + name[1:] + ("" if " " in name else f" ({q.nativeTerritoryName()})")      # "British English" says it already

    @Property(str, notify=changed)
    def languageName(self):
        return self._language_name(QLocale()) if QLocale().language() != QLocale.Language.C else "Choose a language"

    @Slot(str, result="QVariant")
    def app(self, app_id):
        return self._apps.get(app_id)

    @Slot(str, result=str)
    def matchApp(self, wayland_id):
        """Map a window's app_id, or a notification's sender, to a launcher entry."""
        if wayland_id.startswith(brand.ID + "."):
            return wayland_id[len(brand.ID) + 1:]
        low = wayland_id.lower()
        for a in self._apps.values():
            if low and low in (a["id"].lower(), a.get("wmclass", "").lower(), a["id"].lower().rsplit(".", 1)[-1]):
                return a["id"]
        return wayland_id

    @Slot("QVariant", result=str)
    def edgeColor(self, image):
        """The commonest colour in a row of pixels, or "" when it is see-through."""
        if not isinstance(image, QImage) or image.isNull():
            return ""
        seen = {}
        y = image.height() // 2
        for x in range(image.width()):
            c = image.pixelColor(x, y)
            if c.alpha() > 250:
                key = (c.red() >> 3, c.green() >> 3, c.blue() >> 3)
                seen.setdefault(key, []).append(c)
        best = max(seen.values(), key=len, default=[])
        return best[0].name() if len(best) * 3 >= image.width() else ""

    def app_env(self):
        """Environment for a program that should open its windows here."""
        env = dict(os.environ)
        if not self._app_id:
            env.update(WAYLAND_DISPLAY=self._socket, QT_QPA_PLATFORM="wayland", GDK_BACKEND="wayland", MOZ_ENABLE_WAYLAND="1", ELECTRON_OZONE_PLATFORM_HINT="wayland")
        for k in ("QT_IM_MODULE", "QT_NO_GLIB", "DISPLAY"):
            env.pop(k, None)
        if self._cfg["language"]:
            env["LANG"] = self._cfg["language"]
            for k in ("LC_ALL", "LC_MESSAGES", "LANGUAGE"):
                env.pop(k, None)
        if self._cfg["themeApps"]:
            env.update(self._themer.env())
        return env

    @Slot(QObject)
    def catchNext(self, item):
        self._catcher.watch(item)

    @Slot(QObject, QObject)
    def watchKeys(self, compositor, window):
        from .wayland import Keyboards, prime_text_input
        prime_text_input(self._socket)
        try:
            self._keyboards = Keyboards(compositor, window, self)
        except (OSError, AttributeError) as e:
            print(f"Warning: a physical keyboard will not work in Firefox: {e}", file=sys.stderr)

    @Slot()
    def focusMoves(self):
        """Call right before moving the keyboard focus or sending a key from QML."""
        if self._keyboards:
            self._keyboards.listen()

    @Slot(QObject, int, bool, bool, bool)
    def pressKey(self, item, key, ctrl, alt, shift):
        """Press a key in a window, with its modifiers held. WaylandSeat.sendKeyEvent leaves modifiers out."""
        K, M = Qt.Key, Qt.KeyboardModifier
        held, mods = [(k, m) for on, k, m in ((ctrl, K.Key_Control, M.ControlModifier), (alt, K.Key_Alt, M.AltModifier), (shift, K.Key_Shift, M.ShiftModifier)) if on], M.NoModifier

        self.focusMoves()

        def send(kind, k, m):
            self._catcher.sending = True
            QCoreApplication.sendEvent(item, QKeyEvent(kind, k, m))
            self._catcher.sending = False
        for k, m in held:
            mods |= m
            send(QEvent.Type.KeyPress, k, mods)
        send(QEvent.Type.KeyPress, key, mods)
        send(QEvent.Type.KeyRelease, key, mods)
        for k, _ in reversed(held):
            send(QEvent.Type.KeyRelease, k, mods)

    @Slot(str, result=str)
    def launch(self, app_id):
        """In preview, return QML to load in-process. On a phone, start a process."""
        a = self._apps[app_id]
        if self._preview and "qml" in a:
            return self._source(app_id).toString()
        env = self.app_env()
        argv = a.get("argv")
        if app_id == "poopterm":
            env["POOPTERM_CONFIG"] = str(self._state / "terminal.toml")
        if not argv:
            argv = [sys.executable, "-m", "pshellmaterial", "--app", app_id, "--state", str(self._state)]
            env["PYTHONPATH"] = str(QML.parent)
        try:
            subprocess.Popen(argv, env=env, start_new_session=True, cwd=Path.home())
        except OSError as e:
            self._show("", "Couldn't open " + a["name"], str(e))
        return ""

    @Slot(str, str, bool)
    def setPinned(self, where, app_id, on):
        """where: home or dock"""
        if where == "home":
            self._change(**folders.take(self._cfg, app_id, False))
        ids = [x for x in self._cfg[where] if x != app_id]
        self._change(**{where: ids + [app_id] if on else ids})

    @Slot(str, str)
    def putInFolder(self, app_id, target):
        self._change(**folders.put(self._cfg, app_id, target))

    @Slot(str)
    def takeFromFolder(self, app_id):
        self._change(**folders.take(self._cfg, app_id))

    @Slot(str)
    def undoFolder(self, folder_id):
        self._change(**folders.undo(self._cfg, folder_id))

    @Slot(str, str)
    def nameFolder(self, folder_id, text):
        self._change(**folders.name(self._cfg, folder_id, text))

    # --- hardware ---------------------------------------------------------
    def _refresh(self):
        if not self._polling.acquire(blocking=False):
            return

        def work():
            try:
                self._snapshot.emit(self._sys.snapshot())
            except Exception as e:        # one odd sysfs file must not stop the status bar
                print("Reading hardware failed:", repr(e), file=sys.stderr)
            finally:
                self._polling.release()
        threading.Thread(target=work, daemon=True).start()

    refreshSystem = _refresh

    def _got_snapshot(self, s):
        if s != self._now:
            self._now = s
            self.systemChanged.emit()

    @Slot(str, bool)
    def setToggle(self, key, on):
        self._now = dict(self._now, toggles=dict(self._now["toggles"], **{key: {"available": True, "on": on}}))
        self.systemChanged.emit()

        def work():
            try:
                self._sys.set_toggle(key, on)
            except OSError as e:
                print("Couldn't switch", key, e, file=sys.stderr)
            with self._polling:
                self._snapshot.emit(self._sys.snapshot())
        threading.Thread(target=work, daemon=True).start()

    @Slot(float)
    def setBrightness(self, v):
        self._sys.set_brightness(v)
        self._now = dict(self._now, brightness=v)
        self.systemChanged.emit()

    def _toggle_speed(self):
        if self._cfg["showSpeed"] and not self._app_id:
            self._speed_timer.start()
            self._read_speed()
        else:
            self._speed_timer.stop()

    def _read_speed(self):
        self._speed = float(self._sys.speed())
        self.speedChanged.emit()

    toggles = Property("QVariantMap", lambda self: self._now["toggles"], notify=systemChanged)
    battery = Property(int, lambda self: self._now["battery"], notify=systemChanged)
    hardKeyboard = Property(bool, lambda self: self._now["keyboard"], notify=systemChanged)
    charging = Property(bool, lambda self: self._now["charging"], notify=systemChanged)
    brightness = Property(float, lambda self: self._now["brightness"], notify=systemChanged)
    mobile = Property("QVariantMap", lambda self: self._now["mobile"], notify=systemChanged)
    wifi = Property("QVariantMap", lambda self: self._now["wifi"], notify=systemChanged)
    usage = Property("QVariantMap", lambda self: {k: device.size(v) for k, v in dict(
        self._now["usage"], total=sum(self._now["usage"].values())).items()}, notify=systemChanged)
    speed = Property(str, lambda self: device.size(self._speed) + "/s", notify=speedChanged)

    # --- about ------------------------------------------------------------
    @Slot()
    def loadDevice(self):
        s = QGuiApplication.primaryScreen()
        px, r = s.size() * s.devicePixelRatio(), s.devicePixelRatio()
        screen = [("Resolution", f"{px.width()} × {px.height()}"), ("Refresh rate", f"{s.refreshRate():.0f} Hz"),
                  ("Density", f"{s.physicalDotsPerInch() * r:.0f} ppi"), ("Scale", f"{r:g}×")]
        threading.Thread(target=lambda: self._about.emit(device.about(screen, qVersion())), daemon=True).start()

    def _got_about(self, groups):
        self._device = groups
        self.deviceChanged.emit()

    about = Property("QVariantList", lambda self: self._device, notify=deviceChanged)
    @Property(str, constant=True)
    def distroLogo(self):
        for name in (device.release("LOGO"), "distributor-logo-" + device.release("ID"), "distributor-logo", device.release("ID"), device.release("ID") + "-logo"):
            for base in ("/usr/share/icons/hicolor/scalable/apps", "/usr/share/icons/hicolor/256x256/apps", "/usr/share/icons/hicolor/128x128/apps", "/usr/share/pixmaps",
                         "/usr/share/icons/vendor/scalable/emblems", "/usr/share/desktop-base/debian-logos"):
                for ext in (".svg", ".png"):
                    if name and (p := Path(base, name + ext)).is_file():
                        return QUrl.fromLocalFile(str(p)).toString()
        return ""
    distroName = Property(str, lambda self: device.release("NAME") or ("macOS" if sys.platform == "darwin" else "System"), constant=True)
    deviceModel = Property(str, lambda self: device.model(), constant=True)
    deviceForm = Property(str, lambda self: device.form(), constant=True)

    # --- notifications ----------------------------------------------------
    def _got_notification(self, nid, n):
        app_id = self.matchApp(n["appId"] or n["app"])
        app = self._apps.get(app_id)
        sender = app["name"] if app else n["app"] or "App"
        if sender not in self._cfg["notifiers"]:
            self._change(notifiers=(self._cfg["notifiers"] + [sender])[-60:])
        if sender in self._cfg["muted"]:
            return
        icon = n["icon"]
        self.notified.emit(dict(n, nid=nid, app=sender, appId=app_id if app else "", time=time.strftime("%H:%M"),
                                glyph=app["shownGlyph"] if app else "notifications",
                                image=QUrl.fromLocalFile(icon).toString() if icon.startswith("/") and Path(icon).is_file() else ""))

    def tell(self, title, body, sound):
        """A notification from the shell itself, with a sound of its own."""
        self._show("", title, body, sound)

    def _show(self, app_id, title, body, sound=""):
        self._local_id += 1
        name = self._apps[app_id]["name"] if app_id in self._apps else brand.NAME
        self._got_notification(self._local_id, {
            "app": name, "appId": app_id, "icon": "", "title": title, "body": body, "actions": [],
            "openable": False, "urgency": 1, "transient": False, "timeout": -1, "sound": sound})

    @Slot(str, str, str, result=bool)
    def notify(self, app_id, title, body):
        if self._app_id:       # this is an app's own process: go through the service
            return notifications.send(self._apps[app_id]["name"], f"{brand.ID}.{app_id}", title, body)
        self._show(app_id, title, body)
        return True

    @Slot(int, str)
    def notificationAction(self, nid, key):
        if self._server:
            self._server.action(nid, key)

    @Slot(int)
    def notificationDismissed(self, nid):
        if self._server:
            self._server.closed(nid, notifications.DISMISSED)

    # --- expressive look -----------------------------------------------------
    @Property(bool, notify=changed)
    def fx(self):
        """Springs, blur and morphing shapes: on when the graphics chip really works."""
        mode = self._cfg["effects"]
        return mode == "full" or mode == "auto" and not any(x in self._gpu.lower() for x in ("llvmpipe", "softpipe", "swrast", "swiftshader", "software"))
    gpu = Property(str, lambda self: self._gpu, constant=True)

    @Property(str, notify=appsChanged)
    def firefoxLayout(self):
        """"" without Firefox, "phone" with the mobile config installed, else "desktop"."""
        if not any("firefox" in a["id"].lower() for a in self._apps.values()):
            return ""
        return "phone" if any(Path("/usr/lib").glob("firefox*/mobile-config-autoconfig.js")) or any(Path("/usr/lib64").glob("firefox*/mobile-config-autoconfig.js")) else "desktop"

    # --- what the island shows -------------------------------------------------
    @Slot(str, "QVariantMap")
    def setActivity(self, kind, value):
        """For example a running timer, from any process. An empty value ends it."""
        now = dict(self._activities, **{kind: dict(value)})
        config.write(self._state / "activities.json", json.dumps({k: v for k, v in now.items() if v}))
        self._load_activities()

    def _load_activities(self):
        try:
            d = json.loads((self._state / "activities.json").read_text())
        except (OSError, ValueError):
            d = {}
        if d != self._activities:
            self._activities = d
            self.activitiesChanged.emit()
    activities = Property("QVariantMap", lambda self: self._activities, notify=activitiesChanged)

    # --- read-only facts ---------------------------------------------------
    preview = Property(bool, lambda self: self._preview, constant=True)
    hover = Property(bool, lambda self: self._hover, constant=True)      # touch must not leave rows lit
    nested = Property(bool, lambda self: self._nested, constant=True)
    scale = Property(int, lambda self: self._scale, constant=True)
    waylandSocket = Property(str, lambda self: self._socket, constant=True)
    fontFamily = Property(str, lambda self: self._font, constant=True)
    symbolFont = Property(str, lambda self: self._symbols, constant=True)
    brandName = Property(str, lambda self: brand.NAME, constant=True)
    version = Property(str, lambda self: brand.VERSION, constant=True)
    homeUrl = Property(QUrl, lambda self: QUrl.fromLocalFile(str(Path.home())), constant=True)
    picturesUrl = Property(QUrl, lambda self: QUrl.fromLocalFile(
        QStandardPaths.writableLocation(QStandardPaths.StandardLocation.PicturesLocation)), constant=True)
    appName = Property(str, lambda self: self._apps[self._app_id]["name"] if self._app_id else "", constant=True)
    appSource = Property(QUrl, lambda self: self._source(self._app_id) if self._app_id else QUrl(), constant=True)

    def _source(self, app_id):
        return QUrl.fromLocalFile(str(QML / self._apps[app_id]["qml"]))

    # --- files --------------------------------------------------------------
    @Slot(QUrl)
    def useImage(self, url):
        img = QImage(url.toLocalFile())
        if img.isNull():
            return
        small = img.scaled(48, 48).convertToFormat(QImage.Format.Format_RGB32)
        px = [small.pixelColor(x, y).getRgb()[:3] for x in range(48) for y in range(48)]
        path = Path(url.toLocalFile())
        builtin = path.parent == QML / "Wallpapers"          # by name: the folder differs between installs
        self._change(wallpaper=f"picture:{path.stem}" if builtin else url.toString(),
                     wallpaperInk=scheme.ink_on(px), seed=scheme.seed_from_pixels(px))

    @Slot(str, result=str)
    def load(self, name):
        try:
            return (self._state / "apps" / f"{Path(name).name}.json").read_text()
        except OSError:
            return ""

    @Slot(result="QVariantList")
    def pictures(self):
        """The Gallery's pictures, newest first."""
        return [{"path": p, "url": QUrl.fromLocalFile(p).toString(), "at": t * 1000} for p, t in gallery.pictures(gallery.places(Path.home()))]

    @Slot(str, result=bool)
    def trash(self, path):
        return os.path.lexists(path) and bool(QFile(path).moveToTrash())

    folderChanged = Signal()
    transferred = Signal(str)          # empty, or what went wrong

    @Slot(str, str, bool, str, result="QVariantList")
    def folder(self, path, order, hidden, words):
        """What the Files app lists. From then on, folderChanged tells when this folder changes."""
        if not hasattr(self, "_folder_watch"):
            self._folder_watch = QFileSystemWatcher(self)
            self._folder_watch.directoryChanged.connect(lambda _: self.folderChanged.emit())
        if self._folder_watch.directories() != [path]:
            if self._folder_watch.directories():
                self._folder_watch.removePaths(self._folder_watch.directories())
            self._folder_watch.addPath(path)
        return [dict(e, url=QUrl.fromLocalFile(e["path"]).toString()) for e in files.listing(path, order, hidden, words)]

    @Slot(result="QVariantList")
    def places(self):
        """Folders people look for first, then the device and its memory cards."""
        found = [{"name": name, "icon": icon, "path": str(path)} for name, icon, path in files.shelves(Path.home())]
        for name, icon, path in [("This device", "smartphone", str(Path.home()))] + [(Path(c).name, "sd_card", c) for c in files.cards(Path.home().name)]:
            try:
                found.append(dict(files.space(path), name=name, icon=icon, path=path))
            except OSError:
                pass
        return found

    @Slot("QStringList", str, bool)
    def transfer(self, paths, folder, move):
        def work():
            try:
                files.transfer(paths, folder, move)
                said = ""
            except OSError as e:
                said = str(e)
            self.transferred.emit(said)
        threading.Thread(target=work, daemon=True).start()

    @Slot(str, str, result=bool)
    def rename(self, path, name):
        return files.rename(path, name)

    @Slot(str, str, result=bool)
    def makeFolder(self, folder, name):
        return files.make(folder, name)

    @Slot(str, str, str, result="QVariantList")
    def events(self, text, first, last):
        """What the Calendar shows from one day to another, repeats included."""
        return agenda.between(agenda.clean(text), date.fromisoformat(first), date.fromisoformat(last))

    def _remind(self):
        """Runs in the shell, so reminders come with the app closed. After sleep it catches up."""
        since, self._reminded = self._reminded, datetime.now()
        for e, start in agenda.due(agenda.clean(self.load("calendar")), since, self._reminded):
            when = QLocale().toString(QDateTime(start), QLocale.FormatType.ShortFormat) if e.get("time") else QLocale().toString(QDate(start.year, start.month, start.day), QLocale.FormatType.LongFormat)
            self.notify("calendar", e["title"], when)

    @Slot(str, str)
    def save(self, name, text):
        config.write(self._state / "apps" / f"{Path(name).name}.json", text)
