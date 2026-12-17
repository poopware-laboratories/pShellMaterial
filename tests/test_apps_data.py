import json
import os
import re
import tempfile
import unittest
from datetime import date, datetime
from pathlib import Path

from unittest import mock

from pshellmaterial import agenda, files, folders, gallery, sounds
from pshellmaterial.theming import scheme


def event(day, **more):
    return dict({"id": 1, "title": "x", "date": day, "time": "", "minutes": 60, "repeat": "", "remind": -1}, **more)


class TestAgenda(unittest.TestCase):
    def on(self, e, first, last):
        return [d.isoformat() for d in agenda.days(e, date.fromisoformat(first), date.fromisoformat(last))]

    def test_once(self):
        self.assertEqual(self.on(event("2026-12-13"), "2026-12-01", "2026-12-31"), ["2026-12-13"])
        self.assertEqual(self.on(event("2026-12-13"), "2026-12-14", "2026-12-31"), [])

    def test_week(self):
        e = event("2026-12-02", repeat="week")
        self.assertEqual(self.on(e, "2026-12-10", "2026-12-31"), ["2026-12-16", "2026-12-23", "2026-12-30"])
        self.assertEqual(self.on(e, "2026-12-16", "2026-12-16"), ["2026-12-16"])
        self.assertEqual(self.on(e, "2026-11-01", "2026-12-03"), ["2026-12-02"])

    def test_day_never_before_the_first(self):
        self.assertEqual(self.on(event("2026-12-30", repeat="day"), "2026-12-01", "2027-01-01"), ["2026-12-30", "2026-12-31", "2027-01-01"])

    def test_month_on_the_31st(self):
        self.assertEqual(self.on(event("2026-01-31", repeat="month"), "2026-02-01", "2026-04-30"), ["2026-02-28", "2026-03-31", "2026-04-30"])

    def test_leap_year(self):
        self.assertEqual(self.on(event("2024-02-29", repeat="year"), "2026-01-01", "2028-12-31"), ["2026-02-28", "2027-02-28", "2028-02-29"])

    def test_between_is_in_order(self):
        e = [event("2026-12-13", title="b", time="09:00"), event("2026-12-13", title="a"), event("2026-12-12", title="c", time="23:00")]
        self.assertEqual([x["title"] for x in agenda.between(e, date(2026, 12, 1), date(2026, 12, 31))], ["c", "a", "b"])

    def test_reminders_come_once(self):
        e = [event("2026-12-13", time="14:30", remind=10)]
        t = lambda h, m: datetime(2026, 12, 13, h, m)
        self.assertEqual(agenda.due(e, t(14, 18), t(14, 19)), [])
        self.assertEqual([s for _, s in agenda.due(e, t(14, 19), t(14, 20))], [t(14, 30)])
        self.assertEqual(agenda.due(e, t(14, 20), t(14, 21)), [])

    def test_a_reminder_the_day_before(self):
        e = [event("2026-12-13", remind=1440)]
        self.assertEqual(len(agenda.due(e, datetime(2026, 12, 12, 8, 59), datetime(2026, 12, 12, 9, 0))), 1)

    def test_damaged_files(self):
        for text in ("", "{", "{}", "[1]", '[{"title": "x"}]', '[{"title": "x", "date": "soon"}]', '[{"title": "x", "date": "2026-12-13", "time": "25:00"}]'):
            self.assertEqual(agenda.clean(text), [], text)
        self.assertEqual(len(agenda.clean(json.dumps([event("2026-12-13")]))), 1)


class TestGallery(unittest.TestCase):
    def test_newest_first_and_no_hidden_ones(self):
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            (d / "trip").mkdir()
            (d / ".thumbnails").mkdir()
            for i, n in enumerate(("old.JPG", "trip/new.png", ".thumbnails/x.png", "notes.txt", ".hidden.png")):
                (d / n).write_text("")
                os.utime(d / n, (i, i))
            self.assertEqual([Path(p).name for p, _ in gallery.pictures([d, d / "trip"])], ["new.png", "old.JPG"])
            self.assertEqual(len(gallery.pictures([d], most=1)), 1)


