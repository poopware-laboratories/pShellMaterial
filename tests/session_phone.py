"""The phone parts in the real Wayland session, against pretend system services.

    python3 tests/session_phone.py OUT_DIR
"""
import os
import subprocess
import sys
from pathlib import Path

if "SESSION_HOME" in os.environ:
    os.environ["DBUS_SYSTEM_BUS_ADDRESS"] = os.environ["DBUS_SESSION_BUS_ADDRESS"]
    heard_file = Path(os.environ["SESSION_HOME"]) / "heard"
    fakes = subprocess.Popen(["/usr/bin/python3", str(Path(__file__).with_name("fakes.py"))], stdin=subprocess.PIPE, stdout=heard_file.open("w"), text=True)
    import time
    while "ready" not in heard_file.read_text():
        assert fakes.poll() is None
        time.sleep(0.1)
from session_ui import *
from PySide6.QtCore import QEvent
from PySide6.QtGui import QKeyEvent
from pshellmaterial import brand

ctx = engine.rootContext()
lock, tel, music, power = (ctx.contextProperty(n) for n in ("Lock", "Tel", "Media", "Power"))


def tell(line):
    fakes.stdin.write(line + "\n")
    fakes.stdin.flush()


def heard(text, n=1):
    return until(lambda: heard_file.read_text().count(text) >= n, 6)


def app_active(name):
    item = find(win.contentItem(), f"surface-{brand.ID}.{name}")
    assert item, "the app has no window"
    return item.parentItem().property("active")


def press(key, hold=30):
    qapp.sendEvent(win, QKeyEvent(QEvent.Type.KeyPress, key, N))
    wait(hold)
    qapp.sendEvent(win, QKeyEvent(QEvent.Type.KeyRelease, key, N))
    wait(600)


def digits(pin):
    for d in pin:
        QTest.keyClick(win, d)
        wait(40)
    QTest.keyClick(win, Qt.Key.Key_Return)
    wait(1200)


swipe(W / 2, H - 200, W / 2, 200)
check("swipe unlocks while there is no PIN", not get("locked"))
check("a message from before the start is picked up", until(lambda: tel.property("threads"), 8))
check("and removed from the SIM", heard("sms deleted"))
saved = []
lock.saved.connect(saved.append)
lock.change("", "pin", "2468")
check("PIN set", until(lambda: saved == [""], 5))
lock.enroll("right-index-finger")
check("enrolling starts", heard("finger enroll right-index-finger"))
done = []
lock.enrolled.connect(lambda p, d, h: done.append((round(p, 2), d)))
for c in ("stage", "stage", "enrolled"):
    tell(c)
    wait(200)
check(f"enrolling reports progress: {done}", done == [(0.33, False), (0.67, False), (1.0, True)])
check("one finger is known", until(lambda: lock.property("fingers") == 1, 5))
press(Qt.Key.Key_PowerOff)
check("the power button locks", get("locked") and not power.property("screenOn"))
check("no finger works before the first PIN", not lock.property("fingerReady"))
press(Qt.Key.Key_PowerOff)
swipe(W / 2, H - 200, W / 2, 200)
shot("10-pin")
digits("2468")
check("the PIN unlocks", not get("locked"))
press(Qt.Key.Key_PowerOff)
check("now the reader listens", heard("finger verify"))
tell("no-match")
wait(700)
check("a wrong finger stays locked", get("locked"))
check("and the reader listens again", heard("finger verify", 2))
tell("match")
check("the right finger unlocks and wakes", until(lambda: not get("locked") and power.property("screenOn"), 5))
n = heard_file.read_text().count("finger verify")
press(Qt.Key.Key_PowerOff)
for i in range(5):
    check(f"miss {i + 1} heard", heard("finger verify", n + 1 + i))
    tell("no-match")
    wait(500)
check("five misses ask for the PIN", not lock.property("fingerReady") and get("locked"))
tell("match")
wait(600)
check("then even a match does nothing", get("locked"))

# --- an app may not take the keyboard while locked
press(Qt.Key.Key_PowerOff)
call("openById", "notes")
wait(4000)
shot("11-locked-with-app")
check("an app opened behind the lock stays behind it", get("locked") and not app_active("notes"))
swipe(W / 2, H - 200, W / 2, 200)
digits("2468")
check("unlocking shows it", not get("locked") and app_active("notes"))

# --- calls and messages
tell("ring +351912345678")
check("a ringing phone shows the call", until(lambda: tel.property("call").get("state") == "incoming", 5))
check("and rings", heard("feedback phone-incoming-call"))
wait(700)
shot("12-call")
tel.answer()
check("answering reaches the modem", heard("call accept") and until(lambda: tel.property("call").get("state") == "active", 5))
check("the ringing stops", heard("feedback end"))
tel.tone("5")
check("tones reach the modem", heard("call tone 5"))
tel.hangUp()
check("hanging up reaches the modem", heard("call hangup"))
wait(2000)
tell("ring +351912345678")
until(lambda: tel.property("call").get("state") == "incoming", 5)
tell("caller-gone")
check("an unanswered call is missed, with a notification", until(lambda: tel.property("calls") and tel.property("calls")[0]["kind"] == "missed", 5) and until(lambda: get("headsUpShown"), 5))
wait(1600)
tel.dial("912 345 678")
check("dialling reaches the modem", heard("call start 912345678") and until(lambda: tel.property("call").get("state") == "active", 5))
tel.hangUp()
wait(1800)
tell("sms +351912345678 Olá, <b>tudo bem</b>?")
check("a message arrives", until(lambda: tel.thread("912345678"), 5))
call("openById", "messages")
check("the Messages app runs as its own process", until(lambda: get("activeFrame").property("appId") == "messages" and get("activeFrame").property("drawn"), 10))
wait(1500)
shot("13-messages")
until(lambda: not get("headsUpShown"), 8)
wait(600)
tap(W / 2, 130, 1500)
shot("14-thread")
check("reading in the app clears the count here too", until(lambda: tel.property("threads")[0]["unread"] == 0, 5))
tel.send("912345678", "Tudo!")
check("sending reaches the modem", heard("sms sent 912345678 Tudo!"))
check("and is marked sent", until(lambda: tel.thread("912345678")[-1]["state"] == "sent", 5))

# --- media, power
tell("play")
check("the player is found", until(lambda: music.property("now").get("title") == "Test song", 5))
check("no remote picture is fetched", music.property("now")["art"] == "")
call("goHome")
wait(1200)
shot("15-island")
music.act("PlayPause")
check("pausing reaches the player", heard("media Paused") and until(lambda: not music.property("now")["playing"], 5))
press(Qt.Key.Key_PowerOff, 800)
shot("16-power-menu")
power.act("Suspend")
check("sleep reaches logind", heard("power suspend"))
backend.set("sleepAfter", 2)
power.setBusy(True)
power.setScreen(False)
wait(4000)
check("the device stays awake while something goes on", not power.property("screenOn") and heard_file.read_text().count("power suspend") == 1)
power.setBusy(False)
check("a dark screen puts the device to sleep", heard("power suspend", 2))
power.setScreen(True)
backend.set("sleepAfter", 0)
power.act("PowerOff")
check("power off reaches logind", heard("power off"))
fakes.stdin.close()
finish()
