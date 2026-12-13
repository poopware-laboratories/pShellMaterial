"""Android apps through Waydroid. Its apps appear in the drawer by themselves:
Waydroid writes a .desktop file for each one."""
import os
import re
import shutil
import subprocess
from pathlib import Path

from .system import run


def kernel_ready():
    """Waydroid needs the binder driver. False means this kernel cannot run it."""
    if Path("/dev/binder").exists() or Path("/dev/binderfs").exists() or "binder" in Path("/proc/filesystems").read_text():
        return True
    return bool(shutil.which("modinfo") and subprocess.run(["modinfo", "binder_linux"], capture_output=True).returncode == 0)


def parse_status(text):
    return {k.strip().lower(): v.strip() for k, v in re.findall(r"^([^:\n]+):\s*(.*)$", text, re.M)}


def sound_socket():
    """Waydroid hands Android this socket, and cannot start when it is not there."""
    return Path(os.environ.get("PULSE_RUNTIME_PATH") or os.environ.get("XDG_RUNTIME_DIR", "/nowhere") + "/pulse") / "native"


def state():
    """{"stage": missing | kernel | init | sound | stopped | running, "version"}"""
    try:
        if not kernel_ready():
            return {"stage": "kernel", "version": ""}
    except OSError:
        return {"stage": "kernel", "version": ""}
    if not shutil.which("waydroid"):
        return {"stage": "missing", "version": ""}
    if not Path("/var/lib/waydroid/waydroid.cfg").exists():
        return {"stage": "init", "version": ""}
    s = parse_status(run("waydroid", "status", timeout=15))
    if s.get("session") == "RUNNING":
        return {"stage": "running", "version": s.get("android version", "")}
    return {"stage": "stopped" if sound_socket().exists() else "sound", "version": ""}
