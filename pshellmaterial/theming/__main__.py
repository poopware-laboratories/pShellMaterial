"""python3 -m pshellmaterial.theming apply '#4285f4' [--dark] | remove | show '#4285f4'"""
import argparse
import json

from . import scheme
from .apply import Themer

p = argparse.ArgumentParser(prog="pshellmaterial.theming")
p.add_argument("action", choices=["apply", "remove", "show"])
p.add_argument("seed", nargs="?", default="#4285f4")
p.add_argument("--dark", action="store_true")
p.add_argument("--config", help="write here instead of ~/.config")
p.add_argument("--data", help="write here instead of ~/.local/share")
a = p.parse_args()
t = Themer(a.config, a.data, live=not (a.config or a.data))
if a.action == "show":
    print(json.dumps(scheme.build(a.seed, a.dark), indent=2))
elif a.action == "apply":
    t.apply(scheme.build(a.seed, a.dark), a.dark)
else:
    t.remove()
