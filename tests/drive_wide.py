"""The tablet and desktop layout: taskbar, floating windows, app drawer, recents.

    python3 tests/drive_wide.py OUT_DIR
"""
import os

os.environ["SIZE"] = "1280x800"
from ui import *
from PySide6.QtGui import QGuiApplication

wait(800)

if get("locked"):
    swipe(W / 2, H * 0.7, W / 2, H * 0.1)
check("a big screen gets the taskbar", get("wide") and get("navHeight") == 52)
shot("60-home")
def place(app):
    return backend.property("cfg")["homeAt"].get(app)


def icon(app):
    """Middle of an icon on the home screen, without its name."""
    from PySide6.QtCore import QPointF

    def walk(item):
        if item.isVisible() and item.property("iconSize") and item.property("movable"):
            a = item.property("app")
            a = a.toVariant() if hasattr(a, "toVariant") else a
            if a and a["id"] == app:
                p = item.mapToScene(QPointF(item.width() / 2, item.property("iconSize") / 2))
                return p.x(), p.y()
        return next((x for x in map(walk, item.childItems()) if x), None)
    return walk(win.contentItem())


def type_in(text):
    from PySide6.QtGui import QInputMethodEvent
    e = QInputMethodEvent()
    e.setCommitString(text)
    QGuiApplication.sendEvent(win.activeFocusItem(), e)
    wait()


at = find("Clock")
carry(*at, (W / 2, 260, 100))
check("an icon moves to where it is dropped", abs(find("Clock")[0] - W / 2) < 60 and find("Clock")[1] < at[1] - 100)
check("the menu goes away when the icon moves", find("Remove from home") is None)
carry(*find("Notes"), (W - 4, 400, 900), (300, 400, 100))
check("holding it at the edge makes a page", place("notes") and place("notes")["page"] == 1)
shot("60-home-page-2")
carry(*find("Notes"), (W - 4, 400, 900), (300, 400, 100))
check("an empty page closes again", place("notes")["page"] == 1)
carry(*find("Notes"), (4, 400, 900), (300, 400, 100))
check("and back to the first page", place("notes")["page"] == 0 and find("Clock") is not None)
clock, notes = place("clock"), place("notes")
x, y = find("Clock")
carry(*find("Notes"), (x + 46, y, 100))
check("dropping beside an icon swaps the two", place("notes") == clock and place("clock") == notes)
shot("60-home-moved")
carry(*find("Notes"), (*icon("clock"), 100))
made = backend.property("cfg")["folders"]
check("dropping on an icon makes a folder", list(made.values()) == [{"name": "", "apps": ["clock", "notes"]}] and place("folder-1") == notes)
shot("60-home-folder")
tap(*icon("folder-1"), 900)
check("a tap opens it", find("Name this folder") is not None and find("Notes") is not None)
shot("60-home-folder-open")
tap_on("Name this folder", 900)
type_in("Time")
call("goHome")
wait(900)
check("a folder keeps its name", backend.property("cfg")["folders"]["folder-1"]["name"] == "Time" and find("Time") is not None)
tap(*icon("folder-1"), 900)
tap_on("Notes", 1500)
check("its apps start", get("activeWid") >= 0 and find("Name this folder") is None)
call("goHome")
wait(900)
backend.takeFromFolder("notes")
wait()
check("a folder of one becomes the app", backend.property("cfg")["folders"] == {} and place("clock") == notes)
backend.set("homeAt", {})
call("settleDrawer", True, False)
wait(500)
shot("61-drawer")
swipe(W / 2, 500, W / 2, 700)
check("pulling the drawer down closes it", get("drawer") == 0)
call("settleDrawer", True, False)
swipe(W / 2, 60, W / 2, 80)
check("a small pull leaves it open", get("drawer") == 1)
tap_on("Notes", 900)
f = get("activeFrame")
check("apps open floating", f is not None and f.property("floating"))
check("the drawer closes", get("drawer") == 0)
x, y = f.x(), f.y()
swipe(x + 200, y + 18, x + 60, y + 78)
check("the title bar moves the window", abs(f.x() - x + 140) < 3 and abs(f.y() - y - 60) < 3)
w, h = f.width(), f.height()
swipe(f.x() + w - 2, f.y() + h - 2, f.x() + w + 78, f.y() + h + 38)
check("the corner resizes it", abs(f.width() - w - 80) < 4 and abs(f.height() - h - 40) < 4)
call("openById", "calculator")
wait(500)
g = get("activeFrame")
check("two windows show at once", f.property("openness") == 1 and g.property("openness") == 1 and g.z() > f.z())
shot("62-two")
tap(f.x() + 30, f.y() + f.height() - 30)
check("a click brings a window forward", get("activeFrame") is not None and get("activeFrame").property("appId") == "notes")
f = get("activeFrame")
tap(f.x() + f.width() - 57, f.y() + 18, 900)
check("maximise fills the screen", f.width() == W and f.x() == 0)
shot("63-maximised")
tap(W - 91, get("barHeight") + 18, 900)
check("minimise leaves the other window", f.property("openness") == 0 and get("activeFrame").property("appId") == "calculator")
call("openRecents")
wait(500)
shot("64-recents")
call("goHome")
wait(400)
check("home hides every window but keeps them", get("windowCount") == 2 and get("activeFrame") is None)
call("openById", "calculator")
wait(500)
g = get("activeFrame")
check("and it opens again where it was", g.property("floating") and g.property("openness") == 1)
tap(g.x() + g.width() - 23, g.y() + 18, 900)
check("close closes", get("windowCount") == 1)
backend.set("windowMode", "full")
wait(400)
call("openById", "clock")
wait(500)
check("full size mode has no title bars", get("activeFrame").width() == W and not get("activeFrame").property("titled"))
backend.set("desktop", "off")
wait(500)
check("the taskbar can be turned off", get("navHeight") == 24)
backend.set("desktop", "auto")
backend.set("windowMode", "auto")
win.setWidth(892)
win.setHeight(412)
wait(800)
check("a phone on its side stays a phone", not get("wide"))
shot("65-landscape")
finish()
