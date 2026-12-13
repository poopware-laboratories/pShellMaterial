"""The Terminal app's engine, Poopterm: installing and updating it without root.

    python3 -m pshellmaterial.terminal check | install | rollback | remove

Every version gets its own folder and `current` points at one of them, so an
update only takes effect once the new build has started, and can be undone."""
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path

from . import brand
from .theming import hct

REPO = "poopware-laboratories/poopterm"
TAG = re.compile(r"v\d+\.\d+\.\d+")


def key(version):
    return tuple(int(x) for x in re.findall(r"\d+", version)[:3])


def newer(a, b):
    return bool(a) and (not b or key(a) > key(b))


def pick_asset(release, machine):
    """The release's Debian package for this processor, or None."""
    arch = {"x86_64": "amd64", "aarch64": "arm64", "armv7l": "armhf"}.get(machine, machine)
    return next((a for a in release.get("assets", []) if a["name"].endswith(f"_{arch}.deb")), None)


class Terminal:
    def __init__(self, data=None):
        data = Path(data or os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
        self.root = data / brand.ID / "poopterm"
        self.desktop = data / "applications/poopterm.desktop"

    @property
    def binary(self):
        return self.root / "current/bin/poopterm"

    def installed(self):
        """{"version", "managed"}; managed means we installed it and can update it."""
        link = self.root / "current"
        if self.binary.exists():
            return {"version": link.resolve().name, "managed": True}
        system = shutil.which("poopterm")
        return {"version": self._version(system) if system else "", "managed": False}

    @staticmethod
    def _version(binary):
        try:
            out = subprocess.run([str(binary), "--version"], capture_output=True, text=True, timeout=20)
        except (OSError, subprocess.TimeoutExpired):
            return ""
        found = re.search(r"\d+\.\d+\.\d+", out.stdout) if out.returncode == 0 else None
        return found.group() if found else ""

    @staticmethod
    def latest():
        """The newest release. Raises OSError without a connection.

        The version comes from where /releases/latest leads, because GitHub's API
        allows few anonymous requests. Only packages need the API, for their checksum."""
        def get(url):
            return urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "updater"}), timeout=20)
        with get(f"https://github.com/{REPO}/releases/latest") as r:
            tag = r.url.rsplit("/", 1)[-1]
        if not TAG.fullmatch(tag):
            raise OSError("unexpected release name")
        release = {"tag_name": tag, "assets": []}
        if shutil.which("dpkg-deb"):
            try:
                with get(f"https://api.github.com/repos/{REPO}/releases/tags/{tag}") as r:
                    release["assets"] = json.load(r).get("assets", [])
            except OSError:
                pass
        return release

    def method(self, release):
        """How this device would get it: "package", "source", or "" when it cannot."""
        if pick_asset(release, platform.machine()) and shutil.which("dpkg-deb"):
            return "package"
        return "source" if all(self._tool(t) for t in ("cargo", "git", "cc")) else ""

    @staticmethod
    def _tool(name):
        return shutil.which(name) or shutil.which(name, path=str(Path.home() / ".cargo/bin"))

    def install(self, release=None, step=lambda text: None):
        release = release or self.latest()
        version, how = release["tag_name"][1:], self.method(release)
        if not how:
            raise OSError("No package for this processor. Building it needs git, a C compiler and Rust (rustup).")
        self.root.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=self.root, prefix=".new-") as tmp:
            out = Path(tmp) / "out"
            if how == "package":
                step("Downloading")
                self._package(pick_asset(release, platform.machine()), Path(tmp), out)
            else:
                step("Building, this can take a while")
                self._source(release["tag_name"], Path(tmp), out)
            step("Checking")
            got = self._version(out / "bin/poopterm")
            if got != version:
                raise OSError(f"The new build did not start (said {got or 'nothing'}).")
            final = self.root / version
            if final.exists():
                shutil.rmtree(final)
            out.rename(final)
        self._switch(version)
        return version

    @staticmethod
    def _package(asset, tmp, out):
        deb, want = tmp / "poopterm.deb", asset.get("digest") or ""
        if not want.startswith("sha256:"):
            raise OSError("The release has no checksum, so it was not installed.")
        req = urllib.request.Request(asset["browser_download_url"], headers={"User-Agent": "updater"})
        with urllib.request.urlopen(req, timeout=60) as r, deb.open("wb") as f:
            shutil.copyfileobj(r, f)
        if hashlib.sha256(deb.read_bytes()).hexdigest() != want[7:]:
            raise OSError("The download does not match its checksum.")
        subprocess.run(["dpkg-deb", "-x", deb, tmp / "deb"], check=True, capture_output=True)
        (tmp / "deb/usr").rename(out)

    def _source(self, tag, tmp, out):
        # Kept between updates: a rebuild then only compiles what changed.
        src, log = self.root / "src", self.root / "build.log"
        env = dict(os.environ, PREFIX=str(out), PATH=f"{Path.home()}/.cargo/bin:{os.environ.get('PATH', '')}")
        for k in ("DESTDIR", "POOPTERM_BIN"):
            env.pop(k, None)
        out.mkdir()
        if not (src / ".git").is_dir():
            shutil.rmtree(src, ignore_errors=True)
            steps = [["git", "clone", "-q", "--depth", "1", "--branch", tag, f"https://github.com/{REPO}", str(src)]]
        else:
            steps = [["git", "-C", str(src), "fetch", "-q", "--depth", "1", "origin", "tag", tag],
                     ["git", "-C", str(src), "checkout", "-q", "--force", tag]]
        with log.open("w") as f:
            for argv in [*steps, ["nice", "-n", "15", "sh", str(src / "scripts/install.sh")]]:
                if subprocess.run(argv, stdout=f, stderr=f, stdin=subprocess.DEVNULL, env=env).returncode:
                    raise OSError(f"Building failed. Details are in {log}")

    def _versions(self):
        return sorted((p.name for p in self.root.glob("[0-9]*") if (p / "bin/poopterm").exists()), key=key)

    def _switch(self, version):
        new = self.root / "current.new"
        new.unlink(missing_ok=True)
        new.symlink_to(version)
        new.replace(self.root / "current")        # atomic: the launcher never points at nothing
        for old in self._versions()[:-2]:
            if old != version:
                shutil.rmtree(self.root / old)
        text = (self.root / version / "share/applications/poopterm.desktop").read_text()
        text = re.sub(r"(?m)^(Try)?Exec=\S+", lambda m: f"{m[1] or ''}Exec={self.binary}", text)
        text = re.sub(r"(?m)^Icon=.*", f"Icon={self.root}/current/share/icons/hicolor/512x512/apps/poopterm.png", text)
        self.desktop.parent.mkdir(parents=True, exist_ok=True)
        self.desktop.write_text(text)

    def previous(self):
        now = self.installed()
        return next((v for v in reversed(self._versions()) if now["managed"] and key(v) < key(now["version"])), "")

    def rollback(self):
        if v := self.previous():
            self._switch(v)
        return v

    def remove(self):
        if self.root.exists():
            shutil.rmtree(self.root)
            self.desktop.unlink(missing_ok=True)


