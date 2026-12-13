"""Start time, memory and how busy the shell is. Run it on the phone or in the session tests' machine.

    python3 tests/measure.py OUT_DIR
"""
import resource
import time

start = time.monotonic()
from session_ui import *

print(f"   until the home screen answers: {time.monotonic() - start - 2:.1f} s")       # session_ui waits 2 s itself


def busy(seconds=10):
    a = resource.getrusage(resource.RUSAGE_SELF)
    frames = [0]
    count = lambda: frames.__setitem__(0, frames[0] + 1)
    win.frameSwapped.connect(count)
    wait(seconds * 1000)
    win.frameSwapped.disconnect(count)
    b = resource.getrusage(resource.RUSAGE_SELF)
    return (b.ru_utime + b.ru_stime - a.ru_utime - a.ru_stime) / seconds * 100, frames[0] / seconds


def memory():
    text = Path("/proc/self/smaps_rollup").read_text()
    return int(text.split("Pss:")[1].split()[0]) / 1024


wait(4000)
print("   lock screen: %.1f%% of one core, %.1f frames a second" % busy())
swipe(W / 2, H - 200, W / 2, 200)
wait(1500)
print("   home: %.1f%% of one core, %.1f frames a second" % busy())
call("settleDrawer", True, False)
wait(1500)
print("   drawer open: %.1f%%, %.1f frames a second" % busy())
call("settleDrawer", False, False)
call("openById", "notes")
wait(6000)
print("   an app open: %.1f%%, %.1f frames a second" % busy())
print("   memory: %.0f MB" % memory())
finish()
