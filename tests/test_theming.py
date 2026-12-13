import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from pshellmaterial.theming import scheme
from pshellmaterial.theming.apply import Themer

SEEDS = ["#6750a4", "#ff0000", "#00ff00", "#0000ff", "#ffeb3b", "#808080", "#000000", "#ffffff"]


class Scheme(unittest.TestCase):
    def test_matches_material_baseline(self):
        light, dark = scheme.build("#6750a4"), scheme.build("#6750a4", True)
        self.assertEqual((light["primary"], dark["primary"]), ("#65558f", "#cfbdfe"))
        self.assertEqual((light["surface"], dark["surface"]), ("#fdf7ff", "#141218"))

    def test_text_is_readable_for_any_seed(self):
        pairs = [(r, "on" + r[0].upper() + r[1:]) for r in
                 ("primary", "primaryContainer", "secondaryContainer", "tertiaryContainer", "errorContainer", "surface")]
        for seed in SEEDS:
            for dark in (False, True):
                s = scheme.build(seed, dark)
                for bg, fg in pairs:
                    self.assertGreaterEqual(scheme.contrast(s[bg], s[fg]), 4.5, (seed, dark, bg))

    def test_seed_from_pixels(self):
        self.assertEqual(scheme.seed_from_pixels([(128, 128, 128)] * 9), "#4285f4")
        self.assertEqual(scheme.seed_from_pixels([(200, 30, 30)] * 5 + [(128, 128, 128)] * 50), "#c81e1e")


class Apply(unittest.TestCase):
    def snapshot(self, root):
        return {str(p.relative_to(root)): p.read_text() for p in root.rglob("*") if p.is_file()}

    def test_apply_twice_then_remove_restores_everything(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "c/gtk-4.0").mkdir(parents=True)
            (root / "c/gtk-4.0/gtk.css").write_text("label { color: red; }\n")
            (root / "c/kdeglobals").write_text("[KDE]\nSingleClick=false\n\n[Colors:Window]\nBackgroundNormal=1,2,3\n")
            before = self.snapshot(root)
            t = Themer(root / "c", root / "d", live=False)
            t.apply(scheme.build("#6750a4"), False)
            t.apply(scheme.build("#00aa55", True), True)
            css = (root / "c/gtk-4.0/gtk.css").read_text()
            self.assertTrue(css.startswith("@import"))
            self.assertEqual(css.count("@import"), 1)
            self.assertIn("color: red", css)
            kde = (root / "c/kdeglobals").read_text()
            self.assertIn("SingleClick=false", kde)
            self.assertNotIn("1,2,3", kde)
            t.remove()
            self.assertEqual(self.snapshot(root), before)


if __name__ == "__main__":
    unittest.main()
