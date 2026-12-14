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


class TestSettingsAudio(unittest.TestCase):
    def test_audio_without_sleep_control(self):
        from unittest.mock import patch
        self.app = QCoreApplication.instance() or QCoreApplication([])
        backend = Backend()
        p = Power(backend, True, audio_client=True)
        self.assertFalse(p._idle.isActive())
        self.assertLess(p.volume, 0)
        with patch("pshellmaterial.services.shutil.which", return_value="/usr/bin/wpctl"), \
             patch("pshellmaterial.services.subprocess.Popen") as spawn:
            p.setVolume(0.42)
            self.assertEqual([c.args[0] for c in spawn.call_args_list], [
                ["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "0"],
                ["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", "0.420"]])
            spawn.reset_mock()
            Power(backend, True).setVolume(0.3)
            spawn.assert_not_called()


if __name__ == "__main__":
    unittest.main()
