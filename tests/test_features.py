import json
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from pshellmaterial import config, device, notifications
from pshellmaterial.system import UsageMeter, parse_modem
from pshellmaterial.theming import scheme


def modem(**generic):
    g = {"state": "connected", "access-technologies": ["lte"], "signal-quality": {"recent": "yes", "value": "67"},
         "manufacturer": "QUALCOMM", "model": "0", "revision": "fw1", "own-numbers": ["+100"], "ports": ["cdc-wdm0 (qmi)", "wwan0 (net)"],
         "equipment-identifier": "111", "state-failed-reason": "--"}
    return json.dumps({"modem": {"generic": dict(g, **generic), "3gpp": {"imei": "222", "operator-name": "Carrier"}}})


class Mobile(unittest.TestCase):
    def test_connected(self):
        m, info = parse_modem(modem())
        self.assertEqual((m["operator"], m["tech"], m["bars"], m["note"]), ("Carrier", "LTE", 3, ""))
        self.assertEqual((info["IMEI"], info["ports"]), ("222", ["wwan0"]))

    def test_newest_technology_wins(self):
        self.assertEqual(parse_modem(modem(**{"access-technologies": ["lte", "5gnr"]}))[0]["tech"], "5G")

    def test_signal_extremes(self):
        for q, bars in (("0", 0), ("1", 1), ("100", 4)):
            self.assertEqual(parse_modem(modem(**{"signal-quality": {"value": q}}))[0]["bars"], bars, q)

    def test_problems_are_named(self):
        for g, note in (({"state": "failed", "state-failed-reason": "sim-missing"}, "No SIM card"), ({"state": "locked"}, "SIM locked"),
                        ({"state": "searching"}, "Searching"), ({"state": "disabled"}, "Off")):
            m = parse_modem(modem(**g))[0]
            self.assertEqual((m["note"], m["bars"], m["tech"]), (note, 0, ""))

    def test_no_modem_or_garbage(self):
        for text in ("", "{}", "null", "[]", "error: no modem"):
            self.assertFalse(parse_modem(text)[0]["present"], text)

    def test_usage_across_reboot_and_month(self):
        with tempfile.TemporaryDirectory() as d:
            f = Path(d) / "u.json"
            m = UsageMeter(f)
            m.update({"wwan0": (100, 10)}, "a", "2026-12")
            m.update({"wwan0": (150, 20)}, "a", "2026-12")
            m = UsageMeter(f)
            m.update({"wwan0": (150, 20)}, "a", "2026-12")
            self.assertEqual(m.totals(), {"rx": 150, "tx": 20})
            m.update({"wwan0": (30, 5)}, "b", "2026-12")
            self.assertEqual(m.totals(), {"rx": 180, "tx": 25})
            m.update({"wwan0": (40, 5)}, "b", "2027-01")
            self.assertEqual(m.totals(), {"rx": 10, "tx": 0})


class Config(unittest.TestCase):
    def test_defaults_are_valid(self):
        for k, v in config.DEFAULTS.items():
            self.assertEqual(config.coerce(k, v), v, k)

    def test_bad_values(self):
        for k, v in (("columns", "4"), ("columns", True), ("seed", "red"), ("cutout", "x"), ("home", [1]), ("dark", 1), ("nope", 1), ("cutX", float("nan"))):
            self.assertIsNone(config.coerce(k, v), k)
        self.assertEqual((config.coerce("columns", 99), config.coerce("columns", 4.0), config.coerce("cutX", 1)), (6, 4, 1.0))

    def test_broken_file(self):
        with tempfile.TemporaryDirectory() as d:
            f = Path(d) / "s.json"
            for text in ("{", "[]", '{"columns": "x", "dark": true}'):
                f.write_text(text)
                self.assertEqual(config.load(f)["columns"], 4)
            self.assertTrue(config.load(f)["dark"])


class Styles(unittest.TestCase):
    def test_all_readable(self):
        for style in scheme.STYLES:
            for seed in ("#4285f4", "#ffeb3b", "#ff0000", "#808080"):
                for dark in (False, True):
                    s = scheme.build(seed, dark, style)
                    for bg, fg in (("primary", "onPrimary"), ("primaryContainer", "onPrimaryContainer"),
                                   ("tertiaryContainer", "onTertiaryContainer"), ("surface", "onSurfaceVariant")):
                        self.assertGreaterEqual(scheme.contrast(s[bg], s[fg]), 4.5, (style, seed, dark, bg))


