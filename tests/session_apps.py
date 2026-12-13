"""Firefox in the real session, when it is installed. session_terminal.py covers the terminal.

    python3 tests/session_apps.py OUT_DIR
"""
import sys
from pathlib import Path

from session_ui import *

swipe(W / 2, H - 200, W / 2, 200)
wait(3000)
ids = [a["id"] for a in backend.property("apps")]
print(ids)
page = Path(home) / "page.html"
page.write_text("""<!doctype html><meta name=viewport content="width=device-width"><title>start</title>
<body style="background:#0b3d2e;color:white;font:20px sans-serif"><h1>Hello</h1>
<input id=i style="width:90%;font-size:24px" oninput="document.title='typed '+this.value"><p style="height:350px;background:linear-gradient(#d33,#3d3,#33d)">See me through the keys</p><p>And me</p><input id=j><script>document.title = innerWidth + ' wide'</script>""")


def state(app):
    f = get("activeFrame")
    return bool(f) and f.property("appId") == app and f.property("drawn")


def size(app):
    item, f = find(win.contentItem(), "surface-" + app), get("activeFrame")
    room = H - get("barHeight") - max(get("navHeight"), get("keyboardPush"))
    return round(item.width() * item.scale()), round(item.height() * item.scale()), round(room), round(item.scale(), 2)


def fits(app):
    w, h, room, scale = size(app)
    print("   size", w, "x", h, "of", W, "x", room, "scale", scale)
    return abs(w - W) < 2 and abs(h - room) < 3


def letters():
    k = get("keyboardHeight") - 24
    for fx in (0.15, 0.45, 0.75):
        tap(W * fx, H - 24 - k * 0.87, 400)


fox = next((i for i in ids if "firefox" in i), None)
if fox:
    desktop = Path(next(a["exec"] for a in [backend.app(fox)]) if "exec" in backend.app(fox) else "x")
    call("openById", fox)
    check("Firefox opens", until(lambda: state(fox), 60))
    wait(9000)
    shot("22-firefox")
    subprocess.Popen(["firefox-esr", page.as_uri()], env=backend.app_env(), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    wait(9000)
    shot("23-firefox-page")
    print("   top colour", get("activeFrame").property("topColor").name(), "bar ink", get("barInk").name())
    top = get("barHeight")
    for y in (0.14, 0.2, 0.24, 0.28, 0.32):
        if not qapp.inputMethod().isVisible():
            tap(W * 0.3, top + (H - top) * y, 1500)
    check("the keyboard opens for a web page", qapp.inputMethod().isVisible())
    letters()
    wait(800)
    shot("24-firefox-typed")
    check("Firefox fits its space", fits("firefox-esr"))
    check("and its address bar stays above the keyboard", get("keyboardPush") == get("keyboardHeight") > 0)
    call("openRecents")
    wait(1500)
    shot("25-recents")
    titles = [c for c in (find(win.contentItem(), f"surface-{fox}"),) if c]
    check("Firefox is still connected", bool(titles))
finish()
