"""Phone hardware: switches, battery, brightness, Wi-Fi and the modem.

Anything the device lacks reports as unavailable. `snapshot()` may block on
command-line tools, so the backend calls it from a worker thread."""
import json
import os
import re
import shutil
import struct
import subprocess
import time
from pathlib import Path

TECH = [("5gnr", "5G"), ("lte", "LTE"), ("hspa-plus", "H+"), ("hspa", "H"), ("hsdpa", "H"), ("hsupa", "H"),
        ("umts", "3G"), ("evdo", "3G"), ("edge", "E"), ("gprs", "G"), ("gsm", "2G"), ("1xrtt", "2G")]
NO_MODEM = {"present": False, "operator": "", "tech": "", "bars": 0, "quality": 0, "state": "", "note": "No modem"}


def run(*argv, timeout=5):
    """Output of a command, or "" when it is missing, slow or fails."""
    if not shutil.which(argv[0]):
        return ""
    try:
        r = subprocess.run(argv, capture_output=True, text=True, errors="replace", timeout=timeout,
                           env=dict(os.environ, LC_ALL="C.UTF-8"))      # nmcli translates even what scripts read
    except (OSError, subprocess.TimeoutExpired):
        return ""
    return r.stdout if r.returncode == 0 else ""


def read(p):
    try:
        return Path(p).read_text(errors="replace").strip().strip("\0")
    except OSError:
        return ""


