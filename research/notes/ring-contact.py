"""Measures of how a moon meets the ring, for research/notes/ring-contact.md.

    python ring-contact.py FOLDER [FOLDER ...]

FOLDER holds what the test `the_first_opening_at_its_moments` writes: at-S.png with at-S.txt.
Needs numpy, Pillow and scipy.
"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image
from scipy.ndimage import map_coordinates

SUN_HALF = 0.0047


def read(txt):
    rows = [l.split() for l in open(txt)]
    get = lambda k: np.array([float(x) for x in next(r for r in rows if r[0] == k)[1:]])
    moons = [np.array([float(x) for x in r[2:]]) for r in rows if r[0] == "moon"]
    return get("eye"), get("sun"), get("view").reshape(4, 4).T, moons


def seen(view, size, p):
    c = np.c_[p, np.ones(len(p))] @ view.T
    return np.c_[(c[:, 0] / c[:, 3] * 0.5 + 0.5) * size[0], (0.5 - 0.5 * c[:, 1] / c[:, 3]) * size[1]]


def hidden(p, eye, moons, but=None):
    """Whether a moon stands before p."""
    out = np.zeros(len(p), bool)
    for k, m in enumerate(moons):
        if k == but:
            continue
        d = p - eye
        o = eye - m[:3]
        a, b, c = (d * d).sum(1), d @ o, o @ o - m[3] ** 2
        q = b * b - a * c
        t = (-b - np.sqrt(np.maximum(q, 0))) / a
        out |= (q > 0) & (t > 0) & (t < 0.9999)
    return out


def across(lum, xy, reach):
    """Profiles across the curve xy, from -reach to reach pixels."""
    t = np.gradient(xy, axis=0)
    n = np.c_[t[:, 1], -t[:, 0]] / np.hypot(*t.T)[:, None]
    n *= np.where(n[:, 1] > 0, -1, 1)[:, None]
    s = np.arange(-reach, reach + 1)
    x = xy[:, 0, None] + n[:, 0, None] * s - 0.5
    y = xy[:, 1, None] + n[:, 1, None] * s - 0.5
    return s, map_coordinates(lum, [y, x], order=1, mode="nearest")


def evenly(xy, p):
    """One point for each pixel of its length."""
    s = np.r_[0, np.cumsum(np.hypot(*np.diff(xy, axis=0).T))]
    at = np.arange(2, s[-1] - 2)
    return np.c_[[np.interp(at, s, xy[:, k]) for k in (0, 1)]].T


def waterline(lum, eye, view, size, moons, k):
    m = moons[k]
    a = np.linspace(0, 2 * np.pi, 4000)
    p = m[:3] + m[3] * np.c_[np.cos(a), np.sin(a), 0 * a]
    away = eye - p
    n = (p - m[:3]) / m[3]
    ok = (n * away).sum(1) / np.linalg.norm(away, axis=1) > 0.12
    ok &= ~hidden(p, eye, moons, k) & (np.hypot(p[:, 0], p[:, 1]) < 0.85)
    if ok.sum() < 50:
        return None
    # The arc in one piece.
    p = np.roll(p, -int(np.argmin(ok)), axis=0)
    ok = np.roll(ok, -int(np.argmin(ok)))
    xy = evenly(seen(view, size, p[ok]), p)
    r = m[3] / np.linalg.norm(m[:3] - eye) * size[1] / 2 * np.linalg.norm(view[1, :3])
    reach = max(8, int(0.2 * r))
    s, prof = across(lum, xy, reach)
    up, low = prof[:, (s >= 2) & (s <= 8)].mean(1), prof[:, (s <= -2) & (s >= -8)].mean(1)
    contrast = np.abs(up - low).mean() / (0.5 * (up + low)).mean()
    step = np.abs(prof[:, 2:] - prof[:, :-2])
    where = s[1:-1][step.argmax(1)]
    on = (np.abs(where) <= 1.5) & (step.max(1) >= 8)
    return dict(radius=r, contrast=contrast, line=on.mean(), wanders=where.std() / r, long=len(xy))


def shadow(lum, eye, sun, view, size, moons, k):
    """Widths of the edge of moon k's shadow on the ring, 10 to 90%, beyond the moon."""
    m = moons[k]
    a = np.linspace(0, 2 * np.pi, 4000)
    e1 = np.cross(sun, [0, 0, 1.0])
    e1 /= np.linalg.norm(e1)
    e2 = np.cross(sun, e1)
    p = m[:3] + m[3] * (np.cos(a)[:, None] * e1 + np.sin(a)[:, None] * e2)
    p = p - sun * (p[:, 2] / sun[2])[:, None]
    # Away from the Sun only: there the ring is in the shade.
    ok = ((p - m[:3]) @ sun < 0) & ~hidden(p, eye, moons)
    r = np.hypot(p[:, 0], p[:, 1])
    ok &= (r < 0.84) & (r > 0.51) & (np.linalg.norm(p - m[:3], axis=1) > 1.6 * m[3])
    if ok.sum() < 50:
        return None
    first = int(np.argmin(ok))
    p, ok = np.roll(p, -first, axis=0), np.roll(ok, -first)
    q = p[ok]
    xy = evenly(seen(view, size, q), q)
    xy = xy[(xy > 20).all(1) & (xy[:, 0] < size[0] - 20) & (xy[:, 1] < size[1] - 20)]
    if len(xy) < 20:
        return None
    r = m[3] / np.linalg.norm(m[:3] - eye) * size[1] / 2 * np.linalg.norm(view[1, :3])
    s, prof = across(lum, xy, max(10, int(0.3 * r)))
    wide, at, far = [], [], []
    # How far the shadow has fallen, for each profile.
    away = np.interp(np.linspace(0, 1, len(xy)), np.linspace(0, 1, len(q)), np.linalg.norm(q - m[:3], axis=1))
    for v, d in zip(prof, away):
        lo, hi = v[:4].mean(), v[-4:].mean()
        if abs(hi - lo) < 25:
            continue
        x = (v - lo) / (hi - lo)
        # From the last place under 10% to the first over 90% around the middle.
        mid = int(np.argmin(np.abs(x - 0.5)))
        i = mid
        while i > 0 and x[i] > 0.1:
            i -= 1
        j = mid
        while j < len(x) - 1 and x[j] < 0.9:
            j += 1
        wide.append(j - i)
        at.append(s[mid])
        far.append(d)
    if len(wide) < 20:
        return None
    wide, at, far = map(np.array, (wide, at, far))
    lo, hi = np.quantile(far, (1 / 3, 2 / 3))
    grows = np.median(wide[far >= hi]) / max(np.median(wide[far <= lo]), 1)
    # The middle of the shadow, against the ring as far out beside it.
    axis = m[:3] - sun * (m[2] / sun[2])
    inside = axis - (sun - [0, 0, sun[2]]) / np.hypot(*sun[:2]) * np.linspace(1.3, 3.2, 60)[:, None] * m[3]
    ok = ~hidden(inside, eye, moons) & (np.hypot(*inside[:, :2].T) < 0.83) & (np.hypot(*inside[:, :2].T) > 0.51)
    dark = np.nan
    if ok.sum() > 5:
        pix = lambda v: linear(map_coordinates(lum, (seen(view, size, v) - 0.5).T[::-1], order=1, mode="nearest"))
        lit = np.maximum.reduce([pix(turned(inside[ok], a)) for a in (0.15, 0.2, 0.25)])
        dark = np.median(pix(inside[ok]) / np.maximum(lit, 1e-4))
    return dict(soft=np.median(wide), wanders=np.std(at) / r, many=len(wide), grows=grows, dark=dark)


