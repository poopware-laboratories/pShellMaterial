"""Accounts on this device, and the greetd protocol for logging in to one."""
import json
import os
import pwd
import re
import shutil
import socket
import struct
import subprocess
import sys

NAME = re.compile(r"[a-z][a-z0-9_-]{0,30}")
FIRST = 500 if sys.platform == "darwin" else 1000     # lower numbers are services, such as the login screen's own


def everyone():
    """People's accounts: not system ones, and able to log in."""
    out = []
    for u in pwd.getpwall():
        if FIRST <= u.pw_uid < 60000 and not u.pw_shell.endswith(("nologin", "false")):
            out.append({"name": u.pw_name, "full": u.pw_gecos.split(",")[0] or u.pw_name.capitalize(), "me": u.pw_uid == os.getuid()})
    return sorted(out, key=lambda u: (not u["me"], u["full"].casefold()))


def _root(password, argv, stdin=""):
    """Run one command as root with sudo. The password goes through a pipe, never the command line."""
    if not shutil.which("sudo"):
        raise OSError("Managing users needs sudo")
    r = subprocess.run(["sudo", "-S", "-k", "-p", "", "--", *argv], input=f"{password}\n{stdin}", capture_output=True, text=True, timeout=60,
                       env=dict(os.environ, LC_ALL="C.UTF-8"))       # its messages are read below
    if r.returncode:
        last = (r.stderr.strip().splitlines() or ["It did not work"])[-1]
        raise OSError("That is not your password" if "incorrect password" in r.stderr or "no password" in r.stderr else last)


def add(admin_password, name, full, password):
    if not NAME.fullmatch(name):
        raise OSError("Start with a letter; use small letters, digits, - and _")
    if any(u.pw_name == name for u in pwd.getpwall()):
        raise OSError("That name is taken")
    if len(password) < 4 or re.search(r"[\n\0]", password):
        raise OSError("Use a password of at least 4 characters")
    full = re.sub(r"[:,\n\0]", " ", full).strip()
    _root(admin_password, ["useradd", "--create-home", "--shell", "/bin/bash", "--comment", full, name])
    try:
        # sudo may need no password, and then its first line would reach chpasswd: give it a file of its own.
        _root(admin_password, ["sh", "-c", 'while IFS= read -r l; do case $l in "$1":*) printf "%s\\n" "$l";; esac; done | chpasswd', "sh", name],
              f"{name}:{password}\n")
    except OSError:
        _root(admin_password, ["userdel", "--remove", name])
        raise


def remove(admin_password, name):
    """Deletes the account and its files."""
    me = pwd.getpwuid(os.getuid()).pw_name
    if name == me or name not in [u["name"] for u in everyone()]:
        raise OSError("That user can't be removed here")
    _root(admin_password, ["userdel", "--remove", name])


class Greetd:
    """Client for greetd, the login service that starts our login screen."""
    def __init__(self, path=None):
        self.path = path or os.environ.get("GREETD_SOCK", "")
        self.s = None

    def _ask(self, **msg):
        data = json.dumps(msg).encode()
        self.s.sendall(struct.pack("=I", len(data)) + data)
        size = struct.unpack("=I", self._read(4))[0]
        return json.loads(self._read(size))

    def _read(self, n):
        buf = b""
        while len(buf) < n:
            part = self.s.recv(n - len(buf))
            if not part:
                raise OSError("The login service closed the connection")
            buf += part
        return buf

    def login(self, user, secret, cmd):
        """Returns "" when the session is ready to start, else what went wrong."""
        self.s = socket.socket(socket.AF_UNIX)
        try:
            self.s.settimeout(60)
            self.s.connect(self.path)
            r = self._ask(type="create_session", username=user)
            while r["type"] == "auth_message":
                kind = r["auth_message_type"]
                r = self._ask(type="post_auth_message_response", response=secret if kind in ("secret", "visible") else None)
            if r["type"] == "success":
                r = self._ask(type="start_session", cmd=cmd, env=[])
            if r["type"] == "success":
                return ""
            self._ask(type="cancel_session")
            return "That is not right" if r.get("error_type") == "auth_error" else r.get("description", "Couldn't log in")
        except (OSError, ValueError, KeyError) as e:
            return str(e)
        finally:
            self.s.close()
