"""Folders on the home screen. Each function takes the settings and returns the ones to change."""


def _parts(cfg):
    return list(cfg["home"]), {k: dict(v, apps=list(v.get("apps", []))) for k, v in cfg["folders"].items()}, dict(cfg["homeAt"])


def is_folder(app):
    return app.startswith("folder-")


def _dissolve(fid, home, folders, at):
    """A folder with one app becomes that app."""
    if len(folders[fid]["apps"]) > 1:
        return
    left = folders.pop(fid)["apps"]
    home[home.index(fid):home.index(fid) + 1] = left
    place = at.pop(fid, None)
    if left and place:
        at[left[0]] = place


def put(cfg, app, target):
    """Drop one icon on another: both go into a folder, at the place of the one below."""
    home, folders, at = _parts(cfg)
    if app == target or is_folder(app) or app not in home or target not in home:
        return {}
    home.remove(app)
    at.pop(app, None)
    if target not in folders:
        fid = f"folder-{max([int(k[7:]) for k in folders if k[7:].isdigit()], default=0) + 1}"
        folders[fid] = {"name": "", "apps": [target]}
        home[home.index(target)] = fid
        if target in at:
            at[fid] = at.pop(target)
        target = fid
    folders[target]["apps"].append(app)
    return {"home": home, "folders": folders, "homeAt": at}


def take(cfg, app, onto_home=True):
    """Take an app out of its folder."""
    home, folders, at = _parts(cfg)
    fid = next((k for k, v in folders.items() if app in v["apps"]), None)
    if not fid or fid not in home:
        return {}
    folders[fid]["apps"].remove(app)
    _dissolve(fid, home, folders, at)
    if onto_home:
        home.append(app)
    return {"home": home, "folders": folders, "homeAt": at}


def undo(cfg, fid):
    """Put every app of a folder back on the home screen."""
    home, folders, at = _parts(cfg)
    if fid not in folders or fid not in home:
        return {}
    i, inside = home.index(fid), folders.pop(fid)["apps"]
    home[i:i + 1] = inside
    place = at.pop(fid, None)
    if place and inside:
        at[inside[0]] = place
    return {"home": home, "folders": folders, "homeAt": at}


def name(cfg, fid, text):
    _, folders, _ = _parts(cfg)
    if fid not in folders:
        return {}
    folders[fid]["name"] = text.strip()[:40]
    return {"folders": folders}


def shown(cfg, apps):
    """The home screen's icons. Apps that are gone are left out, and so are folders with nothing in them."""
    out = []
    for i in cfg["home"]:
        if i in apps:
            out.append(apps[i])
        elif i in cfg["folders"]:
            f = cfg["folders"][i]
            inside = [apps[a] for a in f.get("apps", []) if a in apps]
            if inside:
                out.append({"id": i, "name": f.get("name") or "Folder", "label": f.get("name", ""), "folder": inside})
    return out
