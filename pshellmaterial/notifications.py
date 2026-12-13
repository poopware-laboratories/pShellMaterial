"""The desktop notification service (org.freedesktop.Notifications).

Uses dbus-python, which phone distributions ship.
Without it, or if another service owns the name, only bundled apps can notify."""
import html
import re
import threading

from . import bus

NAME, PATH = "org.freedesktop.Notifications", "/org/freedesktop/Notifications"
EXPIRED, DISMISSED, CLOSED = 1, 2, 3


def plain(text):
    """Bodies may carry simple markup even though we do not ask for it."""
    text = re.sub(r"<br\s*/?>", "\n", text)
    return html.unescape(re.sub(r"</?(?:b|i|u|a|img)\b[^>]*>", "", text)).strip()


def clean(app, icon, title, body, actions, hints, timeout):
    """D-Bus arguments -> a plain dict."""
    acts = [str(a) for a in actions]
    pairs = list(zip(acts[::2], acts[1::2]))
    image = next((str(hints[k]) for k in ("image-path", "image_path") if hints.get(k)), "") or str(icon)
    return {"app": str(app), "appId": str(hints.get("desktop-entry", "")).removesuffix(".desktop"),
            "icon": image.removeprefix("file://"), "title": plain(str(title)), "body": plain(str(body)),
            "actions": [{"key": k, "label": l} for k, l in pairs if k != "default" and l],
            "openable": any(k == "default" for k, _ in pairs),
            "urgency": int(hints.get("urgency", 1)), "transient": bool(hints.get("transient", False)),
            "timeout": int(timeout)}


class Server:
    """Calls on_notify(id, dict) and on_close(id) from its own thread."""
    def __init__(self, on_notify, on_close, version):
        self.ok, self._service, self._bus = False, None, bus.get()
        if not self._bus.ok:
            return
        dbus = self._bus.dbus
        ready = threading.Event()

        class Service(dbus.service.Object):
            def __init__(self, bus_name):
                super().__init__(bus_name, PATH)
                self.last = 0

            @dbus.service.method(NAME, in_signature="susssasa{sv}i", out_signature="u")
            def Notify(self, app, replaces, icon, title, body, actions, hints, timeout):
                if replaces:
                    nid = int(replaces)
                else:
                    self.last += 1
                    nid = self.last
                on_notify(nid, clean(app, icon, title, body, actions, hints, timeout))
                return dbus.UInt32(nid)

            @dbus.service.method(NAME, in_signature="u")
            def CloseNotification(self, nid):
                on_close(int(nid))
                self.NotificationClosed(nid, CLOSED)

            @dbus.service.method(NAME, out_signature="as")
            def GetCapabilities(self):
                return ["actions", "body", "icon-static", "persistence"]

            @dbus.service.method(NAME, out_signature="ssss")
            def GetServerInformation(self):
                return "pShellMaterial", "pshellmaterial", version, "1.2"

            @dbus.service.signal(NAME, signature="uu")
            def NotificationClosed(self, nid, reason):
                pass

            @dbus.service.signal(NAME, signature="us")
            def ActionInvoked(self, nid, key):
                pass

        def work():
            try:
                conn = self._bus.connect("session")
                if conn:
                    self._service = Service(dbus.service.BusName(NAME, conn, do_not_queue=True))
                    self.ok = True
            except dbus.DBusException:
                pass
            finally:
                ready.set()
        self._bus.run(work)
        ready.wait(3)

    def _later(self, f, *a):
        if self.ok:
            self._bus.run(f, *a)

    def closed(self, nid, reason):
        self._later(lambda: self._service.NotificationClosed(nid, reason))

    def action(self, nid, key):
        self._later(lambda: self._service.ActionInvoked(nid, key))


def send(app_name, app_id, title, body):
    """Used by bundled apps, which are separate processes on a phone."""
    try:
        import dbus
        dbus.Interface(dbus.SessionBus().get_object(NAME, PATH), NAME).Notify(
            app_name, dbus.UInt32(0), "", title, body, dbus.Array([], signature="s"),
            dbus.Dictionary({"desktop-entry": app_id}, signature="sv"), -1)
        return True
    except Exception:      # no library, no bus or no service: the app shows its own message
        return False
