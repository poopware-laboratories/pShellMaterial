"""What is playing, from any app that speaks MPRIS."""
from . import bus

PREFIX, PATH, PLAYER = "org.mpris.MediaPlayer2.", "/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player"


class Players:
    """on_change({title, artist, art, playing, app}) or on_change(None), from the bus thread."""
    def __init__(self, on_change):
        self.on_change, self._bus, self._all, self._now = on_change, bus.get(), {}, None
        self._bus.run(self._start)

    def _start(self):
        self._conn = self._bus.connect("session")
        if not self._conn:
            return
        self._conn.add_signal_receiver(self._owner, "NameOwnerChanged", "org.freedesktop.DBus", arg0namespace="org.mpris.MediaPlayer2")
        for name in self._conn.list_names():
            if name.startswith(PREFIX):
                self._add(str(name))

    def _owner(self, name, _old, new):
        if new:
            self._add(str(name))
        elif self._all.pop(str(name), None) is not None:
            self._pick()

    def _add(self, name):
        obj = self._conn.get_object(name, PATH)
        props = self._bus.dbus.Interface(obj, "org.freedesktop.DBus.Properties")
        if name not in self._all:
            props.connect_to_signal("PropertiesChanged", lambda iface, changed, gone: iface == PLAYER and self._update(name, changed))
        self._all[name] = {}
        props.GetAll(PLAYER, timeout=5, reply_handler=lambda p: self._update(name, p), error_handler=lambda e: None)

    def _update(self, name, p):
        if name not in self._all:
            return
        d = self._all[name]
        if "PlaybackStatus" in p:
            d["status"] = str(p["PlaybackStatus"])
        if "Metadata" in p:
            m = p["Metadata"]
            d.update(title=str(m.get("xesam:title", "")), artist=", ".join(str(a) for a in m.get("xesam:artist", [])),
                     art=str(m.get("mpris:artUrl", "")))
        self._pick()

    def _pick(self):
        live = [(d.get("status") == "Playing", n) for n, d in self._all.items() if d.get("title") and d.get("status") in ("Playing", "Paused")]
        best = max(live, default=None)
        self._now = best[1] if best else None
        if not best:
            return self.on_change(None)
        d = self._all[self._now]
        # Remote pictures would tell a server what is playing; only local ones are shown.
        self.on_change({"title": d["title"], "artist": d.get("artist", ""), "playing": best[0], "app": self._now[len(PREFIX):].split(".")[0],
                        "art": d.get("art", "") if d.get("art", "").startswith("file://") else ""})

    def act(self, what):
        """PlayPause, Next or Previous"""
        def go():
            if self._now:
                self._bus.dbus.Interface(self._conn.get_object(self._now, PATH), PLAYER).get_dbus_method(what)(
                    reply_handler=lambda: None, error_handler=lambda e: None)
        self._bus.run(go)
