"""Plays Cosmos Engine like verify.py, but only to find frames that come late: the game writes
down every frame itself (`--frame-log`), and this tells them apart by what was done.

    python smooth.py cosmos-x.exe --places ring,planets --size 2560x1440 --load 12 --out FOLDER

The game does not wait for the monitor unless --held. --load N keeps N threads busy at normal
priority. SKILL.md says what the computer needs."""

import argparse
import ctypes
import json
import os
import struct
import subprocess
import sys
import threading
import time
from ctypes import wintypes as W
from pathlib import Path

import numpy as np

import verify as v
from frames import read, why

LIMITS = (16.7, 33.0, 100.0)


def monitor(window):
    """The monitor that a window is on: its name, size, rate and place."""

    class Info(ctypes.Structure):
        _fields_ = [("size", W.DWORD), ("all", W.RECT), ("work", W.RECT), ("flags", W.DWORD), ("name", W.WCHAR * 32)]

    info = Info(size=ctypes.sizeof(Info))
    v.user.MonitorFromWindow.restype = W.HANDLE
    v.user.GetMonitorInfoW(W.HANDLE(v.user.MonitorFromWindow(W.HWND(window), 2)), ctypes.byref(info))
    # A DEVMODEW: its own size at byte 68, the picture's at 172 and 176, the rate at 184.
    mode = ctypes.create_string_buffer(220)
    struct.pack_into("<H", mode, 68, 220)
    v.user.EnumDisplaySettingsW(info.name, -1, mode)
    wide, high = struct.unpack_from("<II", mode, 172)
    rate = struct.unpack_from("<I", mode, 184)[0]
    return f"{info.name[4:]} {wide}x{high} at {rate} Hz, from {info.all.left},{info.all.top}"


class Smooth(v.Game):
    """A run whose frames are kept by the game."""

    def __init__(self, setup, place, arguments):
        self.phases = []
        super().__init__(setup, place, arguments)
        # Whoever owns this computer plays first: that ends this run.
        card = setup.home / "target/card/take.ps1"
        if card.exists():
            words = ["pwsh", "-NoProfile", "-File", str(card), "watch", str(self.run.pid), "smooth"]
            subprocess.Popen(words, stdout=subprocess.DEVNULL)
        # With COSMOS_WINDOW_AT set it already is where it was asked to be.
        keep = 0x0002 if os.environ.get("COSMOS_WINDOW_AT") else 0
        # Not beyond the edge of the monitor: Windows shows nothing new there.
        bar = v.user.GetSystemMetrics(4) + v.user.GetSystemMetrics(33) + v.user.GetSystemMetrics(92)
        side = v.user.GetSystemMetrics(32) + v.user.GetSystemMetrics(92)
        v.user.SetWindowPos(v.W.HWND(self.window), v.W.HWND(1), -side, -bar, 0, 0, 0x0010 | 0x0001 | keep)
        if setup.front:
            # On top, but the keyboard stays where it is.
            v.user.SetWindowPos(v.W.HWND(self.window), v.W.HWND(0), 0, 0, 0, 0, 0x0010 | 0x0001 | keep)

        self.monitor = monitor(self.window)

    def phase(self, name):
        self.phases.append((time.time(), name))

    def do(self, name, seconds, what=lambda: None):
        """One thing a player does, and the time after it."""
        self.phase(name)
        what()
        time.sleep(seconds)
        self.check(60)

    def hover(self, seconds):
        """The hand moves over the picture all the time."""
        end, k = time.perf_counter() + seconds, 0
        w, h = v.SIZE
        while time.perf_counter() < end:
            self.point((w * (0.5 + 0.3 * np.sin(k / 40)), h * (0.5 + 0.2 * np.cos(k / 23))))
            time.sleep(0.008)
            k += 1


def turn(g):
    w, h = v.SIZE
    g.drag((w * 0.3, h * 0.72), (w * 0.45, h * 0.66), 0.6)


def moon(g, name, to, still=0.4):
    """A moon from the bottom of the window. It lies in the same place every time, so nobody
    has to read the screen again."""
    if name not in g.at:
        x, y, w, h = v.lying(g, name)
        g.at[name] = (x + w / 2, y - 30 * g.scale())
    start = g.at[name]
    g.press(start)
    g.carry(start, (v.SIZE[0] * to[0], v.SIZE[1] * to[1]), 0.5, still)


def undo(g):
    v.press(g, v.UNDO)


def two_moons(g):
    moon(g, "Big moon", (0.66, 0.70), 0)
    time.sleep(1)
    moon(g, "Moon", (0.35, 0.3), 0)


