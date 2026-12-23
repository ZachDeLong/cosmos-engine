# Tables for near-moon.md, from the files examples/near_moon.rs writes.
#   python near-moon.py DIR REF HOW[,HOW...] SYSTEM[,SYSTEM...]
# For one moon and seeds 301 to 305, REF may also be a file heavy_moon.rs wrote: OLDDIR/ref-12.
import importlib.util, os, sys
import numpy as np

EDGES = np.linspace(.5, .9, 21)


class Run:
    """One file: arrays shaped (time, seed, tracer)."""

    def __init__(self, path):
        d = np.fromfile(path)
        o, s, n = d[:3].astype(int)
        self.periods = d[3:3 + o]
        x, y, self.a, lost, self.near, self.about = np.moveaxis(d[3 + o:].reshape(o, s, n, 6), -1, 0)
        self.x, self.y, self.r, self.lost = x, y, np.hypot(x, y), lost > 0
        self.far = ~self.lost & ((self.a < .5) | (self.a > .9))
        self.marked = self.near < 1


def old(folder, system, how):
    here = os.path.join(os.path.dirname(os.path.abspath(__file__)), "heavy-moon.py")
    spec = importlib.util.spec_from_file_location("heavy", here)
    heavy = importlib.util.module_from_spec(spec); spec.loader.exec_module(heavy)
    name, mass = system.split(":")
    r = heavy.load(folder, name, mass, how)
    r.marked = r.close < 3 * r.hill
    return r


def bins(r, o):
    return np.histogram(np.where(r.lost[o], 99, r.r[o]), EDGES)[0]


def compare(x, ref, o):
    h, g = bins(x, o), bins(ref, o)
    big = g >= 1000
    off = np.where(big, h / np.maximum(g, 1) - 1, 0)
    i = np.argmax(abs(off))
    s = x.lost.shape[1]
    return dict(lost=100 * x.lost[o].mean(), far=100 * x.far[o].mean(), bin=100 * off[i], at=EDGES[i], marked=100 * x.marked[o].mean(),
                differ=100 * (x.marked[o] != ref.marked[o]).mean(), se=100 * (x.lost | x.far)[o].mean(1).std(ddof=1) / s**.5 if s > 1 else np.nan)


def main():
    folder, refname, hows, systems = sys.argv[1:5]
    print(f"{'system':14}{'periods':>8} {'how':14}{'lost%':>8}{'far%':>8}{'(se)':>7}{'bin%':>7} {'at':>5}{'marked%':>9}{'differ%':>8}  levels")
    for system in systems.split(","):
        path = lambda how: os.path.join(folder, f"{system.replace(':', '@')}_{how}.bin")
        ref = old(*os.path.split(refname)[:1], system, os.path.split(refname)[1]) if "/" in refname else Run(path(refname))
        for o, p in enumerate(ref.periods):
            r = compare(ref, ref, o)
            for how, x in [("reference", ref)] + [(h, Run(path(h))) for h in hows.split(",") if os.path.exists(path(h))]:
                c = compare(x, ref, o)
                bad = [n for n, v, most in (("lost", c["lost"] - r["lost"], 1), ("out", c["lost"] + c["far"] - r["lost"] - r["far"], 1), ("bin", c["bin"], 10)) if abs(v) > most]
                print(f"{system:14}{p:8g} {how:14}{c['lost']:8.3f}{c['far']:8.2f}{c['se']:7.2f}{c['bin']:7.1f} {c['at']:5.2f}{c['marked']:9.1f}{c['differ']:8.2f}  {'ok' if not bad else 'MISS ' + ' '.join(bad)}")


if __name__ == "__main__":
    main()
