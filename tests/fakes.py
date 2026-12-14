# SPDX-License-Identifier: AGPL-3.0-or-later
"""Pretend system services on a private bus: fingerprint reader, modem, power, media player, feedback.

Commands come on standard input, one per line; what the shell asked for goes to standard output."""
import os
import sys

import dbus
import dbus.mainloop.glib
import dbus.service
from gi.repository import GLib

dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
PROPS, MM, FP = "org.freedesktop.DBus.Properties", "org.freedesktop.ModemManager1", "net.reactivated.Fprint"
method, signal = dbus.service.method, dbus.service.signal


def say(*a):
    print(*a, flush=True)


def own(name):
    return dbus.service.BusName(name, bus)


class Fprint(dbus.service.Object):
    @method(FP + ".Manager", out_signature="o")
    def GetDefaultDevice(self):
        return dbus.ObjectPath("/net/reactivated/Fprint/Device/0")


class Finger(dbus.service.Object):
    fingers, claimed, active = [], False, None

    @method(FP + ".Device", in_signature="s", out_signature="as")
    def ListEnrolledFingers(self, user):
        if not self.fingers:
            raise dbus.DBusException("none", name=FP + ".Error.NoEnrolledPrints")
        return dbus.Array(self.fingers, signature="s")

    @method(FP + ".Device", in_signature="s", sender_keyword="who")
    def Claim(self, user, who=None):
        if self.claimed:
            raise dbus.DBusException("busy", name=FP + ".Error.AlreadyInUse")
        self.claimed = True
        # As the real one does: whoever leaves gives the reader back.
        self.watch = bus.watch_name_owner(who, lambda owner: owner or self.Release())

    @method(FP + ".Device")
    def Release(self):
        self.claimed, self.active = False, None

    @method(FP + ".Device", in_signature="s")
    def VerifyStart(self, finger):
        assert self.claimed
        self.active = "verify"
        say("finger verify")

    @method(FP + ".Device")
    def VerifyStop(self):
        self.active = None

    @method(FP + ".Device", in_signature="s")
    def EnrollStart(self, finger):
        assert self.claimed
        self.active, self.new = "enroll", str(finger)
        say("finger enroll", finger)

    @method(FP + ".Device")
    def EnrollStop(self):
        self.active = None

    @method(FP + ".Device")
    def DeleteEnrolledFingers2(self):
        self.fingers.clear()

    @method(PROPS, in_signature="ss", out_signature="v")
    def Get(self, iface, name):
        return dbus.Int32(3)

    @signal(FP + ".Device", signature="sb")
    def VerifyStatus(self, result, done):
        pass

    @signal(FP + ".Device", signature="sb")
    def EnrollStatus(self, result, done):
        pass


class Manager(dbus.service.Object):
    @method("org.freedesktop.DBus.ObjectManager", out_signature="a{oa{sa{sv}}}")
    def GetManagedObjects(self):
        empty = dbus.Dictionary({}, signature="sv")
        return {dbus.ObjectPath(modem.PATH): dbus.Dictionary({MM + ".Modem": empty}, signature="sa{sv}")}


class Sms(dbus.service.Object):
    def __init__(self, path, number, text, state):
        super().__init__(bus, path)
        self.p = dbus.Dictionary({"Number": number, "Text": text, "State": dbus.UInt32(state), "Timestamp": "2026-12-13T12:00:00+00"}, signature="sv")

    @method(PROPS, in_signature="s", out_signature="a{sv}")
    def GetAll(self, iface):
        return self.p

    @method(MM + ".Sms")
    def Send(self):
        say("sms sent", self.p["Number"], self.p["Text"])


class Call(dbus.service.Object):
    def __init__(self, path, number, direction, state):
        super().__init__(bus, path)
        self.path, self.number, self.direction, self.state = path, number, direction, state

    @method(PROPS, in_signature="s", out_signature="a{sv}")
    def GetAll(self, iface):
        return dbus.Dictionary({"Number": self.number, "Direction": dbus.Int32(self.direction), "State": dbus.Int32(self.state)}, signature="sv")

    def go(self, state):
        old, self.state = self.state, state
        self.StateChanged(old, state, 0)

    @method(MM + ".Call")
    def Start(self):
        say("call start", self.number)
        self.go(2)
        GLib.timeout_add(700, lambda: self.state == 2 and self.go(4))

    @method(MM + ".Call")
    def Accept(self):
        say("call accept")
        self.go(4)

    @method(MM + ".Call")
    def Hangup(self):
        say("call hangup")
        self.go(7)

    @method(MM + ".Call", in_signature="s")
    def SendDtmf(self, key):
        say("call tone", key)

    @signal(MM + ".Call", signature="iiu")
    def StateChanged(self, old, new, why):
        pass


