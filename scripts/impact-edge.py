"""Measures of research/notes/impact-edge.md on stills of the Moon's hit: `impact-edge.py NAME`.

The stills are those of `how_long_pictures_of_moons_take` (2560 x 1440, five radii away, from
the side of the Sun): target/handover/moons-NAME-HOURS.png.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent.parent / "target" / "handover"
MIDDLE, WIDE = (1280.0, 720.0), 429.0
# Where the Earth was when the Moon's place below was read.
USUAL = 1277.0
# The Moon while it is whole: middle and radii, in pixels.
MOON = {"00.03": (1306.0, 720.0, 137.0, 127.0), "00.05": (1345.0, 718.0, 127.0, 121.0)}


def picture(name, hours):
    im = np.asarray(Image.open(HERE / f"moons-{name}-{hours}.png").convert("RGB")).astype(float)
    return np.roll(im, round(USUAL - earth(im)), axis=1)


def earth(im):
    """Where the Earth is: not at the same place in each run of the program. By its left side."""
    y = np.arange(-200, 201, 5)
    left = np.array([np.nonzero(im[720 + k].max(-1) > 70)[0][:1].sum() for k in y])
    return float(np.median(left + np.sqrt(WIDE**2 - y**2)))


def along(im, x, y):
    x, y = np.clip(x, 0, im.shape[1] - 2), np.clip(y, 0, im.shape[0] - 2)
    i, j = x.astype(int), y.astype(int)
    a, b = (x - i)[..., None], (y - j)[..., None]
    top = im[j, i] * (1 - a) + im[j, i + 1] * a
    return top * (1 - b) + (im[j + 1, i] * (1 - a) + im[j + 1, i + 1] * a) * b


def rings(im, middle, wide, r, angles):
    """Rows: angles; columns: ways out."""
    a = np.radians(angles)[:, None]
    return along(im, middle[0] + np.cos(a) * r * wide[0], middle[1] - np.sin(a) * r * wide[1])


def slide(x, n, f):
    pad = np.pad(x, ((0, 0), (n // 2, n // 2)), mode="edge")
    return f(np.lib.stride_tricks.sliding_window_view(pad, n, axis=1), axis=2)


def thin(x, n, dark):
    """How far thin lines across the way stand out: closing or opening against the picture."""
    f, g = (np.max, np.min) if dark else (np.min, np.max)
    return np.abs(slide(slide(x, n, f), n, g) - x)


def main(name):
    for hours, (cx, cy, a, b) in MOON.items():
        im = picture(name, hours)
        r = np.arange(0.80, 1.12, 1 / a)
        all = rings(im, (cx, cy), (a, b), r, np.arange(0, 360, 1.0)).mean(axis=2)
        dip = thin(all, 11, True).max(axis=1)
        print(f"1 seam at {hours} h: a dark line of {np.median(dip):.1f} of 255 in the median, {np.percentile(dip, 90):.1f} in the worst tenth")
    for hours in ("00.12", "00.18", "00.30"):
        im = picture(name, hours)
        r = np.arange(0.05, 0.97, 1 / WIDE)
        p = rings(im, MIDDLE, (WIDE, WIDE), r, np.arange(100, 260, 1.0))
        hot = (p[..., 0] - p[..., 2]) / 255
        hot = slide(hot, 3, np.mean)
        ways = []
        for row in hot:
            full = np.percentile(row, 90)
            if full < 0.3:
                continue
            strong, weak = np.nonzero(row > 0.6 * full)[0], np.nonzero(row > 0.15 * full)[0]
            ways.append((weak[-1] - strong[-1]) / WIDE * 6371)
        print(f"2 border at {hours} h: from glowing to not in {np.median(ways):.0f} km (tenths {np.percentile(ways, 10):.0f} to {np.percentile(ways, 90):.0f})")
    for hours in ("00.12", "00.18"):
        im = picture(name, hours)
        r = np.arange(0.94, 1.06, 1 / WIDE)
        p = rings(im, MIDDLE, (WIDE, WIDE), r, np.r_[-45:45:0.5])
        line = thin(p[..., 2], 11, False).max(axis=1)
        print(f"4 old edge at {hours} h: a bright line of {np.median(line):.1f} of 255 in the median")
    flat = [rings(picture(name, h), MIDDLE, (WIDE, WIDE), np.array([0.965, 0.975, 0.985]), np.arange(60, 300, 0.5)).mean(axis=2) for h in ("00.03", "00.05")]
    flat = [np.abs(p[3:] - p[:-3]).mean() for p in flat]
    print(f"4 rim of the ground: contrast along it {flat[1]:.1f} at 00.05 h, {flat[0]:.1f} at 00.03 h")
    im = picture(name, "00.05")
    cx, cy, a, b = MOON["00.05"]
    p = rings(im, (cx, cy), (a, b), np.arange(0.70, 0.90, 1 / a), np.arange(0, 360, 1.0))
    m = p.reshape(-1, 3).mean(axis=0)
    print(f"3 the Moon's outer part at 00.05 h: red over blue {m[0] / m[2]:.2f}")
    for hours in ("01.20", "02.00"):
        im = picture(name, hours)
        yy, xx = np.mgrid[0:1440, 0:2560]
        disc = np.hypot(xx - MIDDLE[0], yy - MIDDLE[1]) < WIDE
        c = im[disc]
        glows = ((c[:, 0] - c[:, 2]) > 90).mean()
        print(f"9 aftermath at {hours} h: brightness {c.mean():.0f}, {100 * glows:.0f}% glows")


main(sys.argv[1])