class TestSounds(unittest.TestCase):
    def test_choice_and_fallback(self):
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            for f in ("freedesktop/stereo/message-new-instant.oga", "freedesktop/stereo/power-plug.oga", "ocean/stereo/message-new-instant.oga", "alsa/noise.wav"):
                (d / f).parent.mkdir(parents=True, exist_ok=True)
                (d / f).write_text("")
            name = lambda *a: (lambda f: f and str(f.relative_to(d)))(sounds.find(*a, where=[d]))
            self.assertEqual(sounds.themes([d]), ["ocean", "freedesktop"])
            self.assertEqual(name("message-new-instant"), "ocean/stereo/message-new-instant.oga")
            self.assertEqual(name("message-new-instant", "freedesktop"), "freedesktop/stereo/message-new-instant.oga")
            self.assertEqual(name("message-new-sms"), "ocean/stereo/message-new-instant.oga")
            self.assertEqual(name("power-plug"), "freedesktop/stereo/power-plug.oga")
            self.assertIsNone(name("power-unplug"))


class TestWallpapers(unittest.TestCase):
    def test_ink(self):
        self.assertEqual(scheme.ink_on([(0, 0, 0)] * 4), "light")
        self.assertEqual(scheme.ink_on([(240, 244, 250)] * 4), "dark")

    def test_every_picture_is_offered_and_credited(self):
        root = Path(__file__).resolve().parent.parent / "qml"
        names = {p.stem for p in (root / "Wallpapers").glob("*.jpg")}
        offered = set(re.findall(r"picture:([a-z-]+)\"", (root / "Apps/settings/parts/Wallpapers.qml").read_text()))
        credits = (root / "Wallpapers/README.md").read_text()
        self.assertEqual(names, offered)
        self.assertEqual([n for n in names if n not in credits], [])


class TestFolders(unittest.TestCase):
    def setUp(self):
        self.cfg = {"home": ["a", "b", "c"], "folders": {}, "homeAt": {"b": {"page": 0, "column": 1, "row": 2}}}

    def do(self, what, *a):
        self.cfg.update(what(self.cfg, *a))
        return self.cfg["home"], {k: v["apps"] for k, v in self.cfg["folders"].items()}

    def test_together_and_apart(self):
        self.assertEqual(self.do(folders.put, "a", "b"), (["folder-1", "c"], {"folder-1": ["b", "a"]}))
        self.assertEqual(self.cfg["homeAt"], {"folder-1": {"page": 0, "column": 1, "row": 2}})
        self.assertEqual(self.do(folders.put, "folder-1", "c")[0], ["folder-1", "c"])       # no folders in folders
        self.assertEqual(self.do(folders.put, "c", "folder-1"), (["folder-1"], {"folder-1": ["b", "a", "c"]}))
        self.assertEqual(self.do(folders.take, "b"), (["folder-1", "b"], {"folder-1": ["a", "c"]}))
        self.assertEqual(self.do(folders.take, "a"), (["c", "b", "a"], {}))
        self.assertEqual(self.cfg["homeAt"], {"c": {"page": 0, "column": 1, "row": 2}})

    def test_undo_and_names(self):
        self.do(folders.put, "a", "b")
        self.do(folders.name, "folder-1", "  Work ")
        self.assertEqual(self.cfg["folders"]["folder-1"]["name"], "Work")
        self.assertEqual(self.do(folders.undo, "folder-1"), (["b", "a", "c"], {}))
        self.assertEqual(folders.name(self.cfg, "folder-9", "x"), {})

    def test_shown(self):
        self.do(folders.put, "a", "b")
        apps = {"a": {"id": "a"}, "c": {"id": "c"}}                 # b was removed from the system
        self.assertEqual([(i["id"], [x["id"] for x in i.get("folder", [])]) for i in folders.shown(self.cfg, apps)], [("folder-1", ["a"]), ("c", [])])
        self.assertEqual([i["id"] for i in folders.shown(self.cfg, {"c": {"id": "c"}})], ["c"])


