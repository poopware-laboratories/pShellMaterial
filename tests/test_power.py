import os
import unittest

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
from PySide6.QtCore import QCoreApplication, QObject, Signal
from PySide6.QtTest import QTest

from pshellmaterial.services import Power


class Backend(QObject):
    systemChanged = Signal()
    brightness, nested = 0.5, False

    def __init__(self, **cfg):
        super().__init__()
        self.cfg = dict({"powerSleeps": True, "tapToWake": False, "screenTimeout": 0, "sleepAfter": 0}, **cfg)


class TestPowerButton(unittest.TestCase):
    def make(self, **cfg):
        self.app = QCoreApplication.instance() or QCoreApplication([])
        self.backend = Backend(**cfg)
        p = Power(self.backend, True)
        p._can_sleep, p.asked, p.presses = True, [], 0
        p.act = p.asked.append
        p._button_presses = lambda: p.presses
        p._nap.setInterval(30)
        return p

    def press(self, p, wait=80):
        p._power_key(True)
        p._power_key(False)
        QTest.qWait(wait)

    def test_sleeps(self):
        p = self.make()
        self.press(p)
        self.assertEqual((p._on, p.asked), (False, ["Suspend"]))
        self.press(p)
        self.assertEqual((p._on, p.asked), (True, ["Suspend"]))

    def test_only_the_screen(self):
        p = self.make(powerSleeps=False)
        self.press(p)
        self.assertEqual((p._on, p.asked), (False, []))

    def test_changed_mind_or_music(self):
        p = self.make()
        self.press(p, 0)
        self.press(p)
        self.assertEqual((p._on, p.asked), (True, []))
        p._busy = True
        self.press(p)
        self.assertEqual((p._on, p.asked), (False, []))

    def test_waking(self):
        for late in (False, True):              # the key may still arrive, or not
            p = self.make()
            self.press(p)
            p._sleeping(True)
            p.presses += 1
            p._sleeping(False)
            if late:
                p._woke -= 3                    # after a slow redraw
                self.press(p)
            self.assertEqual((p._on, p.asked), (True, ["Suspend"]))
            if not late:
                p._woke -= 6                    # it never came, so the next one is an ordinary press
            self.press(p)
            self.assertFalse(p._on)

    def test_woken_by_a_clock(self):
        p = self.make()
        self.press(p)
        p._sleeping(True)
        p._sleeping(False)
        self.assertFalse(p._on)


if __name__ == "__main__":
    unittest.main()
