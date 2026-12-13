"""Checking who is at the screen: a shell PIN, or the account password through PAM."""
import ctypes
import ctypes.util
import getpass
import hashlib
import hmac
import json
import os
import time
from pathlib import Path

FREE_TRIES = 5


class Vault:
    """lock.json: which method is on, the PIN's hash, and failed tries.

    Kept apart from settings.json so "Reset settings" cannot remove the lock."""
    def __init__(self, path, clock=time.time, check_password=None):
        self.path, self.clock = path, clock
        self.check_password = check_password or pam_check
        try:
            self.d = json.loads(path.read_text())
        except FileNotFoundError:
            self.d = {}
        except (OSError, ValueError):
            self.d = {"method": "password"}      # unreadable: fail closed, not open

    @property
    def method(self):
        m = self.d.get("method", "swipe")
        return m if m in ("swipe", "pin", "password") else "password"

    def _save(self):
        self.path.parent.mkdir(parents=True, exist_ok=True)
        tmp = self.path.with_name(self.path.name + ".tmp")
        tmp.unlink(missing_ok=True)
        with os.fdopen(os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as f:
            json.dump(self.d, f)
            f.flush()
            os.fsync(f.fileno())
        tmp.replace(self.path)

    def wait(self):
        """Seconds until another try is allowed."""
        left = self.d.get("until", 0) - self.clock()
        # A clock that was set back must not lock anybody out for longer than the penalty.
        return max(0, int(min(left, self._penalty()) + 0.999)) if left > 0 else 0

    def _penalty(self):
        n = self.d.get("fails", 0) - FREE_TRIES
        return 0 if n < 0 else min(3600, 30 * 2 ** n)

    def verify(self, secret, password=False):
        """password: check the account password even when a PIN is set (forgotten PIN)."""
        if self.method == "swipe":
            return True
        if self.wait() or not secret:
            return False
        # Count the try first, so cutting the power during the check gains nothing.
        self.d["fails"] = self.d.get("fails", 0) + 1
        self.d["until"] = self.clock() + self._penalty()
        self._save()
        if self.method == "pin" and not password:
            good = hmac.compare_digest(self._hash(secret, bytes.fromhex(self.d["salt"])), bytes.fromhex(self.d["hash"]))
        else:
            good = self.check_password(getpass.getuser(), secret)
        if good:
            self.d.update(fails=0, until=0)
            self._save()
        return good

    @staticmethod
    def _hash(secret, salt):
        return hashlib.scrypt(secret.encode(), salt=salt, n=2 ** 15, r=8, p=1, maxmem=2 ** 26)

    def change(self, current, method, pin=""):
        """Switch method. Returns an error message, or "" when it worked."""
        if method == "pin" and not (pin.isdigit() and 4 <= len(pin) <= 16):
            return "Use 4 to 16 digits"
        if method != "swipe" and method == "password" and not self.check_password(getpass.getuser(), current if self.method != "pin" else pin):
            # Proves the password works here before anybody depends on it.
            return "That is not your account password"
        if self.method != "swipe" and not self.verify(current):
            return f"Try again in {self.wait()} seconds" if self.wait() else "That is not right"
        self.d = {"method": method}
        if method == "pin":
            salt = os.urandom(16)
            self.d.update(salt=salt.hex(), hash=self._hash(pin, salt).hex())
        self._save()
        return ""


class _Message(ctypes.Structure):
    _fields_ = [("style", ctypes.c_int), ("text", ctypes.c_char_p)]


class _Response(ctypes.Structure):
    _fields_ = [("text", ctypes.c_void_p), ("code", ctypes.c_int)]


_CONV = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_int, ctypes.POINTER(ctypes.POINTER(_Message)),
                         ctypes.POINTER(ctypes.POINTER(_Response)), ctypes.c_void_p)


class _Conversation(ctypes.Structure):
    _fields_ = [("conv", _CONV), ("data", ctypes.c_void_p)]


def pam_check(user, password, service=None):
    """Ask the system whether this is the account's password."""
    if "\0" in password:
        return False
    service = service or next((s for s in ("pshellmaterial", "login") if Path("/etc/pam.d", s).exists()), "login")
    try:
        pam, libc = ctypes.CDLL(ctypes.util.find_library("pam") or "libpam.so.0"), ctypes.CDLL(None)
    except OSError:
        return False
    libc.calloc.restype = libc.strdup.restype = ctypes.c_void_p
    libc.calloc.argtypes, libc.strdup.argtypes = [ctypes.c_size_t, ctypes.c_size_t], [ctypes.c_char_p]

    @_CONV
    def conv(n, messages, responses, _):
        # PAM frees these with free(), so they must come from the C allocator.
        out = ctypes.cast(libc.calloc(n, ctypes.sizeof(_Response)), ctypes.POINTER(_Response))
        for i in range(n):
            if messages[i].contents.style in (1, 2):       # a question, hidden or shown
                out[i].text = libc.strdup(password.encode())
        responses[0] = out
        return 0
    handle, talk = ctypes.c_void_p(), _Conversation(conv, None)
    pam.pam_start.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.POINTER(_Conversation), ctypes.POINTER(ctypes.c_void_p)]
    for f in (pam.pam_authenticate, pam.pam_acct_mgmt, pam.pam_end):
        f.argtypes = [ctypes.c_void_p, ctypes.c_int]
    if pam.pam_start(service.encode(), user.encode(), ctypes.byref(talk), ctypes.byref(handle)):
        return False
    code = pam.pam_authenticate(handle, 0) or pam.pam_acct_mgmt(handle, 0)
    pam.pam_end(handle, code)
    return code == 0
