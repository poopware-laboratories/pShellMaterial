"""Finding and joining Wi-Fi networks through NetworkManager.

Passwords go to NetworkManager over D-Bus: never on a command line, in a file of ours or in a message."""
import getpass

from . import bus

NM, ROOT = "org.freedesktop.NetworkManager", "/org/freedesktop/NetworkManager"
PROPS, SAVED = "org.freedesktop.DBus.Properties", NM + ".Settings.Connection"
WIFI, ACTIVATED, DEACTIVATED = 2, 2, 4
PSK, SAE, OPEN_ENCRYPTED = 0x100, 0x400, 0x800 | 0x1000
SECONDS = 45                                   # NetworkManager itself gives up on a wrong password in about 25


def kind(flags, wpa, rsn):
    """open | wpa-psk | sae | other: what it takes to join. Other is WEP and company networks."""
    both = wpa | rsn
    return "wpa-psk" if both & PSK else "sae" if both & SAE else "open" if both & OPEN_ENCRYPTED or not (flags & 1 or both) else "other"


def merge(points, active, known):
    """Access points -> one entry per network: the connected one, then known ones, then the strongest."""
    best = {}
    for p in points:
        if p["raw"].strip(b"\0") and (p["raw"] not in best or (p["path"] == active, p["strength"]) > (best[p["raw"]]["path"] == active, best[p["raw"]]["strength"])):
            best[p["raw"]] = p
    out = [{"ssid": p["raw"].decode(errors="replace"), "bars": 1 + min(3, p["strength"] * 4 // 101), "kind": p["kind"],
            "active": p["path"] == active, "known": p["raw"] in known, "path": p["path"]} for p in best.values()]
    return sorted(out, key=lambda n: (not n["active"], not n["known"], -n["bars"], n["ssid"].casefold()))


def request(raw, security, password, user=""):
    """The connection to ask NetworkManager for. With `user` it is theirs alone, which needs fewer rights."""
    c = {"connection": {"id": raw.decode(errors="replace"), "type": "802-11-wireless"}, "802-11-wireless": {"ssid": raw}}
    if security != "open":
        c["802-11-wireless-security"] = {"key-mgmt": security, "psk": password}
    if user:
        c["connection"]["permissions"] = [f"user:{user}:"]
    return c


class Networks:
    """on_list(networks), on_join(ssid, error): both are called on the D-Bus thread."""
    def __init__(self, on_list, on_join):
        self.on_list, self.on_join = on_list, on_join
        self._bus, self._dev, self._joining = bus.get(), None, False

    def _get(self, path, iface, name=None):
        props = self._bus.dbus.Interface(self._conn.get_object(NM, path, introspect=False), PROPS)
        return props.Get(iface, name, timeout=10) if name else props.GetAll(iface, timeout=10)

    def _call(self, path, iface):
        return self._bus.dbus.Interface(self._conn.get_object(NM, path, introspect=False), iface)

    def _find(self):
        self._conn = self._bus.connect("system")
        if self._conn and not self._dev:
            self._dev = next((d for d in self._call(ROOT, NM).GetDevices(timeout=10) if self._get(d, NM + ".Device", "DeviceType") == WIFI), None)
        return self._dev

    def _saved(self):
        """{name: path} of the networks that were joined before."""
        out = {}
        for path in self._call(ROOT + "/Settings", NM + ".Settings").ListConnections(timeout=10):
            ssid = self._call(path, SAVED).GetSettings(timeout=10).get("802-11-wireless", {}).get("ssid")
            if ssid:
                out[bytes(ssid)] = path
        return out

    def look(self, scan=False):
        def go():
            if not self._find():
                return self.on_list([])
            if scan:
                try:
                    self._call(self._dev, NM + ".Device.Wireless").RequestScan(self._bus.dbus.Dictionary({}, signature="sv"), timeout=10)
                except self._bus.dbus.DBusException:
                    pass                       # it just did, or the radio is off
            wireless = NM + ".Device.Wireless"
            points = []
            for path in self._call(self._dev, wireless).GetAllAccessPoints(timeout=10):
                try:
                    p = self._get(path, NM + ".AccessPoint")
                except self._bus.dbus.DBusException:
                    continue                   # went out of range meanwhile
                points.append({"raw": bytes(p["Ssid"]), "strength": int(p["Strength"]), "path": str(path),
                               "kind": kind(int(p["Flags"]), int(p["WpaFlags"]), int(p["RsnFlags"]))})
            self.on_list(merge(points, str(self._get(self._dev, wireless, "ActiveAccessPoint")), self._saved()))
        self._bus.run(go)

    def join(self, net, password=""):
        """Without a password a saved network uses the one it has."""
        def go():
            dbus, ssid = self._bus.dbus, net["ssid"]
            if self._joining:
                return
            if not self._find():
                return self.on_join(ssid, "Wi-Fi is not available")
            try:
                raw = bytes(self._get(net["path"], NM + ".AccessPoint", "Ssid"))
                saved, new = self._saved().get(raw), None
                if saved and not password:
                    active = self._call(ROOT, NM).ActivateConnection(saved, self._dev, dbus.ObjectPath(net["path"]), timeout=20)
                else:
                    new, active = self._add(raw, net, password)
            except dbus.DBusException as e:
                gone = "Unknown" in (e.get_dbus_name() or "")
                return self.on_join(ssid, "That network is out of range" if gone else "You may not change networks" if denied(e) else "Couldn't connect")
            self._joining, left = True, [SECONDS * 2]

            def check():
                try:
                    state = int(self._get(active, NM + ".Connection.Active", "State"))
                except dbus.DBusException:
                    state = DEACTIVATED        # NetworkManager already threw it away
                left[0] -= 1
                if state not in (ACTIVATED, DEACTIVATED) and left[0]:
                    return True
                self._joining = False
                if state != ACTIVATED and new:     # a wrong password must not be tried again and again
                    try:
                        self._call(new, SAVED).Delete(timeout=10)
                    except dbus.DBusException:
                        pass
                self.on_join(ssid, "" if state == ACTIVATED else "Couldn't connect" if net["kind"] == "open" else "Couldn't connect. Check the password")
                return False
            self._bus.every(0.5, check)
        self._bus.run(go)

    def _add(self, raw, net, password):
        dbus = self._bus.dbus

        def add(user=""):
            c = request(raw, net["kind"], password, user)
            c["802-11-wireless"]["ssid"] = dbus.ByteArray(raw)
            if user:
                c["connection"]["permissions"] = dbus.Array(c["connection"]["permissions"], signature="s")
            return self._call(ROOT, NM).AddAndActivateConnection({k: dbus.Dictionary(v, signature="sv") for k, v in c.items()},
                                                                self._dev, dbus.ObjectPath(net["path"]), timeout=20)
        try:
            return add()
        except dbus.DBusException as e:
            if not denied(e):
                raise
            return add(getpass.getuser())


def denied(e):
    return "PermissionDenied" in (e.get_dbus_name() or "")


class Pretend:
    """For the preview: any password of 8 characters or more works, except "wrongpass"."""
    def __init__(self, on_list, on_join):
        self.on_list, self.on_join, self.here = on_list, on_join, "Example Wi-Fi"

    def look(self, scan=False):
        self.on_list([{"ssid": s, "bars": b, "kind": k, "active": s == self.here, "known": s == self.here, "path": s} for s, b, k in sorted(
            (("Example Wi-Fi", 4, "wpa-psk"), ("Garden", 3, "wpa-psk"), ("Library", 3, "open"), ("Office", 2, "other"), ("Upstairs", 1, "sae")),
            key=lambda n: n[0] != self.here)])

    def join(self, net, password=""):
        good = net["kind"] == "open" or net["known"] or password != "wrongpass"
        if good:
            self.here = net["ssid"]
        self.on_join(net["ssid"], "" if good else "Couldn't connect. Check the password")
