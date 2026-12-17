"""Event sounds from an installed freedesktop sound theme, for devices without feedbackd.

KDE's Ocean comes first, then whatever else is there. Names follow the sound naming
specification, so any theme works."""
import os
import shutil
import subprocess
import threading
from pathlib import Path

PLAYERS = ("pw-play", "paplay")
REPEAT = ("phone-incoming-call",)
QUIET = ("button-pressed",)            # starting a player for every key would lag on weak devices


def folders():
    data = [os.environ.get("XDG_DATA_HOME") or str(Path.home() / ".local/share")]
    data += (os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share").split(":")
    return [Path(d) / "sounds" for d in data if d]


def themes(where=None):
    """Names of the installed themes that have sounds, Ocean first."""
    found = {p.parent.name for d in (where or folders()) for p in d.glob("*/stereo")}
    return sorted(found, key=lambda n: (n != "ocean", n))


def find(event, theme="", where=None):
    """The file for an event. `message-new-sms` falls back to `message-new`, as the specification says."""
    where = where or folders()
    have = themes(where)
    order = [t for t in (theme, *have) if t in have]
    name = event
    while name:
        for t in order:
            for d in where:
                for end in (".oga", ".ogg", ".wav"):
                    f = d / t / "stereo" / (name + end)
                    if f.is_file():
                        return f
        # Every theme has this one, and few have a sound for each kind of message.
        name = "message-new-instant" if name == "message-new" else name.rpartition("-")[0]
    return None


class Player:
    """Plays one sound per event at a time. Never waits."""
    def __init__(self):
        self._command = next((shutil.which(p) for p in PLAYERS if shutil.which(p)), None)
        self._playing, self._lock = {}, threading.Lock()

    def play(self, event, theme=""):
        f = None if event in QUIET or not self._command else find(event, theme)
        if not f:
            return
        with self._lock:
            if event in self._playing:
                return
            self._playing[event] = None
        threading.Thread(target=self._run, args=(event, f), daemon=True).start()

    def _run(self, event, f):
        # A broken sound server must not leave it trying for ever: at most two minutes of ringing.
        for _ in range(40 if event in REPEAT else 1):
            with self._lock:
                if event not in self._playing:
                    return
                try:
                    p = self._playing[event] = subprocess.Popen([self._command, str(f)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                except OSError:
                    break
            try:
                if p.wait(20):
                    break
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()
                break
        with self._lock:
            self._playing.pop(event, None)

    def stop(self, event):
        with self._lock:
            p = self._playing.pop(event, None)
        if p and p.poll() is None:
            p.terminate()
