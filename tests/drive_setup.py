"""The first-start setup, every step of it. SIZE picks the screen, PLAIN=1 turns effects and animations off.

    python3 tests/drive_setup.py OUTPUT_DIR
    SIZE=1280x800 python3 tests/drive_setup.py OUTPUT_DIR
"""
import json
import os

os.environ["SETUP"] = "1"
os.environ.setdefault("SIZE", "412x915")
from ui import *
from PySide6.QtCore import QObject
from PySide6.QtQuick import QQuickItem

lock = engine.rootContext().contextProperty("Lock")
settings = Path(state.name, "settings.json")
if os.environ.get("PLAIN"):
    backend.setAll({"effects": "reduced", "animScale": 0.0})


def items(item):
    yield item
    for c in item.childItems():
        yield from items(c)


def setup():
    return next((i for i in items(win.contentItem()) if i.metaObject().className().startswith("Setup_QMLTYPE")), None)


def step():
    s = setup()
    return s.property("step") if s else None


def saved(key):
    return json.loads(settings.read_text())[key]


def flick():
    return next(i for i in items(setup()) if i.metaObject().className().startswith("QQuickFlickable"))


def swatch(colour):
    hit = [i.mapToScene(i.boundingRect().center()) for i in items(setup()) if i.property("modelData") == colour]
    return (hit[0].x(), hit[0].y()) if hit else None


def bring(text):
    """Scroll until `text` can be tapped, then return where it is."""
    f = flick()
    top, bottom = f.y(), f.y() + f.height()
    f.setProperty("contentY", 0.0)
    for _ in range(12):
        wait(60)
        at = find(text, setup()) or swatch(text)
        if at and top + 10 < at[1] < bottom - 10:
            return at
        f.setProperty("contentY", min(f.property("contentY") + f.height() * 0.4, max(0, f.property("contentHeight") - f.height())))
    check(f"'{text}' can be reached", False)


def pick(text, ms=600):
    front()
    at = bring(text)
    if at:
        tap(*at, ms)


def button(text, ms=700):
    front()
    at = find_low(text)
    check(f"the button says {text}", at is not None)
    if at:
        tap(*at, ms)


def find_low(text):
    """Like find(), but also right at the bottom of the screen, where the buttons are."""
    hit = [i for i in items(setup()) if i.isVisible() and i.property("text") == text and i.metaObject().className().startswith("MButton")]
    if hit:
        p = hit[-1].mapToScene(hit[-1].boundingRect().center())
        return p.x(), p.y()


def typed(text):
    """Through the window, as a keyboard would."""
    front()
    for c in text:
        QTest.keyClick(win, c)
    wait(150)


def arrived(what, name):
    check(what, step() == name)
    if step() != name:
        finish()           # everything after this would only fail too


QTest.qWaitForWindowExposed(win)
wait(1200)
arrived("a first start opens the setup", "welcome")
check("without the swipe cover, as there is no lock", not get("locked"))
shot("s0-welcome")
if H > 900 and W < 500:
    shell_before = get("activeWid")
    swipe(W / 2, H - 8, W / 2, H * 0.4)
    swipe(W / 2, 6, W / 2, H * 0.6)
    check("no home, shade or drawer behind it", get("shadeProgress") == 0 and get("drawer") == 0 and step() == "welcome")
QTest.keyClick(win, Qt.Key.Key_Escape)
wait(200)
check("back on the first step stays", step() == "welcome")
pick(backend.property("languageName"))
shot("s0-languages")
portuguese = next(x["name"] for x in backend.property("languages") if x["id"] == "pt_PT.utf8")
pick(portuguese)
check("a language is stored", saved("language") == "pt_PT.utf8")
check("and shown", backend.property("languageName") == portuguese)
button("Start")

