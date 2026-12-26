"""Plays Cosmos Engine in a window as a player would, looks at the screen and times the
frames. How to use it: SKILL.md. What is done in each place: PLACES, at the end."""

import argparse
import ctypes as C
import ctypes.wintypes as W
import json
import os
import re
import struct
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path

import numpy as np
from PIL import Image

import frames

HERE = Path(__file__).resolve().parent
SIZE = (1600, 960)
# Other programs may use this much of the graphics card, in percent, for timings to count.
QUIET = 10
# And this much of the processor, all together. A build takes far more.
BUSY = 25
# If others use more than this of it, something that does not come in time proves nothing.
OVERLOAD = 60
# A picture as slow as this against the baseline is slower: this much more of the time, or
# three times what the baseline's repeats differ by, and at least so many milliseconds.
SLOWER, AT_LEAST = 0.15, 0.1
# Share of the picture, without its words, that has to be brighter than black space.
LIT = 0.0005
# And no less than this share of what it is in the baseline.
DIM = 0.1
# What must never be in the game's own output.
BAD = r"panicked|run error|surface: Validation|save failed|cannot |comparison error|[Dd]evice.{0,20}lost"

user, gdi = C.WinDLL("user32"), C.WinDLL("gdi32")
user.SetProcessDpiAwarenessContext.argtypes = [C.c_void_p]
user.SetProcessDpiAwarenessContext(-4)
for f in (gdi.CreateCompatibleDC, gdi.CreateDIBSection, gdi.SelectObject):
    f.restype = C.c_void_p
user.OpenInputDesktop.restype = C.c_void_p
user.PostMessageW.argtypes = [W.HWND, W.UINT, C.c_size_t, C.c_ssize_t]


class Fault(Exception):
    """The game does something wrong."""


class Late(Fault):
    """Something did not come in time."""


class Absent(Exception):
    """This build does not have the place."""


class Screen:
    """Windows draws no windows while the monitor is off or the computer is locked: then
    every picture is white, and that says nothing about the game."""

    def __init__(self):
        self.state, self.went = 1, False
        call = C.WINFUNCTYPE(C.c_ulong, C.c_void_p, C.c_ulong, C.c_void_p)

        def changed(_, __, setting):
            # The number of a POWERBROADCAST_SETTING: 0 is off.
            self.state = C.cast(setting + 20, C.POINTER(C.c_uint))[0]
            self.went |= self.state == 0
            return 0

        self.call = call(changed)
        self.about = (C.c_void_p * 2)(C.cast(self.call, C.c_void_p), None)
        console_display_state = uuid.UUID("6fe69556-704a-47a0-8f24-c28d936fda47").bytes_le
        self.handle = C.c_void_p()
        C.WinDLL("powrprof").PowerSettingRegisterNotification(
            console_display_state, 2, C.byref(self.about), C.byref(self.handle)
        )
        time.sleep(1)  # Windows tells the state soon after.
        # Until this program ends, the monitor does not switch off by itself.
        C.windll.kernel32.SetThreadExecutionState(0x80000003)

    def locked(self):
        desk = C.c_void_p(user.OpenInputDesktop(0, False, 1))
        name = C.create_unicode_buffer(64)
        if desk:
            user.GetUserObjectInformationW(desk, 2, name, 128, None)
            user.CloseDesktop(desk)
        return name.value != "Default"

    def wake(self):
        """Switch the monitor on, by a mouse that moves by nothing. Never unlocks."""
        if self.state == 0 and not self.locked():
            user.mouse_event(1, 0, 0, 0, 0)
            time.sleep(5)
        self.went = self.state == 0

    def dark(self):
        """Why the pictures since `wake` say nothing, or None."""
        return "the computer is locked" if self.locked() else "the monitor was off" if self.went else None


def windows(pid):
    """Handle, class and title of the visible windows of a process."""
    found = []

    @C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def look(h, _):
        owner = W.DWORD()
        user.GetWindowThreadProcessId(W.HWND(h), C.byref(owner))
        if owner.value == pid and user.IsWindowVisible(W.HWND(h)):
            kind, title = C.create_unicode_buffer(256), C.create_unicode_buffer(256)
            user.GetClassNameW(W.HWND(h), kind, 256)
            user.GetWindowTextW(W.HWND(h), title, 256)
            if title.value:
                found.append((h, kind.value, title.value))
        return True

    user.EnumWindows(look, 0)
    return found


# The window's own ground (window_at.rs), under every picture of the program.
GROUND = (4, 5, 8)
# How often it had to be asked for a picture again, since the last run began.
ASKED = []


def grab(h):
    """What a window shows, also behind others. While the program draws without waiting for
    the screen, Windows often hands out the bare ground of the window instead of the picture
    on it, though the screen shows the picture (measured on 25 December 2026: 297 of 831, and
    none of the 2,369 pictures that Windows put together meanwhile). So the ground is asked
    for again. If it stays for a second, there is no picture."""
    for _ in range(40):
        image = grab_once(h)
        if image.getextrema() != tuple((x, x) for x in GROUND):
            break
        ASKED.append(h)
        time.sleep(0.025)
    return image


def grab_once(h):
    r = W.RECT()
    user.GetClientRect(W.HWND(h), C.byref(r))
    w, tall = r.right, r.bottom
    if not w or not tall:
        raise Fault("the window has no size")
    dc = C.c_void_p(gdi.CreateCompatibleDC(None))
    head = struct.pack("<IiiHHIIiiII", 40, w, -tall, 1, 32, 0, 0, 0, 0, 0, 0)
    bits = C.c_void_p()
    bitmap = C.c_void_p(gdi.CreateDIBSection(dc, head, 0, C.byref(bits), None, 0))
    old = C.c_void_p(gdi.SelectObject(dc, bitmap))
    done = user.PrintWindow(W.HWND(h), dc, 3)
    gdi.GdiFlush()
    image = Image.frombuffer("RGB", (w, tall), C.string_at(bits, w * tall * 4), "raw", "BGRX", 0, 1)
    image = image.copy()
    gdi.SelectObject(dc, old)
    gdi.DeleteObject(bitmap)
    gdi.DeleteDC(dc)
    if not done:
        raise Fault("Windows gives no picture of the window")
    return image


def powershell(script, *more):
    return ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(HERE / script), *more]


def squeeze(text):
    """Letters and digits only: Windows reads some signs wrong, and spaces."""
    return re.sub(r"[^a-z0-9]", "", text.lower())


def around(boxes):
    left, top = min(b[0] for b in boxes), min(b[1] for b in boxes)
    right, bottom = max(b[0] + b[2] for b in boxes), max(b[1] + b[3] for b in boxes)
    return left, top, right - left, bottom - top


def find(lines, words, whole=False):
    """Where these words are, or the whole line that they are in. If they are in several, in
    the shortest: "Close" is the button, and not the "close" in a sentence."""
    lines = [x for x in lines if squeeze(words) in squeeze(x[0])]
    if not lines:
        return None
    _, box, parts = min(lines, key=lambda x: len(x[0]))
    if whole:
        return box
    start = squeeze("".join(w for w, _ in parts)).index(squeeze(words))
    end, at, hit = start + len(squeeze(words)), 0, []
    for word, b in parts:
        if at < end and at + len(squeeze(word)) > start:
            hit.append(b)
        at += len(squeeze(word))
    return around(hit)


