"""Waydroid in the real session. Needs a kernel with binder and `waydroid init` done.

    python3 tests/session_waydroid.py OUT_DIR
"""
import os
import socket
from pathlib import Path

if "SESSION_HOME" in os.environ:       # there is no sound server here, so stand in for its socket
    Path(os.environ["XDG_RUNTIME_DIR"], "pulse").mkdir()
    sound = socket.socket(socket.AF_UNIX)
    sound.bind(os.environ["XDG_RUNTIME_DIR"] + "/pulse/native")
from session_ui import *

droid = engine.rootContext().contextProperty("Droid")
swipe(W / 2, H - 200, W / 2, 200)
droid.refresh()
check("found, not running: " + str(until(lambda: droid.property("stage"), 10) and droid.property("stage")), droid.property("stage") == "stopped")
droid.act("start")
check("the session starts", until(lambda: (droid.refresh(), wait(2000), droid.property("stage") == "running")[-1], 120))
print("   Android", droid.property("androidVersion"))
shot("30-started")
droid.act("open")
shown = until(lambda: get("activeFrame") and get("activeFrame").property("drawn"), 120)
check("Android's screen opens as a window", shown)
if not shown:
    finish()
wait(45000)
shot("31-android")
wait(30000)
shot("32-android-later")
print("apps:", [a["id"] for a in backend.property("apps") if "waydroid" in a["id"].lower()])
droid.act("stop")
wait(8000)
finish()