def in_a_ring(g, slow=1.0):
    """What Zach did when it stopped: drag, throw, undo, faster, back, start again."""
    g.do("still", 3)
    g.do("hand over it", 0.2, lambda: g.hover(3))
    g.do("turn the view", 0.5, lambda: [turn(g) for _ in range(3)])
    g.do("a moon set down", 2 * slow, lambda: moon(g, "Big moon", (0.70, 0.73)))
    g.do("a moon thrown", 4 * slow, lambda: moon(g, "Moon", (0.72, 0.30), 0))
    g.do("undo", 2 * slow, lambda: undo(g))
    g.do("undo again", 2 * slow, lambda: undo(g))
    g.do("two moons thrown", 5 * slow, lambda: two_moons(g))
    g.do("faster", 6, lambda: g.key("]", 6))
    g.do("slower again", 2, lambda: g.key("[", 6))
    g.do("back in time", 2 * slow, lambda: g.key("left", 2))
    g.do("and on", 3 * slow, lambda: g.key("space"))
    g.do("start again", 3 * slow, lambda: g.key("r"))
    g.do("undo start again", 3 * slow, lambda: undo(g))
    g.do("still, at the end", 3)


def ring(g):
    g.phase("opening")
    x, y, w, h = g.until("Grab this moon", whole=True, seconds=40)
    g.do("the first picture", 2)
    x, y, w, h = g.until("Grab this moon", whole=True, seconds=10)
    at = (x + w / 2, y + h / 2 + 66)
    g.do("the first throw", 6, lambda: g.drag(at, (at[0] - 260, at[1] - 90), 0.15))
    in_a_ring(g)


def on_the_line(g):
    """Click the time line near its beginning, before the first throw."""
    k = g.scale()
    at = (45 * k, v.SIZE[1] - 21.5 * k)
    g.drag(at, at, 0.05)


def far_back(g):
    """All the way back on the time line, from there on, and to the end again."""
    g.phase("opening")
    x, y, w, h = g.until("Grab this moon", whole=True, seconds=40)
    g.do("the first picture", 2)
    x, y, w, h = g.until("Grab this moon", whole=True, seconds=10)
    at = (x + w / 2, y + h / 2 + 66)
    g.do("the first throw", 4, lambda: g.drag(at, (at[0] - 260, at[1] - 90), 0.15))
    g.do("a moon set down", 4, lambda: moon(g, "Big moon", (0.70, 0.73)))
    g.do("to the beginning", 3, lambda: on_the_line(g))
    g.do("and on", 3, lambda: g.key("space"))
    g.do("to the beginning again", 3, lambda: on_the_line(g))
    g.do("another moon there", 4, lambda: moon(g, "Moon", (0.72, 0.30), 0))
    g.do("undo", 3, lambda: undo(g))


def big_ring(g):
    g.phase("opening")
    g.until("fps", "CONTROLS", seconds=90)
    g.do("the first picture", 3)
    # Without the panels, as a player has it.
    g.do("panels away", 1, lambda: g.key("h"))
    in_a_ring(g, 1.5)


def planets(g):
    g.phase("opening")
    g.until("ASTEROID BELT", seconds=60)
    g.do("the first picture", 3)
    g.do("hand over it", 0.2, lambda: g.hover(3))
    g.do("turn the view", 0.5, lambda: [turn(g) for _ in range(3)])
    # The script's clock begins with the asteroids: star at 16 s, Earth at 26, Saturn at 42.
    g.do("a star, and the flight to Earth", 20)
    g.do("back in time", 3, lambda: g.key("left", 2))
    # It may have come back to the end by itself already.
    if at := g.look("Back to the end"):
        g.do("on to the end", 3, lambda: g.click(at))
    if g.look("Time waits"):
        g.do("and on", 0.5, lambda: g.key("space"))
    g.do("the flight to Saturn", 24)
    g.do("through the door", 5, lambda: g.key("enter"))
    if not g.look("Back to the planets"):
        g.until("Back to the planets", seconds=60, fault="the door at Saturn does not open")
    g.do("in Saturn's ring", 5)
    g.do("turn the view there", 0.5, lambda: [turn(g) for _ in range(3)])
    g.do("a moon thrown there", 6, lambda: moon(g, "Moon", (0.7, 0.6), 0))
    g.do("undo there", 4, lambda: undo(g))
    g.do("another moon there", 5, lambda: moon(g, "Moon", (0.62, 0.62), 0))
    g.do("very fast there", 15, lambda: g.key("]", 12))
    g.do("slower there", 3, lambda: g.key("[", 12))
    g.do("back in time there", 4, lambda: g.key("left", 2))
    g.do("out of the door", 6, lambda: g.key("esc"))
    if g.look("Back to the planets"):
        g.do("out of the door", 6, lambda: g.key("esc"))
    g.do("turn the view outside", 0.5, lambda: [turn(g) for _ in range(3)])
    g.do("in again", 6, lambda: g.key("enter"))


