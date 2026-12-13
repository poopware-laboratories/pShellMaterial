import json
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from pshellmaterial import config, device, notifications, wifi
from pshellmaterial.system import UsageMeter, languages, parse_modem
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


    def test_language(self):
        for ok in ("", "pt_PT.utf8", "en_GB.UTF-8", "ca_ES.utf8@valencia", "eo"):
            self.assertEqual(config.coerce("language", ok), ok)
        for bad in ("C; rm -rf", "../x", "pt_PT\nA=b", "PT"):
            self.assertIsNone(config.coerce("language", bad), bad)


class FirstStart(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.state = Path(d.name)

    def done(self, skip=False):
        config.first_start(self.state, skip)
        return config.load(self.state / "settings.json")["setupDone"]

    def test_asked_until_finished(self):
        (self.state / "icons").mkdir()           # made before anything else
        self.assertFalse(self.done())
        (self.state / "terminal.toml").write_text("")
        self.assertFalse(self.done(), "a restart halfway does not skip it")
        config.save(self.state / "settings.json", dict(config.load(self.state / "settings.json"), setupDone=True))
        self.assertTrue(self.done())

    def test_not_after_an_update(self):
        (self.state / "settings.json").write_text('{"dark": true}')
        self.assertTrue(self.done())
        self.assertTrue(config.load(self.state / "settings.json")["dark"])

    def test_not_for_somebody_who_never_changed_a_setting(self):
        for f in ("terminal.toml", "lock.json"):
            (self.state / f).write_text("")
            self.assertTrue(self.done(), f)
            (self.state / f).unlink()

    def test_not_with_broken_settings(self):
        (self.state / "settings.json").write_text("{")
        self.assertTrue(self.done())

    def test_skip(self):
        self.assertTrue(self.done(skip=True))
        self.assertTrue(self.done(), "and it stays skipped")

    def test_skip_ends_one_that_was_begun(self):
        self.assertFalse(self.done())
        self.assertTrue(self.done(skip=True))

    def test_reset_does_not_bring_it_back(self):
        self.assertTrue(config.DEFAULTS["setupDone"])


class Wifi(unittest.TestCase):
    def test_kinds(self):
        for flags, wpa, rsn, want in ((0, 0, 0, "open"), (1, 0, 0x188, "wpa-psk"), (1, 0x108, 0, "wpa-psk"), (1, 0, 0x588, "wpa-psk"), (1, 0, 0x488, "sae"),
                                      (1, 0, 0x288, "other"), (1, 0, 0, "other"), (0, 0, 0x888, "open")):
            self.assertEqual(wifi.kind(flags, wpa, rsn), want, (flags, wpa, rsn))

    def test_one_entry_per_network(self):
        def ap(raw, strength, path):
            return {"raw": raw, "strength": strength, "path": path, "kind": "open"}
        nets = wifi.merge([ap(b"a", 90, "/1"), ap(b"b", 20, "/2"), ap(b"b", 70, "/3"), ap(b"c", 10, "/4"), ap(b"c", 80, "/5"), ap(b"", 99, "/6"), ap(b"d\xff", 5, "/7")], "/4", {b"b": "/s"})
        self.assertEqual([(n["ssid"], n["path"]) for n in nets], [("c", "/4"), ("b", "/3"), ("a", "/1"), ("d\ufffd", "/7")])
        self.assertEqual((nets[0]["active"], nets[1]["known"], nets[2]["bars"], nets[3]["bars"]), (True, True, 4, 1))

    def test_requests(self):
        self.assertNotIn("802-11-wireless-security", wifi.request(b"x", "open", ""))
        c = wifi.request(b"x", "sae", "secret", "ana")
        self.assertEqual(c["802-11-wireless-security"], {"key-mgmt": "sae", "psk": "secret"})
        self.assertEqual(c["connection"]["permissions"], ["user:ana:"])

    def test_languages(self):
        self.assertEqual(languages("C\nC.utf8\nPOSIX\npt_PT.utf8\nen_US.ISO8859-1\nen_GB.UTF-8\nC.UTF-8"), ["en_GB.UTF-8", "pt_PT.utf8"])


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
