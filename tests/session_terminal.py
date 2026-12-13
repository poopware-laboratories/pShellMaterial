"""The Terminal app in the real session: typing, Ctrl, extra keys, tabs and its settings.

    python3 tests/session_terminal.py OUT_DIR
"""
import os
import shutil
import sys
from pathlib import Path

real = os.environ.get("REAL_HOME") or os.environ["HOME"]      # the session test has a home of its own
os.environ["REAL_HOME"] = real
from session_ui import *

term = Path(real) / ".local/share/applications/poopterm.desktop"
if not term.exists():
    sys.exit("Install the terminal first: python3 -m pshellmaterial.terminal install")
shutil.copy(term, apps_dir)
swipe(W / 2, H - 200, W / 2, 200)
wait(3000)
app = backend.app("poopterm")
check("it is called Terminal", app and app["name"] == "Terminal")
marks = Path(home) / "marks"


def root():
    f = get("activeFrame")
    return next((c for c in _all(f) if c.property("takesTabs")), None) if f else None


def _all(item):
    for c in item.childItems():
        yield c
        yield from _all(c)


def named(text):
    """Centre of the visible thing with this accessible name or text."""
    from PySide6.QtCore import QPointF
    for c in reversed(list(_all(win.contentItem()))):
        if c.isVisible() and c.width() and text in (c.property("text"), c.property("icon")):
            p = c.mapToScene(QPointF(c.width() / 2, c.height() / 2))
            return p.x(), p.y()
    return None


def press(text, after=500):
    at = named(text)
    check(f"'{text}' is there", at is not None)
    if at:
        tap(*at, after)


def text(s):
    """What the on-screen keyboard does: hand finished text to the app in focus."""
    from PySide6.QtGui import QInputMethodEvent
    e = QInputMethodEvent()
    e.setCommitString(s)
    qapp.sendEvent(win.activeFocusItem(), e)
    wait(150)


def run(cmd):
    text(cmd)
    QTest.keyClick(win, Qt.Key.Key_Return)
    wait(900)


def said():
    return marks.read_text() if marks.exists() else ""


call("openById", "poopterm")
check("it opens", until(lambda: root() is not None and root().property("drawn"), 30))
wait(2500)
shot("40-terminal")
if not qapp.inputMethod().isVisible():
    tap(W / 2, H * 0.3, 1500)
check("the keyboard opens", qapp.inputMethod().isVisible())
run(f"echo plain é ç >> {marks}")
check("typing works, accents too", until(lambda: "plain é ç" in said(), 5))
run("seq 60")
wait(500)
shot("41-typed")
run(f"sleep 30; echo slept >> {marks}")
press("Ctrl")
shot("42-ctrl")
k = get("keyboardHeight") - 24
tap(W * 0.36, H - 24 - k * 0.36, 800)       # the C key
check("Ctrl goes out after one key", root().property("ctrl") is False)
run(f"echo after-ctrl-c >> {marks}")
check("Ctrl and C stops a program", until(lambda: "after-ctrl-c" in said(), 5) and "slept" not in said())
run("clear")
text(f"echo xy >> {marks}")
for _ in range(len(f"y >> {marks}")):
    press("←", 60) if _ == 0 else tap(*named("←"), 60)
text("Z")
QTest.keyClick(win, Qt.Key.Key_Return)
wait(900)
check("arrows move the cursor", until(lambda: "xZy" in said(), 5))
text(f"echo a")
row = named("←")[1]
swipe(W * 0.9, row, W * 0.1, row)
press("|", 200)
run(f"cat >> {marks}")
check("the symbol keys type", until(lambda: "a\n" in said(), 5))
press("add", 4000)
check("a second tab opens in the same window", root().property("nextTab") == 2 and get("windowCount") == 1)
run(f"echo tab-two >> {marks}")
check("and typing goes to it", until(lambda: "tab-two" in said(), 5))
shot("43-tabs")
press("tune")
shot("44-options")
press("Larger text", 1200)
shot("45-larger")
press("close", 2500)
shot("46-closed")
run(f"echo back-in-one >> {marks}")
check("closing it goes back to the first", until(lambda: "back-in-one" in said(), 5))
backend.set("dark", True)
wait(2500)
shot("47-dark-live")
check("an open terminal turns dark too", win.grabWindow().pixelColor(int(W * 0.9), int(H * 0.45)).lightness() < 60)
press("add", 4000)
run("ls --color=always /")
shot("48-dark")
run("exit")
run("exit")
check("the window closes with its last tab", until(lambda: get("windowCount") == 0, 8))
finish()