# --- colours -----------------------------------------------------------------
def palette(s, dark):
    """The shell's colours as a terminal theme: familiar hues, leaning towards the accent."""
    accent = hct.from_hex(s["primary"])[0]

    def hue(h):
        d = (accent - h + 540) % 360 - 180
        return (h + max(-12, min(12, d * 0.25))) % 360
    out = {"theme": "custom", "foreground": s["onSurface"], "background": s["surface"], "border": s["outlineVariant"]}
    hues = [25, 145, 90, 265, 330, 200]
    for bright in (0, 8):
        tone = (88 if bright else 78) if dark else (35 if bright else 42)
        for i, h in enumerate(hues):
            out[f"color{bright + 1 + i}"] = hct.to_hex(hue(h), 48, tone)
    out.update(color0=s["surfaceContainerHighest"] if dark else s["onSurface"], color7=s["onSurfaceVariant"],
               color8=s["outline"], color15=s["onSurface"])
    return out


# Features a phone has no use for, or that the shell draws itself. An unknown key
# name never matches, which is how Poopterm turns a shortcut off.
OFF = ["new_tab", "close_tab", "next_tab", "previous_tab", "command_palette", "cycle_theme", "quick_select", "split_right", "split_down",
       "focus_pane_left", "focus_pane_right", "focus_pane_up", "focus_pane_down", "next_pane", "previous_pane"]


def write_config(path, colors, size):
    """The settings the Terminal app runs with. The user's own Poopterm config is left alone."""
    lines = [f'{k} = "{v}"' for k, v in (colors or {}).items()]
    lines += [f"font_size = {size:g}", "padding = 6", 'touch_ui = "on"', "restore_sessions = false"]
    lines += [f"{k} = false" for k in ("show_tabs", "show_new_tab_button", "show_settings_button", "show_bottom_bar")]
    lines += [f'shortcut_{k} = "none"' for k in OFF]
    text = "\n".join(["# Written by the shell. Change these in Settings > Terminal.", *lines]) + "\n"
    if not path.exists() or path.read_text() != text:
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_name(path.name + ".tmp")
        tmp.write_text(text)
        tmp.replace(path)


def recolour(colors, proc=Path("/proc")):
    """Give terminals that are already open the new colours, by the escape codes programs use for it."""
    codes = "".join(f"\033]4;{i};{colors[f'color{i}']}\033\\" for i in range(16) if f"color{i}" in colors)
    codes += f"\033]10;{colors['foreground']}\033\\\033]11;{colors['background']}\033\\"
    seen = set()
    for stat in proc.glob("[0-9]*/stat"):
        try:
            parent = stat.read_text().rpartition(")")[2].split()[1]
            if (proc / parent / "comm").read_text().strip() != "poopterm":
                continue
            tty = os.readlink(stat.parent / "fd/0")
            if tty.startswith("/dev/pts/") and tty not in seen:
                seen.add(tty)
                fd = os.open(tty, os.O_WRONLY | os.O_NOCTTY | os.O_NONBLOCK)
                try:
                    os.write(fd, codes.encode())
                finally:
                    os.close(fd)
        except (OSError, IndexError):      # it just closed
            pass
    return seen


def main():
    t, what = Terminal(), sys.argv[1] if len(sys.argv) > 1 else "check"
    try:
        if what == "install":
            print("Installed", t.install(step=lambda x: print(x + "...", flush=True)))
        elif what == "rollback":
            print("Now using", t.rollback() or "the same version; there is no older one")
        elif what == "remove":
            t.remove()
        else:
            r = t.latest()
            print("Installed:", t.installed()["version"] or "none", "\nLatest:", r["tag_name"][1:], "\nWould use:", t.method(r) or "nothing available")
    except (OSError, subprocess.CalledProcessError) as e:
        sys.exit(str(e))


if __name__ == "__main__":
    main()
