"""Where each app's icon comes from, and drawing it into the chosen shape.

Order: the icon you picked, a file in icons/ named after the app, the icon pack,
then the app's own. A pack is a folder or .zip in icons/packs/ holding images
named after the app's id or its icon name."""
import math
import zipfile
from pathlib import Path, PurePosixPath

from PySide6.QtCore import QBuffer, QByteArray, QPointF, QRectF, QSize, Qt
from PySide6.QtGui import QColor, QIcon, QImageReader, QPainter, QPainterPath, QPixmap
from PySide6.QtQuick import QQuickImageProvider

KINDS = (".svg", ".png", ".webp", ".jpg", ".jpeg")
RADIUS = {"circle": 0.5, "squircle": 0.36, "rounded": 0.22, "square": 0.06}
MAX_FILE = 8 * 1024 * 1024


class Library:
    def __init__(self, root):
        self.root = Path(root)
        (self.root / "packs").mkdir(parents=True, exist_ok=True)
        self._packs = {}

    def packs(self):
        return sorted(p.stem if p.suffix == ".zip" else p.name for p in (self.root / "packs").iterdir()
                      if p.is_dir() or p.suffix.lower() == ".zip")

    def _index(self, pack):
        """{lowercase file stem: (container, member)} for one pack."""
        base = self.root / "packs" / pack
        zipped = base.with_name(pack + ".zip")
        source = base if base.is_dir() else zipped
        if not pack or not source.exists():
            return {}
        stamp = source.stat().st_mtime_ns
        if self._packs.get(pack, (None,))[0] != stamp:
            out = {}
            if source.is_dir():
                for f in sorted(source.rglob("*")):
                    if f.suffix.lower() in KINDS:
                        out.setdefault(f.stem.lower(), ("", str(f)))
            else:
                try:
                    with zipfile.ZipFile(source) as z:      # read in place, never unpacked
                        for i in z.infolist():
                            n = PurePosixPath(i.filename)
                            if n.suffix.lower() in KINDS and i.file_size <= MAX_FILE:
                                out.setdefault(n.stem.lower(), (str(source), i.filename))
                except (OSError, zipfile.BadZipFile):
                    pass
            self._packs[pack] = (stamp, out)
        return self._packs[pack][1]

    def find(self, app, pack):
        """(container, file) of a replacement icon, or None."""
        names = [n.lower() for n in (app["id"], app.get("icon", "")) if n and "/" not in n]
        for f in sorted(self.root.iterdir()):
            if f.suffix.lower() in KINDS and f.stem.lower() in names:
                return "", str(f)
        index = self._index(pack)
        return next((index[n] for n in names if n in index), None)

    def user_files(self):
        return [str(f) for f in sorted(self.root.iterdir()) if f.suffix.lower() in KINDS]


def outline(shape, px):
    path = QPainterPath()
    if shape == "cookie":
        pts = []
        for i in range(181):
            a = i / 180 * 2 * math.pi
            r = px / 2 * (0.94 + 0.06 * math.cos(9 * a))
            pts.append(QPointF(px / 2 + r * math.sin(a), px / 2 - r * math.cos(a)))
        path.addPolygon(pts)
    else:
        r = RADIUS[shape] * px
        path.addRoundedRect(QRectF(0, 0, px, px), r, r)
    return path


def load(container, name, px, cover):
    """Decode an image file at the size needed."""
    if container:
        try:
            with zipfile.ZipFile(container) as z:
                data = z.read(name)
        except (OSError, KeyError, zipfile.BadZipFile):
            return QPixmap()
        buf = QBuffer()
        buf.setData(QByteArray(data))
        buf.open(QBuffer.OpenModeFlag.ReadOnly)
        reader = QImageReader(buf)
    else:
        reader = QImageReader(name)
    reader.setAutoTransform(True)
    if reader.size().isValid():
        mode = Qt.AspectRatioMode.KeepAspectRatioByExpanding if cover else Qt.AspectRatioMode.KeepAspectRatio
        reader.setScaledSize(reader.size().scaled(QSize(px, px), mode))
    return QPixmap.fromImage(reader.read())


class Provider(QQuickImageProvider):
    """image://appicon/KEY where KEY was handed out by Backend for one app."""
    def __init__(self, lookup):
        super().__init__(QQuickImageProvider.ImageType.Pixmap)
        self._lookup = lookup

    def requestPixmap(self, key, size, requested):
        px = max(48, requested.width())
        out = QPixmap(px, px)
        out.fill(Qt.GlobalColor.transparent)
        spec = self._lookup(key.split("?")[0])
        if not spec:
            return out
        p = QPainter(out)
        p.setRenderHints(QPainter.RenderHint.Antialiasing | QPainter.RenderHint.SmoothPixmapTransform)
        if spec["file"]:
            pm = load(*spec["file"], px, cover=spec["crop"])
            if spec["crop"]:
                p.setClipPath(outline(spec["shape"], px))
            p.drawPixmap((px - pm.width()) // 2, (px - pm.height()) // 2, pm)
        else:
            inner = round(px * 0.68) if spec["crop"] else px
            name = spec["name"]
            icon = QIcon(name) if name.startswith("/") else QIcon.fromTheme(name)
            if icon.isNull():
                icon = QIcon.fromTheme("application-x-executable")
            if spec["crop"]:
                p.fillPath(outline(spec["shape"], px), QColor("white"))
            pm = icon.pixmap(inner, inner)
            p.drawPixmap((px - pm.width()) // 2, (px - pm.height()) // 2, pm)
        p.end()
        return out
