"""The first-start setup in the real Wayland session, and running it again from Settings, which is another process.

    python3 tests/session_setup.py OUT_DIR
"""
import json
import os

os.environ["SETUP"] = "1"
from session_ui import *

settings = Path(home) / "state/settings.json"


def setup():
    def walk(i):
        if i.metaObject().className().startswith("Setup_QMLTYPE"):
            return i
        return next((r for c in i.childItems() if (r := walk(c))), None)
    return walk(win.contentItem())


def press(text):
    """One of the buttons at the bottom."""
    def walk(i):
        if i.isVisible() and i.property("text") == text and i.metaObject().className().startswith("MButton"):
            return i
        return next((r for c in i.childItems() if (r := walk(c))), None)
    b = walk(setup())
    check(f"the button says {text}", b is not None)
    if b:
        p = b.mapToScene(b.boundingRect().center())
        tap(p.x(), p.y())


def through():
    seen = []
    while len(seen) < 8 and (s := setup()):
        seen.append(s.property("step"))
        press({"welcome": "Start", "done": "Finish", "lock": "Skip"}.get(seen[-1]) or ("Skip" if seen[-1] == "wifi" and not backend.property("wifi")["ssid"] else "Next"))
    return seen


check("a first start opens the setup", setup() is not None and not get("locked"))
shot("s0-session")
wait(2500)                                      # the hardware has been read by now
steps = through()
print("   steps:", steps)
check("every step there is hardware for", steps == ["welcome", *(["wifi"] if backend.property("toggles")["wifi"]["available"] else []), "look", "navigation", "lock", "done"])
check("it is over and remembered", setup() is None and json.loads(settings.read_text())["setupDone"])
call("openById", "settings")
check("apps open afterwards", until(lambda: get("activeFrame") and get("activeFrame").property("drawn")))
subprocess.run([sys.executable, "-c", f"""
import sys; sys.path.insert(0, {str(ROOT)!r})
from pathlib import Path
from pshellmaterial import config
f = Path({str(settings)!r}); config.save(f, dict(config.load(f), setupDone=False))"""], check=True)
check("another process can start it again", until(lambda: setup() is not None, 5))
wait(800)
check("and the open app steps back", get("activeWid") == -1)
shot("s1-session-again")
through()
check("and it ends again", setup() is None)
finish()
