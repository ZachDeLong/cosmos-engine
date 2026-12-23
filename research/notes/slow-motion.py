"""The strip and the clip of research/notes/slow-motion.md.

    slow_motion frames solid|about FILE      (crates/cosmos-gpu/examples), old and new code
    python slow-motion.py strip OUT.png SOLID_OLD SOLID_NEW ABOUT_OLD ABOUT_NEW
    python slow-motion.py clip OUT.mp4 OLD NEW

The files hold the same frames of a run: a moon on its way through the ring,
at 0.03 moon periods and 60 frames a second, seen from above and turning with it.
"""

import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

WIDE = 0.075  # half the picture, in orbits of the starting moon
SIDE = 720
MOON = 0.022


def frames(path):
    raw = open(path, "rb").read()
    at, all = 0, []
    while at < len(raw):
        n = int.from_bytes(raw[at : at + 4], "little")
        all.append(np.frombuffer(raw, "<f4", 5 * n, at + 4).reshape(n, 5))
        at += 4 + 20 * n
    return all


def add(image, points, weight):
    """Points as light, shared between the four nearest pixels."""
    x = (points[:, 1] / WIDE + 1) * SIDE / 2
    y = (1 - points[:, 0] / WIDE) * SIDE / 2
    i, j = np.floor(x).astype(int), np.floor(y).astype(int)
    ok = (i >= 0) & (j >= 0) & (i < SIDE - 1) & (j < SIDE - 1)
    i, j, fx, fy = i[ok], j[ok], (x - i)[ok], (y - j)[ok]
    for di, dj, w in [(0, 0, (1 - fx) * (1 - fy)), (1, 0, fx * (1 - fy)),
                      (0, 1, (1 - fx) * fy), (1, 1, fx * fy)]:
        np.add.at(image, (j + dj, i + di), w * weight)


def picture(image, gain, text):
    light = 1 - np.exp(-image * gain)
    rgb = (light[..., None] * np.array([255, 236, 205])).astype(np.uint8)
    out = Image.fromarray(rgb)
    draw = ImageDraw.Draw(out)
    r = MOON / WIDE * SIDE / 2
    draw.ellipse([SIDE / 2 - r, SIDE / 2 - r, SIDE / 2 + r, SIDE / 2 + r], fill=(95, 95, 100))
    label(out, text)
    return out


def label(image, text):
    font = ImageFont.truetype("arial.ttf", 26)
    ImageDraw.Draw(image).text(
        (16, 12), text, fill=(255, 255, 255), font=font, stroke_width=3, stroke_fill=(0, 0, 0))


def side_by_side(parts):
    out = Image.new("RGB", (sum(p.width for p in parts) + 8 * (len(parts) - 1), SIDE), (70, 70, 70))
    at = 0
    for p in parts:
        out.paste(p, (at, 0))
        at += p.width + 8
    return out


def paths(all, end, text):
    """Where one particle in 25 goes in the 16 frames before a step ends (blue) and
    after it (yellow). Red: from where it would be if it had gone on, to where it is.
    """
    out = Image.new("RGB", (2 * SIDE, 2 * SIDE), (8, 8, 12))
    draw = ImageDraw.Draw(out)
    at = {}
    for k in range(end - 16, end + 16):
        for f in all[k]:
            if int(f[4]) % 25 == 0:
                spot = ((f[1] / WIDE + 1) * SIDE, (1 - f[0] / WIDE) * SIDE)
                at.setdefault(int(f[4]), {})[k] = spot
    for path in at.values():
        for k, p in path.items():
            if k + 1 in path and k + 1 != end:
                draw.line([p, path[k + 1]], fill=(120, 170, 255) if k < end else (255, 214, 110), width=3)
        if all_there(path, end):
            (a, b, c) = (path[end - 2], path[end - 1], path[end])
            on = (2 * b[0] - a[0], 2 * b[1] - a[1])
            draw.line([b, on], fill=(120, 170, 255), width=3)
            if np.hypot(c[0] - on[0], c[1] - on[1]) > 3:
                draw.line([on, c], fill=(255, 60, 60), width=4)
    r = MOON / WIDE * SIDE
    draw.ellipse([SIDE - r, SIDE - r, SIDE + r, SIDE + r], fill=(95, 95, 100))
    out = out.resize((SIDE, SIDE), Image.LANCZOS)
    label(out, text)
    return out


def all_there(path, end):
    return all(k in path for k in (end - 2, end - 1, end))


def strip(out, files):
    """A row for each pair of files. A step takes 51 frames; one ends at frame 81."""
    whole = Image.new("RGB", (2 * SIDE + 8, SIDE * len(files) // 2 + 8 * (len(files) // 2 - 1)), (70, 70, 70))
    for k in range(0, len(files), 2):
        kind = ["Solid moon", "Not solid"][k // 2]
        pair = [paths(frames(f), 81, f"{kind}, {n}") for f, n in zip(files[k:], ["before", "now"])]
        whole.paste(side_by_side(pair), (0, k // 2 * (SIDE + 8)))
    whole.quantize(48).save(out, optimize=True)


def clip(out, old, new):
    size = f"{2 * SIDE + 8}x{SIDE}"
    to = subprocess.Popen(
        ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", size,
         "-r", "60", "-i", "-", "-pix_fmt", "yuv420p", "-crf", "23", out], stdin=subprocess.PIPE)
    for pair in zip(frames(old), frames(new)):
        parts = []
        for f, n in zip(pair, ["Before", "Now"]):
            image = np.zeros((SIDE, SIDE))
            add(image, f, 1.0)
            parts.append(picture(image, 1.2, n))
        to.stdin.write(side_by_side(parts).tobytes())
    to.stdin.close()
    to.wait()


if sys.argv[1] == "strip":
    strip(sys.argv[2], sys.argv[3:])
else:
    clip(*sys.argv[2:])