def read(image):
    """The lines of words in a picture: text, (left, top, width, height), and each word so."""
    path = Path(tempfile.gettempdir()) / f"cosmos-verify-{os.getpid()}.png"
    image.save(path, compress_level=1)
    out = subprocess.run(powershell("ocr.ps1", str(path)), capture_output=True, text=True, encoding="utf-8")
    path.unlink()
    if out.returncode or out.stderr.strip():
        sys.exit(f"Windows could not read a picture: {out.stderr}")
    lines = {}
    for line in out.stdout.splitlines():
        number, *box, word = line.split(" ", 5)
        lines.setdefault(number, []).append((word, tuple(map(int, box))))
    return [(" ".join(w for w, _ in x), around([b for _, b in x]), x) for x in lines.values()]


def lit(image, lines):
    """Share of the picture brighter than black space, and how bright it is, without words."""
    a = np.asarray(image.convert("L"), dtype=np.float32).copy()
    for _, (x, y, w, h), _ in lines:
        a[max(y - 8, 0) : y + h + 8, max(x - 12, 0) : x + w + 12] = 0
    return float((a > 40).mean()), float(a.mean())


def processor(run=None):
    """Seconds that all cores have been busy, without this program's, and seconds of all."""
    idle, kernel, spent, *none = (C.c_ulonglong() for _ in range(5))
    C.windll.kernel32.GetSystemTimes(C.byref(idle), C.byref(kernel), C.byref(spent))
    own = [C.c_ulonglong(), C.c_ulonglong()]
    if run:
        times = [C.byref(x) for x in (*none, *own)]
        C.windll.kernel32.GetProcessTimes(W.HANDLE(int(run._handle)), *times)
    # The time of the kernel has the idle time in it.
    every = kernel.value + spent.value
    return (every - idle.value - own[0].value - own[1].value) / 1e7, every / 1e7


def busy(before, after):
    return round(100 * (after[0] - before[0]) / max(after[1] - before[1], 1e-3), 1)


class Others:
    """Who else uses the graphics card."""

    def __init__(self, folder):
        self.path = folder / "gpu-users.txt"
        self.out = open(self.path, "w")
        self.run = subprocess.Popen(powershell("gpu_users.ps1", str(os.getpid())), stdout=self.out)

    def during(self, own, start, end):
        """The mean percentage of all others on the game's card, and the one that uses most."""
        ticks, rows = 0, []
        for line in self.path.read_text(encoding="utf-8", errors="replace").splitlines():
            part = line.split()
            if len(part) == 4 and start <= float(part[0]) <= end + 1.5:
                ticks += part[1] == "tick"
                rows += [(int(part[1]), part[2], float(part[3]))] if part[1] != "tick" else []
        cards = {card for pid, card, _ in rows if pid == own}
        use = {}
        for pid, card, x in rows:
            if pid != own and card in cards:
                use[pid] = use.get(pid, 0) + x / max(ticks, 1)
        if not ticks or not cards:
            return None, "nobody looked"
        most = max(use, key=use.get, default=None)
        return round(sum(use.values()), 1), f"process {most}" if most else ""

    def wait_for_quiet(self, seconds):
        """Wait until others have left every card and the processor alone for 10 s, but no
        longer than this."""
        end = time.time() + seconds
        while time.time() < end:
            before = processor()
            time.sleep(10)
            rows = [x.split() for x in self.path.read_text(encoding="utf-8", errors="replace").splitlines()]
            late = [x for x in rows if len(x) == 4 and float(x[0]) > time.time() - 10]
            used = any(x[1] != "tick" and float(x[3]) > QUIET for x in late)
            if len(late) > 3 and not used and busy(before, processor()) <= BUSY:
                return

    def stop(self):
        self.run.kill()
        self.out.close()