arrived("Wi-Fi comes second", "wifi")
wait(300)
shot("s1-wifi")
pick("Garden", 900)
check("a protected network asks for its password", find("Garden", setup()) is not None and get("keyboardHeight") > 100)
shot("s1-wifi-password")
field = win.activeFocusItem()
p = field.mapToScene(field.boundingRect().bottomLeft())
check("the field stays above the keyboard", p.y() <= H - get("keyboardHeight"))
typed("wrongpass")
QTest.keyClick(win, Qt.Key.Key_Return)
wait(700)
check("a wrong password asks again", find("Couldn't connect. Check the password", setup()) is not None and get("keyboardHeight") > 100)
shot("s1-wifi-wrong")
typed("rightpass")
QTest.keyClick(win, Qt.Key.Key_Return)
wait(700)
check("the right one connects", find("Connected", setup()) is not None or bring("Connected") is not None)
check("the password is nowhere in the files", not any(b"rightpass" in f.read_bytes() for f in Path(state.name).rglob("*") if f.is_file()))
shot("s1-wifi-joined")
button("Next")

arrived("then the look", "look")
shot("s2-look")
pick("Dark")
check("dark applies at once", backend.property("dark") and saved("dark"))
pick("#3c7d3f")
check("so does an accent", saved("seed") == "#3c7d3f")
pick("Waves")
check("and a wallpaper", saved("wallpaper") == "waves")
shot("s2-look-dark")
pick("Light")
QTest.keyClick(win, Qt.Key.Key_Escape)
wait(700)
check("back goes back", step() == "wifi")
button("Next")
button("Next")

arrived("then getting around", "navigation")
shot("s3-navigation")
for name, want in (("Phone", ("off", "auto")), ("Tablet", ("on", "full")), ("Desktop", ("on", "float")), ("Automatic", ("auto", "auto"))):
    pick(name, 500)
    check(f"{name} is stored", (saved("desktop"), saved("windowMode")) == want)
button("Next")

arrived("then the lock", "lock")
shot("s4-lock")
check("which can be skipped", find_low("Skip") is not None)
pick("PIN", 900)
shot("s4-lock-pin")
p = win.activeFocusItem().mapToScene(win.activeFocusItem().boundingRect().bottomLeft())
check("the PIN field stays above the keyboard", get("keyboardHeight") > 100 and p.y() <= H - get("keyboardHeight"))
for pin in ("2468", "2468"):
    typed(pin)
    QTest.keyClick(win, Qt.Key.Key_Return)
    wait(500)
wait(900)
check("a PIN can be set", lock.property("method") == "pin")
check("and is not stored as typed", not any(b"2468" in f.read_bytes() for f in Path(state.name).glob("*.json")))
qapp.inputMethod().hide()
wait(400)
shot("s4-lock-on")
call("lock")
check("locking covers the setup", get("locked"))
shot("s4-locked")
swipe(W / 2, H * 0.8, W / 2, H * 0.2)
check("and a swipe does not get past it", get("locked"))
QTest.keyClick(win, Qt.Key.Key_Escape)
for d in "2468":
    QTest.keyClick(win, d)
QTest.keyClick(win, Qt.Key.Key_Return)
wait(1200)
check("the PIN returns to the same step", not get("locked") and step() == "lock")
button("Next")

arrived("the last step", "done")
shot("s5-done")
check("is still not remembered as finished", saved("setupDone") is False)
button("Finish", 1200)
check("finishing ends and unloads it", setup() is None and saved("setupDone") is True)
shot("s6-home")
call("settleDrawer", True, False)
check("the home screen works", get("drawer") == 1)
call("goHome")

# Again, from Settings: a lock that is on stays on unless its PIN is given.
call("openById", "settings")
backend.set("setupDone", False)
wait(900)
check("it can be run again", step() == "welcome" and get("activeWid") == -1)
for _ in range(4):
    button({"welcome": "Start"}.get(step(), "Next"))
check("the lock step knows the lock is on", step() == "lock" and find_low("Next") is not None)
pick("Swipe", 900)
check("turning it off asks for the PIN", lock.property("method") == "pin" and find("Current PIN", setup()) is not None)
typed("1111")
QTest.keyClick(win, Qt.Key.Key_Return)
wait(1200)
check("a wrong one changes nothing", lock.property("method") == "pin")
finish()
