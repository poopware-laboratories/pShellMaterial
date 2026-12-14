"""Lock, buttons, calls, messages, keyboard, island and their settings.

    python3 tests/drive_phone.py OUTPUT_DIR
"""
from ui import *
from PySide6.QtCore import QUrl
from PySide6.QtCore import QEvent
from PySide6.QtGui import QImage, QKeyEvent

ctx = engine.rootContext()
lock, tel, music, power = (ctx.contextProperty(n) for n in ("Lock", "Tel", "Media", "Power"))
Key = Qt.Key
QTest.qWaitForWindowExposed(win)
wait(900)


def press(key, hold=0):
    # QTest's own keys print a warning for the power button.
    qapp.sendEvent(win, QKeyEvent(QEvent.Type.KeyPress, key, Qt.KeyboardModifier.NoModifier))
    wait(hold or 30)
    qapp.sendEvent(win, QKeyEvent(QEvent.Type.KeyRelease, key, Qt.KeyboardModifier.NoModifier))
    wait(500)


def setting(**kw):
    for k, v in kw.items():
        backend.set(k, v)
    wait(350)


def open_app(name):
    call("openById", name)
    wait(500)


# --- lock
swipe(W / 2, H - 200, W / 2, 200)
check("without a PIN a swipe unlocks", not get("locked"))
saved = []
lock.saved.connect(saved.append)
lock.change("", "pin", "2468")
wait(900)
check("a PIN can be set", lock.property("method") == "pin" and saved == [""])
check("the PIN is not stored", "2468" not in Path(state.name, "lock.json").read_text())
press(Key.Key_PowerOff)
check("the power button turns the screen off", not power.property("screenOn"))
check("and locks", get("locked"))
press(Key.Key_PowerOff)
check("and on again", power.property("screenOn"))
shot("30-locked")
swipe(W / 2, H - 200, W / 2, 200)
check("a swipe no longer unlocks", get("locked"))
for d in "1111":
    tap_on(d, 120)
shot("31-pin")
tap_on("Unlock", 900)
check("a wrong PIN stays locked", get("locked"))
shot("32-wrong")
swipe(6, H / 2, W / 2, H / 2)
swipe(W / 2, 4, W / 2, H * 0.7)
check("no shade, back or apps while locked", get("locked") and get("activeWid") == -1 and get("shadeProgress") == 0)
swipe(W / 2, H - 200, W / 2, 200)
for d in "2468":
    tap_on(d, 120)
tap_on("Unlock", 900)
check("the right PIN unlocks", not get("locked"))
shot("33-unlocked")

# --- buttons
press(Key.Key_VolumeUp)
check("volume up", power.property("volume") > 0.5)
shot("34-volume")
press(Key.Key_PowerOff, 800)
check("holding power keeps the screen on", power.property("screenOn") and not get("locked"))
shot("35-power-menu")
tap_on("Lock", 800)
check("Lock in the power menu locks", get("locked"))

# --- calls
tel.pretend("+351 912 345 678", "")
wait(900)
shot("36-incoming-locked")
tap_on("call", 900)
check("a call can be answered while locked", tel.property("call").get("state") == "active")
check("answering does not unlock", get("locked"))
wait(1300)
shot("37-call")
tap_on("call_end", 1800)
check("a call that was answered is not missed", not any(c["kind"] == "missed" for c in tel.property("calls")))
check("hanging up ends it", tel.property("call").get("state") in (None, "ended"))
shot("38-after-call")
front()
for d in "2468":
    QTest.keyClick(win, d)
    wait(60)
press(Key.Key_Return)
wait(700)
check("the PIN works from a hardware keyboard", not get("locked"))

# --- phone and messages
open_app("phone")
for d in "912":
    tap_on(d, 120)
