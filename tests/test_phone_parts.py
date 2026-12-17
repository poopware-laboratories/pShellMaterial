"""Lock, accounts, login, phone store and terminal, without any real hardware or account."""
import json
import os
import socket
import struct
import sys
import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from pshellmaterial import auth, config, phone, terminal, users, waydroid


class Temp(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = Path(d.name)


class TestVault(Temp):
    def vault(self):
        return auth.Vault(self.dir / "lock.json", clock=lambda: self.now, check_password=lambda user, p: p == "hunter2")

    def setUp(self):
        super().setUp()
        self.now = 1000.0

    def test_no_lock_opens(self):
        self.assertTrue(self.vault().verify(""))

    def test_pin(self):
        v = self.vault()
        self.assertEqual(v.change("", "pin", "2468"), "")
        self.assertEqual((self.dir / "lock.json").stat().st_mode & 0o777, 0o600)
        v = self.vault()
        self.assertFalse(v.verify("1111"))
        self.assertTrue(v.verify("2468"))
        self.assertTrue(v.verify("hunter2", password=True), "a forgotten PIN leaves the password")
        self.assertFalse(v.verify("2468", password=True), "the PIN is not the password")

    def test_bad_pins_are_refused(self):
        for pin in ("", "123", "12a4", "1" * 17):
            self.assertTrue(self.vault().change("", "pin", pin))
        self.assertEqual(self.vault().method, "swipe")

    def test_waits_grow_and_survive_a_restart(self):
        self.vault().change("", "pin", "2468")
        waits = []
        for _ in range(8):
            v = self.vault()
            self.now += v.wait()
            v.verify("0000")
            waits.append(self.vault().wait())
        self.assertEqual(waits, [0, 0, 0, 0, 30, 60, 120, 240])
        self.assertFalse(self.vault().verify("2468"), "even the right PIN waits")
        self.now += 240
        self.assertTrue(self.vault().verify("2468"))
        self.assertEqual(self.vault().wait(), 0)

    def test_clock_set_back_does_not_lock_out_for_years(self):
        self.vault().change("", "pin", "2468")
        for _ in range(5):
            self.vault().verify("0")
        self.now -= 10 ** 8
        self.assertLessEqual(self.vault().wait(), 30)

    def test_broken_file_stays_locked(self):
        (self.dir / "lock.json").write_text("{oops")
        v = self.vault()
        self.assertEqual(v.method, "password")
        self.assertFalse(v.verify("x"))
        (self.dir / "lock.json").write_text('{"method": "banana"}')
        self.assertEqual(self.vault().method, "password")

    def test_changing_needs_the_current_secret(self):
        self.vault().change("", "pin", "2468")
        self.assertTrue(self.vault().change("1357", "swipe"))
        self.assertEqual(self.vault().method, "pin")
        self.assertTrue(self.vault().change("2468", "password", "wrong"))
        self.assertEqual(self.vault().change("2468", "password", "hunter2"), "")
        self.assertEqual(self.vault().change("hunter2", "swipe"), "")


class TestGreetd(Temp):
    def serve(self, replies):
        """Answers each request with the next reply; keeps what it heard."""
        heard, path = [], str(self.dir / "s")
        s = socket.socket(socket.AF_UNIX)
        s.bind(path)
        s.listen(1)

        def run():
            c, _ = s.accept()
            with c:
                for r in replies:
                    n = c.recv(4, socket.MSG_WAITALL)
                    if len(n) < 4:
                        return
                    heard.append(json.loads(c.recv(struct.unpack("=I", n)[0], socket.MSG_WAITALL)))
                    data = json.dumps(r).encode()
                    c.sendall(struct.pack("=I", len(data)) + data)
        t = threading.Thread(target=run, daemon=True)
        t.start()
        self.addCleanup(s.close)
        return path, heard, t

    ASK = {"type": "auth_message", "auth_message_type": "secret", "auth_message": "Password:"}

    def test_login(self):
        path, heard, t = self.serve([self.ASK, {"type": "success"}, {"type": "success"}])
        self.assertEqual(users.Greetd(path).login("ana", "pw", ["shell"]), "")
        t.join(5)
        self.assertEqual([h["type"] for h in heard], ["create_session", "post_auth_message_response", "start_session"])
        self.assertEqual(heard[1]["response"], "pw")
        self.assertEqual(heard[2]["cmd"], ["shell"])

    def test_wrong_password(self):
        path, heard, t = self.serve([self.ASK, {"type": "error", "error_type": "auth_error", "description": "x"}, {"type": "success"}])
        self.assertEqual(users.Greetd(path).login("ana", "no", ["shell"]), "That is not right")
        t.join(5)
        self.assertEqual(heard[-1]["type"], "cancel_session")

    def test_no_service(self):
        self.assertTrue(users.Greetd(str(self.dir / "none")).login("a", "b", []))


class TestUsers(unittest.TestCase):
    def test_bad_names_never_reach_sudo(self):
        with mock.patch.object(users, "_root") as root:
            for name in ("", "Root", "-x", "a b", "a;b", "root"):
                with self.assertRaises(OSError):
                    users.add("pw", name, "X", "secret")
            with self.assertRaises(OSError):
                users.add("pw", "newperson", "X", "a\nroot:x")
            with self.assertRaises(OSError):
                users.remove("pw", "root")
        root.assert_not_called()


class TestPhone(Temp):
    def test_same_number(self):
        self.assertTrue(phone.same("+351 912 345 678", "912345678"))
        self.assertTrue(phone.same("00351912345678", "912 345 678"))
        self.assertFalse(phone.same("912345678", "912345679"))
        self.assertFalse(phone.same("112", "+351912345112"))

    def test_threads(self):
        s = phone.Store(self.dir / "p")
        s.add_message("+351912345678", "one", False, when=1)
        s.add_message("912345678", "two", True, when=2)
        s.add_message("+351913000000", "other", False, when=3)
        s.write("insert into contacts(name, number) values(?,?)", "Ana", "912 345 678")
        self.assertEqual([(t["name"], t["body"], t["unread"]) for t in s.threads()], [("", "other", 1), ("Ana", "two", 1)])
        s.mark_read("912345678")
        self.assertEqual(s.threads()[1]["unread"], 0)
        s.remove_thread("912345678")
        self.assertEqual(len(s.threads()), 1)
        self.assertEqual((self.dir / "p/phone.db").stat().st_mode & 0o777, 0o600)

    def test_call_kinds(self):
        kind = lambda **k: phone.call_kind(dict({"incoming": True, "answered": 0}, **k))
        self.assertEqual([kind(), kind(answered=5), kind(declined=True), kind(incoming=False), kind(answered=5, declined=True)],
                         ["missed", "in", "declined", "out", "in"])


class TestTerminal(Temp):
    def fake(self, t, version):
        (t.root / version / "bin").mkdir(parents=True)
        (t.root / version / "bin/poopterm").write_text(f"#!/bin/sh\necho poopterm {version}\n")
        (t.root / version / "bin/poopterm").chmod(0o755)
        (t.root / version / "share/applications").mkdir(parents=True)
        (t.root / version / "share/applications/poopterm.desktop").write_text("[Desktop Entry]\nTryExec=poopterm\nExec=poopterm %F\nIcon=poopterm\n")

    def test_versions(self):
        self.assertTrue(terminal.newer("v26.12.10", "26.12.9"))
        self.assertFalse(terminal.newer("v26.12.1", "26.12.1"))

    def test_switch_and_rollback(self):
        t = terminal.Terminal(self.dir)
        for v in ("26.11.1", "26.12.1", "26.12.2"):
            self.fake(t, v)
            t._switch(v)
        self.assertEqual(t.installed(), {"version": "26.12.2", "managed": True})
        self.assertFalse((t.root / "26.11.1").exists(), "only one older version is kept")
        self.assertIn(f"Exec={t.binary} %F", t.desktop.read_text())
        self.assertEqual(t.rollback(), "26.12.1")
        self.assertEqual(t.installed()["version"], "26.12.1")
        self.assertEqual(t.rollback(), "")

    def test_package_needs_its_checksum(self):
        deb = self.dir / "x.deb"
        deb.write_bytes(b"not it")
        for digest in (None, "sha256:" + "0" * 64):
            tmp = self.dir / f"t{bool(digest)}"
            tmp.mkdir()
            with self.assertRaises(OSError):
                terminal.Terminal._package({"digest": digest, "browser_download_url": deb.as_uri()}, tmp, tmp / "out")

    def test_config(self):
        path = self.dir / "c/terminal.toml"
        for c in ("#111111", "#222222"):
            terminal.write_config(path, {"theme": "custom", "background": c}, 13.0)
        have = dict(x.split(" = ", 1) for x in path.read_text().splitlines() if " = " in x)
        self.assertEqual(have["background"], '"#222222"')
        self.assertEqual(have["font_size"], "13")
        self.assertEqual(have["show_tabs"], "false")
        terminal.write_config(path, None, 13.5)
        self.assertNotIn("\ntheme = ", path.read_text())


class TestKeyboard(unittest.TestCase):
    def test_only_real_keyboards_count(self):
        from pshellmaterial.system import has_keyboard
        buttons = "N: Name=\"gpio-keys\"\nS: Sysfs=/devices/platform/gpio-keys/input/input1\nB: KEY=1000000000000 4000000 8000000000000 0\n"
        real = "N: Name=\"USB Keyboard\"\nS: Sysfs=/devices/usb1/input/input5\nB: KEY=1000000000007 ff9f207ac14057ff febeffdfffefffff fffffffffffffffe\n"
        self.assertFalse(has_keyboard(buttons))
        self.assertTrue(has_keyboard(buttons + "\n" + real))
        self.assertFalse(has_keyboard(real.replace("/usb1/", "/virtual/")))
        self.assertFalse(has_keyboard(""))

    def test_a_32_bit_kernel_prints_shorter_words(self):
        from unittest import mock

        from pshellmaterial import system
        real = "N: Name=\"USB Keyboard\"\nS: Sysfs=/devices/usb1/input/input5\nB: KEY=10000 7 ff9f207a c14057ff febeffdf ffefffff ffffffff fffffffe\n"
        with mock.patch.object(system, "WORD", 32):
            self.assertTrue(system.has_keyboard(real))

    def test_a_touchscreen_is_no_mouse(self):
        from pshellmaterial.system import has_mouse
        touch = "N: Name=\"Touchscreen\"\nH: Handlers=mouse0 event2\nB: PROP=2\n"
        self.assertFalse(has_mouse(touch))
        self.assertTrue(has_mouse(touch + "\nN: Name=\"USB Mouse\"\nH: Handlers=mouse1 event5\nB: PROP=0\n"))


class TestWaydroid(unittest.TestCase):
    def test_status(self):
        s = waydroid.parse_status("Session:\tRUNNING\nContainer:\tRUNNING\nVendor type:\tMAINLINE\nAndroid version:\t13\n")
        self.assertEqual((s["session"], s["android version"]), ("RUNNING", "13"))


if __name__ == "__main__":
    unittest.main()
