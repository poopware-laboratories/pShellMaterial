"""Mouse gestures, screenshots and checks for tests that drive the preview."""
import os
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from PySide6.QtCore import QPoint, Qt
from PySide6.QtTest import QTest

from pshellmaterial.__main__ import close, make, p

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
failures = []
# Qt logs from its render thread too, where a Python handler would deadlock: log to a file.
log = out / "qt.log"
os.environ["QT_LOGGING_TO_CONSOLE"] = "1"
os.dup2(os.open(log, os.O_CREAT | os.O_TRUNC | os.O_WRONLY), 2)
state = tempfile.TemporaryDirectory()
qapp, engine, backend = make(p.parse_args(["--state", state.name, "--size", os.environ.get("SIZE", "412x892"), *([] if os.environ.get("SETUP") else ["--skip-setup"])]))
win = engine.rootObjects()[0]
shell = win.findChild(object, "shell")
W, H = win.width(), win.height()
L = Qt.MouseButton.LeftButton


def wait(ms=650):
    end = time.monotonic() + ms / 1000
    while time.monotonic() < end:
        qapp.processEvents()
        time.sleep(0.004)      # qWait keeps Python's lock, which would stall worker threads


def front():
    """Typing only reaches the window in front, and someone may be using the computer."""
    if not win.isActive():
        win.raise_()
        win.requestActivate()
        wait(400)


def shot(name):
    win.grabWindow().save(str(out / f"{name}.png"))


def tap(x, y, ms=650):
    QTest.mouseClick(win, L, Qt.KeyboardModifier.NoModifier, QPoint(int(x), int(y)))
    wait(ms)


def swipe(x0, y0, x1, y1, steps=12, hold=0, mid=None, after=700):
    QTest.mousePress(win, L, Qt.KeyboardModifier.NoModifier, QPoint(int(x0), int(y0)))
    for i in range(1, steps + 1):
        QTest.mouseMove(win, QPoint(int(x0 + (x1 - x0) * i / steps), int(y0 + (y1 - y0) * i / steps)))
        QTest.qWait(12)
    if mid:
        shot(mid)
    if hold:
        QTest.qWait(hold)
    QTest.mouseRelease(win, L, Qt.KeyboardModifier.NoModifier, QPoint(int(x1), int(y1)))
    wait(after)


def carry(x0, y0, *stops, after=700):
    """Hold an icon, then take it along `stops`: (x, y, ms to stay there)."""
    QTest.mousePress(win, L, Qt.KeyboardModifier.NoModifier, QPoint(int(x0), int(y0)))
    wait(1000)
    for x, y, stay in stops:
        for i in range(1, 9):
            QTest.mouseMove(win, QPoint(int(x0 + (x - x0) * i / 8), int(y0 + (y - y0) * i / 8)))
            wait(16)
        x0, y0 = x, y
        wait(stay)
    QTest.mouseRelease(win, L, Qt.KeyboardModifier.NoModifier, QPoint(int(x0), int(y0)))
    wait(after)


def get(name):
    return shell.property(name)


def check(what, ok):
    print("ok  " if ok else "FAIL", what)
    if not ok:
        failures.append(what)


def finish():
    noise = ("propertyCache.append: Member contentWidth of the object PopupList", "Hunspell dictionary is missing", "Populating font family aliases")      # inside Qt's own keyboard
    text = [x for x in log.read_text().splitlines() if x.strip() and not any(n in x for n in noise)]
    check("no QML warnings", not text)
    print("\n".join(text[:20]))
    print("FAILED: " + str(failures) if failures else "all passed")
    win.close()
    close(engine)
    sys.exit(bool(failures))


def call(name, *a):
    from PySide6.QtCore import Q_ARG, QMetaObject
    QMetaObject.invokeMethod(shell, name, *[Q_ARG("QVariant", x) for x in a])
    wait()


def find(text, inside=None):
    """Centre of the visible item showing or named `text`, the topmost one."""
    from PySide6.QtCore import QPointF
    from PySide6.QtQuick import QQuickItem
    hits = []

    def walk(item, seen):
        if not item.isVisible() or item.opacity() < 0.5:
            return
        if item.property("text") == text or item.property("title") == text or item.property("icon") == text or item.property("name") == text:
            p = item.mapToScene(QPointF(item.width() / 2, item.height() / 2))
            if item.width() and 0 <= p.x() <= W and 0 <= p.y() <= H - 55:
                hits.append(p)
        for c in item.childItems():
            walk(c, seen)
    walk(inside or win.contentItem(), 0)
    return (hits[-1].x(), hits[-1].y()) if hits else None


def tap_on(text, ms=500):
    front()
    at = find(text)
    check(f"'{text}' is on screen", at is not None)
    if at:
        tap(*at, ms)
