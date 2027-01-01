"""Measures of research/notes/first-contact.md on stills of the Moon's hit: `first-contact.py NAME KEEP`.

The stills are those of `how_long_pictures_of_moons_take` (2560 x 1440, five radii away, from the
side of the Sun): target/handover/moons-NAME-HOURS.png. KEEP is the folder with the kept moments
that they were drawn from (`COSMOS_KEEP`).
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

HERE = Path(__file__).resolve().parent.parent / "target" / "handover"
MIDDLE, WIDE = (1280.0, 720.0), 429.0
PIECES, CELLS = 101376, 48 * 48


def middle_of(im):
    """Where the Earth is: it is not at the same place in each run of the program, nor at each moment. By its left side, which is not hit."""
    y = np.arange(-200, 201, 5)
    left = np.array([np.nonzero(im[720 + k].max(-1) > 70)[0][:1].sum() for k in y])
    return float(np.median(left + np.sqrt(WIDE**2 - y**2))), 720.0


def picture(name, hours):
    return np.asarray(Image.open(HERE / f"moons-{name}-{hours:05.2f}.png").convert("RGB")).astype(float)


def kept(folder, hours):
    raw = np.fromfile(Path(folder) / f"45,1,100000,earth-{hours:05.2f}", dtype=np.uint8)
    at, own = 8, {}
    for name, size, kind in [("place", 16, "f4"), ("guess", 16, "f4"), ("clock", 0, "u4"), ("state", 16, "u4"), ("dense", 16, "f4"), ("lean", 16, "f4")]:
        n = 64 if name == "clock" else size * PIECES
        own[name] = np.frombuffer(raw[at : at + n].tobytes(), kind).reshape(-1, 4)
        at += n
    own["bodies"] = np.frombuffer(raw[at : at + 128].tobytes(), "f4").reshape(2, 4, 4)
    at += 128
    own["skins"] = np.frombuffer(raw[at : at + 16 * PIECES].tobytes(), "f4").reshape(-1, 4)
    own["map"] = np.frombuffer(raw[at + 16 * PIECES :].tobytes(), "f4").reshape(-1, CELLS, 4)
    return own


def on_screen(x, sun_side=5.0 * 1.0):
    """Where a place of the run is in the picture. The Sun stands 3 degrees beside -y there."""
    a = np.radians(3.2)
    right = x[..., 0] * np.cos(a) + x[..., 1] * np.sin(a)
    deep = -(-x[..., 0] * np.sin(a) + x[..., 1] * np.cos(a))
    k = WIDE / 1.018 * np.sqrt(sun_side**2 - 1) / (sun_side - deep)
    return MIDDLE[0] + right * k, MIDDLE[1] - x[..., 2] * k


def aim(own, im):
    """Sets where the middle of the run is in this picture, and says where the Earth is."""
    global MIDDLE
    MIDDLE = 0.0, 720.0
    earth = middle_of(im)[0]
    MIDDLE = earth - on_screen(own["bodies"][0, 0, :3])[0], 720.0
    return earth


def along(im, x, y):
    return np.stack([ndimage.map_coordinates(im[..., c], [y, x], order=1, mode="nearest") for c in range(im.shape[-1])], -1)


def collar(name, folder):
    """Row 6: light around the Moon by direction, in the picture and in the run."""
    for hours in (0.03, 0.05):
        own, im = kept(folder, hours), picture(name, hours)
        aim(own, im)
        moon = own["bodies"][1, 0]
        cx, cy = on_screen(moon[:3])
        angles = np.radians(np.arange(0, 360, 5) + 2.5)
        r = np.arange(60, 330)
        p = along(im, cx + np.cos(angles)[:, None] * r, cy - np.sin(angles)[:, None] * r)
        # Light before the film's curve (1 - 1 / (1 + x / 2)^2, then sRGB): how much more red than blue.
        q = p / 255
        q = np.where(q < 0.04045, q / 12.92, ((q + 0.055) / 1.055) ** 2.4).clip(0, 0.985)
        light = 2 * (1 / np.sqrt(1 - q) - 1)
        seen = np.clip(light[..., 0] - light[..., 2] - 0.15, 0, None).sum(1)
        number = own["state"][:, 2]
        melted = own["skins"][number, 0] >= 0
        x = own["place"][:, :3]
        far = np.linalg.norm(x - own["bodies"][0, 0, :3], axis=1)
        use = melted & (own["place"][:, 3] > 0) & (far > 0.99)
        px, py = on_screen(x[use])
        way = np.degrees(np.arctan2(cy - py, px - cx)) % 360
        out = np.hypot(px - cx, py - cy)
        run = np.histogram(way[out > 95], bins=72, range=(0, 360))[0].astype(float)
        wrap = lambda v: ndimage.gaussian_filter1d(v, 2.0, mode="wrap")
        a, b = wrap(seen), wrap(run)
        uneven = lambda v: v.std() / v.mean()
        print(f"6 collar at {hours} h: uneven {uneven(a):.2f} in the picture, {uneven(b):.2f} in the run ({uneven(a) / uneven(b):.2f}); alike {np.corrcoef(a, b)[0, 1]:.2f}")


def shape(folder):
    """Row 2: the Moon as drawn against its pieces."""
    j, i = np.mgrid[0:48, 0:48]
    x, y = (i + 0.5) / 24 - 1, (j + 0.5) / 24 - 1
    z = 1 - abs(x) - abs(y)
    sign = lambda q: np.where(q < 0, -1, 1)
    w = np.stack([np.where(z >= 0, x, (1 - abs(y)) * sign(x)), np.where(z >= 0, y, (1 - abs(x)) * sign(y)), z], -1).reshape(-1, 3)
    w /= np.linalg.norm(w, axis=1)[:, None]
    for hours in (-0.10, 0.01):
        own = kept(folder, hours)
        number = own["state"][:, 2]
        moon = ((number >= 98786) | ((number >= 19165) & (number <= 19179))) & (own["place"][:, 3] > 0)
        q = own["place"][moon, :3].astype(float)
        q -= q.mean(0)
        ways = np.linalg.eigh(np.cov(q.T))[1][:, ::-1]
        t, wide = own["bodies"][1, 3], own["bodies"][1, 0, 3]
        s = np.cross(t[:3], w) * 2
        out = (w + s * t[3] + np.cross(t[:3], s)) * (1 + own["map"][1][:, 0])[:, None] * wide
        # Half a piece lies outside of the middle of the outermost.
        drawn = [np.ptp(out @ ways[:, k]) / 2 for k in range(3)]
        run = [np.diff(np.percentile(q @ ways[:, k], [0.2, 99.8]))[0] / 2 + 0.02 for k in range(3)]
        print(f"2 the Moon at {hours} h: longest over shortest {drawn[0] / drawn[2]:.3f} drawn, {run[0] / run[2]:.3f} in the run")


def rays(name, folder):
    """Row 7: which way streaks lie, against the straight line from the hit, by the picture's own slopes."""
    for hours in (0.18, 0.30):
        own, im = kept(folder, hours), picture(name, hours)
        earth = aim(own, im)
        im = im.mean(-1)
        fine = ndimage.gaussian_filter(im, 1.5) - ndimage.gaussian_filter(im, 9)
        gy, gx = np.gradient(fine)
        a, b, c = (ndimage.gaussian_filter(q, 9) for q in (gx * gx, gy * gy, gx * gy))
        way = 0.5 * np.arctan2(2 * c, a - b) + np.pi / 2
        clear = np.hypot(a - b, 2 * c) / (a + b + 1e-3)
        moon = kept(folder, 0.01)["bodies"]
        hit = moon[0, 0, :3] + (moon[1, 0, :3] - moon[0, 0, :3]) * (1.018 / np.linalg.norm(moon[1, 0, :3] - moon[0, 0, :3]))
        cx, cy = on_screen(hit)
        yy, xx = np.mgrid[0:1440, 0:2560]
        out = np.hypot(xx - earth, yy - 720) > 440
        use = out & (clear > 0.5) & (im > 40)
        straight = np.arctan2(yy - cy, xx - cx)
        off = np.degrees((way - straight + np.pi / 2) % np.pi - np.pi / 2)[use]
        print(f"7 streaks at {hours} h: {off.std():.1f} degrees from straight (half within {np.median(abs(off)):.1f}), {use.sum()} pixels")
        # How far out the light of each direction reaches.
        angles = np.radians(np.arange(0, 360, 2))
        r = np.arange(440, 720)
        p = along(im[..., None], earth + np.cos(angles)[:, None] * r, 720 - np.sin(angles)[:, None] * r)[..., 0]
        far = np.array([(np.nonzero(q > 45)[0].max(initial=-1) + 1) for q in ndimage.gaussian_filter1d(p, 3, axis=1)])
        far = far[far > 5]
        if len(far) > 10:
            print(f"7b lengths at {hours} h: longest tenth over shortest {np.percentile(far, 90) / np.percentile(far, 10):.1f} in {len(far)} of 180 directions")