class Modem(dbus.service.Object):
    PATH, n, things = "/org/freedesktop/ModemManager1/Modem/0", 0, {}

    def new(self, cls, *a):
        self.n += 1
        path = f"/org/freedesktop/ModemManager1/{cls.__name__}/{self.n}"
        self.things[path] = cls(path, *a)
        return dbus.ObjectPath(path)

    @method(MM + ".Modem.Messaging", out_signature="ao")
    def List(self):
        return dbus.Array([p for p in self.things if "/Sms/" in p], signature="o")

    @method(MM + ".Modem.Messaging", in_signature="a{sv}", out_signature="o")
    def Create(self, d):
        return self.new(Sms, d["number"], d["text"], 1)

    @method(MM + ".Modem.Messaging", in_signature="o")
    def Delete(self, path):
        self.things.pop(str(path)).remove_from_connection()
        say("sms deleted")

    @signal(MM + ".Modem.Messaging", signature="ob")
    def Added(self, path, received):
        pass

    @method(MM + ".Modem.Voice", out_signature="ao")
    def ListCalls(self):
        return dbus.Array([p for p in self.things if "/Call/" in p], signature="o")

    @method(MM + ".Modem.Voice", in_signature="a{sv}", out_signature="o")
    def CreateCall(self, d):
        path = self.new(Call, d["number"], 2, 0)
        GLib.idle_add(self.CallAdded, path)
        return path

    @method(MM + ".Modem.Voice", in_signature="o")
    def DeleteCall(self, path):
        self.things.pop(str(path)).remove_from_connection()

    @signal(MM + ".Modem.Voice", signature="o")
    def CallAdded(self, path):
        pass


class Login(dbus.service.Object):
    @method("org.freedesktop.login1.Manager", in_signature="ssss", out_signature="h")
    def Inhibit(self, what, who, why, mode):
        say("power inhibit", what, mode)
        return dbus.types.UnixFd(os.open("/dev/null", os.O_RDONLY))

    @method("org.freedesktop.login1.Manager", out_signature="s")
    def CanSuspend(self):
        return "yes"

    @method("org.freedesktop.login1.Manager", in_signature="b")
    def PowerOff(self, _):
        say("power off")

    @method("org.freedesktop.login1.Manager", in_signature="b")
    def Reboot(self, _):
        say("power reboot")

    @method("org.freedesktop.login1.Manager", in_signature="b")
    def Suspend(self, _):
        say("power suspend")


class Player(dbus.service.Object):
    I = "org.mpris.MediaPlayer2.Player"
    status = "Playing"

    @method(PROPS, in_signature="s", out_signature="a{sv}")
    def GetAll(self, iface):
        meta = dbus.Dictionary({"xesam:title": "Test song", "xesam:artist": dbus.Array(["Band"], signature="s"), "mpris:artUrl": "https://example.com/a.jpg"}, signature="sv")
        return dbus.Dictionary({"PlaybackStatus": self.status, "Metadata": meta}, signature="sv")

    @method(I)
    def PlayPause(self):
        self.status = "Paused" if self.status == "Playing" else "Playing"
        say("media", self.status)
        self.PropertiesChanged(self.I, {"PlaybackStatus": self.status}, [])

    @signal(PROPS, signature="sa{sv}as")
    def PropertiesChanged(self, iface, changed, gone):
        pass


class Feedback(dbus.service.Object):
    n = 0

    @method("org.sigxcpu.Feedback", in_signature="ssa{sv}i", out_signature="u")
    def TriggerFeedback(self, app, event, hints, timeout):
        self.n += 1
        say("feedback", event)
        return self.n

    @method("org.sigxcpu.Feedback", in_signature="u")
    def EndFeedback(self, n):
        say("feedback end")


names = [own(n) for n in (FP, MM, "org.freedesktop.login1", "org.sigxcpu.Feedback")]
Fprint(bus, "/net/reactivated/Fprint/Manager")
finger = Finger(bus, "/net/reactivated/Fprint/Device/0")
modem = Modem(bus, Modem.PATH)
Manager(bus, "/org/freedesktop/ModemManager1")
Login(bus, "/org/freedesktop/login1")
Feedback(bus, "/org/sigxcpu/Feedback")
modem.new(Sms, "+351910000000", "Arrived while the phone was off", 3)
players = []


def command(line):
    what, *rest = line.rstrip("\n").split(" ", 2)
    if what == "sms":
        modem.Added(modem.new(Sms, rest[0], rest[1], 3), True)
    elif what == "ring":
        modem.CallAdded(modem.new(Call, rest[0], 1, 3))
    elif what == "caller-gone":
        next(c for c in modem.things.values() if isinstance(c, Call)).go(7)
    elif what == "match":
        finger.VerifyStatus("verify-match", True)
    elif what == "no-match":
        finger.VerifyStatus("verify-no-match", True)
    elif what == "stage":
        finger.EnrollStatus("enroll-stage-passed", False)
    elif what == "enrolled":
        finger.fingers.append(finger.new)
        finger.EnrollStatus("enroll-completed", True)
    elif what == "play":
        names.append(own("org.mpris.MediaPlayer2.test"))
        players.append(Player(bus, "/org/mpris/MediaPlayer2"))


def read(fd, _):
    line = sys.stdin.readline()
    if not line:
        loop.quit()
        return False
    command(line)
    return True


GLib.io_add_watch(sys.stdin.fileno(), GLib.IO_IN | GLib.IO_HUP, read)
say("ready")
loop = GLib.MainLoop()
loop.run()