class Game:
    """One run of the program, in a window behind all others that never takes the keyboard."""

    def __init__(self, setup, place, arguments):
        self.setup, self.place = setup, place
        self.name = f"{place}-{setup.round}"
        folder = setup.out
        self.log, self.err = folder / f"{self.name}.frames", folder / f"{self.name}.txt"
        self.pictures, self.times, self.window = [], {}, None
        self.log.unlink(missing_ok=True)
        self.csv = folder / f"{self.name}.csv"
        self.csv.unlink(missing_ok=True)
        if frames.knows(setup.exe):
            arguments = [*arguments, "--frame-log", str(self.csv)]
        # With --frames the window does not come to the front.
        arguments = [*arguments, "--frames", "1000000000", "--window", f"{SIZE[0]}x{SIZE[1]}"]
        env = dict(
            os.environ,
            VK_ADD_LAYER_PATH=str(setup.layer),
            VK_INSTANCE_LAYERS="VK_LAYER_COSMOS_verify",
            VERIFY_LOG=str(self.log),
            VERIFY_UNCAPPED="0" if getattr(setup, "held", False) else "1",
        )
        if setup.maps:
            env["COSMOS_MAPS"] = str(setup.maps)
        self.begun = time.perf_counter()
        with open(self.err, "w") as err:
            err.write(" ".join(["#", str(setup.exe), *arguments, "\n"]))
            err.flush()
            self.run = subprocess.Popen(
                [str(setup.exe), *arguments], stdout=err, stderr=err, env=env, cwd=setup.home
            )
        while not self.window:
            time.sleep(0.02)
            self.check(60)
            self.window = next((h for h, kind, _ in windows(self.run.pid) if kind != "#32770"), None)
        # Behind all others, and not activated.
        # With COSMOS_WINDOW_AT set it already is where it was asked to be.
        keep = 0x0002 if os.environ.get("COSMOS_WINDOW_AT") else 0
        user.SetWindowPos(W.HWND(self.window), W.HWND(1), 40, 40, 0, 0, 0x0010 | 0x0001 | keep)

    # What can go wrong

    def said(self):
        return self.err.read_text(encoding="utf-8", errors="replace").split("\n", 1)[-1]

    def frames(self):
        """(ns, what, number) of every note of the layer."""
        data = self.log.read_bytes() if self.log.exists() else b""
        data = data[: len(data) // 16 * 16]
        return np.frombuffer(data, dtype=[("at", "<u8"), ("what", "<u4"), ("number", "<i4")])

    def check(self, patience=15):
        """Raise what is wrong now. The picture may stand still for so many seconds."""
        code, said = self.run.poll(), self.said()
        if code is None and "panicked" in said:
            try:
                code = self.run.wait(5)
            except subprocess.TimeoutExpired:
                pass
            said = self.said()
        if code is not None:
            # A build stops at an option that it does not know, before it opens a window.
            missing = re.search(r"panicked[^\n]*main\.rs[^\n]*\n(?:unknown argument )?(--[\w-]+)", said)
            if missing and self.window is None:
                raise Absent(f"it does not know {missing[1]} as it is used here")
            raise Fault(f"the program ended by itself, status {code}: {said.strip()[-600:]}")
        for h, kind, title in windows(self.run.pid):
            if kind == "#32770":
                raise Fault(f"a message box: {title}: {[x[0] for x in read(grab(h))]}")
        if bad := re.search(rf"[^\n]*({BAD})[^\n]*", said):
            raise Fault(f"it says: {bad[0].strip()}")
        frames = self.frames()
        # Resizing makes a swapchain out of date. Everything else below 0 is an error.
        failed = frames[(frames["what"] == 2) & (frames["number"] != -1000001004)]
        if len(failed):
            number = failed["number"][0]
            raise Fault("the graphics card was lost" if number == -4 else f"Vulkan error {number}")
        last = frames["at"][-1] / 1e9 if len(frames) else self.begun
        if time.perf_counter() - last > patience:
            raise Fault(f"no new picture for {patience} s")

    # What a player does

    def wait(self, seconds):
        end = time.perf_counter() + seconds
        while (left := end - time.perf_counter()) > 0:
            time.sleep(min(left, 0.5))
            self.check()

    def look(self, *words, whole=False):
        """The place of the first of these words on the screen, or None."""
        lines = read(grab(self.window))
        return next((box for w in words if (box := find(lines, w, whole))), None)

    def number(self, before, corner=None):
        """The number that stands before these words on the screen, or None. Small words on a
        restless picture are only read well alone: `corner` is the part to look at."""
        image = grab(self.window)
        if corner:
            image = image.crop(corner).resize([2 * (b - a) for a, b in zip(corner, corner[2:])])
        for text, *_ in read(image):
            if found := re.search(rf"([\d.,]+)\s*{before}", text):
                digits = found[1].replace(",", "").strip(".")
                return float(digits) if digits.count(".") < 2 and digits else None
        return None

    def until(self, *words, seconds=30, fault=None, whole=False):
        end = time.perf_counter() + seconds
        while time.perf_counter() < end:
            self.check()
            if box := self.look(*words, whole=whole):
                return box
            time.sleep(0.2)
        raise Late(fault or f'"{words[0]}" did not appear within {seconds} s')

    def key(self, key, times=1):
        """Press a key: a character, or the name of one."""
        code = {"left": 0x25, "right": 0x27, "esc": 0x1B, "enter": 0x0D, "space": 0x20, "[": 0xDB, "]": 0xDD}
        code = code.get(key) or ord(key.upper())
        scan = user.MapVirtualKeyW(code, 0)
        flags = 1 | scan << 16 | (key in ("left", "right")) << 24
        for _ in range(times):
            shown = self.shown()
            user.PostMessageW(self.window, 0x100, code, flags)
            time.sleep(0.05)
            # If both come within one picture, the program does not take it for a key.
            end = time.perf_counter() + 2
            while self.shown() < shown + 2 and time.perf_counter() < end:
                time.sleep(0.02)
            user.PostMessageW(self.window, 0x101, code, C.c_int32(flags | 0xC0000000).value)
            time.sleep(0.05)

    def shown(self):
        """How many pictures there were."""
        return int((self.frames()["what"] == 1).sum())

    def scale(self):
        """Pixels in a point, as Windows is set up."""
        return user.GetDpiForWindow(W.HWND(self.window)) / 96

    def mouse(self, what, how, at):
        user.PostMessageW(self.window, what, how, int(at[1]) << 16 | int(at[0]) & 0xFFFF)

    def point(self, at):
        """Move the mouse there."""
        self.mouse(0x200, 0, at)

    def press(self, at):
        self.point(at)
        time.sleep(0.05)
        self.mouse(0x201, 1, at)

    def let_go(self, at):
        self.mouse(0x202, 0, at)

    def carry(self, start, end, seconds=0.4, still=0.2):
        """With the button down, move and let go."""
        steps = max(int(seconds / 0.01), 1)
        for k in range(1, steps + 1):
            time.sleep(0.01)
            self.mouse(0x200, 1, [a + (b - a) * k / steps for a, b in zip(start, end)])
        time.sleep(still)
        self.let_go(end)

    def drag(self, start, end, seconds=0.5, still=0.0):
        """Press the mouse at `start` and let go at `end`, there `still` for so long."""
        self.press(start)
        self.carry(start, end, seconds, still)

    def wheel(self, clicks):
        """Turn the wheel over the middle of the window: above 0 is nearer."""
        middle = (SIZE[0] // 2, SIZE[1] // 2)
        point = W.POINT(*middle)
        user.ClientToScreen(W.HWND(self.window), C.byref(point))
        user.PostMessageW(self.window, 0x200, 0, middle[1] << 16 | middle[0])
        for _ in range(abs(clicks)):
            way = 120 if clicks > 0 else -120
            user.PostMessageW(self.window, 0x20A, (way & 0xFFFF) << 16, point.y << 16 | point.x & 0xFFFF)
            time.sleep(0.05)

    def click(self, box):
        x, y, w, h = box
        at = (x + w / 2, y + h / 2)
        self.drag(at, at, 0.05)

    def twice(self, at):
        """A double click, quick enough also when the computer is busy."""
        self.point(at)
        # A picture in between, or the pointer is still on the button from before.
        time.sleep(0.1)
        for _ in range(2):
            self.mouse(0x201, 1, at)
            time.sleep(0.04)
            self.mouse(0x202, 0, at)
            time.sleep(0.04)

    # What is kept of it

    def picture(self, name):
        """Save what is on the screen. It must not be black."""
        image = grab(self.window)
        lines = read(image)
        share, mean = lit(image, lines)
        path = self.setup.out / f"{self.name}-{len(self.pictures) + 1:02}-{re.sub('[^a-zA-Z0-9]+', '-', name)}.png"
        image.save(path)
        text = " | ".join(x[0] for x in lines)
        self.pictures.append(dict(name=name, file=path.name, lit=share, mean=round(mean, 2), words=text))
        if name == "fault":
            return
        if share < LIT:
            raise Fault(f"the picture {path.name} is black or empty")
        if len(image.getcolors(1 << 24)) < 100:
            raise Fault(f"the picture {path.name} is empty")

    def moves(self, seconds=1.0):
        """Fail if the picture is the same after so long."""
        a = np.asarray(grab(self.window))
        self.wait(seconds)
        if np.array_equal(a, np.asarray(grab(self.window))):
            raise Fault("the picture stands still")

    def measure(self, name, seconds=5.0):
        """Time every frame for so long, with nobody looking at the window meanwhile."""
        start, wall, before = time.perf_counter_ns(), time.time(), processor(self.run)
        time.sleep(seconds)
        end = time.perf_counter_ns()
        self.check()
        frames = self.frames()
        at = frames["at"][frames["what"] == 1]
        ms = np.diff(at[(at >= start) & (at <= end)]) / 1e6
        if len(ms) < 10:
            raise Fault(f"{len(ms)} pictures in {seconds} s")
        self.times[name] = dict(
            median=round(float(np.median(ms)), 3),
            p95=round(float(np.percentile(ms, 95)), 3),
            p99=round(float(np.percentile(ms, 99)), 3),
            longest=round(float(ms.max()), 1),
            frames=len(ms),
            processor=busy(before, processor(self.run)),
            wall=[wall, wall + seconds],
        )

    def longest(self):
        """The longest stop after the first picture, ms, and seconds from the start."""
        frames = self.frames()
        at = frames["at"][frames["what"] == 1]
        if len(at) < 3:
            return None
        # The first pictures load the program.
        gaps = np.diff(at)[2:] / 1e6
        k = int(gaps.argmax())
        return [round(float(gaps[k]), 1), round(float(at[k + 2] / 1e9 - self.begun), 1)]

    def close(self):
        """Close the window as its cross does. It must end in good order."""
        user.PostMessageW(self.window, 0x10, 0, 0)
        try:
            code = self.run.wait(30)
        except subprocess.TimeoutExpired:
            raise Fault("it does not close") from None
        if code:
            raise Fault(f"it ended with status {code}: {self.said().strip()[-600:]}")
        if bad := re.search(rf"[^\n]*({BAD})[^\n]*", self.said()):
            raise Fault(f"it says: {bad[0].strip()}")


def play(setup, place):
    """One run in one place."""
    arguments, steps = PLACES[place]
    result = dict(place=place, round=setup.round, fault=None, absent=None, dark=None)
    # Made in two steps, so that what a start that fails has left is still known.
    game = Game.__new__(Game)
    setup.screen.wake()
    before, late = processor(), None
    try:
        game.__init__(setup, place, arguments)
        steps(game)
        game.close()
    except Absent as e:
        result["absent"] = str(e)
    except Fault as e:
        result["fault"] = str(e)
        load = busy(before, processor(game.run)) if isinstance(e, Late) else 0
        if load > OVERLOAD:
            late = f"{e}, but others used {load}% of the processor. Play it again when they do not"
        if game.window and game.run.poll() is None:
            game.picture("fault")
            # The game writes down its frames when it ends by itself.
            try:
                game.close()
            except Fault:
                pass
    finally:
        if game.run.poll() is None:
            game.run.kill()
            game.run.wait()
    if dark := setup.screen.dark() or late:
        result.update(dark=dark, fault=None)
        game.times = {}
    for t in game.times.values():
        t["others"], t["who"] = setup.others.during(game.run.pid, *t.pop("wall"))
    card = [int(n) for n in game.frames()["number"][game.frames()["what"] == 4]]
    result.update(pictures=game.pictures, times=game.times, longest=game.longest(), card=card)
    result.update(stops=frames.stops(game.csv) if game.csv.exists() else [])
    return result


# ---------------------------------------------------------------------------------------------
# What a player does in each place. When the words or keys of the game change, change them here.


# The buttons at the bottom left have no words: how far they are from that corner, in
# points. A point is a pixel at 100%.
UNDO, PLAY = (42, 76), (164, 76)
# The number of orbits, at the bottom right.
ORBITS = (SIZE[0] - 300, SIZE[1] - 40, SIZE[0], SIZE[1])


def lies(lines, thing):
    """The words under this thing at the bottom, or None. A hint has the same words in it, and
    the three of them may be read as one line."""
    words = [(squeeze(t), b) for _, _, parts in lines for t, b in parts if b[1] > 0.88 * SIZE[1]]
    *size, last = [squeeze(w) for w in thing.split()]
    for k, (word, box) in enumerate(words):
        before = words[k - 1][0] if k else ""
        if word == last and (before == size[0] if size else before not in ("small", "big")):
            return around([words[k - 1][1], box]) if size else box
    return None


def lying(g, thing):
    """Wait until this thing lies at the bottom, and where its words are."""
    end = time.perf_counter() + 10
    while not (box := lies(read(grab(g.window)), thing)):
        if time.perf_counter() > end:
            raise Late(f'there is no "{thing}" at the bottom')
        g.wait(0.2)
    return box


def take(g, thing, to, still=0.4):
    """Drag a thing from the bottom to a place in the picture and let go of it there."""
    x, y, w, h = lying(g, thing)
    # It lies over its name.
    g.drag((x + w / 2, y - 30 * g.scale()), to, 0.4, still)


def press(g, button):
    """Click a button that has no words."""
    x, up = (a * g.scale() for a in button)
    g.click((x, SIZE[1] - up, 0, 0))


def named(g, name):
    """Where this name stands alone, beside its moon and not in a sentence, or None."""
    lines = read(grab(g.window))
    return next((box for text, box, _ in lines if squeeze(text) == squeeze(name)), None)


def by_name(g, name):
    """Where the moon with this name is. That stands beside it, away from the planet. It may
    be behind that, but not for longer than one time round."""
    end = time.perf_counter() + 40
    while not (box := named(g, name)):
        if time.perf_counter() > end:
            raise Late(f"{name} is not in the picture")
        g.wait(0.2)
    x, y, w, h = box
    return (x - 24 if x + w / 2 > SIZE[0] / 2 else x + w + 24, y + h / 2)


def near(g, name):
    """Bring the hand near a moon that flies, which slows time down, and say where it is. Reading
    a picture takes this script most of a second, so it does what an eye does: it follows the
    moon, and goes to where it will be by then."""
    g.point(by_name(g, name))
    time.sleep(0.2)
    seen = []
    for _ in range(2):
        at = time.perf_counter()
        x, y = by_name(g, name)
        # From one side of the planet to the other the name changes sides, so begin again.
        # A name that was read wrongly looks like that too, and leads as far away as the time line.
        if time.perf_counter() - at > 3 or (seen and np.hypot(x - seen[0][1], y - seen[0][2]) > 150):
            return x, y
        seen.append((at, x, y))
        g.point((x, y))
    (t0, x0, y0), (t1, x1, y1) = seen
    ahead = min((time.perf_counter() - t1) / (t1 - t0), 1.5)
    return x1 + (x1 - x0) * ahead, y1 + (y1 - y0) * ahead


def catch(g, name):
    """Take hold of a moon that flies. Then time waits. A busy processor can make the script
    later than any hand, so it may try a second time."""
    for _ in range(2):
        at = near(g, name)
        g.press(at)
        if g.look("Time waits"):
            return at
        g.let_go(at)
        g.wait(0.3)
        g.key("esc")
    raise Fault(f"{name} cannot be taken hold of, or time does not wait for the hand")


def open_card(g, name):
    """Click a moon, and say where its card has the buttons."""
    for _ in range(2):
        at = near(g, name)
        g.click((*at, 0, 0))
        g.wait(0.4)
        if box := g.look("Put away", whole=True):
            return box
        g.key("esc")
    raise Fault(f"a click on {name} does not open its card")


def middle(box):
    x, y, w, h = box
    return (x + w / 2, y + h / 2)


def change_a_moon(g):
    """The card at a moon, its slider, the arrow, the view from there, and Start again."""
    name = "Moon 4"
    take(g, "Moon", (1130, 700))
    g.wait(1)
    away = open_card(g, name)
    g.picture("the card at a moon")
    if not g.look("As heavy as Pluto"):
        raise Fault("the card does not say how heavy the moon is")
    # The slider is between what the card says and its buttons.
    copy, says = middle(g.until("Copy", seconds=5, whole=True)), g.until("On a round orbit", seconds=5)
    k = g.scale()
    y = says[1] + says[3] + 26 * k
    g.press((copy[0], y))
    g.carry((copy[0], y), (away[0] + away[2] + 60 * k, y))
    g.until("than Saturn's moon Titan", "than Titan", seconds=5, fault="the slider does not make the moon heavier")
    g.wait(0.5)
    g.picture("a bigger moon")
    press(g, UNDO)
    g.until("made bigger", seconds=10, fault="another size cannot be taken back")
    g.until("As heavy as Pluto", seconds=10, fault="undo does not give the moon its size back")
    # Point and click.
    g.click(g.until("Push", seconds=5, whole=True))
    g.until("Point where to push it", seconds=5, fault='"Push" does nothing')
    to = (SIZE[0] * 0.62, SIZE[1] * 0.18)
    g.point((to[0] - 40, to[1] + 40))
    g.wait(0.2)
    g.point(to)
    g.wait(0.5)
    g.picture("the way before it is pushed")
    if not g.look("Time waits"):
        raise Fault("time does not wait for the push")
    g.click((*to, 0, 0))
    g.wait(1)
    # Its card is there again, and leads close to it.
    g.click(g.until("Go there", seconds=5, fault="after a push the card is gone"))
    g.until("The whole ring", seconds=5, fault='"Go there" does not lead anywhere')
    g.wait(2)
    g.picture("close to the moon")
    g.moves()
    g.key("esc")
    g.wait(1.5)
    if g.look("The whole ring"):
        raise Fault("Esc does not lead back to the whole ring")
    # A key that is pressed by mistake.
    g.key("r")
    g.until("Started again", seconds=20, fault="R says nothing")
    g.wait(1)
    if named(g, name):
        raise Fault("Start again does not start again")
    g.picture("started again")
    press(g, UNDO)
    g.until("Undone", seconds=30, fault="Start again cannot be undone")
    g.wait(1)
    # The view stays where Start again has put it, and the moons may be beside the picture.
    if g.look("The whole ring"):
        g.key("esc")
        g.wait(1.5)
    by_name(g, name)
    g.picture("the run from before")


def ring(g):
    g.until("Grab this moon", seconds=40, fault="the ring did not open, or does not ask for the throw")
    g.picture("start")
    g.measure("slow motion", 4)
    x, y, w, h = g.until("Grab this moon", whole=True)
    # The moon is below the words, in a circle.
    moon = (x + w / 2, y + h / 2 + 66)
    g.drag(moon, (moon[0] - 260, moon[1] - 90), 0.15)
    g.wait(1)
    if g.look("Grab this moon"):
        raise Fault("the moon was not thrown")
    g.wait(5)
    g.picture("thrown")
    g.measure("after the throw", 5)
    g.moves()
    # Another one from the bottom, let go still. The two before it were moons 1 and 2.
    take(g, "Big moon", (1130, 700))
    g.wait(1)
    by_name(g, "Moon 3")
    g.picture("a moon from the bottom")
    press(g, UNDO)
    g.until("Undone", seconds=10, fault="undo does nothing")
    g.wait(1)
    g.picture("undone")
    if named(g, "Moon 3"):
        raise Fault("undo leaves the moon there")
    g.click(g.until("Do it again", seconds=5))
    g.wait(1)
    by_name(g, "Moon 3")
    # Back down with it.
    g.carry(catch(g, "Moon 3"), (SIZE[0] / 2, SIZE[1] - 90 * g.scale()))
    g.until("is put away", seconds=5, fault="a moon that is dragged to the bottom is not put away")
    g.picture("put away")
    g.wait(1)
    if named(g, "Moon 3"):
        raise Fault("the moon is still there")
    change_a_moon(g)
    g.key("left", 3)
    g.until("You went back", seconds=20)
    g.wait(1)
    g.picture("back in time")
    g.key("space")
    g.wait(3)
    g.moves()


def ice(g):
    g.until("orbits since the start", seconds=40, fault="the ice up close did not open")
    g.wait(3)
    g.picture("start")
    g.measure("clumps", 5)
    # The script throws a boulder after 14 seconds.
    g.until("Take it out", seconds=15, fault="there is no boulder")
    g.wait(3)
    g.picture("boulder")
    g.measure("after the throw", 5)
    g.moves()
    panel = (20, 80, 440, 220)
    late = g.number("orbits since", panel)
    g.picture("boulder thrown")
    g.click(g.until("Throw again", seconds=5))
    g.wait(0.5)
    g.picture("back before the throw")
    early = g.number("orbits since", panel)
    if late is None or early is None:
        raise Fault("the number of orbits is not on the screen")
    if early >= late:
        raise Fault(f'"Throw again" does not go back to before the throw: {late} orbits, then {early}')


def solar(g):
    # The script's clock begins when the asteroids are there. It throws a star at 12 s,
    # flies to the Earth at 32 s and to Saturn at 75 s, late enough for a busy computer.
    g.until("ASTEROID BELT", seconds=60, fault="the solar system did not open")
    g.wait(2)
    g.picture("start")
    g.measure("all of it", 5)
    g.wait(8)
    g.picture("star thrown")
    g.measure("after the throw", 4)
    g.key("left", 2)
    g.until("Back to the end", seconds=10, fault="it does not go back in time")
    g.picture("back in time")
    for body in ("Earth", "Saturn"):
        g.click(g.until(f"{body}: what is real here", seconds=80, fault=f"the flight to {body} does not arrive"))
        close = g.until("Close", seconds=10)
        g.wait(3)
        words = " ".join(x[0] for x in read(grab(g.window)))
        if found := re.search(r"On.y a (small map|plain).{0,80}", words):
            raise Fault(f"the map of {body} is missing: {found[0]}")
        g.click(g.look("Close") or close)
        g.wait(1)
        g.picture(body)
        g.measure(f"at {body}", 4)


def hands(g):
    """Worlds are taken from beside them: the card of the Earth is opened, it is thrown and
    that is taken back, and then the Moon. The script's clock flies to the Earth at 4 s and to the Moon at 60 s."""
    middle = (SIZE[0] / 2, SIZE[1] / 2)
    for body in ("Earth", "Moon"):
        g.until(f"{body}: what is real here", seconds=80, fault=f"the flight to {body} does not arrive")
        g.wait(1)
        # Its card opens with a click and goes away with a click beside it. Before the throw:
        # after it the view is back at the Sun, or at the Earth.
        g.click((*middle, 0, 0))
        g.until(f"As heavy as the {body}", seconds=10, fault=f"a click on {body} does not show its card")
        g.wait(1)
        g.picture(f"the card of {body}")
        g.click((SIZE[0] * 0.8, SIZE[1] * 0.75, 0, 0))
        g.wait(1)
        if g.look("Put away"):
            raise Fault("a click beside the card does not close it")
        to = (middle[0] + 260 * g.scale(), middle[1] - 60 * g.scale())
        g.press(middle)
        for k in range(1, 31):
            time.sleep(0.02)
            g.mouse(0x200, 1, [a + (b - a) * k / 30 for a, b in zip(middle, to)])
        # Parts of it too: over clouds not every letter can be read.
        words = ("Goes round", "round the", "the Sun in", "the Earth in", "12 months", "Hits", "Leaves")
        g.until(*words, seconds=15, fault=f"nothing says what becomes of {body} in the hand")
        g.wait(1)
        g.picture(f"{body} in the hand")
        # Let go on the move.
        back = (to[0] - 200 * g.scale(), to[1])
        g.carry(to, back, 0.15, 0)
        g.wait(3)
        g.picture(f"{body} thrown")
        g.measure(f"after {body} was thrown", 4)
        press(g, UNDO)
        g.until("Taken back", seconds=15, fault=f"the throw of {body} is not taken back")
        g.wait(1)
        g.picture(f"{body} is back")
        g.key("space")


def to_the_sun(g):
    """As a player goes who only opens the game: the first throw, the button that leads to
    the planets, and two clicks on the Sun, which is in the middle."""
    x, y, w, h = g.until("Grab this moon", whole=True, seconds=40, fault="the ring did not open")
    moon = (x + w / 2, y + h / 2 + 66)
    g.drag(moon, (moon[0] - 260, moon[1] - 90), 0.15)
    g.click(g.until("To the planets", seconds=40, fault="there is no way from the ring to the planets"))
    g.until("ASTEROID BELT", seconds=60, fault="the solar system did not open")
    g.until("Double-click the Sun", seconds=60, fault="the asteroids do not come")
    # The Sun is made ready beside the window.
    g.wait(4)
    g.twice((SIZE[0] / 2, SIZE[1] / 2))
    g.until("Back to the planets", seconds=20, fault="two clicks on the Sun do not lead there")


def sun(g):
    to_the_sun(g)
    button = g.until("Eruption", seconds=60, whole=True, fault="this Sun has no eruptions")
    g.wait(4)
    g.picture("the whole Sun")
    g.measure("the whole Sun", 5)
    g.moves()
    g.click(button)
    g.until("km high", seconds=10, fault='"Eruption" does nothing')
    g.wait(9)
    g.picture("an eruption")
    g.measure("an eruption", 5)
    # Fast time, and stopped.
    g.key("]", 2)
    g.until("4 minutes in a second", seconds=10, fault="time does not go faster")
    g.wait(2)
    g.picture("the eruption later")
    g.key("[", 2)
    g.key("space")
    g.until("Paused", seconds=10, fault="time on the Sun does not stop")
    g.key("space")
    g.click(g.until("Down to the loops", seconds=10))
    g.until("The whole Sun", seconds=15, fault="the way down to the loops does not lead there")
    g.wait(3)
    g.picture("low before the loops")
    g.measure("low before the loops", 5)
    g.moves()
    g.click(g.look("Eruption", whole=True) or button)
    g.until("km high", seconds=10, fault="there is no eruption from low above the ground")
    g.wait(8)
    g.picture("an eruption from low above")
    g.measure("an eruption from low above", 4)
    g.key("esc")
    g.until("ASTEROID BELT", seconds=20, fault="Esc does not lead back to the planets")
    g.wait(5)
    if g.look("Back to the planets", "km high"):
        raise Fault("something of the Sun stays on the screen among the planets")
    g.picture("back among the planets")
    g.measure("back among the planets", 4)
    g.moves()
    g.key("esc")
    g.until("Press Esc again", seconds=5)
    g.key("esc")
    g.until("To the planets", seconds=10, fault="the second Esc does not lead back to the ring")
    g.wait(1)
    g.picture("back at the ring")


def saturn(g):
    # The way out, which is there only inside.
    inside = "Back to the planets"
    # The script flies there, goes in, and throws the moon after 12 seconds in the ring.
    g.until(inside, seconds=90, fault="the door at Saturn does not open")
    g.wait(2)
    g.picture("inside")
    g.measure("in the ring", 5)
    g.wait(6)
    g.picture("moon thrown")
    g.measure("after the throw", 5)
    g.key("left", 2)
    g.until("You went back", seconds=20, fault="it does not go back in time in Saturn's ring")
    g.wait(1)
    g.picture("back in time")
    g.click(g.until("Back to the end", seconds=5))
    g.wait(2)
    if g.look("Back to the end"):
        raise Fault("the way back to the end does not lead there")
    g.until("Paused", seconds=10, fault="the way back to the end does not wait there")
    press(g, PLAY)
    # The note about a moved moon is there after a throw and not before it.
    g.until("Exploratory", seconds=5, fault="the way back to the end has lost the throw")
    # Two years, for the ice that the moon throws out: 1,250 of the outer moon's periods.
    g.key("]", 12)
    end = time.perf_counter() + 60
    # Looked at once each time: now and then the number cannot be read.
    while (g.number("orbits", ORBITS) or 0) < 1250:
        if time.perf_counter() > end:
            raise Fault("two years do not pass in a minute")
        g.wait(0.5)
    g.key("[", 12)
    g.wait(1)
    g.picture("years later")
    g.measure("years later", 4)
    middle = (SIZE[0] / 2, SIZE[1] / 2)
    # Around it and from farther away, to see all of the cloud: the night side is among these.
    g.wheel(-4)
    for k in range(4):
        # Not from where the moon may be: that would throw it once more.
        g.drag((400, 720), (660, 720))
        g.wait(1.5)
        g.picture(f"years later, turned {k + 1}")
    if not g.look(inside):
        raise Fault("the ring was left by itself")
    g.wheel(4)
    g.wait(1)
    g.key("esc")
    g.wait(5)
    if g.look(inside):
        raise Fault("the way out of the ring does not lead out")
    g.picture("from outside")
    g.measure("from outside", 4)
    # Far enough to see all of the cloud, and around it: the night side is among these.
    g.wheel(-8)
    g.wait(2)
    g.picture("from afar")
    for k in range(4):
        g.drag((middle[0] - 250, middle[1] + 200), (middle[0] + 50, middle[1] + 200))
        g.wait(1.5)
        g.picture(f"from afar, turned {k + 1}")
    g.drag((middle[0], middle[1] + 200), (middle[0], middle[1] - 100))
    g.wait(1.5)
    g.picture("from afar, higher")
    g.key("enter")
    g.until(inside, seconds=30, fault="the door does not open a second time")
    g.wait(2)
    g.picture("inside again")


def hole(g):
    g.until("A BLACK HOLE", seconds=40, fault="the black hole did not open")
    g.wait(3)
    g.picture("start")
    g.measure("accurate look", 5)
    g.key("m")
    g.wait(2)
    g.picture("movie look")
    g.measure("movie look", 5)
    g.key("m")
    g.key("1")
    g.wait(4)
    g.picture("star thrown")
    g.measure("after the throw", 5)
    g.moves()
    # It cannot go back in time. This takes the star away.
    g.key("0")
    g.wait(2)
    g.picture("star taken away")


def hole_ways(g):
    """The buttons to the black hole and back, twice from the ring and once from the planets."""
    x, y, w, h = g.until("Grab this moon", whole=True, seconds=40, fault="the ring did not open")
    moon = (x + w / 2, y + h / 2 + 66)
    g.drag(moon, (moon[0] - 260, moon[1] - 90), 0.15)
    for k in range(2):
        g.click(g.until("To the black hole", seconds=40, fault="there is no way from the ring to the black hole"))
        back = g.until("Back to the ring", seconds=60, fault="the black hole does not come")
        g.wait(2)
        g.picture(f"the hole from the ring, {k + 1}")
        g.click(back)
        g.until("To the planets", seconds=10, fault="the button does not lead back to the ring")
        g.wait(1)
        g.moves()
        g.picture(f"back at the ring, {k + 1}")
    g.click(g.look("To the planets"))
    g.until("Double-click the Sun", seconds=60, fault="the asteroids do not come")
    g.click(g.until("To the black hole", seconds=10, fault="there is no way from the planets to the black hole"))
    g.until("Back to the planets", seconds=60, fault="the black hole does not come")
    g.wait(2)
    g.picture("the hole from the planets")
    g.key("esc")
    g.until("ASTEROID BELT", seconds=10, fault="Esc does not lead back to the planets")
    g.wait(1)
    g.moves()
    g.picture("back among the planets")


def to_the_card(g):
    """Click the ice of the ring until its card is there, and say where the way down is."""
    for k in range(12):
        if box := g.look("See the ice up close"):
            return box
        # Before the planet and beside it, since a moon may be in the way.
        across, down = ((0.46, 0.55), (0.60, 0.53), (0.34, 0.53))[k % 3]
        g.click((SIZE[0] * across, SIZE[1] * down, 0, 0))
        g.wait(0.5)
    raise Fault("a click on the ring shows no card with the way to the ice")


def doors(g, rounds=20):
    """As somebody in a hurry: the way down to the ice and the one to the planets, both clicked
    before either has led anywhere, in both orders and at many distances in time. Once the
    program ended there. Then back to the ring."""
    x, y, w, h = g.until("Grab this moon", whole=True, seconds=40, fault="the ring did not open")
    moon = (x + w / 2, y + h / 2 + 66)
    g.drag(moon, (moon[0] - 260, moon[1] - 90), 0.15)
    lost = 0
    for k in range(rounds):
        planets = g.until("To the planets", seconds=40, fault="there is no way to the planets")
        ice = to_the_card(g)
        gap = (0.0, 0.05, 0.12, 0.2, 0.3, 0.4, 0.5, 0.6, 0.75, 0.9)[k // 2 % 10]
        for box in (ice, planets) if k % 2 == 0 else (planets, ice):
            g.click(box)
            time.sleep(gap)
        # Whatever came first, and then what came after it.
        end, still, stays = time.perf_counter() + 60, 0, 0
        while still < 2:
            g.wait(0.7)
            g.check()
            at_ice = g.look("orbits since the start")
            there = at_ice or g.look("ASTEROID BELT")
            still = still + 1 if there else 0
            # On a card that needs seconds for a picture a click can get lost.
            stays = stays + 1 if not there and g.look("To the planets") else 0
            if stays >= 12:
                lost += 1
                break
            if time.perf_counter() > end:
                raise Late("neither the ice nor the planets come")
        else:
            came, last = "ice" if at_ice else "planets", "planets" if k % 2 == 0 else "ice"
            print(f"doors {k + 1}: {gap} s apart, {last} clicked last, {came} came", flush=True)
        if lost > rounds // 3:
            raise Late(f"the clicks lead nowhere, {lost} times of {k + 1}")
        if k < 2:
            g.picture(f"where it leads, {k + 1}")
        for _ in range(8):
            if back := g.look("Back to the ring") or g.look("Back to the big ring"):
                g.click(back)
            elif g.look("To the planets"):
                break
            else:
                g.key("esc")
            g.wait(1.2)
    g.moves()
    g.picture("back at the ring")
    print(f"doors: {rounds} times, {lost} of them led nowhere", flush=True)


def big_ring(g):
    g.until("fps", "CONTROLS", seconds=60, fault="the ring of 10 million did not open")
    g.wait(5)
    g.picture("start")
    g.measure("untouched", 5)
    # The key takes a moon, and a click lets it go: on the left, as the panel covers the right.
    # A click that hits the panel leaves it in the hand, and time stands still.
    g.key("a")
    g.click((420, 540, 0, 0))
    g.wait(5)
    g.picture("a moon more")
    g.measure("a moon more", 5)


BELT = ["--belt", "known"]
SOLAR = ["12:throw", "32:fly=earth", "75:fly=saturn"]
AT = "--belt-at"
PLACES = {
    "ring": (["--opening", "1", "--solid"], ring),
    "ice": (["--patch", "--patch-unpaced", "--patch-at", "13:boulder=here", "--patch-at", "14:throw=20,60,60"], ice),
    "solar": ([*BELT, *(x for at in SOLAR for x in (AT, at))], solar),
    "hands": ([*BELT, AT, "4:fly=earth", AT, "60:fly=moon"], hands),
    "saturn": ([*BELT, AT, "1:fly=saturn", AT, "3:enter", "--ring-at", "12:throw=0.3,0"], saturn),
    "sun": (["--opening", "1", "--solid"], sun),
    "hole": (["--black-hole"], hole),
    "hole-ways": (["--opening", "1", "--solid"], hole_ways),
    "doors": (["--opening", "1", "--solid"], doors),
    "big-ring": (["--tracers", "10000000", "--solid"], big_ring),
}
QUICK = ["ring", "ice", "solar", "hands", "sun", "saturn", "hole"]


# ---------------------------------------------------------------------------------------------
# What comes of it


def counts(t):
    """Whether others left the computer alone while this was timed."""
    return t["others"] is not None and t["others"] <= QUIET and t["processor"] <= BUSY


def usual(results, place):
    """For each time measured in a place: its median over the runs that nobody disturbed, and
    by how much those differ, from least to most."""
    each = {}
    for r in results:
        for name, t in r["times"].items() if r["place"] == place else ():
            if counts(t):
                each.setdefault(name, []).append(t["median"])
    return {n: (float(np.median(v)), max(v) - min(v), len(v)) for n, v in each.items()}


def slower(new, base):
    """How many ms a picture may take before it counts as slower."""
    return base[0] + max(base[0] * SLOWER, 3 * base[1], AT_LEAST)


def judge(results, reference, expected):
    """Lines of the report, the faults, and what could not be judged."""
    lines, faults, unsure = [], [], []
    for place in dict.fromkeys(r["place"] for r in results):
        runs = [r for r in results if r["place"] == place]
        absent = next((r["absent"] for r in runs if r["absent"]), None)
        lines += ["", f"## {place}", ""]
        if absent:
            lines.append(f"NOT IN THIS BUILD: {absent}.")
            if place in expected:
                faults.append(f"{place}: not in this build, but expected")
            continue
        for r in runs:
            if r["fault"]:
                faults.append(f"{place}, run {r['round']}: {r['fault']}")
                lines += [f"FAILED in run {r['round']}: {r['fault']}", ""]
            if r["dark"]:
                unsure.append(f"{place}, run {r['round']}: {r['dark']}")
                lines += [f"Run {r['round']} says nothing: {r['dark']}.", ""]
        old = reference.get(place)
        base = usual(old["results"], place) if old else {}
        now = usual(results, place)
        source = f"baseline ({old['build']})" if old else "baseline"
        lines += [f"| ms a picture | now | varies by | runs | {source} | |", "|---|--:|--:|--:|--:|---|"]
        for name in dict.fromkeys(n for r in runs for n in r["times"]):
            was = base.get(name)
            if name not in now:
                least = min(
                    ((t["others"], t["processor"]) for r in runs if (t := r["times"].get(name)) and t["others"] is not None),
                    default=("?", "?"),
                )
                why = f"other programs used {least[0]}% of the graphics card and {least[1]}% of the processor"
                unsure.append(f"{place}, {name}: {why}")
                lines.append(f"| {name} | not counted | | 0 | {was[0] if was else ''} | {why} |")
                continue
            t = now[name]
            word = "no baseline"
            if was:
                bad = t[0] > slower(t, was)
                word = f"{'SLOWER, ' if bad else ''}{t[0] / was[0] - 1:+.0%}"
                if bad and t[2] < 2:
                    unsure.append(f"{place}, {name}: slower, but only one run counts")
                elif bad:
                    faults.append(f"{place}, {name}: {t[0]:.2f} ms a picture, baseline {was[0]:.2f}")
            else:
                unsure.append(f"{place}, {name}: no baseline")
            lines.append(f"| {name} | {t[0]:.2f} | {t[1]:.2f} | {t[2]} | {f'{was[0]:.2f}' if was else ''} | {word} |")
        stops = [r["longest"] for r in runs if r["longest"]]
        if stops:
            lines += ["", "Longest stop of each run: " + ", ".join(f"{ms:.0f} ms at {at:.0f} s" for ms, at in stops) + "."]
        if any(r.get("asked_again") for r in runs):
            lines += ["", "Windows gave the bare ground of the window instead of its picture, and was asked again: " + ", ".join(f"{r.get('asked_again', 0)} times" for r in runs) + "."]
        # Where the time of a long one went is only known here, not once it is reported.
        if any(r.get("stops") for r in runs):
            lines += ["", f"Pictures that took over {frames.LONG:.0f} ms, and what in them did:", ""]
            for k, r in enumerate(runs, 1):
                lines += [f"- run {k}, {ms} ms at {at} s: {text}" for ms, at, text in r.get("stops", [])]
        lines += ["", "Pictures to look at:", ""]
        for p in (p for r in runs if not r["dark"] for p in r["pictures"] if p["name"] != "fault"):
            least = min((q["lit"] for r in (old or {}).get("results", []) for q in r["pictures"] if r["place"] == place and q["name"] == p["name"]), default=0)
            if p["lit"] < DIM * least:
                faults.append(f"{place}: {p['file']} is almost black: {p['lit']:.1%} of it is lit, {least:.1%} in the baseline")
        light = {p["name"]: p for r in (old or {}).get("results", []) if r["place"] == place for p in r["pictures"]}
        for p in next((r for r in runs if not r["dark"]), runs[0])["pictures"]:
            was = light.get(p["name"])
            odd = was and not 1 / 3 < (p["lit"] + 1e-4) / (was["lit"] + 1e-4) < 3
            word = f" **LOOK: {p['lit']:.1%} of it is lit, {was['lit']:.1%} in the baseline**" if odd else ""
            lines.append(f"- `{p['file']}`{word}")
    return lines, faults, unsure


def load_reference(folder):
    """The baseline of each place, from the build that `reference.json` names for it."""
    which = folder / "reference.json"
    if not which.exists():
        return {}
    found = {}
    for place, build in json.loads(which.read_text()).items():
        file = folder / build / "results.json"
        if file.exists():
            found[place] = json.loads(file.read_text())
    return found


def maps(setup):
    """The planets' maps that this program should find, with their sizes."""
    name = setup.exe.stem.removeprefix("cosmos-")
    beside = [setup.exe.with_name(f"maps-{name}"), setup.exe.with_name("maps")]
    folders = [setup.maps] if setup.maps else [*beside, setup.home / "target/data/maps-ready"]
    folder = next((f for f in folders if f.is_dir()), None)
    return {"folder": str(folder), **{f.name: f.stat().st_size for f in sorted(folder.glob("*.map"))}} if folder else {}


class Setup:
    pass


def main_checkout():
    out = subprocess.run(["git", "worktree", "list", "--porcelain"], cwd=HERE, capture_output=True, text=True)
    return Path(out.stdout.split("\n")[0].removeprefix("worktree "))


def build_layer(folder):
    """Compile layer.rs, if it is not there or older."""
    folder.mkdir(parents=True, exist_ok=True)
    source, dll = HERE / "layer.rs", folder / "verify_layer.dll"
    if not dll.exists() or dll.stat().st_mtime < source.stat().st_mtime:
        line = ["rustc", "--edition", "2024", "-O", "--crate-type", "cdylib", "-o", str(dll), str(source)]
        subprocess.run(line, check=True, cwd=HERE)
    about = dict(
        name="VK_LAYER_COSMOS_verify",
        type="GLOBAL",
        library_path=str(dll),
        api_version="1.4.0",
        implementation_version="1",
        description="Notes when each picture is shown",
    )
    (folder / "verify.json").write_text(json.dumps(dict(file_format_version="1.0.0", layer=about)))
    return folder


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("exe", nargs="?", type=Path, help="the program; without it, this checkout is built")
    p.add_argument("--places", help=f"some of {','.join(PLACES)}")
    p.add_argument("--full", action="store_true", help="also a ring of 10 million, and each place three times")
    p.add_argument("--repeat", type=int, help="times that each place is played")
    p.add_argument("--expect", default="", help="places that must be in this build, or all")
    p.add_argument("--maps", type=Path, help="folder of the planets' maps")
    p.add_argument("--out", type=Path, help="where pictures and times go")
    p.add_argument("--baseline", type=Path, help="folder with reference.json")
    p.add_argument("--quiet-first", type=float, default=0, metavar="MINUTES", help="wait so long for other programs to leave the graphics card alone")
    a = p.parse_args()
    s = Setup()
    s.home = main_checkout()
    own = HERE.parents[2]
    if a.exe is None:
        subprocess.run(["cargo", "build", "--release", "-p", "cosmos-viewer"], cwd=own, check=True)
        a.exe = own / "target/release/cosmos-viewer.exe"
    s.exe = a.exe.resolve(strict=True)
    s.maps = a.maps and a.maps.resolve(strict=True)
    s.out = (a.out or s.home / "target/verify/runs" / f"{time.strftime('%m%d-%H%M%S')}-{s.exe.stem}").resolve()
    if (s.out / "results.json").exists():
        sys.exit(f"{s.out} holds results already")
    s.out.mkdir(parents=True, exist_ok=True)
    s.layer = build_layer(HERE.parents[2] / "target/verify/layer")
    places = a.places.split(",") if a.places else list(PLACES) if a.full else QUICK
    if unknown := set(places) - set(PLACES):
        p.error(f"no such place: {unknown}")
    expected = places if a.expect == "all" else [x for x in a.expect.split(",") if x]
    if unknown := set(expected) - set(places):
        p.error(f"expected, but not among the places to play: {unknown}")
    reference = load_reference(a.baseline or s.home / "target/verify/baseline")
    repeat = a.repeat or (3 if a.full else 1)
    s.others, s.screen = Others(s.out), Screen()
    results, began = [], time.time()
    try:
        for s.round in range(1, 4 if repeat < 3 else repeat + 1):
            for place in places:
                before = [r for r in results if r["place"] == place]
                if any(r["absent"] or r["fault"] for r in before):
                    continue
                # Once more if it seems slower, since one run can be slow by chance, or if
                # others were in the way and may be gone.
                _, slow, unsure = judge(before, reference, [])
                again = slow or a.quiet_first and any("other programs" in x for x in unsure) or any(r["dark"] for r in before[-1:])
                if s.round > repeat and not again:
                    continue
                s.others.wait_for_quiet(a.quiet_first * 60)
                ASKED.clear()
                r = play(s, place)
                r["asked_again"] = len(ASKED)
                results.append(r)
                print(f"{place}, run {s.round}: {r['dark'] or r['fault'] or r['absent'] or 'played'}", flush=True)
    finally:
        s.others.stop()
    lines, faults, unsure = judge(results, reference, expected)
    own_maps, others_maps = maps(s), reference.get("solar", {}).get("maps", {})
    if "solar" in places and not any(r["absent"] for r in results if r["place"] == "solar"):
        for name in sorted({*own_maps, *others_maps} - {"folder"}) if others_maps else ():
            if own_maps.get(name) != others_maps.get(name):
                unsure.append(
                    f"{name} is not that of the baseline: {own_maps.get(name)} bytes in {own_maps.get('folder')}, "
                    f"there {others_maps.get(name)} in {others_maps.get('folder')}. An old map looks wrong and nothing says so"
                )
    broken = {k: v for k, v in os.environ.items() if k in ("VERIFY_SLOW_MS", "VERIFY_LOSE_AT")}
    head = [f"# {'FAILED' if faults else 'No fault found' if not unsure else 'No fault found, but not all could be judged'}: {s.exe.name}", ""]
    head += [f"{s.exe}, {time.strftime('%d %B %Y, %H:%M')}, {(time.time() - began) / 60:.0f} minutes."]
    head += [f"Broken on purpose: {broken}."] if broken else []
    for title, each in (("Faults", faults), ("Not judged", unsure)):
        head += ["", f"{title}:", "", *(f"- {x}" for x in each)] if each else []
    text = "\n".join([*head, *lines, ""])
    (s.out / "report.md").write_text(text, encoding="utf-8")
    kept = dict(build=s.exe.stem, exe=str(s.exe), bytes=s.exe.stat().st_size, broken=broken, maps=own_maps, results=results)
    (s.out / "results.json").write_text(json.dumps(kept, indent=1), encoding="utf-8")
    print(text)
    print(f"All of it is in {s.out}")
    sys.exit(1 if faults else 3 if unsure else 0)


if __name__ == "__main__":
    main()