class TestFiles(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.top = Path(self.tmp.name)
        for name, text in (("b.txt", "1"), ("A.jpg", "22"), (".secret", ""), ("in/deep/b two.txt", "333")):
            (self.top / name).parent.mkdir(parents=True, exist_ok=True)
            (self.top / name).write_text(text)
        (self.top / "to").mkdir()

    def names(self, *a, **k):
        return [e["name"] for e in files.listing(str(self.top), *a, **k)]

    def test_listing(self):
        (self.top / "broken").symlink_to("/nowhere")
        self.assertEqual(self.names(), ["in", "to", "A.jpg", "b.txt", "broken"])
        self.assertEqual(self.names("large")[:3], ["in", "to", "A.jpg"])
        self.assertIn(".secret", self.names(hidden=True))
        self.assertEqual(self.names(words="B txt"), ["b two.txt", "b.txt"])
        self.assertEqual(files.listing("/nowhere"), [])

    def test_copy_keeps_both(self):
        for _ in range(2):
            files.transfer([self.top / "b.txt", self.top / "in"], self.top / "to")
        self.assertEqual(sorted(os.listdir(self.top / "to")), ["b (2).txt", "b.txt", "in", "in (2)"])
        self.assertTrue((self.top / "to/in (2)/deep/b two.txt").exists() and (self.top / "b.txt").exists())

    def test_move(self):
        files.transfer([self.top / "in"], self.top / "to", True)
        self.assertTrue((self.top / "to/in/deep/b two.txt").exists() and not (self.top / "in").exists())
        with self.assertRaisesRegex(OSError, "inside itself"):
            files.transfer([self.top / "to"], self.top / "to/in", True)
        files.transfer([self.top / "b.txt"], self.top, True)        # to where it already is
        self.assertTrue((self.top / "b.txt").exists())

    def test_move_to_another_drive(self):
        away = mock.patch("os.rename", side_effect=OSError(18, "another drive"))
        with away:
            files.transfer([self.top / "in"], self.top / "to", True)
        self.assertTrue((self.top / "to/in/deep/b two.txt").exists() and not (self.top / "in").exists())
        # A full drive leaves the original alone and no half copy.
        with away, mock.patch("shutil.copy2", side_effect=OSError(28, "No space left")), self.assertRaisesRegex(OSError, "doesn't fit"):
            files.transfer([self.top / "b.txt"], self.top / "to", True)
        self.assertTrue((self.top / "b.txt").exists() and not (self.top / "to/b.txt").exists())
        # An original that can't be deleted never costs the copy.
        with away, mock.patch("pathlib.Path.unlink"), self.assertRaisesRegex(OSError, "was copied"):
            files.transfer([self.top / "b.txt"], self.top / "to", True)
        self.assertEqual((self.top / "to/b.txt").read_text(), "1")

    def test_shelves(self):
        (self.top / "Pictures").mkdir()
        (self.top / ".config").mkdir()
        (self.top / ".config/user-dirs.dirs").write_text('# x\nXDG_DOWNLOAD_DIR="$HOME/in"\nXDG_MUSIC_DIR="$HOME/"\n')
        with mock.patch.dict(os.environ, {"XDG_CONFIG_HOME": ""}):
            self.assertEqual([(n, p.name) for n, _, p in files.shelves(self.top)], [("Downloads", "in"), ("Pictures", "Pictures")])

    def test_names(self):
        self.assertFalse(files.rename(self.top / "b.txt", "A.jpg"))
        self.assertFalse(files.rename(self.top / "b.txt", "../x"))
        self.assertTrue(files.rename(self.top / "b.txt", "c.txt"))
        self.assertTrue(files.make(self.top, "new"))
        self.assertFalse(files.make(self.top, "new"))

if __name__ == "__main__":
    unittest.main()
