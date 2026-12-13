"""One D-Bus thread shared by notifications, calls, fingerprint and media.

It owns GLib's default context, so the session sets QT_NO_GLIB. Callbacks run on
that thread; the Qt objects hand results over with queued signals."""
import sys
import threading

_lock, _bus = threading.Lock(), None


class Bus:
    def __init__(self):
        self.ok = False
        try:
            import dbus
            import dbus.service  # noqa: F401  (loaded here so users need not check for it)
            from dbus.mainloop.glib import DBusGMainLoop
            from gi.repository import GLib
        except ImportError:
            return
        self.dbus, self.glib, self._conn = dbus, GLib, {}
        self._mainloop = DBusGMainLoop()
        self.ok = True
        threading.Thread(target=GLib.MainLoop().run, daemon=True).start()

    def connect(self, which):
        """The "session" or "system" bus, or None. Call on the bus thread."""
        if which not in self._conn:
            try:
                cls = self.dbus.SessionBus if which == "session" else self.dbus.SystemBus
                self._conn[which] = cls(mainloop=self._mainloop, private=True)
            except self.dbus.DBusException:
                self._conn[which] = None
        return self._conn[which]

    def run(self, f, *a):
        """Run f on the bus thread."""
        def guarded():
            try:
                f(*a)
            except self.dbus.DBusException as e:
                print("D-Bus:", e.get_dbus_message() or e, file=sys.stderr)
            return False
        if self.ok:
            self.glib.idle_add(guarded)

    def every(self, seconds, f):
        def guarded():
            try:
                return f() is not False
            except self.dbus.DBusException:
                return True
        self.glib.timeout_add(int(seconds * 1000), guarded)


def get():
    global _bus
    with _lock:
        if _bus is None:
            _bus = Bus()
        return _bus