class Notes(unittest.TestCase):
    def test_markup(self):
        self.assertEqual(notifications.plain('<b>Hi</b> <a href="x">you</a> &amp; me, 1 < 2'), "Hi you & me, 1 < 2")

    def test_clean(self):
        n = notifications.clean("App", "mail", "T", "B", ["default", "", "reply", "Reply"], {"desktop-entry": "a.desktop", "urgency": 2}, -1)
        self.assertEqual((n["appId"], n["openable"], n["actions"], n["urgency"]), ("a", True, [{"key": "reply", "label": "Reply"}], 2))


class Icons(unittest.TestCase):
    def test_lookup_order(self):
        from pshellmaterial.icons import Library
        with tempfile.TemporaryDirectory() as d:
            lib = Library(d)
            app = {"id": "org.x.Mail", "icon": "mail-app"}
            self.assertIsNone(lib.find(app, ""))
            with zipfile.ZipFile(Path(d) / "packs/Neat.zip", "w") as z:
                z.writestr("a/b/mail-app.svg", "<svg/>")
                z.writestr("../evil.txt", "x")
            self.assertEqual(lib.packs(), ["Neat"])
            self.assertEqual(lib.find(app, "Neat")[1], "a/b/mail-app.svg")
            (Path(d) / "org.x.mail.png").write_bytes(b"")
            self.assertTrue(lib.find(app, "Neat")[1].endswith("org.x.mail.png"))

    def test_bad_zip(self):
        from pshellmaterial.icons import Library
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "packs").mkdir()
            (Path(d) / "packs/Bad.zip").write_bytes(b"not a zip")
            self.assertIsNone(Library(d).find({"id": "a"}, "Bad"))


class Cutouts(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        from PySide6.QtCore import QCoreApplication
        from PySide6.QtQml import QJSEngine
        cls.app = QCoreApplication.instance() or QCoreApplication([])
        cls.js = QJSEngine()
        r = cls.js.evaluate((ROOT / "qml/Shell/Cutouts.js").read_text().replace(".pragma library", ""))
        assert not r.isError(), r.toString()

    def test_content_never_touches_the_cutout(self):
        presets = json.loads(self.js.evaluate("JSON.stringify(presets)").toString())
        self.assertGreater(len(presets), 6)
        shapes = [p["cut"] for p in presets] + [{"cutout": "hole", "cutX": x / 20, "cutY": 8, "cutW": w, "cutH": 24}
                                                for x in range(21) for w in (16, 60, 160, 300)]
        for w in (320, 360, 412, 892):
            for c in shapes:
                r = json.loads(self.js.evaluate(f"JSON.stringify(layout({w}, {json.dumps(c)}, 20))").toString())
                for side in ("left", "right"):
                    s = r[side]
                    self.assertGreaterEqual(s["x"], 0)
                    self.assertGreaterEqual(s["w"], 40, (w, c, r))
                    self.assertLessEqual(s["x"] + s["w"], w)
                    if c["cutout"] != "none" and not r["below"]:
                        a, b = w * c["cutX"] - c["cutW"] / 2, w * c["cutX"] + c["cutW"] / 2
                        self.assertTrue(s["x"] + s["w"] <= a or s["x"] >= b, (w, c, r))
                self.assertLessEqual(r["left"]["x"] + r["left"]["w"], r["right"]["x"])
                if c["cutout"] != "none":
                    self.assertGreaterEqual(r["height"], c["cutY"] + c["cutH"])


class DeviceForm(unittest.TestCase):
    def form(self, files):
        with mock.patch.object(device, "read", lambda p: files.get(str(p), "")), mock.patch.object(device.sys, "platform", "linux"), \
             mock.patch.object(device.Path, "glob", lambda self, _: [Path("/bat")] if "/bat/type" in files else []):
            return device.form()

    def test_forms(self):
        dmi, battery = "/sys/class/dmi/id/chassis_type", {"/bat/type": "Battery"}
        self.assertEqual(self.form({"/sys/firmware/devicetree/base/chassis-type": "handset\0"}), "phone")
        self.assertEqual(self.form({dmi: "10"}), "laptop")
        self.assertEqual(self.form({dmi: "30"}), "tablet")
        self.assertEqual(self.form({dmi: "3", "/etc/machine-info": "CHASSIS=tablet"}), "tablet")
        self.assertEqual(self.form({dmi: "1"}), "desktop")
        self.assertEqual(self.form(battery), "phone")
        self.assertEqual(self.form({"/bat/type": "Battery", "/bat/scope": "Device"}), "desktop")

    def test_every_form_has_a_logo(self):
        for name in ("phone", "tablet", "laptop", "desktop"):
            self.assertTrue((ROOT / "qml/logos" / f"{name}.svg").exists())


if __name__ == "__main__":
    unittest.main()