def parse_modem(text):
    """`mmcli -m any -J` -> what the status bar and Settings show."""
    try:
        m = json.loads(text)["modem"]
    except (ValueError, KeyError, TypeError):
        return dict(NO_MODEM), {}
    g, gpp = m.get("generic", {}), m.get("3gpp", {})

    def val(d, k):
        v = d.get(k, "")
        return "" if not isinstance(v, str) or v == "--" else v
    techs = " ".join(g.get("access-technologies") or [])
    quality = (g.get("signal-quality") or {}).get("value", "0")
    quality = int(quality) if str(quality).isdigit() else 0
    state = val(g, "state")
    live = state in ("registered", "connecting", "connected", "disconnecting")
    reason = val(g, "state-failed-reason")
    note = ("" if live else "No SIM card" if reason == "sim-missing" else "SIM locked" if state == "locked"
            else "Searching" if state in ("searching", "enabling", "enabled") else "Off" if state in ("disabled", "disabling") else "No service")
    ports = [p.split(" ")[0] for p in g.get("ports") or [] if p.endswith("(net)")]
    info = {"Modem": " ".join(x for x in (val(g, "manufacturer"), val(g, "model")) if x),
            "Modem firmware": val(g, "revision"), "Phone number": ", ".join(g.get("own-numbers") or []),
            "IMEI": val(gpp, "imei") or val(g, "equipment-identifier"), "ports": ports}
    return {"present": True, "operator": val(gpp, "operator-name"), "state": state, "note": note,
            "tech": next((n for k, n in TECH if k in techs), "") if live else "",
            "quality": quality if live else 0, "bars": (0 if quality <= 0 else min(4, 1 + quality * 4 // 101)) if live else 0}, info


WORD = struct.calcsize("l") * 8         # the kernel prints key maps in words of this size


def has_mouse(devices):
    """Whether something can hover: a mouse or touchpad, not a touchscreen."""
    for block in devices.split("\n\n"):
        prop = re.search(r"^B: PROP=(\w+)", block, re.M)
        if re.search(r"^H: Handlers=.*\bmouse\d", block, re.M) and not (prop and int(prop[1], 16) & 2):
            return True
    return False


def has_keyboard(devices):
    """Whether a real keyboard is attached: an input device with all the letter keys.

    Power and volume buttons also call themselves keyboards, but have few keys."""
    letters = [*range(16, 26), *range(30, 39), *range(44, 51)]
    for block in devices.split("\n\n"):
        found = re.search(r"^B: KEY=(.+)$", block, re.M)
        if found and "/virtual/" not in block:
            bits = 0
            for word in found[1].split():
                bits = bits << WORD | int(word, 16)
            if all(bits >> k & 1 for k in letters):
                return True
    return False


def net_counters():
    """{interface: (received, sent)} in bytes since boot."""
    out = {}
    for line in read("/proc/net/dev").splitlines()[2:]:
        name, _, rest = line.partition(":")
        f = rest.split()
        if len(f) >= 9 and name.strip() != "lo":
            out[name.strip()] = (int(f[0]), int(f[8]))
    return out


def languages(listed):
    """`locale -a` -> the ones worth offering: UTF-8, and not the C locale."""
    return sorted({x for x in listed.split() if re.fullmatch(r"[a-z]{2,3}(_[A-Z]{2})?\.(utf|UTF)-?8(@[a-z]+)?", x)})


class UsageMeter:
    """Adds up mobile data per calendar month. Kernel counters restart at boot."""
    def __init__(self, path):
        self.path = path
        try:
            self.d = json.loads(path.read_text())
        except (OSError, ValueError):
            self.d = {"month": "", "rx": 0, "tx": 0, "last": {}}

    def update(self, counters, boot, month):
        before = json.dumps(self.d)
        if month != self.d["month"]:
            self.d.update(month=month, rx=0, tx=0)
        last = self.d["last"] if self.d["last"].get("boot") == boot else {"boot": boot}
        for name, now in counters.items():
            old = last.get(name, (0, 0))
            for key, a, b in (("rx", old[0], now[0]), ("tx", old[1], now[1])):
                self.d[key] += b - a if b >= a else b     # interface was recreated
            last[name] = list(now)
        self.d["last"] = last
        if json.dumps(self.d) != before:
            from .config import write
            write(self.path, json.dumps(self.d))

    def totals(self):
        return {"rx": self.d["rx"], "tx": self.d["tx"]}


class Preview:
    """Pretend hardware so the shell can be tried on a computer."""
    def __init__(self, _state):
        self.on = {"wifi": True, "mobile": True, "bluetooth": False, "torch": False, "airplane": False}
        self.level = 0.6

    def snapshot(self):
        air = self.on["airplane"]
        on = dict(self.on, wifi=self.on["wifi"], mobile=self.on["mobile"] and not air)
        mobile = dict(NO_MODEM, present=True, note="Off") if air else \
            {"present": True, "operator": "Example Mobile", "tech": "LTE", "bars": 3, "quality": 68, "state": "connected", "note": ""}
        return {"toggles": {k: {"available": True, "on": v} for k, v in on.items()},
                "battery": 82, "charging": False, "keyboard": False, "brightness": self.level, "mobile": mobile,
                "wifi": {"ssid": "Example Wi-Fi", "bars": 3} if on["wifi"] else {"ssid": "", "bars": 0},
                "usage": {"rx": 1_830_000_000, "tx": 214_000_000}}

    def set_toggle(self, k, on):
        self.on[k] = on

    def set_brightness(self, v):
        self.level = v

    def speed(self):
        return 148_000


class Linux:
    def __init__(self, state, meter=True):
        lights = sorted(Path("/sys/class/backlight").glob("*"))
        self.light = lights[0] if lights else None
        self.torch = next((p for p in Path("/sys/class/leds").glob("*")
                           if ("torch" in p.name or "flash" in p.name) and os.access(p / "brightness", os.W_OK)), None)
        self.usage, self.metering = UsageMeter(state / "data-usage.json"), meter
        self._speed = (time.monotonic(), None)

    def snapshot(self):
        radio = run("nmcli", "-t", "-f", "WIFI,WWAN", "radio").strip().split(":")
        bt = run("bluetoothctl", "show")
        blocked = run("rfkill", "-rn", "-o", "SOFT").split()
        mobile, info = parse_modem(run("mmcli", "-m", "any", "-J"))
        if self.metering:
            c = net_counters()
            self.usage.update({p: c[p] for p in info.get("ports", []) if p in c},
                              read("/proc/sys/kernel/random/boot_id"), time.strftime("%Y-%m"))
        else:
            self.usage = UsageMeter(self.usage.path)
        wifi = {"ssid": "", "bars": 0}
        for line in run("nmcli", "-t", "-f", "IN-USE,SIGNAL,SSID", "device", "wifi", "list", "--rescan", "no").splitlines():
            used, signal, ssid = (line.split(":", 2) + ["", ""])[:3]
            if used == "*":
                wifi = {"ssid": ssid.replace("\\:", ":"), "bars": 1 + min(3, int(signal or 0) * 4 // 101)}
        pct, charging = self._battery()
        return {"toggles": {
                    "wifi": {"available": len(radio) == 2 and bool(self._wifi_devices()), "on": radio[0] == "enabled" and bool(self._wifi_devices())},
                    "mobile": {"available": mobile["present"], "on": mobile["present"] and radio[-1] == "enabled"},
                    "bluetooth": {"available": "Controller" in bt, "on": "Powered: yes" in bt},
                    "torch": {"available": self.torch is not None, "on": bool(self.torch and read(self.torch / "brightness") not in ("", "0"))},
                    "airplane": {"available": bool(blocked), "on": bool(blocked) and all(b == "blocked" for b in blocked)}},
                "battery": pct, "charging": charging, "keyboard": has_keyboard(read("/proc/bus/input/devices")), "brightness": self._brightness(),
                "mobile": mobile, "wifi": wifi, "usage": self.usage.totals()}

    @staticmethod
    def _wifi_devices():
        return list(Path("/sys/class/net").glob("*/phy80211"))

    def set_toggle(self, k, on):
        if k == "wifi":
            run("nmcli", "radio", "wifi", "on" if on else "off")
        elif k == "mobile":
            run("nmcli", "radio", "wwan", "on" if on else "off")
        elif k == "bluetooth":
            run("bluetoothctl", "power", "on" if on else "off")
        elif k == "airplane":
            run("rfkill", "block" if on else "unblock", "all")
        elif k == "torch" and self.torch:
            (self.torch / "brightness").write_text(read(self.torch / "max_brightness") if on else "0")

    @staticmethod
    def _battery():
        for p in Path("/sys/class/power_supply").glob("*"):
            if read(p / "type") == "Battery" and read(p / "capacity").isdigit():
                return int(read(p / "capacity")), read(p / "status") in ("Charging", "Full")
        return -1, False

    def _brightness(self):
        try:
            return int(read(self.light / "brightness")) / int(read(self.light / "max_brightness"))
        except (TypeError, ValueError, ZeroDivisionError):
            return -1

    def set_brightness(self, v):
        if not self.light:
            return
        value = max(1, round(int(read(self.light / "max_brightness")) * max(0.02, v)))
        try:
            (self.light / "brightness").write_text(str(value))
        except OSError:
            run("brightnessctl", "-q", "set", str(value))

    def speed(self):
        """Bytes per second over all interfaces since the last call."""
        now, total = time.monotonic(), sum(a + b for a, b in net_counters().values())
        (then, old), self._speed = self._speed, (now, total)
        return 0 if old is None or now <= then else max(0, (total - old) / (now - then))
