"""One picture with a fixed view of every place of the game, for docs/LOOK.md.

    python scripts/look-sheet.py EXE SHEET.png [--only NAME,NAME] [--size 2560x1440] [--commit TEXT] [--lock FOLDER]

EXE is the built program, best the one out of the package. No window is shown: each view is
the program itself, recording as `--record-hidden` does, with its own scripts. Below each view
stand its name, two times (median and 99% of the last 120 frames), and the commit. "picture" is
the time from one picture to the next, with the recorder's own work in it; "card" is how long the
card works on one, with the steps of the simulation, which fill up a frame on purpose in the ice. The single pictures, 2560x1440, are kept in a folder beside the sheet. Needs Pillow,
and ffmpeg on the path. With --lock each view waits until it can make that folder, and takes it
away again: so several who share a graphics card take turns.
"""
import argparse, csv, os, subprocess, sys, tempfile, time
from contextlib import contextmanager
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


def at(*cues):
    return [x for c in cues for x in ("--belt-at", c)]


BELT = ["--belt", "known"]
BREAK = [*BELT, "--break-worlds"]
# With its buttons, for which the picture makes room as it does for a player.
RING = ["--opening", "1", "--solid", "--record-hud"]
# Name, frame to look at, what the program is told. The black hole goes by the clock and not by
# frames, so its star is not at the same point on every card. No arguments: it cannot be drawn so.
VIEWS = [
    ("ring from the start", 240, RING),
    ("throw and hit", 420, [*RING, "--tracers", "10000000"]),
    # Late, because a recording makes the kernels between its pictures and takes some 900 for all.
    ("ring against the Sun", 1100, ["--solid", "--tracers", "10000000", "--record-view", "0:1.57,0.08,1.6,0,0,0"]),
    ("moon in the hand", 0, None),
    ("Earth", 1100, BELT + at("1:pause", "2:fly=earth")),
    ("Jupiter", 1100, BELT + at("1:pause", "2:fly=jupiter")),
    ("Saturn with its ring", 1100, BELT + at("1:pause", "2:fly=saturn")),
    ("a moon close up", 1100, BELT + at("1:pause", "2:fly=moon")),
    ("belt", 500, BELT + at("1:pause")),
    ("Sun, whole", 1300, BELT + at("1:pause", "2:fly=sun")),
    ("Sun, low", 2000, BELT + at("1:pause", "2:fly=sun", "14:loops")),
    ("eruption", 2100, BELT + at("1:pause", "2:fly=sun", "14:eruption")),
    ("black hole, as it is", 900, ["--black-hole"]),
    ("black hole, as in films", 900, ["--black-hole", "--hole-set", "film=1"]),
    # Without the gas: with it a star that is asked for so never comes to a hole that spins.
    ("star falling in", 900, ["--black-hole", "--no-gas-star", "--hole-set", "star=1"]),
    ("ice close up", 900, ["--patch"]),
    ("ice of many sizes", 900, ["--patch", "--patch-set", "sizes=10"]),
    ("our Moon hits the Earth", 1500, BREAK + at("2:crash=moon", "3:fly=earth")),
    ("Dione hits Rhea", 1500, BREAK + at("2:crash=dione", "3:fly=rhea")),
    ("the same, later", 3600, BREAK + at("2:crash=dione", "3:fly=rhea")),
    # Its star takes some 26 seconds to be ready, and the stream meets itself 100 seconds later.
    ("star torn as gas", 9000, ["--gas-star", "--hole-set", "spin=0", "--hole-set", "star=1"]),
]


@contextmanager
def turn(lock):
    while lock:
        try:
            lock.mkdir()
            break
        except FileExistsError:
            time.sleep(0.5)
    try:
        yield
    finally:
        if lock:
            lock.rmdir()


def draw(exe, name, frame, args, size, folder):
    picture = folder / (name.replace(" ", "-").replace(",", "") + ".png")
    picture.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory() as t:
        log = Path(t) / "log.csv"
        # The video is thrown away. It is what lets the program run without showing itself.
        hidden = ["--record", str(Path(t) / "x.mp4"), "--record-hidden", "--record-seconds", "600"]
        more = ["--window", size, "--screenshot", str(picture), "--after", str(frame), "--frame-log", str(log)]
        quiet = 0x08000000 if os.name == "nt" else 0
        run = subprocess.run([str(exe), *args, *hidden, *more], capture_output=True, text=True,
                             errors="replace", timeout=240, creationflags=quiet)
        if not picture.exists():
            return None, "no picture: " + " ".join(run.stderr.split())[-160:]
        rows = log.read_text().splitlines()
        # Two columns are called "steps".
        head = rows[1].split(",")
        says = []
        for column, name in (("ms", "picture"), ("card_clock", "card")):
            at = head.index(column)
            took = sorted(float(r[at] or 0) for r in csv.reader(rows[2:][-120:]) if len(r) > at)
            took = [x for x in took if x > 0]
            if took:
                says.append(f"{name} {took[len(took) // 2]:.1f}, 99% {took[int(0.99 * (len(took) - 1))]:.1f} ms")
        return picture, "   ".join(says) or "no times"


def main():
    p = argparse.ArgumentParser()
    p.add_argument("exe", type=Path)
    p.add_argument("sheet", type=Path)
    p.add_argument("--only", default="")
    p.add_argument("--size", default="2560x1440")
    p.add_argument("--commit", default="")
    p.add_argument("--lock", type=Path)
    a = p.parse_args()
    here = Path(__file__).resolve().parent
    commit = a.commit or subprocess.run(["git", "-C", str(here), "rev-parse", "--short", "HEAD"],
                                        capture_output=True, text=True).stdout.strip()
    folder = a.sheet.resolve().with_suffix("")
    folder.mkdir(parents=True, exist_ok=True)
    only = [x.strip() for x in a.only.split(",") if x.strip()]
    views = [v for v in VIEWS if not only or v[0].replace(",", "") in only]
    wide, tall, foot, cols = 960, 540, 44, 4
    rows = -(-len(views) // cols)
    sheet = Image.new("RGB", (cols * wide, rows * (tall + foot)), (24, 24, 28))
    pen = ImageDraw.Draw(sheet)
    font = ImageFont.load_default(22)
    for k, (name, frame, args) in enumerate(views):
        x, y = k % cols * wide, k // cols * (tall + foot)
        if args is None:
            picture, says = None, "cannot be drawn without a window yet"
        else:
            with turn(a.lock):
                picture, says = draw(a.exe.resolve(), name, frame, args, a.size, folder)
        if picture:
            sheet.paste(Image.open(picture).convert("RGB").resize((wide, tall), Image.LANCZOS), (x, y))
        else:
            pen.text((x + 30, y + tall // 2), "left empty", font=font, fill=(150, 150, 150))
        pen.text((x + 12, y + tall + 8), f"{name}   {says}   {commit}", font=font, fill=(225, 225, 225))
        print(f"{name}: {says}", flush=True)
    sheet.save(a.sheet)
    print(a.sheet.resolve())


if __name__ == "__main__":
    main()
