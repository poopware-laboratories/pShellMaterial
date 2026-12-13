"""Calls and messages through ModemManager, with contacts and history in SQLite.

The shell watches the modem and records what arrives. The Phone and Messages apps
are other processes: they read the same database and ask the modem to act."""
import re
import sqlite3
import sys
import time
from datetime import datetime
from pathlib import Path

from . import bus

MM, ROOT = "org.freedesktop.ModemManager1", "/org/freedesktop/ModemManager1"
PROPS = "org.freedesktop.DBus.Properties"
CALL = {0: "dialing", 1: "dialing", 2: "ringing", 3: "incoming", 4: "active", 5: "held", 6: "incoming", 7: "ended"}


def digits(number):
    return re.sub(r"[^\d+*#]", "", number)


def same(a, b):
    """Do two spellings mean the same phone? Country and area codes may be missing from one."""
    a, b = digits(a).lstrip("+0"), digits(b).lstrip("+0")
    if min(len(a), len(b)) < 7:
        return a == b
    n = min(len(a), len(b), 10)
    return a[-n:] == b[-n:]


class Store:
    def __init__(self, folder):
        folder.mkdir(parents=True, exist_ok=True, mode=0o700)
        self.path, self.stamp = folder / "phone.db", folder / "changed"
        db = self._db()
        db.executescript("""
                create table if not exists messages(id integer primary key, number text, body text, time integer, sent int, state text, seen int);
                create table if not exists calls(id integer primary key, number text, time integer, seconds int, kind text, seen int);
                create table if not exists contacts(id integer primary key, name text, number text);""")
        db.close()
        self.path.chmod(0o600)

    def _db(self):
        db = sqlite3.connect(self.path, timeout=10)
        db.row_factory = sqlite3.Row
        return db

    def write(self, sql, *args):
        db = self._db()
        try:
            with db:
                n = db.execute(sql, args).lastrowid
        finally:
            db.close()
        self.stamp.write_text(str(time.time_ns()))      # other processes watch this file
        return n

    def read(self, sql, *args):
        db = self._db()
        try:
            return [dict(r) for r in db.execute(sql, args)]
        finally:
            db.close()

    def contacts(self):
        return self.read("select * from contacts order by name collate nocase")

    def name(self, number, contacts=None):
        return next((c["name"] for c in (self.contacts() if contacts is None else contacts) if same(c["number"], number)), "")

    def add_message(self, number, body, sent, state="", when=None, seen=None):
        return self.write("insert into messages(number, body, time, sent, state, seen) values(?,?,?,?,?,?)",
                          number, body, int(when or time.time()), int(sent), state, int(sent if seen is None else seen))

    def threads(self):
        """Newest message per person, newest first."""
        contacts, out = self.contacts(), []
        for m in self.read("select * from messages order by time desc, id desc"):
            t = next((t for t in out if same(t["number"], m["number"])), None)
            if t is None:
                t = dict(m, name=self.name(m["number"], contacts), unread=0)
                out.append(t)
            t["unread"] += not m["seen"]
        return out

    def thread(self, number):
        return [m for m in self.read("select * from messages order by time, id") if same(m["number"], number)]

    def mark_read(self, number):
        for m in self.read("select * from messages where seen = 0"):
            if same(m["number"], number):
                self.write("update messages set seen = 1 where id = ?", m["id"])

    def remove_thread(self, number):
        for m in self.thread(number):
            self.write("delete from messages where id = ?", m["id"])

    def history(self):
        contacts = self.contacts()
        return [dict(c, name=self.name(c["number"], contacts)) for c in self.read("select * from calls order by time desc limit 200")]


