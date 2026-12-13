"""Starts the real Wayland session (Linux) in its own home and bus, for the session tests."""
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
wanted = sys.argv[2:]
if "SESSION_HOME" not in os.environ:
    # Settings services read HOME when the bus starts them, so set it up first.
    with tempfile.TemporaryDirectory(dir=os.environ.get("SESSION_DIR"), ignore_cleanup_errors=True) as d:
        runtime = Path(d) / "run"
        runtime.mkdir(mode=0o700)
        env = dict(os.environ, SESSION_HOME=d, HOME=d, XDG_CONFIG_HOME=d + "/.config", XDG_DATA_HOME=d + "/.local/share", XDG_RUNTIME_DIR=str(runtime))
        sys.exit(subprocess.call(["dbus-run-session", "xvfb-run", "-a", "-s", "-screen 0 500x1000x24", sys.executable, *sys.argv], env=env))
home = os.environ["SESSION_HOME"]

apps_dir = Path(home) / ".local/share/applications"
apps_dir.mkdir(parents=True)
(apps_dir / "testclient.desktop").write_text(f"[Desktop Entry]\nType=Application\nName=Test client\nExec={sys.executable} {ROOT}/tests/client.py\n")

(apps_dir / "testgtk4.desktop").write_text(f"[Desktop Entry]\nType=Application\nName=GTK client\nExec=/usr/bin/python3 {ROOT}/tests/client_gtk4.py {home}/typed\n")

# A pretend modem, since test machines have none.
fake = Path(home) / "bin"
fake.mkdir()
(fake / "mmcli").write_text("""#!/bin/sh
echo '{"modem":{"generic":{"state":"connected","access-technologies":["5gnr","lte"],"signal-quality":{"recent":"yes","value":"90"},"manufacturer":"Test","model":"Modem","revision":"1","own-numbers":[],"ports":["wwan0 (net)"],"equipment-identifier":"000000000000000"},"3gpp":{"imei":"000000000000000","operator-name":"Test Mobile"}}}'
""")
(fake / "mmcli").chmod(0o755)
os.environ["PATH"] = f"{fake}:{os.environ['PATH']}"

from PySide6.QtCore import QEventLoop, QPoint, Qt, QTimer
from PySide6.QtTest import QTest

from pshellmaterial.__main__ import close, make, p

log = out / "session.log"
os.dup2(os.open(log, os.O_CREAT | os.O_TRUNC | os.O_WRONLY), 2)
qapp, engine, backend = make(p.parse_args(["--session", "--scale", "1", "--state", home + "/state", *([] if os.environ.get("SETUP") else ["--skip-setup"])]))
failures = []
backend.set("kbdAuto", False)      # virtual machines have a "real" keyboard


def wait(ms):
    loop = QEventLoop()        # a real loop, as the compositor only sends to apps when it goes idle
    QTimer.singleShot(int(ms), loop.quit)
    loop.exec()


def until(test, seconds=20):
    end = time.monotonic() + seconds
    while time.monotonic() < end and not test():
        wait(100)
    return bool(test())


def check(what, ok):
    print("ok  " if ok else "FAIL", what, flush=True)
    if not ok:
        failures.append(what)


def find(item, name):
    if item.objectName() == name:
        return item
    return next((r for c in item.childItems() if (r := find(c, name))), None)


wait(1500)
windows = [w for w in qapp.allWindows() if w.isVisible()]
check("the compositor opens its window", bool(windows))
if not windows:
    print(log.read_text()[-3000:])
    os._exit(1)
win = windows[0]
shell = find(win.contentItem(), "shell")
win.requestActivate()      # no window manager here to do it
wait(500)
check("the window has focus", win.isActive())
W, H = win.width(), win.height()
L, N = Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier


def get(name):
    return shell.property(name)


def shot(name):
    win.grabWindow().save(str(out / f"{name}.png"))


def call(name, *a):
    from PySide6.QtCore import Q_ARG, QMetaObject
    QMetaObject.invokeMethod(shell, name, *[Q_ARG("QVariant", x) for x in a])


def swipe(x0, y0, x1, y1, hold=0):
    QTest.mousePress(win, L, N, QPoint(int(x0), int(y0)))
    for i in range(1, 13):
        QTest.mouseMove(win, QPoint(int(x0 + (x1 - x0) * i / 12), int(y0 + (y1 - y0) * i / 12)))
        wait(14)
    wait(hold)
    QTest.mouseRelease(win, L, N, QPoint(int(x1), int(y1)))
    wait(900)


def tap(x, y, after=900):
    QTest.mouseClick(win, L, N, QPoint(int(x), int(y)))
    wait(after)


def finish():
    print("--- log")
    print(*sorted(set(log.read_text().splitlines()))[:40], sep="\n")
    print("FAILED" if failures else "all passed", failures or "", flush=True)
    os._exit(bool(failures))