def linear(v):
    v = v / 255
    return np.where(v < 0.04045, v / 12.92, ((v + 0.055) / 1.055) ** 2.4)


def turned(p, a):
    c, s = np.cos(a), np.sin(a)
    return np.c_[p[:, 0] * c - p[:, 1] * s, p[:, 0] * s + p[:, 1] * c, p[:, 2]]


def lane(lum, eye, view, size, moons, a0, a1):
    """The edges of the empty lane between the angles a0 and a1 (degrees): how far they wander about
    a smooth line, and how many go from 80 to 20% within two pixels."""
    a = np.radians(np.arange(a0, a1, 0.02))
    lines = {-1: [], 1: []}
    for r in np.arange(0.66, 0.84, 0.0008):
        p = np.c_[r * np.cos(a), r * np.sin(a), 0 * a]
        xy = seen(view, size, p)
        ok = (xy > 4).all(1) & (xy[:, 0] < size[0] - 4) & (xy[:, 1] < size[1] - 4) & ~hidden(p, eye, moons)
        if ok.sum() < 100:
            continue
        v = linear(map_coordinates(lum, (xy - 0.5).T[::-1], order=1, mode="nearest"))
        full = np.median(v[ok])
        v = np.where(ok, v / full, 1.0)
        k = int(np.argmin(v))
        if v[k] > 0.35:
            continue
        for way in (-1, 1):
            hit = {}
            j = k
            while 0 < j < len(v) - 1 and len(hit) < 3:
                for x in (0.2, 0.5, 0.8):
                    if x not in hit and v[j] >= x:
                        hit[x] = j
                j += way
            # The outline of a moon before it is not an edge of the lane.
            if len(hit) == 3 and ok[min(k, hit[0.8] - 3):max(k, hit[0.8] + 3) + 1].all():
                px = np.hypot(*(xy[hit[0.8]] - xy[hit[0.2]]))
                lines[way].append((r, a[hit[0.5]] * r, px))
    for way, l in lines.items():
        if len(l) < 60:
            continue
        r, at, px = np.array(l).T
        # A place that belongs to something else, such as the shadow, lies far from the others.
        for _ in range(4):
            off = at - np.polyval(np.polyfit(r, at, 4), r)
            keep = np.abs(off) < 4 * np.median(np.abs(off)) + 1e-9
            r, at, px, off = r[keep], at[keep], px[keep], off[keep]
        print(f"    lane's edge {way:+d}: wanders {off.std() / moons[0][3]:.3f} r, 80-20% in {np.median(px):.0f} px, hard on {(px <= 2).mean():.0%} ({len(l)} places)")


