"""Run the real Wayland session (Linux) with real apps as clients.

    python3 tests/session.py OUT_DIR [desktop-id ...]
"""
from session_ui import *

shot("01-lock")
swipe(W / 2, H - 200, W / 2, 200)
check("swipe unlocks", not get("locked"))
check("the modem's network shows", until(lambda: backend.property("mobile")["tech"] == "5G", 12))
shot("02-home")
print("apps:", [a["id"] for a in backend.property("apps")])
call("settleDrawer", True, False)
wait(900)
shot("03-drawer")
for app in ["notes", "settings", *wanted]:
    before = get("windowCount")
    call("openById", app)
    check(f"{app} opens a window", until(lambda: get("windowCount") > before))
    wait(3500)
    loaded = get("activeFrame")
    check(f"{app} draws something", bool(loaded) and loaded.property("drawn"))
    print("   top colour", loaded.property("topColor").name() if loaded else None)
    shot(f"04-{app}")


ime = qapp.inputMethod()
call("openById", "notes")
wait(900)
tap(W - 56, H - 24 - 56, 1500)
f = win.activeFocusItem()
print("   focus", f.metaObject().className() if f else None, "accepts IM", bool(f and f.flags() & f.flags().ItemAcceptsInputMethod), "ime", ime.isVisible(), "window active", win.isActive(), "app focus object", qapp.focusObject())
check("the keyboard opens for a Qt app", until(ime.isVisible, 4))
shot("04b-keyboard-notes")


def type_letters():
    # Qt gives the keyboard's own rectangle, so work out where it is on screen.
    k = get("keyboardHeight") - 24
    for fx in (0.15, 0.45, 0.75):      # any three letters of the top row
        tap(W * fx, H - 24 - k * 0.87, 350)


type_letters()
wait(900)
shot("04c-typed")
saved = Path(home) / "state/apps/notes.json"
text = saved.read_text() if saved.exists() else ""
check("keys reach the Qt app: " + text[:60], '"text":""' not in text and '"text"' in text)
for app in ["testgtk4", *wanted]:
    call("openById", app)
    until(lambda: get("activeFrame") and get("activeFrame").property("appId") == app and get("activeFrame").property("drawn"))
    wait(1500)
    tap(W / 2, H * 0.4, 1500)
    if app == "org.gnome.Calculator":      # has its own buttons; only noted
        print("   keyboard for the calculator:", until(ime.isVisible, 2))
        continue
    check(f"the keyboard opens for {app}", until(ime.isVisible, 4))
    type_letters()
    shot(f"04d-typed-{app}")
typed = Path(home) / "typed"
check("keys reach a GTK 4 app: " + (typed.read_text() if typed.exists() else "nothing"), typed.exists() and len(typed.read_text()) == 3)
call("openById", "testclient")
check("the dark app draws", until(lambda: get("activeFrame") and get("activeFrame").property("appId") == "testclient" and get("activeFrame").property("drawn")))
check("the bar takes the app's colour", until(lambda: get("activeFrame").property("topColor").name() == "#3b0a0a", 8))
wait(400)
check("the clock turns light on it", get("barInk").lightnessF() > 0.7)
shot("04e-dark-app")
tap(W / 2, H / 2, 1200)
check("full screen hides the bar", get("barHidden"))
shot("04f-fullscreen")
backend.setAll({"cutout": "notch", "cutX": 0.5, "cutY": 0, "cutW": 170, "cutH": 33})
wait(900)
shot("04g-fullscreen-notch")
backend.set("cutout", "none")
tap(W / 2, H / 2, 1200)
check("and leaving it brings the bar back", not get("barHidden"))
shot("04h-back")


def app_size():
    item = find(win.contentItem(), "surface-testclient")
    return (item.width(), item.height()) if item else None


check(f"and the app fills its space again: {app_size()}", app_size() == (W, H - get("barHeight") - get("navHeight")))
call("openRecents")
wait(1200)
check("the keyboard hides in recents", until(lambda: not ime.isVisible(), 3))
shot("05-recents")
n = get("windowCount")
swipe(W / 2, H * 0.5, W / 2, H * 0.12)
check("swiping a card closes the app's process window", until(lambda: get("windowCount") == n - 1, 8))
call("goHome")
wait(900)

got = subprocess.Popen(["notify-send", "-a", "Messages", "-A", "reply=Reply", "-w", "Hello", "A message with <b>markup</b>"], stdout=subprocess.PIPE, text=True)
check("notify-send reaches the shell", until(lambda: get("headsUpShown"), 8))
wait(600)
shot("06-notification")
call("settleShade", True)
wait(900)
shot("07-shade")
check("the pop-up makes way for the shade", not get("headsUpShown"))
call("settleShade", False)
wait(700)
call("clearNotes")
wait(800)
check("the sender hears about dismissal", until(lambda: got.poll() is not None, 5))
p2 = subprocess.Popen([sys.executable, "-c", "from pshellmaterial.notifications import send; print(send('Clock', 'pshellmaterial.clock', 'Timer finished', '05:00'))"], cwd=ROOT, stdout=subprocess.PIPE, text=True)
until(lambda: p2.poll() is not None, 8)
said = p2.stdout.read()
check("bundled apps can notify from their own process: " + said.strip(), "True" in said and until(lambda: get("headsUpShown"), 5))
backend.loadDevice()
check("About reads this device", until(lambda: len(backend.property("about")) >= 4, 10))
for g in backend.property("about"):
    print("  ", g["title"], [(r["name"], "…" if r["private"] else r["value"]) for r in g["rows"]])
check("no client was disconnected", "error in client communication" not in log.read_text())


def frames(item):
    if item.metaObject().className().startswith("WindowFrame"):
        yield item.property("appId")
    for c in item.childItems():
        yield from frames(c)


call("closeAll")
wait(2500)
backend.set("headsUp", False)
wait(5000)
shot("08-after-clear-all")
left = set(frames(win.contentItem()))
print("   still open, asking to save:", left)
check("clear all closes every client without unsaved text", all("mousepad" in x or "featherpad" in x for x in left))

finish()
