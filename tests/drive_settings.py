"""Exercise the one-shot requests made by the Rust tablet overview."""
import os
import tempfile

os.environ.update(QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software", PSHELLMATERIAL_GPU="software")
from PySide6.QtQuick import QQuickItem
from pshellmaterial.__main__ import p, make, close


def children(item):
    yield item
    for child in item.childItems():
        yield from children(child)


def main():
    with tempfile.TemporaryDirectory() as state:
        app, engine, backend = make(p.parse_args(["--app", "settings", "--state", state]))
        win = engine.rootObjects()[0]
        win.resize(1280, 748)
        def frame():
            for _ in range(5):
                app.processEvents()
            assert not win.grabWindow().isNull()
        frame()
        root = next(i for i in children(win.contentItem()) if i.property("page") == "")
        for name in ("Network Display Notifications Colour Home Icons StatusBar QuickSettings "
                     "Security Users Keys Gestures Language Terminal Android About Search").split():
            backend.set("settingsPage", name)
            frame()
            assert root.property("page") == ("" if name == "Search" else name), name
            assert not backend.cfg["settingsPage"]
            if name != "Search":
                assert any(i.property("source") and str(i.property("source")).find(name+".qml") >= 0
                           and i.childItems() for i in children(root)), name
        win.resize(360, 800)
        frame()
        # Let workers started by the hardware pages finish before tearing down Qt.
        from PySide6.QtCore import QTimer
        QTimer.singleShot(2500, app.quit)
        app.exec()
        close(engine)
        print("16 pages and search passed")


if __name__ == "__main__":
    main()