def sun(g):
    g.phase("opening")
    g.until("Double-click the Sun", seconds=90)
    g.do("among the planets", 4)
    middle = (v.SIZE[0] / 2, v.SIZE[1] / 2)
    g.do("the flight there", 5, lambda: g.twice(middle))
    x, y, w, h = g.until("Eruption", seconds=60, whole=True)
    button = (x, y, w, h)
    g.do("the whole Sun", 6)
    g.do("turn the view", 0.5, lambda: [turn(g) for _ in range(3)])
    g.do("an eruption", 25, lambda: g.click(button))
    g.do("another one, fast", 10, lambda: [g.key("]", 2), g.click(button)])
    g.do("slower again", 2, lambda: g.key("[", 2))
    g.do("nearer", 3, lambda: g.wheel(8))
    g.do("nearer still", 3, lambda: g.wheel(12))
    g.do("low, turn the view", 0.5, lambda: [turn(g) for _ in range(3)])
    g.do("down to the loops", 6, lambda: g.key("l"))
    g.do("low before the loops", 8)
    g.do("an eruption from there", 25, lambda: g.key("e"))
    g.do("turn the view there", 0.5, lambda: [turn(g) for _ in range(3)])
    g.do("back to the planets", 6, lambda: g.key("esc"))
    g.do("there again", 8, lambda: g.twice(middle))


def ice(g):
    g.phase("opening")
    g.until("orbits since the start", seconds=40)
    g.do("clumps", 4)
    g.do("turn the view", 0.5, lambda: [turn(g) for _ in range(3)])
    g.do("a boulder thrown", 10)
    g.do("still", 4)


def hole(g):
    g.phase("opening")
    g.until("A BLACK HOLE", seconds=40)
    g.do("accurate look", 4)
    g.do("turn the view", 0.5, lambda: [turn(g) for _ in range(3)])
    g.do("a star thrown", 10, lambda: g.key("1"))
    g.do("movie look", 5, lambda: g.key("m"))


CUES = ("16:throw", "26:fly=earth", "42:fly=saturn")
PLACES = {
    "ring": (v.PLACES["ring"][0], ring),
    "back": (v.PLACES["ring"][0], far_back),
    "ring10": (["--tracers", "10000000", "--solid"], big_ring),
    "ring50": (["--tracers", "50000000", "--solid"], big_ring),
    "planets": ([*v.BELT, *(x for at in CUES for x in (v.AT, at))], planets),
    "sun": (v.BELT, sun),
    "ice": (["--patch", "--patch-at", "9:boulder=here", "--patch-at", "10:throw=20,60,60"], ice),
    "hole": (v.PLACES["hole"][0], hole),
}


# ---------------------------------------------------------------------------------------------


def numbers(ms):
    if not len(ms):
        return None
    all_ = np.sort(ms)

    def q(p):
        return round(float(all_[min(len(ms) - 1, max(0, int(np.ceil(len(ms) * p)) - 1))]), 2)

    over = [int((all_ > x).sum()) for x in LIMITS]
    return dict(n=len(ms), median=q(0.5), p95=q(0.95), p99=q(0.99), p999=q(0.999), worst=q(1.0), over=over)


HEAD = f"{'':34} {'frames':>7} {'median':>7} {'95%':>7} {'99%':>7} {'99.9%':>7} {'worst':>7}  over 16.7/33/100 ms"


def line(name, ms):
    x = numbers(ms)
    if not x:
        return f"{name:34} {'-':>7}"
    over = "/".join(map(str, x["over"]))
    return (
        f"{name:34} {x['n']:7} {x['median']:7.2f} {x['p95']:7.2f} {x['p99']:7.2f} "
        f"{x['p999']:7.2f} {x['worst']:7.1f}  {over}"
    )


class Load(threading.Thread):
    """How busy other programs keep the processor, every quarter of a second: a frame that waits for
    a thread's turn looks like a slow program, and a mean over the whole run does not show it."""

    def __init__(self, game):
        super().__init__(daemon=True)
        self.game, self.all, self.ends = game, [], threading.Event()
        self.start()

    def run(self):
        before = v.processor(getattr(self.game, "run", None))
        while not self.ends.wait(0.25):
            after = v.processor(getattr(self.game, "run", None))
            self.all.append((time.time(), v.busy(before, after)))
            before = after

    def at(self, when):
        # The piece that this moment lies in, or the last.
        return next((x for t, x in self.all if t >= when), self.all[-1][1] if self.all else None)


