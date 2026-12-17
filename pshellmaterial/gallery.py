"""Finding the pictures on the device for the Gallery app."""
import os
from pathlib import Path

KINDS = (".jpg", ".jpeg", ".png", ".webp", ".gif")


def pictures(folders, most=3000):
    """(path, time changed) of every picture in the folders and those inside them, newest first."""
    found, seen = [], set()
    for top in folders:
        for where, inside, names in os.walk(top):
            real = os.path.realpath(where)
            if real in seen:
                inside[:] = []
                continue
            seen.add(real)
            inside[:] = [d for d in inside if not d.startswith(".")]
            for n in names:
                if n.lower().endswith(KINDS) and not n.startswith("."):
                    try:
                        found.append((os.path.join(where, n), os.stat(os.path.join(where, n)).st_mtime))
                    except OSError:
                        pass
    return sorted(found, key=lambda f: -f[1])[:most]


def places(home):
    """Where pictures usually are. Memory cards are mounted under /media or /run/media."""
    home = Path(home)
    user = home.name
    return [p for p in (home / "Pictures", home / "DCIM", home / "Downloads", home / "Download",
                        Path("/media") / user, Path("/run/media") / user) if p.is_dir()]
