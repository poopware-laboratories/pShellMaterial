"""What the Files app shows and does."""
import errno
import os
import shutil
from pathlib import Path

ORDERS = {"name": lambda e: e["name"].casefold(), "new": lambda e: -e["at"], "large": lambda e: -e["size"]}
PICTURES = (".jpg", ".jpeg", ".png", ".webp", ".gif", ".svg")
MUSIC = (".mp3", ".ogg", ".flac", ".opus", ".m4a", ".wav")
FILMS = (".mp4", ".mkv", ".webm", ".avi", ".mov")


def kind(name):
    name = name.lower()
    return "picture" if name.endswith(PICTURES) else "music" if name.endswith(MUSIC) else "film" if name.endswith(FILMS) else "file"


def listing(folder, order="name", hidden=False, words=""):
    """Everything in a folder, folders first. With words: what matches them, in the folders inside too."""
    found = []

    def add(entry):
        try:
            isdir, lost = entry.is_dir(), False
            try:
                info = entry.stat()
            except OSError:
                info, lost = entry.stat(follow_symlinks=False), True        # a link to nowhere
            found.append({"name": entry.name, "path": entry.path, "folder": isdir, "kind": "folder" if isdir else kind(entry.name),
                          "size": 0 if isdir or lost else info.st_size, "at": info.st_mtime * 1000})
        except OSError:
            pass

    words = words.casefold().split()
    waiting = [folder]
    while waiting and len(found) < 2000:
        try:
            with os.scandir(waiting.pop()) as entries:
                for e in entries:
                    if e.name.startswith(".") and not hidden:
                        continue
                    if not words or all(w in e.name.casefold() for w in words):
                        add(e)
                    if words and e.is_dir(follow_symlinks=False):
                        waiting.append(e.path)
        except OSError:
            continue
    return sorted(found, key=lambda e: (not e["folder"], ORDERS.get(order, ORDERS["name"])(e), e["name"]))


def shelves(home):
    """(name, icon, folder) of the usual folders, wherever xdg-user-dirs put them."""
    home, names = Path(home), {}
    try:
        for line in (Path(os.environ.get("XDG_CONFIG_HOME") or home / ".config") / "user-dirs.dirs").read_text().splitlines():
            key, _, value = line.strip().partition("=")
            names[key] = Path(value.strip('"').replace("$HOME", str(home)))
    except OSError:
        pass
    found = [(name, icon, names.get(f"XDG_{key}_DIR", home / name)) for name, icon, key in (
        ("Downloads", "download", "DOWNLOAD"), ("Pictures", "image", "PICTURES"), ("Documents", "draft", "DOCUMENTS"),
        ("Music", "music_note", "MUSIC"), ("Videos", "movie", "VIDEOS"))]
    return [f for f in found if f[2] != home and f[2].is_dir()]


def cards(user, tops=("/media", "/run/media")):
    """Memory cards and USB drives."""
    found = []
    for top in tops:
        try:
            found += [e.path for e in os.scandir(os.path.join(top, user)) if e.is_dir() and os.path.ismount(e.path)]
        except OSError:
            pass
    return sorted(found)


def space(path):
    use = shutil.disk_usage(path)
    return {"total": use.total, "free": use.free}


def free_name(folder, name):
    """The name, or "name (2)" and so on when it is taken."""
    stem, end = os.path.splitext(name)
    n, target = 1, Path(folder) / name
    while os.path.lexists(target):
        n += 1
        target = Path(folder) / f"{stem} ({n}){end}"
    return target


def _copy(path, target):
    """A whole copy or none."""
    try:
        if path.is_dir() and not path.is_symlink():
            shutil.copytree(path, target, symlinks=True)
        else:
            shutil.copy2(path, target, follow_symlinks=False)
    except (OSError, shutil.Error):
        _remove(target)
        raise


def _remove(path):
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path, ignore_errors=True)
    else:
        path.unlink(missing_ok=True)


def transfer(paths, folder, move=False):
    """Copy or move into a folder. Never replaces anything. Raises OSError with a sentence for the user."""
    folder = Path(folder)
    for path in map(Path, paths):
        if path.is_dir() and not path.is_symlink() and folder.resolve().is_relative_to(path.resolve()):
            raise OSError(f"{path.name} can't go inside itself")
        if move and path.parent == folder:
            continue
        target = free_name(folder, path.name)
        try:
            if move:
                try:
                    os.rename(path, target)
                    continue
                except OSError as e:
                    if e.errno != errno.EXDEV:          # another drive: copy, and only then delete
                        raise
            _copy(path, target)
        except (OSError, shutil.Error) as e:
            full = getattr(e, "errno", None) == errno.ENOSPC or "No space left" in str(e)
            raise OSError(f"{path.name} doesn't fit" if full else f"{path.name} couldn't be {'moved' if move else 'copied'}") from e
        if move:
            _remove(path)
            if os.path.lexists(path):
                raise OSError(f"{path.name} was copied, but the original couldn't be removed")


def fits_name(name):
    return bool(name.strip()) and "/" not in name and "\0" not in name and name not in (".", "..") and len(name.encode()) <= 255


def rename(path, name):
    path = Path(path)
    if not fits_name(name) or os.path.lexists(path.with_name(name)):
        return False
    try:
        path.rename(path.with_name(name))
        return True
    except OSError:
        return False


def make(folder, name):
    try:
        if fits_name(name):
            (Path(folder) / name).mkdir()
            return True
    except OSError:
        pass
    return False
