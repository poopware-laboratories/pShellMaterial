"""python3 -m pshellmaterial            preview on any computer
   python3 -m pshellmaterial --session  Wayland compositor (Linux phone)
   python3 -m pshellmaterial --app notes"""
import argparse
import os
import signal
import sys
from pathlib import Path

from PySide6.QtCore import qVersion

from . import brand

p = argparse.ArgumentParser(prog="pshellmaterial")
p.add_argument("--session", action="store_true", help="run as the Wayland compositor (Linux)")
p.add_argument("--greeter", action="store_true", help="run as the login screen, started by greetd")
p.add_argument("--size", default="412x892", help="preview window size, such as 1280x800 for the tablet layout")
p.add_argument("--app", help="run one bundled app in its own window")
p.add_argument("--state", type=Path, help="folder for settings and app data")
p.add_argument("--scale", type=int, default=int(os.environ.get("QT_SCALE_FACTOR", "1").split(".")[0] or 1))

p.add_argument("--skip-setup", action="store_true", default=os.environ.get("PSHELLMATERIAL_SKIP_SETUP", "") not in ("", "0"),
               help="start without the first-start setup; PSHELLMATERIAL_SKIP_SETUP=1 does the same")


def gpu_name():
    """What draws the screen, such as "FD640" or "llvmpipe (LLVM 19, 128 bits)"."""
    from PySide6.QtGui import QOffscreenSurface, QOpenGLContext
    surface, gl = QOffscreenSurface(), QOpenGLContext()
    surface.create()
    if not gl.create() or not gl.makeCurrent(surface):
        return "software"
    name = gl.functions().glGetString(0x1F01)        # GL_RENDERER
    gl.doneCurrent()
    return name.decode(errors="replace") if isinstance(name, bytes) else str(name or "unknown")


def make(args):
    from PySide6.QtCore import QUrl
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlApplicationEngine

    from .backend import QML, Backend
    from .icons import Provider
    greeter = args.greeter
    preview = not args.session and not args.app and not greeter
    nested = bool(os.environ.get("WAYLAND_DISPLAY") or os.environ.get("DISPLAY"))
    if args.session:
        os.environ["QT_IM_MODULE"] = "qtvirtualkeyboard"
        if tuple(map(int, qVersion().split(".")[:2])) < (6, 9):
            print(f"Warning: Qt {qVersion()} can disconnect GTK 4 apps when they move a menu or tooltip. Qt 6.9 fixes it.", file=sys.stderr)
        os.environ["QT_NO_GLIB"] = "1"      # the notification thread runs GLib's loop
    if (args.session or greeter) and not nested:
        os.environ.setdefault("QT_QPA_PLATFORM", "eglfs")
    if args.session:
        from PySide6.QtCore import QCoreApplication, Qt
        QCoreApplication.setAttribute(Qt.ApplicationAttribute.AA_ShareOpenGLContexts)
    if args.session or preview or greeter:
        os.environ["QT_IM_MODULE"] = "qtvirtualkeyboard"
    qapp = QGuiApplication(sys.argv[:1])
    if args.session:
        os.environ["PSHELLMATERIAL_GPU"] = gpu_name()          # apps inherit this instead of asking again
    qapp.setApplicationName(brand.NAME)
    saved = Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state")
    if not preview:
        saved /= brand.ID
    else:       # an installed copy does not write beside itself
        saved = QML.parent / ".preview" if (QML.parent / "tests").is_dir() else saved / f"{brand.ID}-preview"
    state = args.state or saved
    if args.app:
        qapp.setDesktopFileName(f"{brand.ID}.{args.app}")
    backend = Backend(state, preview, args.app or ("greeter" if greeter else None), f"{brand.ID}-0", nested, args.scale, args.skip_setup)
    from . import services
    shell = not args.app and not greeter
    parts = {"Lock": services.Lock(state, preview, fingerprints=shell or args.app == "settings"),
             "Tel": services.Phone(state, preview, watch=shell), "Media": services.Media(preview or not shell),
             "Nets": services.Nets(backend, preview), "Droid": services.Android(backend, preview),
             "Power": services.Power(backend, preview or not shell, audio_client=args.app == "settings"), "Term": services.Term(backend, preview, daily=shell)}
    backend.parts = parts                     # keeps them alive as long as the Backend
    engine = QQmlApplicationEngine()
    engine.addImportPath(str(QML))
    engine.addImageProvider("appicon", Provider(backend.icon_spec))
    for name, part in {"Backend": backend, **parts}.items():
        engine.rootContext().setContextProperty(name, part)
    engine.rootContext().setContextProperty("PreviewSize", [int(x) for x in args.size.split("x")])
    page = "AppHost.qml" if args.app else "Greeter.qml" if greeter else "Compositor.qml" if args.session else "Preview.qml"
    engine.load(QUrl.fromLocalFile(str(QML / page)))
    if shell:
        for w in qapp.allWindows():
            parts["Power"].watch(w)
    return qapp, engine, backend


def close(engine):
    """Destroy the QML objects before the Backend they read from."""
    import shiboken6
    for o in engine.rootObjects():
        shiboken6.delete(o)
    engine.clearSingletons()


def main():
    args = p.parse_args()
    if args.session and sys.platform != "linux":
        p.error("--session needs Linux; run without it for the preview")
    signal.signal(signal.SIGINT, signal.SIG_DFL)
    qapp, engine, _backend = make(args)
    if not engine.rootObjects():
        sys.exit(1)
    code = qapp.exec()
    close(engine)
    sys.exit(code)


if __name__ == "__main__":
    main()
