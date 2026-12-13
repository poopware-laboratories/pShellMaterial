"""The home screen, drawer, gestures, windows, shade and settings.

    python3 tests/drive.py OUTPUT_DIR
"""
import json
from ui import *
from ui import ROOT, state


QTest.qWaitForWindowExposed(win)
wait(900)
shot("01-lock")
swipe(W / 2, H - 200, W / 2, 200)
check("swipe up unlocks", not get("locked"))
shot("02-home")
swipe(W / 2, H * 0.6, W / 2, H * 0.2)
check("swipe up opens the drawer", get("drawer") == 1)
shot("03-drawer")
call("goHome")
swipe(60, H - 265, 60, H * 0.3)
check("a swipe starting on an icon opens the drawer too", get("drawer") == 1 and get("activeWid") == -1)
tap(60, 190)
check("tapping an icon opens an app", get("activeWid") > 0)
shot("04-calculator")
swipe(W / 2, H - 8, W / 2, H * 0.72, mid="05-going-home")
check("swipe up from the pill goes home", get("activeWid") == -1 and not get("recentsOpen"))
for app in ("clock", "notes", "files", "settings"):
    call("openById", app)
    check(f"{app} opens", get("activeWid") > 0)
    shot(f"06-{app}")
first = get("activeWid")
swipe(W / 2 + 80, H - 8, W / 2 - 80, H - 8)
check("sideways at newest app stays put", get("activeWid") == first)
swipe(W / 2 - 80, H - 8, W / 2 + 80, H - 8)
check("sideways swipe returns to the previous app", get("activeWid") not in (-1, first))
swipe(W / 2, H - 8, W / 2, H * 0.6, hold=400)
check("swipe up and hold opens recents", get("recentsOpen"))
shot("07-recents")
swipe(W * 0.3, H * 0.5, W * 0.9, H * 0.5)
shot("07a-recents-panned")
check("panning keeps recents open", get("recentsOpen") and get("activeWid") == -1)
n = get("windowCount")
swipe(W / 2, H * 0.5, W / 2, H * 0.15, after=1300)
shot("07b-after-card-swipe")
check("swiping a card up closes the app", get("windowCount") == n - 1)
tap(W / 2, H * 0.5, 900)
check("tapping a card returns to that app", get("activeWid") > 0 and not get("recentsOpen"))
swipe(W / 2, 10, W / 2, H * 0.6)
check("pull down opens the shade", get("shadeProgress") == 1)
shot("08-shade")
backend.notify("clock", "Timer finished", "05:00")
backend.set("dark", True)
wait()
shot("09-shade-dark")
swipe(W / 2, H * 0.6, W / 2, H * 0.1)
check("swipe up closes the shade", get("shadeProgress") == 0)
call("openRecents")
tap(W / 2, H - 64, 900)
check("clear all closes everything", get("windowCount") == 0 and not get("recentsOpen"))
call("goHome")
shot("10-home-dark")
backend.setAll({"seed": "#b3261e", "themedIcons": False, "wallpaper": "arches"})
wait()
shot("11-home-red")

# Notifications
backend.setAll({"dark": False, "seed": "#4285f4", "wallpaper": "bloom"})
backend.notify("clock", "Timer finished", "05:00")
wait()
check("a notification pops up", get("headsUpShown"))
shot("12-heads-up")

# Custom icons
backend.setGlyphIcon("calculator", "star", "#8e24aa")
(Path(state.name) / "icons/notes.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#ffd600"/><circle cx="5" cy="5" r="3" fill="#d50000"/></svg>')
backend.set("iconShape", "squircle")
wait(6000)
check("picked icon is used", backend.app("calculator")["shownGlyph"] == "star")
check("a dropped-in file is used without a restart", backend.app("notes")["custom"])
shot("13-custom-icons")
swipe(60, H - 255, 60, H - 255, steps=1, hold=900)
shot("14-icon-menu")
tap(W / 2, 5)
tap(W / 2, 200)

# Settings pages
call("openById", "settings")
shot("20-settings")
from PySide6.QtQuick import QQuickItem


def find(item, name):
    if item.metaObject().className().startswith(name):
        return item
    return next((r for c in item.childItems() if (r := find(c, name))), None)


page = find(win.contentItem(), "Settings_QMLTYPE")
for i, name in enumerate(["Network", "Colour", "Icons", "Home", "StatusBar", "Notifications", "QuickSettings", "Display", "Gestures", "About"]):
    page.setProperty("page", name)
    wait(500)
    check(f"settings page {name} loads", page.property("page") == name)
    if name == "About":
        wait(2500)
        check("device details appear", len(backend.property("about")) >= 3)
    shot(f"21-{i}-{name}")
page.setProperty("page", "StatusBar")
from PySide6.QtQml import QJSEngine
js = QJSEngine()
js.evaluate((ROOT / "qml/Shell/Cutouts.js").read_text().replace(".pragma library", ""))
for i, p in enumerate(json.loads(js.evaluate("JSON.stringify(presets)").toString())):
    backend.setAll(p["cut"])
    wait(250)
    shot(f"22-{i}-cut")
    check(f"status icons fit beside: {p['name']}", get("statusFits"))
    check(f"cutout saved: {p['name']}", backend.property("cfg")["cutout"] == p["cut"]["cutout"])
backend.resetSettings()
wait()
check("reset restores defaults", backend.property("cfg")["cutout"] == "none" and backend.property("cfg")["icons"] == {})
print("theme files:", len(list(Path(state.name).joinpath("themed-home").rglob("*"))))
finish()
