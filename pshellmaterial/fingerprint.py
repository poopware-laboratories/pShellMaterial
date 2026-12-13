"""Fingerprints through fprintd (net.reactivated.Fprint)."""
import getpass

from . import bus

NAME, ROOT = "net.reactivated.Fprint", "/net/reactivated/Fprint/Manager"
DEVICE = NAME + ".Device"
HINTS = {"retry-scan": "Try again", "swipe-too-short": "Too short, try again", "too-fast": "Too fast, try again",
         "finger-not-centered": "Centre your finger", "remove-and-retry": "Lift your finger and try again",
         "disconnected": "The reader was disconnected", "data-full": "The reader has no room left",
         "duplicate": "That finger is already added"}


def explain(status):
    return HINTS.get(status.split("-", 1)[-1], "Not recognised")


class Reader:
    """on_state(available, enrolled), on_verify("match"|"no-match"|"retry"|"off", hint), on_enroll(progress 0-1, done, hint)"""
    def __init__(self, on_state, on_verify, on_enroll):
        self.on_state, self.on_verify, self.on_enroll = on_state, on_verify, on_enroll
        self._bus, self._dev, self._busy = bus.get(), None, ""
        self._stages = self._passed = 0
        self._bus.run(self._find)

    def _find(self):
        conn = self._bus.connect("system")
        if not conn:
            return
        dbus = self._bus.dbus
        try:
            path = dbus.Interface(conn.get_object(NAME, ROOT), NAME + ".Manager").GetDefaultDevice(timeout=10)
        except dbus.DBusException:
            return self.on_state(False, 0)       # no service or no reader
        obj = conn.get_object(NAME, path)
        self._dev, self._props = dbus.Interface(obj, DEVICE), dbus.Interface(obj, "org.freedesktop.DBus.Properties")
        self._dev.connect_to_signal("VerifyStatus", self._verify_status)
        self._dev.connect_to_signal("EnrollStatus", self._enroll_status)
        self._count()

    def _count(self):
        try:
            n = len(self._dev.ListEnrolledFingers(getpass.getuser(), timeout=10))
        except self._bus.dbus.DBusException:     # also how "none enrolled" is reported
            n = 0
        self.on_state(True, n)

    def recount(self):
        """Settings, another process, may have added or removed fingers."""
        self._bus.run(lambda: self._dev and not self._busy and self._count())

    def _claim(self, what):
        if not self._dev or self._busy:
            return False
        self._dev.Claim("", timeout=10)
        self._busy = what
        return True

    def _release(self):
        what, self._busy = self._busy, ""
        for f in ({"verify": self._dev.VerifyStop, "enroll": self._dev.EnrollStop}.get(what), self._dev.Release):
            try:
                if f:
                    f(timeout=10)
            except self._bus.dbus.DBusException:
                pass

    def verify(self):
        def go():
            try:
                if self._claim("verify"):
                    self._dev.VerifyStart("any", timeout=10)
            except self._bus.dbus.DBusException:
                self._release()
                self.on_verify("off", "")
        self._bus.run(go)

    def _verify_status(self, result, done):
        if self._busy != "verify":
            return
        result = str(result)
        if done:
            self._release()
        if result == "verify-match":
            self.on_verify("match", "")
        elif result == "verify-no-match":
            self.on_verify("no-match", "Not recognised")
        elif result in ("verify-disconnected", "verify-unknown-error"):
            self.on_verify("off", explain(result) if "disconnected" in result else "")
        else:
            self.on_verify("retry", explain(result))

    def enroll(self, finger):
        def go():
            try:
                if not self._claim("enroll"):
                    return
                self._passed, self._stages = 0, int(self._props.Get(DEVICE, "num-enroll-stages"))
                self._dev.EnrollStart(finger, timeout=10)
            except self._bus.dbus.DBusException as e:
                self._release()
                self.on_enroll(0.0, True, e.get_dbus_message() or "Couldn't start")
        self._bus.run(go)

    def _enroll_status(self, result, done):
        if self._busy != "enroll":
            return
        result = str(result)
        if result == "enroll-stage-passed":
            self._passed += 1
        if done:
            self._release()
            self._count()
        good = result == "enroll-completed"
        self.on_enroll(1.0 if good else min(0.95, self._passed / max(1, self._stages)), bool(done),
                       "" if good or result == "enroll-stage-passed" else explain(result))

    def stop(self):
        self._bus.run(lambda: self._busy and self._release())

    def forget(self):
        def go():
            if self._claim("delete"):
                try:
                    self._dev.DeleteEnrolledFingers2(timeout=10)
                finally:
                    self._release()
                    self._count()
        self._bus.run(go)
