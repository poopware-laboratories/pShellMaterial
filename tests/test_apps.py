import math
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from PySide6.QtCore import QCoreApplication
from PySide6.QtQml import QJSEngine

from pshellmaterial.apps import parse_desktop


class Calculator(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.app = QCoreApplication.instance() or QCoreApplication([])
        cls.js = QJSEngine()
        r = cls.js.evaluate((ROOT / "qml/Apps/Calc.js").read_text().replace(".pragma library", ""))
        assert not r.isError(), r.toString()

    def calc(self, text):
        return self.js.evaluate(f'evaluate("{text}")').toNumber()

    def test_values(self):
        for text, want in {"1+2×3": 7, "(1+2)×3": 9, "8÷4÷2": 1, "10−2−3": 5, "−5+2": -3, "50%": 0.5, "200×10%": 20,
                           "2(3+4)": 14, "2×−3": -6, ".5+1.": 1.5, "0.1+0.2": 0.3, "((2))": 2}.items():
            self.assertAlmostEqual(self.calc(text), want, msg=text)

    def test_malformed(self):
        for text in ("", "1+", "(1", "1)", "×2", "1÷0", "1..2", "abc"):
            self.assertTrue(math.isnan(self.calc(text)), text)

    def test_format(self):
        self.assertEqual(self.js.evaluate("format(0.1+0.2)").toString(), "0.3")
        self.assertEqual(self.js.evaluate("format(-3)").toString(), "−3")


class Desktop(unittest.TestCase):
    def parse(self, body, **kw):
        with tempfile.TemporaryDirectory() as d:
            f = Path(d) / "org.example.App.desktop"
            f.write_text("[Desktop Entry]\nType=Application\nName=App\n" + body)
            return parse_desktop(f, **kw)

    def test_exec_field_codes_and_quotes(self):
        a = self.parse('Exec=app --open "two words" %U --pct=50%%\nCategories=Network;WebBrowser;\n')
        self.assertEqual(a["argv"], ["app", "--open", "two words", "--pct=50%"])
        self.assertEqual((a["id"], a["glyph"]), ("org.example.App", "language"))

    def test_localised_name(self):
        self.assertEqual(self.parse("Name[pt]=Aplicação\nExec=a\n", lang="pt_BR")["name"], "Aplicação")

    def test_hidden_entries(self):
        for body in ("Exec=a\nNoDisplay=true\n", "Exec=a\nHidden=true\n", "Exec=a\nOnlyShowIn=GNOME;\n", "Exec=a\nTerminal=true\n",
                     "Exec=a\nTryExec=/no/such/file\n", "Name=No exec\n", 'Exec=a "unclosed\n'):
            self.assertIsNone(self.parse(body, desktop="pShellMaterial"), body)


if __name__ == "__main__":
    unittest.main()
