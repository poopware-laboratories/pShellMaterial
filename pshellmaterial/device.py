"""Facts for Settings > About. Reads sysfs, procfs and a few standard tools."""
import os
import platform
import re
import shutil
import socket
import sys
from pathlib import Path

from . import brand
from .system import parse_modem, read, run


def size(n):
    for unit in ("B", "kB", "MB", "GB", "TB"):
        if n < 1000 or unit == "TB":
            return f"{n:.0f} {unit}" if n >= 100 or unit == "B" else f"{n:.1f} {unit}"
        n /= 1000


def duration(seconds):
    d, h, m = int(seconds // 86400), int(seconds // 3600 % 24), int(seconds // 60 % 60)
    return " ".join(f"{v} {n}" for v, n in ((d, "d"), (h, "h"), (m, "min")) if v or n == "min")


def model():
    """What to call this device."""
    if sys.platform == "darwin":
        return "Mac"
    tree = read("/sys/firmware/devicetree/base/model") or read("/proc/device-tree/model")
    if tree:
        return "virtual machine" if tree == "linux,dummy-virt" else tree
    vendor, name = read("/sys/class/dmi/id/sys_vendor"), read("/sys/class/dmi/id/product_name")
    # "Apple Inc." + "Apple Something" should not say Apple twice.
    return name if vendor and name.lower().startswith(vendor.lower().split()[0]) else f"{vendor} {name}".strip() or "device"


# SMBIOS chassis numbers; everything else in that list is a desk or rack machine, or says nothing.
_DMI = {**dict.fromkeys((8, 9, 10, 14, 31, 32), "laptop"), 30: "tablet", 11: "phone",
        **dict.fromkeys((3, 4, 5, 6, 7, 13, 15, 16, 24, 35, 36), "desktop")}
_CHASSIS = {"handset": "phone", "tablet": "tablet", "laptop": "laptop", "convertible": "laptop",
            "desktop": "desktop", "all-in-one": "desktop", "server": "desktop"}


def form():
    """phone, tablet, laptop or desktop: what the device says it is, else a guess from its parts."""
    if sys.platform == "darwin":
        return "laptop" if "InternalBattery" in run("pmset", "-g", "batt") else "desktop"
    chosen = re.search(r'^CHASSIS="?([\w-]+)', read("/etc/machine-info"), re.M)
    for said in (chosen and chosen[1], read("/sys/firmware/devicetree/base/chassis-type").strip("\0")):
        if said in _CHASSIS:
            return _CHASSIS[said]
    number = read("/sys/class/dmi/id/chassis_type")
    if number.isdigit() and int(number) in _DMI:
        return _DMI[int(number)]
    # A battery that runs the machine, not one inside a mouse, means it is carried around.
    if not any(read(p / "type") == "Battery" and read(p / "scope") != "Device" for p in Path("/sys/class/power_supply").glob("*")):
        return "desktop"
    return "laptop" if read("/sys/class/dmi/id/product_name") else "phone"


def release(key):
    """A value from os-release, such as NAME, ID or LOGO."""
    return dict(re.findall(r'^(\w+)="?([^"\n]*)"?$', read("/etc/os-release"), re.M)).get(key, "")


def _linux_os():
    return release("PRETTY_NAME") or release("NAME") or "Linux"


def _processor():
    if sys.platform == "darwin":
        return run("sysctl", "-n", "machdep.cpu.brand_string").strip()
    cpu = read("/proc/cpuinfo")
    named = re.search(r"^(?:model name|Hardware)\s*:\s*(.+)$", cpu, re.M)
    if named:
        return named[1]
    # Device trees list board then chip, e.g. "google,sargo\0qcom,sdm670".
    compatible = [c for c in read("/sys/firmware/devicetree/base/compatible").split("\0") if c]
    if compatible:
        return compatible[-1].replace(",", " ")
    found = re.search(r"^Model name:\s*(.+)$", run("lscpu"), re.M)
    return found[1] if found and found[1] != "-" else platform.machine()


def _memory():
    if sys.platform == "darwin":
        n = run("sysctl", "-n", "hw.memsize").strip()
        return size(int(n)) if n else ""
    m = {k: int(v) * 1024 for k, v in re.findall(r"^(\w+):\s+(\d+) kB", read("/proc/meminfo"), re.M)}
    return f"{size(m['MemTotal'])}, {size(m['MemAvailable'])} free" if "MemAvailable" in m else ""


def _battery():
    for p in Path("/sys/class/power_supply").glob("*"):
        if read(p / "type") != "Battery" or read(p / "scope") == "Device":
            continue

        def num(*names, p=p):
            return next((int(v) for v in (read(p / n) for n in names) if re.fullmatch(r"-?\d+", v)), None)
        full, design = num("charge_full", "energy_full"), num("charge_full_design", "energy_full_design")
        temp, volt, cycles = num("temp"), num("voltage_now"), num("cycle_count")
        mah = num("charge_full_design")
        return [("Charge", f"{read(p / 'capacity')}%, {read(p / 'status').lower()}"),
                ("Health", f"{min(100, round(100 * full / design))}% of original capacity" if full and design else ""),
                ("Capacity", f"{mah // 1000} mAh" if mah else ""),
                ("Charge cycles", str(cycles) if cycles else ""),
                ("Temperature", f"{temp / 10:.1f} °C" if temp is not None else ""),
                ("Voltage", f"{volt / 1e6:.2f} V" if volt else ""),
                ("Type", read(p / "technology"))]
    return []


def _network():
    rows = []
    for p in sorted(Path("/sys/class/net").glob("*")) if sys.platform == "linux" else []:
        if (p / "device").exists() and re.fullmatch(r"(?:[0-9a-f]{2}:){5}[0-9a-f]{2}", read(p / "address")):
            kind = "Wi-Fi" if (p / "phy80211").exists() else p.name
            rows.append((f"{kind} MAC address", read(p / "address"), True))
    ips = re.findall(r"^\d+: (\S+)\s+inet6? (\S+?)/\d+ .*scope global", run("ip", "-o", "addr"), re.M)
    if ips:
        rows.append(("IP addresses", "\n".join(ip for _, ip in ips), True))
    return rows


def _gpu():
    for p in sorted(Path("/sys/class/drm").glob("renderD*")):
        driver = re.search(r"^DRIVER=(.+)$", read(p / "device/uevent"), re.M)
        if driver:
            return driver[1]
    return ""


def about(screen, qt_version):
    """[{title, rows: [{name, value, private}]}]; empty facts are left out."""
    up = read("/proc/uptime").split()
    disk = shutil.disk_usage(Path.home())
    _, modem = parse_modem(run("mmcli", "-m", "any", "-J")) if sys.platform == "linux" else (None, {})
    mac = sys.platform == "darwin"
    groups = [
        ("Device", [("Model", run("sysctl", "-n", "hw.model").strip() if mac else model()), ("Type", form().capitalize()), ("Name", socket.gethostname()),
                    ("Serial number", read("/sys/firmware/devicetree/base/serial-number"), True)]),
        ("Software", [("System", f"macOS {platform.mac_ver()[0]}" if mac else _linux_os()),
                      (brand.NAME, brand.VERSION), ("Kernel", f"{platform.system()} {platform.release()}"),
                      ("Qt", qt_version), ("Python", platform.python_version()),
                      ("Running for", duration(float(up[0])) if up else "")]),
        ("Hardware", [("Processor", _processor()), ("Cores", str(os.cpu_count() or "")), ("Architecture", platform.machine()),
                      ("Graphics driver", _gpu()), ("Memory", _memory()),
                      ("Storage", f"{size(disk.total)}, {size(disk.free)} free")]),
        ("Display", screen),
        ("Battery", _battery()),
        ("Mobile", [("Modem", modem.get("Modem", "")), ("Modem firmware", modem.get("Modem firmware", "")),
                    ("Phone number", modem.get("Phone number", ""), True), ("IMEI", modem.get("IMEI", ""), True)]),
        ("Network", _network()),
    ]
    out = []
    for title, rows in groups:
        rows = [{"name": r[0], "value": str(r[1]), "private": len(r) > 2} for r in rows if r[1]]
        if rows:
            out.append({"title": title, "rows": rows})
    return out