class Modem:
    """on_call(dict or None) for the current call; on_sms(number, text) for new ones. watch: record and report."""
    def __init__(self, store, watch, on_call, on_sms):
        self.store, self.watch, self.on_call, self.on_sms = store, watch, on_call, on_sms
        self._bus, self._path, self._call = bus.get(), None, None
        self._bus.run(self._start)

    def _iface(self, path, name):
        return self._bus.dbus.Interface(self._conn.get_object(MM, path), name)

    def _start(self):
        self._conn = self._bus.connect("system")
        if self._conn:
            self._conn.watch_name_owner(MM, self._owner)

    def _owner(self, owner):
        self._path = None
        if not owner:
            return
        om = self._iface(ROOT, "org.freedesktop.DBus.ObjectManager")
        if self.watch:
            om.connect_to_signal("InterfacesAdded", lambda path, ifaces: self._attach(path, ifaces))
        for path, ifaces in om.GetManagedObjects(timeout=10).items():
            self._attach(path, ifaces)

    def _attach(self, path, ifaces):
        if self._path or MM + ".Modem" not in ifaces:
            return
        self._path = str(path)
        if not self.watch:
            return
        sms, voice = self._iface(path, MM + ".Modem.Messaging"), self._iface(path, MM + ".Modem.Voice")
        sms.connect_to_signal("Added", lambda p, received: received and self._sms(p))
        voice.connect_to_signal("CallAdded", self._added)
        for p in sms.List(timeout=10):           # arrived while the shell was not running
            self._sms(p)
        for p in voice.ListCalls(timeout=10):
            self._added(p)

    # --- messages
    def _sms(self, path, last=False):
        iface = MM + ".Sms"
        p = self._iface(path, PROPS).GetAll(iface, timeout=10)
        if int(p["State"]) == 2 and not last:        # more parts to come
            self._iface(path, PROPS).connect_to_signal(
                "PropertiesChanged", lambda i, changed, _: int(changed.get("State", 0)) == 3 and self._sms(path, True))
            return
        if int(p["State"]) != 3:
            return
        number, text = str(p["Number"]), str(p["Text"])
        try:
            when = datetime.fromisoformat(re.sub(r"([+-]\d\d)$", r"\1:00", str(p["Timestamp"]))).timestamp()
        except (ValueError, KeyError):
            when = None
        self.store.add_message(number, text, False, when=when)
        self.on_sms(number, text)
        # It is in our database now; SIMs only hold a few dozen.
        self._iface(self._path, MM + ".Modem.Messaging").Delete(path, reply_handler=lambda: None, error_handler=lambda e: None)

    def send(self, number, text):
        row = self.store.add_message(number, text, True, "sending")

        def done(state):
            self.store.write("update messages set state = ? where id = ?", state, row)

        def go():
            if not self._path:
                return done("failed")
            try:
                path = self._iface(self._path, MM + ".Modem.Messaging").Create({"number": digits(number), "text": text}, timeout=15)
                self._iface(path, MM + ".Sms").Send(timeout=90, reply_handler=lambda: done("sent"), error_handler=lambda e: done("failed"))
            except self._bus.dbus.DBusException:
                done("failed")
        if self._bus.ok:
            self._bus.run(go)
        else:
            done("failed")

    # --- calls
    def dial(self, number, failed=lambda why: None):
        def go():
            if not self._path:
                return failed("No modem")
            try:
                path = self._iface(self._path, MM + ".Modem.Voice").CreateCall({"number": digits(number)}, timeout=15)
                self._iface(path, MM + ".Call").Start(timeout=60, reply_handler=lambda: None, error_handler=lambda e: failed(e.get_dbus_message()))
            except self._bus.dbus.DBusException as e:
                failed(e.get_dbus_message())
        if self._bus.ok:
            self._bus.run(go)
        else:
            failed("Calls need dbus-python and ModemManager")

    def _added(self, path):
        props = self._iface(path, PROPS)
        p = props.GetAll(MM + ".Call", timeout=10)
        if int(p["State"]) == 7:
            return
        if self._call:         # a second call: leave it to the network's busy or voicemail handling
            return
        incoming = int(p["Direction"]) == 1
        self._call = {"path": str(path), "number": str(p["Number"]), "incoming": incoming, "state": CALL[int(p["State"])],
                      "began": int(time.time()), "answered": 0}
        self._iface(path, MM + ".Call").connect_to_signal("StateChanged", lambda old, new, why: self._state(str(path), int(new)))
        self._report()

    def _state(self, path, new):
        c = self._call
        if not c or c["path"] != path:
            return
        c["state"] = CALL.get(new, "ended")
        if c["state"] == "active" and not c["answered"]:
            c["answered"] = int(time.time())
            self._audio(1)
        if c["state"] == "ended":
            seconds = int(time.time()) - c["answered"] if c["answered"] else 0
            kind = call_kind(c)
            self.store.write("insert into calls(number, time, seconds, kind, seen) values(?,?,?,?,?)",
                             c["number"], c["began"], seconds, kind, int(kind != "missed"))
            self._audio(0)
            self._iface(self._path, MM + ".Modem.Voice").DeleteCall(path, reply_handler=lambda: None, error_handler=lambda e: None)
        self._report()
        if c["state"] == "ended":
            self._call = None

    def _report(self):
        self.on_call(dict(self._call, name=self.store.name(self._call["number"])))

    def _audio(self, mode):
        """Earpiece and microphone routing, where callaudiod is installed."""
        try:
            s = self._bus.connect("session")
            s and self._bus.dbus.Interface(s.get_object("org.mobian_project.CallAudio", "/org/mobian_project/CallAudio"),
                                           "org.mobian_project.CallAudio").SelectMode(self._bus.dbus.UInt32(mode), timeout=3)
        except self._bus.dbus.DBusException:
            pass

    def act(self, what, *args):
        """Accept, Hangup or SendDtmf on the current call."""
        if self._call and what == "Hangup":
            self._call["declined"] = True
        def go():
            if self._call:
                getattr(self._iface(self._call["path"], MM + ".Call"), what)(*args, timeout=20, reply_handler=lambda: None,
                                                                            error_handler=lambda e: print("Call:", e, file=sys.stderr))
        self._bus.run(go)


def call_kind(c):
    return "out" if not c["incoming"] else "in" if c["answered"] else "declined" if c.get("declined") else "missed"


class PretendModem:
    """For the desktop preview: nobody is really called."""
    def __init__(self, store, watch, on_call, on_sms):
        self.store, self.on_call, self.on_sms, self._call = store, on_call, on_sms, None

    def send(self, number, text):
        self.store.add_message(number, text, True, "sent")

    def receive(self, number, text):
        self.store.add_message(number, text, False)
        self.on_sms(number, text)

    def dial(self, number, failed=None, incoming=False):
        self._call = {"path": "", "number": number, "incoming": incoming, "state": "incoming" if incoming else "ringing",
                      "began": int(time.time()), "answered": 0}
        self._report()

    def act(self, what, *args):
        c = self._call
        if not c or what == "SendDtmf":
            return
        if what == "Accept":
            c.update(state="active", answered=int(time.time()))
        else:
            c.update(state="ended", declined=True)
            self.store.write("insert into calls(number, time, seconds, kind, seen) values(?,?,?,?,1)", c["number"], c["began"],
                             int(time.time()) - c["answered"] if c["answered"] else 0,
                             call_kind(c))
        self._report()
        if c["state"] == "ended":
            self._call = None

    def _report(self):
        self.on_call(dict(self._call, name=self.store.name(self._call["number"])))
