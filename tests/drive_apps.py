"""Gallery, Files and Calendar, by touch.

    python3 tests/drive_apps.py OUT_DIR          SIZE=1280x800 for a tablet"""
import json
import os
import tempfile
import time
from datetime import date, datetime, timedelta
from pathlib import Path

home = tempfile.TemporaryDirectory()
os.environ["HOME"] = home.name
from ui import *
from PySide6.QtGui import QColor, QImage, QLinearGradient, QPainter

folder = Path(home.name) / "Pictures"
folder.mkdir()
for i in range(14):
    img = QImage(900, 600 if i % 3 else 1200, QImage.Format.Format_RGB32)
    g = QLinearGradient(0, 0, 900, 900)
    g.setColorAt(0, QColor.fromHsv(i * 25, 160, 230))
    g.setColorAt(1, QColor.fromHsv((i * 25 + 60) % 360, 200, 120))
    paint = QPainter(img)
    paint.fillRect(img.rect(), g)
    paint.end()
    img.save(str(folder / f"{i:02}.jpg"))
    at = time.time() - i * 5 * 86400
    os.utime(folder / f"{i:02}.jpg", (at, at))


def app(**has):
    """The item on screen whose properties include all of these names, or this value."""
    def walk(item):
        names = item.metaObject()
        if all(names.indexOfProperty(n) >= 0 and (v is ... or item.property(n) == v) for n, v in has.items()):
            return item
        return next((x for x in map(walk, item.childItems()) if x), None)
    return walk(win.contentItem())


backend.set("lockOnStart", False)
backend.set("windowMode", "full")
wait(1500)
if get("locked"):
    swipe(W / 2, H * 0.7, W / 2, H * 0.1)
check("the shell is unlocked", not get("locked"))

call("openById", "gallery")
wait(1500)
g = app(pictures=..., across=...)
check("the gallery finds the pictures", len(g.property("pictures")) == 14)
shot("60-gallery")
tap(40, get("barHeight") + 64 + 48 + 40, 1200)
check("a tap opens the newest picture", g.property("current") == 0)
shot("61-picture")
swipe(W * 0.8, H / 2, W * 0.2, H / 2)
check("a swipe shows the next one", g.property("current") == 1)
tap_on("Delete")
check("deleting asks first", (folder / "01.jpg").exists())
before = backend.cfg["wallpaper"]
tap_on("Use as wallpaper", 900)
check("a picture becomes the wallpaper", backend.cfg["wallpaper"] != before and backend.cfg["wallpaper"].endswith("01.jpg"))
tap(W / 2, H / 2, 900)
shot("62-bars-hidden")
check("a tap hides the buttons", find("Use as wallpaper") is None)
tap(W / 2, H / 2, 900)
g.back()
wait()
check("back returns to all pictures", g.property("current") == -1)
call("goHome")
wait(900)

for name in ("Downloads", "Documents"):
    (Path(home.name) / name).mkdir(exist_ok=True)
(Path(home.name) / "Downloads/list.txt").write_text("milk")
call("openById", "files")
wait(1200)
f = app(trail=..., carried=...)
if any(not p["path"].startswith(home.name) for p in backend.places() if not p["path"].startswith(("/media", "/run/media"))):
    raise SystemExit("Files would work outside the test's own folder")
check("files starts with the places", find("Pictures") is not None and find("This device") is not None)
shot("68-places")
tap_on("Downloads", 700)
x, y = find("list.txt")
swipe(x, y, x, y, steps=2, hold=1000)
check("holding a file picks it", f.property("count") == 1)
shot("69-picked")
tap_on("content_copy", 500)
f.back()
wait()
tap_on("Documents", 700)
tap_on("Copy here", 900)
check("a file is copied", (Path(home.name) / "Documents/list.txt").read_text() == "milk" and (Path(home.name) / "Downloads/list.txt").exists())
check("and the list shows it", find("list.txt") is not None)
tap_on("create_new_folder", 700)
app(hint="Name").setProperty("text", "Old")
shot("70-new-folder")
tap_on("Create", 700)
check("a folder is made", (Path(home.name) / "Documents/Old").is_dir() and find("Old") is not None)
f.back()
wait()
tap_on("Pictures", 900)
tap_on("grid_view", 1500)
check("the keyboard is gone", not f.property("activeFocus") or not app(hint="Name").property("input").property("activeFocus"))
shot("71-grid")
f.back()
wait()
check("back returns to the places", f.property("folder") == "")
call("goHome")
wait(900)

call("openById", "calendar")
wait(1200)
c = app(picked=..., agenda=...)
shot("63-calendar")
check("today is picked", c.property("picked") == date.today().isoformat())
tap_on("add", 900)
shot("64-new-event")
check("a new event asks for its name", c.property("editing"))
title = app(hint="What is it?")
title.setProperty("text", "Dentist")
tap_on("Every week", 400)
tap_on("Save", 900)
saved = json.loads(backend.load("calendar"))
check("the event is saved", len(saved) == 1 and saved[0]["title"] == "Dentist" and saved[0]["repeat"] == "week")
check("and listed on its day", find("Dentist") is not None)
shot("65-event")
shown = c.property("shown")
y = get("barHeight") + 64 + 160
swipe(W * 0.45, y, W * 0.08, y)
check("a sideways swipe turns the month", c.property("shown") != shown)
check("repeats reach the next month", any(e["title"] == "Dentist" for e in backend.events(backend.load("calendar"), (date.today() + timedelta(28)).isoformat(), (date.today() + timedelta(28)).isoformat())))
shot("66-next-month")
now = datetime.now() + timedelta(minutes=10)
if now.date() == date.today():
    saved[0].update(date=date.today().isoformat(), time=now.strftime("%H:%M"), remind=10)
    backend.save("calendar", json.dumps(saved))
    backend._reminded = datetime.now() - timedelta(minutes=2)
    backend._remind()
    wait(700)
    check("the shell reminds", get("headsUpShown"))
    shot("67-reminder")
x, y = find("arrow_back")
tap(x - 48, y, 500)                          # today
tap_on("Dentist", 700)
tap_on("delete", 700)
check("events can be deleted", json.loads(backend.load("calendar")) == [])
finish()
