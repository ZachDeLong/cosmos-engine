"""The ice close up from seven places, before and now (research/notes/ring-pieces.md).

    python scripts/ring-pieces-sheet.py draw EXE FOLDER [--only NAME,NAME] [--size 2560x1440]
        [--sizes RATIO]
    python scripts/ring-pieces-sheet.py sheet BEFORE NOW SHEET.png

With --sizes, the largest pieces are so many times as large as the smallest.

"draw" makes the pictures without a window, as look-sheet.py does, and prints the times. "sheet"
puts two such folders side by side. Needs Pillow, and ffmpeg on the path.
"""
import importlib.util, sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

here = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("look", here / "look-sheet.py")
look = importlib.util.module_from_spec(spec)
spec.loader.exec_module(look)


def view(yaw, pitch, distance, *more):
    sets = [f"view={yaw},{pitch},{distance}", *more]
    return ["--patch", *[x for s in sets for x in ("--patch-set", s)]]


# The Sun stands 0.444 high at yaw 5.325. Name, picture to look at, what the program is told.
VIEWS = [
    ("default", 900, ["--patch"]),
    ("very near", 900, view(0.52, 0.35, 0.09)),
    ("low against the Sun", 900, view(2.183, 0.08, 0.7)),
    ("Sun behind the camera", 900, view(5.325, 0.444, 0.6)),
    ("from above", 900, view(0.52, 1.5, 0.9)),
    ("dense with clumps", 900, view(0.52, 0.3, 0.7, "density=1.5", "hill=0.9", "warm=1500")),
    ("far", 900, view(4.0, 0.4, 14)),
]


def file(folder, name):
    return Path(folder) / (name.replace(" ", "-") + ".png")


def draw(exe, folder, only, size, ratio):
    Path(folder).mkdir(parents=True, exist_ok=True)
    for name, frame, args in VIEWS:
        if only and name not in only:
            continue
        if ratio:
            args = [*args, "--patch-set", f"sizes={ratio}"]
        _, says = look.draw(Path(exe).resolve(), name, frame, args, size, Path(folder).resolve())
        print(f"{name}: {says}", flush=True)


def sheet(before, now, out):
    wide, tall, foot = 1280, 720, 40
    all_of_it = Image.new("RGB", (2 * wide, len(VIEWS) * (tall + foot)), (24, 24, 28))
    pen, font = ImageDraw.Draw(all_of_it), ImageFont.load_default(24)
    for k, (name, _, _) in enumerate(VIEWS):
        for side, (folder, what) in enumerate([(before, "before"), (now, "now")]):
            x, y = side * wide, k * (tall + foot)
            if file(folder, name).exists():
                one = Image.open(file(folder, name)).convert("RGB")
                all_of_it.paste(one.resize((wide, tall), Image.LANCZOS), (x, y))
            pen.text((x + 12, y + tall + 6), f"{name}, {what}", font=font, fill=(225, 225, 225))
    all_of_it.save(out)


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["draw"] and len(a) >= 3:
        more = dict(zip(a[3::2], a[4::2]))
        only = [x.strip() for x in more.get("--only", "").split(",") if x.strip()]
        draw(a[1], a[2], only, more.get("--size", "2560x1440"), more.get("--sizes"))
    elif a[:1] == ["sheet"] and len(a) == 4:
        sheet(*a[1:])
    else:
        sys.exit(__doc__)
