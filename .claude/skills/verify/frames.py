"""What the game writes down about each of its frames (`--frame-log`), and what one says."""

import csv

import numpy as np

PARTS = "events card held loads steps replay reads screen hud encode submit present deeds".split()
# A picture that takes longer is a stop that a player sees.
LONG = 33.0


def knows(exe):
    """Whether this program can write it. Older ones cannot."""
    return b"frame_log.rs" in exe.read_bytes()


def read(path, phases):
    """The frames of a run, each with the phase it ended in."""
    with open(path, newline="") as f:
        began = float(f.readline().split()[3])
        names = f.readline().strip().replace("card_clock,steps,", "card_clock,steps_done,").split(",")
        rows = list(csv.DictReader(f, names))
    times = [t - began for t, _ in phases]
    for r in rows:
        k = int(np.searchsorted(times, float(r["at_s"]), side="right")) - 1
        r["phase"] = phases[k][1] if k >= 0 else "opening"
    return rows


def why(r):
    ms = float(r["ms"])
    most = sorted(PARTS, key=lambda p: -float(r[p]))[:3]
    text = ", ".join(f"{p} {float(r[p]):.1f}" for p in most if float(r[p]) >= 0.05 * ms)
    if float(r["card_clock"]) >= 0:
        text += f"; card's clock {float(r['card_clock']):.1f}"
    if int(r["steps_done"]):
        text += f"; {r['steps_done']} steps"
    if int(r["pipelines"]) > 0:
        text += f"; {r['pipelines']} pipelines"
    if abs(float(r["megabytes"])) >= 1:
        text += f"; {float(r['megabytes']):+.0f} MB"
    return text + (f"  [{r['what']}]" if r["what"] else "")


def stops(path, most=8):
    """The longest frames, as they came: (ms, seconds from the start, where the time went)."""
    rows = [r for r in read(path, []) if float(r["ms"]) > LONG]
    rows = sorted(rows, key=lambda r: -float(r["ms"]))[:most]
    rows.sort(key=lambda r: float(r["at_s"]))
    return [(round(float(r["ms"])), round(float(r["at_s"]), 1), why(r)) for r in rows]
