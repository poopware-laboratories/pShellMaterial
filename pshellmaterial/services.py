"""QML-facing objects for the phone parts: Lock, Phone, Media, Power and Term.

Slow or blocking work happens on threads; results come back as queued signals."""
import os
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

from PySide6.QtCore import Property, QEvent, QFileSystemWatcher, QObject, Qt, QTimer, Signal, Slot

from . import auth, bus, device, fingerprint, media, phone, sounds, system, terminal, users, waydroid, wifi


def thread(f):
    threading.Thread(target=f, daemon=True).start()


class Lock(QObject):
    changed = Signal()
    verified = Signal(bool)
    finger = Signal(str, str)                  # match | no-match | retry | off, hint
    enrolled = Signal(float, bool, str)        # progress, done, hint
    saved = Signal(str)                        # error, or "" when it worked
    usersSaved = Signal(str)
    loggedIn = Signal(str)
    _state = Signal(bool, int)
    _verdict = Signal(bool, bool)

    def __init__(self, state, preview, fingerprints=True):
        super().__init__()
        self._file, self._preview = Path(state) / "lock.json", preview
        self._vault = auth.Vault(self._file)
        self._fp, self._strong, self._misses, self._users = (False, 0), False, 0, users.everyone()
        self._busy = self._want = False
        self._reader = None
        if not preview and fingerprints:
            self._reader = fingerprint.Reader(self._state.emit, self.finger.emit, self.enrolled.emit)
        self._state.connect(self._got_state)
        self._verdict.connect(self._got_verdict)
        self.finger.connect(self._got_finger)
        self._tick = QTimer(self, interval=1000)
        self._tick.timeout.connect(self._count_down)
        self._watch = QFileSystemWatcher([str(self._file.parent)], self)
        self._watch.directoryChanged.connect(self.reload)

    @Slot()
    def reload(self):
        """Settings runs in another process and may have changed the lock."""
        if not self._busy:
            fresh = auth.Vault(self._file)
            if fresh.d != self._vault.d:
                self._vault = fresh
                self.changed.emit()

    def _count_down(self):
        if not self._vault.wait():
            self._tick.stop()
        self.changed.emit()

    def _got_state(self, available, count):
        self._fp = (available, count)
        self.changed.emit()
        if self._want and self.fingerReady:
            self._reader.verify()

    @Slot(str, bool)
    def verify(self, secret, password):
        if self._busy:
            return
        self._busy = True
        vault = self._vault = auth.Vault(self._file)

        def work():
            good = False
            try:
                good = vault.verify(secret, password)
            finally:
                self._verdict.emit(good, True)
        thread(work)

    def _got_verdict(self, good, _typed):
        self._busy = False
        if good:
            self._strong, self._misses = True, 0
        elif self._vault.wait():
            self._tick.start()
        self.verified.emit(good)
        self.changed.emit()

    def _got_finger(self, result, _hint):
        if result == "match":
            self._misses = 0
        elif result == "no-match":
            self._misses += 1
            self.changed.emit()

    @Slot()
    def startFinger(self):
        """Listen for a finger until stopFinger. It starts once the count is back."""
        if self._reader and self._strong:
            self._want = True
            self._reader.recount()

    @Slot()
    def stopFinger(self):
        self._want = False
        if self._reader:
            self._reader.stop()

    @Slot(str)
    def enroll(self, finger):
        if self._reader:
            self._reader.enroll(finger)

    @Slot()
    def forgetFingers(self):
        if self._reader:
            self._reader.forget()

    @Slot(str, str, str)
    def change(self, current, method, pin):
        vault = self._vault = auth.Vault(self._file)

        def work():
            try:
                self.saved.emit(vault.change(current, method, pin))
            except OSError as e:
                self.saved.emit(str(e))
        self.saved.connect(self.changed, Qt.ConnectionType.SingleShotConnection)
        thread(work)

    def _admin(self, f, *a):
        def work():
            try:
                f(*a)
                self._users = users.everyone()
                self.usersSaved.emit("")
            except (OSError, subprocess.TimeoutExpired) as e:
                self.usersSaved.emit(str(e))
        if self._preview:
            return self.usersSaved.emit("Users can only be changed on the phone itself")
        thread(work)

    @Slot(str, str, str, str)
    def addUser(self, admin, name, full, password):
        self._admin(users.add, admin, name, full, password)

    @Slot(str, str)
    def removeUser(self, admin, name):
        self._admin(users.remove, admin, name)

    @Slot(str, str)
    def login(self, name, secret):
        """Login screen only."""
        cmd = [shutil.which("pshellmaterial-session") or str(Path(__file__).resolve().parent.parent / "session/pshellmaterial-session")]
        thread(lambda: self.loggedIn.emit(users.Greetd().login(name, secret, cmd)))

    method = Property(str, lambda self: self._vault.method, notify=changed)
    secure = Property(bool, lambda self: self._vault.method != "swipe", notify=changed)
    wait = Property(int, lambda self: self._vault.wait(), notify=changed)
    users = Property("QVariantList", lambda self: self._users, notify=usersSaved)
    hasReader = Property(bool, lambda self: self._fp[0], notify=changed)
    fingers = Property(int, lambda self: self._fp[1], notify=changed)
    # Like Android: the PIN comes first after a restart, and after five strange fingers.
    fingerReady = Property(bool, lambda self: all(self._fp) and self._strong and self._misses < 5 and self._vault.method != "swipe", notify=changed)