def front(folder):
    """Row 4: how far from the middle of what glows half of a cloud is gone, and how far that is seen."""
    j, i = np.mgrid[0:48, 0:48]
    x, y = (i + 0.5) / 24 - 1, (j + 0.5) / 24 - 1
    z = 1 - abs(x) - abs(y)
    sign = lambda q: np.where(q < 0, -1, 1)
    w = np.stack([np.where(z >= 0, x, (1 - abs(y)) * sign(x)), np.where(z >= 0, y, (1 - abs(x)) * sign(y)), z], -1).reshape(-1, 3)
    # Cells are not all as large.
    face = 1 / np.linalg.norm(w, axis=1) ** 3
    face /= face.sum()
    w /= np.linalg.norm(w, axis=1)[:, None]
    begins, found = None, []
    for hours in (0.01, 0.02, 0.03, 0.05, 0.08, 0.12):
        maps = kept(folder, hours)["map"]
        fire, had = maps[5], maps[0][:, 3]
        if begins is None:
            begins = (w * (fire[:, 0] + fire[:, 1])[:, None]).sum(0)
            begins /= np.linalg.norm(begins)
        out = np.degrees(np.arccos(np.clip(w @ begins, -1, 1)))
        gone = had > 0.7e-4
        burns = (fire[:, 0] > 0.003) | (fire[:, 1] > 0.003)
        # Where the farthest of it is and what stands highest over its own horizon.
        high = np.where(fire[:, 1] > 0.003, fire[:, 2], 1.012)
        sees = (out + np.degrees(np.arccos(1 / np.maximum(high, 1.0))))[burns].max()
        found.append(np.degrees(np.arccos(1 - 2 * face[gone].sum())))
        print(f"4 clouds at {hours} h: gone within {found[-1]:.1f} degrees (farthest {out[gone].max():.1f}); debris can be seen to {sees:.1f}")
    print("4 always farther out:", all(b > a for a, b in zip(found, found[1:])))


name, folder = sys.argv[1:3]
if len(kept(folder, 0.03)["map"]) > 5:
    front(folder)
shape(folder)
collar(name, folder)
rays(name, folder)