def report(place, rows, phases, load=None, began=0.0):
    others = lambda r: f"; others {load.at(began + float(r['at_s']))}% of the processor" if load else ""
    out = [f"## {place}", "", "```", HEAD]
    ms = np.array([float(r["ms"]) for r in rows])
    opened = np.array([r["phase"] != "opening" for r in rows])
    out.append(line("all, once open", ms[opened]))
    for name in dict.fromkeys(["opening", *(p for _, p in phases)]):
        own = np.array([r["phase"] == name for r in rows])
        out.append(line(f"  {name}", ms[own]))
    out += ["", "worst frames once open:"]
    for k in [k for k in np.argsort(-ms) if opened[k]][:14]:
        r = rows[k]
        out.append(f"{ms[k]:8.1f} ms at {float(r['at_s']):7.2f} s, {r['phase']}: {why(r)}{others(r)}")
    out += ["", "worst frames while it opens:"]
    for k in [k for k in np.argsort(-ms) if not opened[k]][:8]:
        out.append(f"{ms[k]:8.1f} ms at {float(rows[k]['at_s']):7.2f} s: {why(rows[k])}{others(rows[k])}")
    return "\n".join([*out, "```", ""])


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("exe", type=Path)
    p.add_argument("--places", default="ring,planets,ice")
    p.add_argument("--size", default="1600x960")
    p.add_argument("--held", action="store_true", help="wait for the monitor, as a player's game does")
    p.add_argument("--front", action="store_true", help="the window on top of all others")
    p.add_argument("--load", type=int, default=0, metavar="THREADS")
    p.add_argument("--repeat", type=int, default=1)
    p.add_argument("--maps", type=Path)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--more", default="", help="more words for the command line of the game")
    a = p.parse_args()
    v.SIZE = tuple(int(x) for x in a.size.split("x"))
    s = v.Setup()
    s.home = v.main_checkout()
    s.exe, s.maps = a.exe.resolve(strict=True), a.maps and a.maps.resolve(strict=True)
    s.held, s.front = a.held, a.front
    s.out = a.out.resolve()
    s.out.mkdir(parents=True, exist_ok=True)
    s.layer = v.build_layer(v.HERE.parents[2] / "target/verify/layer")
    s.others, s.screen = v.Others(s.out), v.Screen()
    busy = [sys.executable, "-c", "while True: pass"]
    load = [subprocess.Popen(busy, creationflags=0x20) for _ in range(a.load)]
    held = "held to the monitor" if a.held else "not held"
    text, kept = [f"# {s.exe.name}, {a.size}, {held}, {a.load} busy threads", ""], []
    try:
        for s.round in range(1, a.repeat + 1):
            for place in a.places.split(","):
                arguments, steps = PLACES[place]
                s.screen.wake()
                g, fault, began, before = Smooth.__new__(Smooth), None, time.time(), v.processor()
                g.at, felt = {}, Load(g)
                try:
                    g.__init__(s, place, [*arguments, *a.more.split()])
                    steps(g)
                    # Times on two monitors are not to be compared.
                    if monitor(g.window) != g.monitor:
                        raise v.Fault(f"the window went to {monitor(g.window)}")
                except v.Fault as e:
                    fault = str(e)
                    if g.window and g.run.poll() is None:
                        v.grab(g.window).save(s.out / f"{place}-{s.round}-fault.png")
                finally:
                    try:
                        g.close()
                    except v.Fault as e:
                        fault = fault or str(e)
                    if g.run.poll() is None:
                        g.run.kill()
                felt.ends.set()
                share = v.busy(before, v.processor())
                others, who = s.others.during(g.run.pid, began, time.time())
                (s.out / f"{place}-{s.round}.phases.json").write_text(json.dumps(g.phases))
                where = getattr(g, "monitor", "no monitor")
                note = f"{where}; processor {share}% (all programs), others on the card {others}% {who}"
                text += [note + (f"; FAULT: {fault}" if fault else ""), ""]
                if g.csv.exists():
                    rows = read(g.csv, g.phases)
                    began = float(open(g.csv).readline().split()[3])
                    text.append(report(place, rows, g.phases, felt, began))
                    once = np.array([float(r["ms"]) for r in rows if r["phase"] != "opening"])
                    run = dict(place=place, round=s.round, processor=share, others=others, fault=fault, monitor=where)
                    kept.append({**run, **(numbers(once) or {})})
                print("\n".join(text[-3:]), flush=True)
    finally:
        for x in load:
            x.kill()
        s.others.stop()
        (s.out / "smooth.md").write_text("\n".join(text), encoding="utf-8")
        (s.out / "smooth.json").write_text(json.dumps(kept, indent=1), encoding="utf-8")


if __name__ == "__main__":
    main()