class Phone(QObject):
    changed = Signal()
    callChanged = Signal()
    failed = Signal(str)
    smsArrived = Signal(str, str, str)         # number, name, text
    missed = Signal(str, str)
    _call_in = Signal(object)
    _sms_in = Signal(str, str)

    def __init__(self, state, preview, watch):
        super().__init__()
        self.store, self._call = phone.Store(Path(state) / "phone"), {}
        self._modem = (phone.PretendModem if preview else phone.Modem)(self.store, watch, self._call_in.emit, self._sms_in.emit)
        self._call_in.connect(self._got_call)
        self._sms_in.connect(lambda n, t: self.smsArrived.emit(n, self.store.name(n), t))
        self.store.stamp.touch()
        self._watch = QFileSystemWatcher([str(self.store.stamp)], self)
        self._watch.fileChanged.connect(self.changed)

    def _got_call(self, c):
        self._call = c
        if c["state"] == "ended" and phone.call_kind(c) == "missed":
            self.missed.emit(c["number"], c["name"])
        self.callChanged.emit()

    @Slot(str)
    def dial(self, number):
        if phone.digits(number):
            self._modem.dial(number, self.failed.emit)

    @Slot()
    def answer(self):
        self._modem.act("Accept")

    @Slot()
    def hangUp(self):
        self._modem.act("Hangup")

    @Slot(str)
    def tone(self, key):
        self._modem.act("SendDtmf", key)

    @Slot(str, str)
    def send(self, number, text):
        if phone.digits(number) and text.strip():
            self._modem.send(number, text)
            self.changed.emit()

    @Slot(str, result="QVariantList")
    def thread(self, number):
        return self.store.thread(number)

    @Slot(str)
    def markRead(self, number):
        self.store.mark_read(number)

    @Slot(str)
    def removeThread(self, number):
        self.store.remove_thread(number)

    @Slot(int, str, str)
    def saveContact(self, cid, name, number):
        if cid:
            self.store.write("update contacts set name = ?, number = ? where id = ?", name.strip(), number.strip(), cid)
        else:
            self.store.write("insert into contacts(name, number) values(?,?)", name.strip(), number.strip())

    @Slot(int)
    def removeContact(self, cid):
        self.store.write("delete from contacts where id = ?", cid)

    @Slot(str, result=str)
    def nameOf(self, number):
        return self.store.name(number)

    @Slot(str, str)
    def pretend(self, number, text):
        """Preview only: an incoming message, or a call when there is no text."""
        if isinstance(self._modem, phone.PretendModem):
            self._modem.receive(number, text) if text else self._modem.dial(number, incoming=True)

    threads = Property("QVariantList", lambda self: self.store.threads(), notify=changed)
    calls = Property("QVariantList", lambda self: self.store.history(), notify=changed)
    contacts = Property("QVariantList", lambda self: self.store.contacts(), notify=changed)
    call = Property("QVariantMap", lambda self: self._call, notify=callChanged)


class Media(QObject):
    changed = Signal()
    _in = Signal(object)

    def __init__(self, preview):
        super().__init__()
        self._now = {}
        self._in.connect(self._got)
        self._players = None if preview else media.Players(self._in.emit)

    def _got(self, d):
        self._now = d or {}
        self.changed.emit()

    @Slot(str)
    def act(self, what):
        if self._players:
            self._players.act(what)
        elif what == "PlayPause" and self._now:
            self._got(dict(self._now, playing=not self._now["playing"]))

    @Slot("QVariantMap")
    def pretend(self, d):
        if not self._players:
            self._got(d)

    now = Property("QVariantMap", lambda self: self._now, notify=changed)