def main():
    for folder in map(Path, sys.argv[1:]):
        for png in sorted(folder.glob("at-?.??.png")):
            im = np.asarray(Image.open(png).convert("RGB")).astype(float)
            lum = im @ [0.2126, 0.7152, 0.0722]
            size = (im.shape[1], im.shape[0])
            eye, sun, view, moons = read(png.with_suffix(".txt"))
            burnt = (im.min(2) >= 250).mean()
            white = (lum >= 235).mean()
            print(f"{folder.name} {png.stem}: burnt {100 * burnt:.3f}%, over 235 {100 * white:.3f}%")
            if len(moons) == 2:
                gap = np.linalg.norm(moons[0][:3] - moons[1][:3]) - moons[0][3] - moons[1][3]
                print(f"    gap {gap / moons[0][3]:+.3f} radii")
            for k in range(len(moons)):
                w = waterline(lum, eye, view, size, moons, k)
                if w:
                    print("    moon {} r {radius:.0f} px: contrast {contrast:.2f}, a line on {line:.0%}, wanders {wanders:.3f} r ({long} px)".format(k, **w))
                w = shadow(lum, eye, sun, view, size, moons, k)
                if w:
                    print("    its shadow: 10-90% in {soft:.0f} px, far to near {grows:.1f}, wanders {wanders:.3f} r, light in it {dark:.1%} ({many} px)".format(**w))
            if float(png.stem[3:]) > 3:
                a = np.degrees(np.arctan2(moons[0][1], moons[0][0]))
                lane(lum, eye, view, size, moons, a - 60, a + 60)


if __name__ == "__main__":
    main()