shot("39-dialler")
tap_on("person_add")
shot("40-new-contact")
tel.saveContact(0, "Ana", "912 345 678")
wait(300)
check("country codes match the contact", tel.nameOf("+351912345678") == "Ana")
open_app("messages")
tel.pretend("+351912345678", "<b>Olá!</b> Jantar às 8?")
tel.pretend("912345678", "Responde quando puderes")
wait(600)
check("both number forms are one conversation", len(tel.property("threads")) == 1)
shot("41-threads")
wait(4500)                                  # the pop-up covers the list
tap_on("Ana")
tap_on("Text message", 1200)
check("tapping a text field opens the keyboard", get("keyboardHeight") > 150)
shot("42-keyboard-glass")
e = QPoint(int(W * 0.25), int(H - 24 - (get("keyboardHeight") - 24) * 0.87))
QTest.mousePress(win, L, Qt.KeyboardModifier.NoModifier, e)
QTest.qWait(1100)
shot("42b-long-press")
QTest.mouseRelease(win, L, Qt.KeyboardModifier.NoModifier, e)
wait(400)
tap_on("q", 300)
shot("43-typed")
tap_on("send", 600)
check("a message is sent", any(m["sent"] for m in tel.thread("912345678")))
check("holding a top row letter types its digit", any(m["sent"] and m["body"].startswith("3") for m in tel.thread("912345678")))
shot("44-sent")
setting(kbdBack="solid")
shot("45-keyboard-solid")
pic = Path(state.name, "pic.png")
img = QImage(400, 300, QImage.Format.Format_RGB32)
for y in range(300):
    for x in range(400):
        img.setPixel(x, y, (x * 255 // 400) << 16 | (y * 255 // 300) << 8 | 160)
img.save(str(pic))
setting(kbdBack="picture", kbdPicture=pic.as_uri(), kbdOpacity=0.3)
wait(600)
shot("46-keyboard-picture")
setting(kbdBack="glass", kbdOpacity=0.6)
call("goHome")
check("the keyboard closes with the app", get("keyboardHeight") == 0)

# --- drawer search: live glass over the shell
swipe(W / 2, H * 0.6, W / 2, H * 0.2)
shot("47-drawer")

call("goHome")
# --- island
music.pretend({"title": "Midnight City", "artist": "M83", "art": "", "playing": True, "app": "x"})
for name, cut in {"none": {"cutout": "none"}, "centre": {"cutout": "hole", "cutX": 0.5, "cutY": 10, "cutW": 24, "cutH": 24},
                  "right": {"cutout": "hole", "cutX": 0.92, "cutY": 10, "cutW": 24, "cutH": 24},
                  "left": {"cutout": "hole", "cutX": 0.08, "cutY": 10, "cutW": 24, "cutH": 24},
                  "notch": {"cutout": "notch", "cutX": 0.5, "cutY": 0, "cutW": 160, "cutH": 30}}.items():
    setting(**cut)
    wait(600)
    check(f"status icons stay clear of the island: {name}", get("statusFits"))
    shot(f"48-{name}")
tap(W / 2, 12, 900)
check("a wide notch opens when touched", find("Midnight City") is not None)
tap(W / 2, H / 2, 700)
setting(cutout="hole", cutX=0.5, cutY=10, cutW=24, cutH=24)
wait(500)
tap(W / 2, 22, 900)
shot("49-island-open")
check("the island opens", find("Midnight City") is not None)
tap_on("pause", 400)
tap(W / 2, H / 2, 700)
check("a tap outside closes it without touching home", get("activeWid") == -1)
import time as clock
backend.setActivity("timer", {"end": int(clock.time() * 1000) + 125000})
wait(1400)
shot("50-island-timer")
setting(island=False)
shot("51-island-off")
backend.setActivity("timer", {})
music.pretend({})
setting(island=True, cutout="none")

# --- settings pages
open_app("settings")
for i, page in enumerate(("Lock screen", "Users", "Keyboard", "Terminal", "Android apps", "About this " + backend.property("deviceModel"))):
    call("goHome")
    open_app("settings")
    for _ in range(8):
        if find(page):
            break
        swipe(W / 2, H * 0.75, W / 2, H * 0.45, after=500)
    tap_on(page, 900)
    shot(f"6{i}-{page.split()[0].lower()}")
    swipe(6, H / 2, W / 2, H / 2)
for i, w in enumerate(("waves", "dunes", "orbit", "petals", "sunrise")):
    call("goHome")
    setting(wallpaper=w)
    shot(f"7{i}-{w}")
for i, w in enumerate(("earthrise", "arctic-fox", "canyon")):
    backend.useImage(QUrl.fromLocalFile(str(ROOT / "qml" / "Wallpapers" / f"{w}.jpg")))
    wait(1200)
    shot(f"75-{w}")
    check(f"{w} is kept by name", backend.cfg["wallpaper"] == f"picture:{w}")
    check(f"text on {w} is readable", backend.cfg["wallpaperInk"] == ("dark" if w == "arctic-fox" else "light"))
    if w == "canyon":
        call("lock")
        wait(900)
        shot("76-lock-picture")
        backend.property("cfg")
        swipe(W / 2, H * 0.8, W / 2, H * 0.2)
        shot("77-after")
setting(effects="reduced")
check("effects can be turned off", backend.property("fx") is False)
swipe(W / 2, 4, W / 2, H * 0.7)
shot("80-shade-plain")
setting(effects="full")
shot("81-shade-blur")
finish()