class Power(QObject):
    """Screen, buttons, volume and shutting down."""
    changed = Signal()
    volumeChanged = Signal()
    volumePressed = Signal()
    powerMenu = Signal()
    lockNow = Signal()
    sleepChanged = Signal()
    _volume_in = Signal(float, bool)

    def __init__(self, backend, preview, audio_client=False):
        super().__init__()
        self._backend, self._preview = backend, preview
        # Standalone Settings may control PipeWire without managing sleep or buttons.
        self._audio = audio_client or not preview
        self._on, self._volume, self._mute, self._seen, self._inhibited = True, 0.5 if preview else -1.0, False, time.monotonic(), False
        self._hold = QTimer(self, singleShot=True, interval=550)
        self._hold.timeout.connect(self._held)
        self._idle = QTimer(self, interval=1000)
        self._idle.timeout.connect(self._check_idle)
        self._volume_in.connect(self._got_volume)
        if audio_client:
            self._volume = -1.0
        self._light = None
        self._held_lock = None
        self._player, self._plugged, self._low = sounds.Player(), None, False
        backend.systemChanged.connect(self._battery)
        self._can_sleep, self._busy, self._dark = False, False, time.monotonic()
        self._presses, self._woke = None, -9.0
        # A moment for the lock screen to be drawn, so that it is the first thing seen on waking.
        self._nap = QTimer(self, singleShot=True, interval=1200)
        self._nap.timeout.connect(lambda: None if self._on or self._busy else self.act("Suspend"))
        if not preview:
            self._idle.start()
            self.refreshVolume()
            bus.get().run(self._logind)

    # --- buttons and idling: one filter on the window sees every event first
    def watch(self, window):
        window.installEventFilter(self)

    def eventFilter(self, _obj, e):
        t = e.type()
        if t in (QEvent.Type.KeyPress, QEvent.Type.KeyRelease):
            down, key = t == QEvent.Type.KeyPress, e.key()
            if key in (Qt.Key.Key_PowerOff, Qt.Key.Key_PowerDown, Qt.Key.Key_Sleep, Qt.Key.Key_Suspend):
                if not e.isAutoRepeat():
                    self._power_key(down)
                return True
            if key in (Qt.Key.Key_VolumeUp, Qt.Key.Key_VolumeDown, Qt.Key.Key_VolumeMute):
                if down:
                    self.volumeKey(0 if key == Qt.Key.Key_VolumeMute else 1 if key == Qt.Key.Key_VolumeUp else -1)
                return True
            self._seen = time.monotonic()
            if self._on:
                return False
            if down:              # computers have no power button within reach: any key wakes them
                self.setScreen(True)
            return True
        if t in (QEvent.Type.TouchBegin, QEvent.Type.TouchUpdate, QEvent.Type.TouchEnd, QEvent.Type.MouseButtonPress,
                 QEvent.Type.MouseButtonRelease, QEvent.Type.MouseMove):
            if self._on:
                self._seen = time.monotonic()
                return False
            mouse = t == QEvent.Type.MouseButtonPress and e.source() == Qt.MouseEventSource.MouseEventNotSynthesized
            if mouse or t == QEvent.Type.TouchBegin and self._backend.cfg["tapToWake"]:
                self.setScreen(True)
            return True           # a touch on a dark screen must not press anything
        return False

    def _power_key(self, down):
        if down:
            # Not the press that just woke it. That one can come late: redrawing the screen goes first, and takes seconds on a slow device.
            self._was_on = self._on and time.monotonic() - self._woke > 5
            self._woke = -9.0
            if not self._on:
                self.setScreen(True)
            self._hold.start()
        elif self._hold.isActive():
            self._hold.stop()
            if getattr(self, "_was_on", False):
                self.setScreen(False)
                if self._can_sleep and self._backend.cfg["powerSleeps"]:
                    self._nap.start()

    def _held(self):
        self.setScreen(True)
        self.powerMenu.emit()

    def _check_idle(self):
        limit, rest = self._backend.cfg["screenTimeout"], self._backend.cfg["sleepAfter"]
        if not self._on and rest and self._can_sleep and not self._busy and time.monotonic() - self._dark > rest:
            self._dark = time.monotonic()       # when woken by something other than the user, rest again after a while
            self.act("Suspend")
        if self._on and limit and not self._inhibited and not self._backend.nested and time.monotonic() - self._seen > limit:
            self.setScreen(False)

    @Slot(bool)
    def setScreen(self, on):
        if on:
            self._seen = time.monotonic()
        if on == self._on:
            return
        self._on = on
        # Off means the backlight too, where there is one; OLED screens are dark anyway.
        if not on:
            self._light = self._backend.brightness
            self._backlight(False)
        else:
            self._backlight(True)
        self._dark = time.monotonic()
        self.changed.emit()
        if not on:
            self.lockNow.emit()

    def _backlight(self, on):
        for p in Path("/sys/class/backlight").glob("*/bl_power") if not self._preview else []:
            try:
                p.write_text("0" if on else "4")
            except OSError:
                pass

    @Slot(bool)
    def setInhibited(self, v):
        self._inhibited = v
        self._seen = time.monotonic()

    @Slot(bool)
    def setBusy(self, v):
        """Something goes on that sleep would cut off: a call, music, a timer."""
        self._busy = v
        self._dark = time.monotonic()

    # --- volume
    @Slot()
    def refreshVolume(self):
        if not self._audio:
            return

        def work():
            parts = system.run("wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@").split()
            if len(parts) >= 2:
                self._volume_in.emit(float(parts[1]), "[MUTED]" in parts)
        thread(work)

    def _got_volume(self, v, mute):
        self._volume, self._mute = min(1.0, v), mute
        self.volumeChanged.emit()

    @Slot(int)
    def volumeKey(self, step):
        if self._volume >= 0:
            if step:
                self.setVolume(max(0.0, min(1.0, self._volume + step * 0.0625)))
            else:
                self.setMuted(not self._mute)
            self.feedback("audio-volume-change")
        self.volumePressed.emit()

    @Slot(float)
    def setVolume(self, v):
        self._got_volume(v, False)
        self._wpctl("set-mute", "0")
        self._wpctl("set-volume", f"{v:.3f}")

    @Slot(bool)
    def setMuted(self, on):
        self._got_volume(self._volume, on)
        self._wpctl("set-mute", "1" if on else "0")

    def _wpctl(self, what, value):
        if self._audio and shutil.which("wpctl"):
            subprocess.Popen(["wpctl", what, "@DEFAULT_AUDIO_SINK@", value], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    # --- logind
    def _manager(self):
        conn = bus.get().connect("system")
        return conn and bus.get().dbus.Interface(conn.get_object("org.freedesktop.login1", "/org/freedesktop/login1"), "org.freedesktop.login1.Manager")

    def _logind(self):
        m = self._manager()
        if m:
            if not self._backend.nested:       # inside another desktop the button is not ours
                self._held_lock = m.Inhibit("handle-power-key", "pShellMaterial", "The shell handles the power button", "block")
            m.connect_to_signal("PrepareForSleep", self._sleeping)
            try:
                self._can_sleep = str(m.CanSuspend()) == "yes"
            except bus.get().dbus.DBusException:
                pass
            self.sleepChanged.emit()

    @staticmethod
    def _button_presses():
        """How often a button woke the device or could have. A short press can be over before it arrives as a key."""
        n = 0
        for p in Path("/sys/class/wakeup").glob("*"):
            try:
                if any(w in (p / "name").read_text().lower() for w in ("pwrbutton", "pwrkey", "pwrctl", "powerkey", "gpio_keys", "gpio-keys")):
                    n += int((p / "event_count").read_text())
            except (OSError, ValueError):
                pass
        return n

    def _sleeping(self, going):
        if going:
            self._presses = self._button_presses()
            self.lockNow.emit()
            return
        self._dark = time.monotonic()
        if self._presses is not None and self._button_presses() > self._presses and not self._on:
            self._woke = time.monotonic()
            self.setScreen(True)
        self._presses = None

    @Slot(str)
    def act(self, what):
        """PowerOff, Reboot or Suspend; "Logout" ends this session."""
        if self._preview:
            return
        if what == "Logout":
            from PySide6.QtGui import QGuiApplication
            QGuiApplication.quit()
        elif what in ("PowerOff", "Reboot", "Suspend"):
            bus.get().run(lambda: getattr(self._manager(), what)(False))

    @Slot(str)
    def feedback(self, event):
        """Sound, vibration and light for an event name, through feedbackd."""
        if self._preview:
            return
        cfg = self._backend.cfg
        sound = cfg["sounds"] and (not cfg["dnd"] or event == "alarm-clock-elapsed")
        b, NAME = bus.get(), "org.sigxcpu.Feedback"

        def go():
            s = b.connect("session")
            if s and (s.name_has_owner(NAME) or NAME in s.list_activatable_names()):      # feedbackd is optional
                b.dbus.Interface(s.get_object("org.sigxcpu.Feedback", "/org/sigxcpu/Feedback"), "org.sigxcpu.Feedback").TriggerFeedback(
                    "pshellmaterial", event, b.dbus.Dictionary({}, signature="sv"), b.dbus.Int32(-1 if event != "phone-incoming-call" else 0),
                    reply_handler=lambda i: self._feedbacks.__setitem__(event, i), error_handler=lambda e: None)
            elif sound:
                self._player.play(event, cfg["soundTheme"])
        b.run(go)
    _feedbacks = {}

    def _battery(self):
        """Says when the charger goes in or out and when the battery runs low."""
        level, plugged = self._backend.battery, self._backend.charging
        if self._preview or level < 0:
            return
        if self._plugged is not None and plugged != self._plugged:
            self.feedback("power-plug" if plugged else "power-unplug")
        self._plugged = plugged
        low = level <= 15 and not plugged
        if low and not self._low:
            self._backend.tell("Battery low", f"{level}% left", "battery-low")
        self._low = low

    @Slot(str, result=bool)
    def tryTheme(self, name):
        self._player.stop("message-new-instant")
        self._player.play("message-new-instant", name)
        return True

    soundThemes = Property("QVariantList", lambda self: ["ocean", "freedesktop"] if self._preview else sounds.themes(), constant=True)

    @Slot(str)
    def endFeedback(self, event):
        self._player.stop(event)
        b, fid = bus.get(), self._feedbacks.pop(event, None)
        if fid is not None:
            b.run(lambda: b.dbus.Interface(b.connect("session").get_object("org.sigxcpu.Feedback", "/org/sigxcpu/Feedback"),
                                           "org.sigxcpu.Feedback").EndFeedback(fid, reply_handler=lambda *a: None, error_handler=lambda e: None))

    screenOn = Property(bool, lambda self: self._on, notify=changed)
    canSleep = Property(bool, lambda self: self._preview or self._can_sleep, notify=sleepChanged)
    volume = Property(float, lambda self: self._volume, notify=volumeChanged)
    muted = Property(bool, lambda self: self._mute, notify=volumeChanged)


class Term(QObject):
    """The Terminal app's engine: which version is here, and updating it."""
    changed = Signal()
    updated = Signal(str)                      # version
    _step = Signal(str)
    _found = Signal(object, str)
    _done = Signal(str, str)

    def __init__(self, backend, preview, daily):
        super().__init__()
        self._backend, self._preview, self._t = backend, preview, terminal.Terminal()
        self._have, self._release, self._how, self._status, self._busy = self._t.installed(), None, "", "", False
        self._step.connect(self._say)
        self._found.connect(self._got_release)
        self._done.connect(self._finished)
        self._stamp = Path(backend._state) / "terminal-check"
        if daily and not preview:
            self._timer = QTimer(self, interval=3600 * 1000)
            self._timer.timeout.connect(self._daily)
            self._timer.start()
            QTimer.singleShot(60 * 1000, self._daily)

    def _daily(self):
        try:
            last = self._stamp.stat().st_mtime
        except OSError:
            last = 0
        if self._have["managed"] and time.time() - last > 86400:
            self._stamp.touch()
            self.check(quiet=True)

    def _say(self, text):
        self._status = text
        self.changed.emit()

    @Slot()
    def check(self, quiet=False):
        if self._busy:
            return
        self._busy, self._quiet = True, quiet
        self._say("" if quiet else "Checking")

        def work():
            try:
                r = self._t.latest()
                self._found.emit(r, self._t.method(r))
            except OSError:
                self._found.emit(None, "")
        thread(work)

    def _got_release(self, r, how):
        self._busy, self._release, self._how = False, r, how
        self._have = self._t.installed()
        self._say("" if r else "Couldn't reach GitHub")
        if self._quiet and self.available and how:
            if self._backend.cfg["termAuto"]:
                self.install()
            else:
                self._backend._show("settings", "Terminal update", f"Version {r['tag_name'][1:]} is out. Update it in Settings > Terminal.")

    @Slot()
    def install(self):
        if self._busy or self._preview or not self._release:
            return
        self._busy = True
        self._say("Starting")
        r = self._release

        def work():
            try:
                self._done.emit(self._t.install(r, self._step.emit), "")
            except (OSError, subprocess.CalledProcessError) as e:
                self._done.emit("", str(e))
        thread(work)

    def _finished(self, version, error):
        self._busy, self._have = False, self._t.installed()
        self._say(error or f"Updated to {version}. Open windows keep the old version until you close them.")
        if version:
            self.updated.emit(version)

    @Slot()
    def rollback(self):
        v = self._t.rollback()
        self._have = self._t.installed()
        self._say(f"Back on {v}" if v else "There is no older version here")
        self.updated.emit(v)

    version = Property(str, lambda self: self._have["version"], notify=changed)
    managed = Property(bool, lambda self: self._have["managed"], notify=changed)
    previous = Property(str, lambda self: self._t.previous(), notify=changed)
    latest = Property(str, lambda self: self._release["tag_name"][1:] if self._release else "", notify=changed)
    available = Property(bool, lambda self: bool(self._release) and terminal.newer(self._release["tag_name"], self._have["version"] if self._have["managed"] else ""), notify=changed)
    how = Property(str, lambda self: self._how, notify=changed)
    busy = Property(bool, lambda self: self._busy, notify=changed)
    status = Property(str, lambda self: self._status, notify=changed)


class Android(QObject):
    changed = Signal()
    _in = Signal(object)

    def __init__(self, backend, preview):
        super().__init__()
        self._backend, self._preview, self._s, self._busy = backend, preview, {"stage": "preview" if preview else "", "version": ""}, False
        self._in.connect(self._got)

    def _got(self, s):
        self._s, self._busy = s, False
        self.changed.emit()

    @Slot()
    def refresh(self):
        if not self._preview:
            thread(lambda: self._in.emit(waydroid.state()))

    @Slot(str)
    def act(self, what):
        """start, stop or open"""
        argv = {"start": ["waydroid", "session", "start"], "stop": ["waydroid", "session", "stop"], "open": ["waydroid", "show-full-ui"]}[what]
        self._busy = what != "open"
        self.changed.emit()
        try:
            # The container's windows must come to us, not to a desktop we may run inside.
            subprocess.Popen(argv, env=self._backend.app_env(), start_new_session=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except OSError:
            pass
        QTimer.singleShot(6000, self.refresh)

    @Slot(bool)
    def setWindows(self, on):
        """Each Android app in its own window, instead of one Android screen."""
        thread(lambda: (system.run("waydroid", "prop", "set", "persist.waydroid.multi_windows", "true" if on else "false", timeout=15), self._in.emit(waydroid.state())))

    stage = Property(str, lambda self: self._s["stage"], notify=changed)
    androidVersion = Property(str, lambda self: self._s["version"], notify=changed)
    busy = Property(bool, lambda self: self._busy, notify=changed)


class Nets(QObject):
    """Wi-Fi networks in range. Only looks while a page that shows them is open."""
    changed = Signal()
    joined = Signal(str, str)                  # network, error or ""
    _seen = Signal(object)

    def __init__(self, backend, preview):
        super().__init__()
        self._backend, self._list, self._joining, self._ticks, self._preview = backend, [], "", 0, preview
        self._nm = None                        # made on first use
        self._seen.connect(self._got_list)
        self.joined.connect(self._got_joined)
        self._timer = QTimer(self, interval=3000)
        self._timer.timeout.connect(self._look)

    def _look(self):
        self._nm.look(scan=self._ticks % 5 == 0)
        self._ticks += 1

    @Slot(bool)
    def watch(self, on):
        if not on:
            return self._timer.stop()
        self._nm = self._nm or (wifi.Pretend if self._preview else wifi.Networks)(self._seen.emit, self.joined.emit)
        self._ticks = 0
        self._timer.start()
        self._look()

    def _got_list(self, nets):
        if nets != self._list:
            self._list = nets
            self.changed.emit()

    @Slot(str, str)
    def join(self, ssid, password):
        net = next((n for n in self._list if n["ssid"] == ssid), None)
        if net and not self._joining:
            self._joining = ssid
            self.changed.emit()
            self._nm.join(net, password)

    def _got_joined(self, _ssid, _error):
        self._joining = ""
        self.changed.emit()
        self._nm.look()
        self._backend.refreshSystem()

    list = Property("QVariantList", lambda self: self._list, notify=changed)
    joining = Property(str, lambda self: self._joining, notify=changed)
