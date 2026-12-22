# Tables and figure for heavy-moon.md, from the files examples/heavy_moon.rs writes.
#   python heavy-moon.py table DIR REF HOW[,HOW...] [setups] [masses]   against the reference REF
#   python heavy-moon.py figure BIG MAIN OUT.png FIX
import os, sys
import numpy as np

SETUPS = {"home": (1, 0), "parked": (.7, 0), "throw": (.7, .2), "drop": (1 / 1.3, .3), "steep": (.45 / .7, .3)}
MASSES = "1e-7 1e-6 3e-6 1e-5 3e-5 1e-4 3e-4".split()
DT = 2 * np.pi * .55**1.5 / 16
EDGES = np.linspace(.5, .9, 21)


def orbit(setup):
    return SETUPS[setup] if setup in SETUPS else tuple(map(float, setup.split("+")))


def moon_at(setup, m, t):
    a, e = orbit(setup)
    M = np.sqrt((1 + m) / a**3) * t + np.pi; E = M + e * np.sin(M)
    for _ in range(60):
        E -= (E - e * np.sin(E) - M) / (1 - e * np.cos(E))
    return -a * (np.cos(E) - e), -a * np.sqrt(1 - e * e) * np.sin(E)


class Run:
    """One file: arrays shaped (output, seed, tracer)."""

    def __init__(self, path, setup, mass):
        d = np.fromfile(path)
        o, s, n = d[:3].astype(int)
        self.periods = d[3:3 + o]
        x, y, vx, vy, self.close, self.flag, self.steps = np.moveaxis(d[3 + o:].reshape(o, s, n, 7), -1, 0)
        m = float(mass)
        self.x, self.y, self.r = x, y, np.hypot(x, y)
        t = np.round(self.periods * 2 * np.pi / DT) * DT
        q = np.array([moon_at(setup, m, u) for u in t])
        away = np.hypot(x - q[:, 0, None, None], y - q[:, 1, None, None]) > (m / 3) ** (1 / 3) * np.hypot(*q.T)[:, None, None]
        with np.errstate(all="ignore"):
            self.energy = (vx**2 + vy**2) / 2 - 1 / self.r
            self.a = np.where(self.energy < 0, -.5 / self.energy, 99)
        # Dropped by the method, or unbound from the planet and not just swinging round the moon.
        self.lost = (self.flag > 0) | ((self.energy >= 0) & away)
        self.far = ~self.lost & ((self.a < .5) | (self.a > .9))
        a, e = orbit(setup)
        self.hill = (m / 3) ** (1 / 3) * min(1, a * (1 + e))  # as the engine marks

    def bins(self, o):
        r = np.where(self.lost[o], 99, self.r[o])
        return np.histogram(r, EDGES)[0]


def load(d, setup, mass, how):
    p = os.path.join(d, f"{setup}_{mass}_{how}.bin")
    return Run(p, setup, mass) if os.path.exists(p) else None


def worst(h, ref):
    big = ref >= 1000 if (ref >= 1000).any() else ref >= ref.max() / 2
    i = np.argmax(np.where(big, abs(h / np.maximum(ref, 1) - 1), -1))
    return h[i] / ref[i] - 1, EDGES[i]


def compare(x, ref, o, start):
    """Shares in percent. `start`: the orbit size each tracer began with."""
    n = x.lost[o].size
    h, g = x.bins(o), ref.bins(o)
    # Radii 0 to 3 in steps of 0.02, everything beyond, and the lost.
    e = np.append(np.linspace(0, 3, 151), 1e9)
    fine = lambda r: np.append(np.histogram(np.where(r.lost[o], -1, r.r[o]), e)[0], r.lost[o].sum())
    met = lambda r: r.close[o] < 3 * r.hill
    scatter = lambda r: np.percentile(abs(r.a[o] - start)[met(r) & ~r.lost[o]], 90) if met(r).any() else np.nan
    seeds = x.lost.shape[1]
    se = lambda v: 100 * v.mean(1).std(ddof=1) / seeds**.5 if seeds > 1 else np.nan
    off, at = worst(h, g)
    return dict(lost=100 * x.lost[o].mean(), lost_se=se(x.lost[o]), far=100 * x.far[o].mean(), bin=100 * off, at=at,
                moved=50 * abs(fine(x) - fine(ref)).sum() / n, close=100 * met(x).mean(), scatter=scatter(x) / scatter(ref),
                unbound=100 * (x.flag[o] == 1).mean(), failed=100 * (x.flag[o] == 2).mean(), steps=x.steps[o].mean())


def starts(d, ref):
    p = os.path.join(d, "home_1e-5_start.bin")
    return Run(p, "home", "1e-5").a[0] if os.path.exists(p) else np.full(ref.lost.shape[1:], np.nan)


def table(d, refname, hows, setups, masses):
    for o in range(9):
        said = False
        for s in setups:
            for m in masses:
                ref = load(d, s, m, refname)
                if ref is None or o >= len(ref.periods):
                    continue
                if not said:
                    print(f"\n== {ref.periods[o]:g} periods\nsetup  mass  how            lost% (se)      far%    out%  worst bin% (at)  misplaced%  scatter  close%  unbound/failed%  steps")
                    said = True
                start = starts(d, ref)
                for how in [refname] + hows:
                    x = load(d, s, m, how)
                    if x is None:
                        continue
                    c = compare(x, ref, o, start)
                    print(f"{s:7}{m:6}{how:14} {c['lost']:7.3f} ({c['lost_se']:.3f}) {c['far']:7.2f} {c['lost'] + c['far']:7.2f}  {c['bin']:6.1f} ({c['at']:.2f})  {c['moved']:6.2f}     {c['scatter']:5.2f}   {c['close']:6.1f}  {c['unbound']:.3f}/{c['failed']:.3f}  {c['steps']:.0f}")


INK, SOFT, GRID = "#191919", "#666666", "#e4e4e4"
COLOUR = {"truth": INK, "engine": "#f47230", "fix": "#257de0"}


def figure(big, main, out, fix, mass="3e-4"):
    """What really happens, the engine and the fix, for the heaviest moon parked in the ring."""
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    from matplotlib.colors import LinearSegmentedColormap, PowerNorm
    plt.rcParams.update({"font.size": 10, "text.color": INK, "axes.labelcolor": SOFT, "xtick.color": SOFT, "ytick.color": SOFT,
                         "axes.edgecolor": GRID, "axes.spines.top": False, "axes.spines.right": False, "axes.titlelocation": "left"})
    runs = {k: load(big, "parked", mass, h) for k, h in (("truth", "ref-12"), ("engine", "engine"), ("fix", fix))}
    fig = plt.figure(figsize=(12, 7.9), facecolor="white")
    grid = fig.add_gridspec(2, 6, height_ratios=[1.35, 1], hspace=.2, wspace=.75, left=.05, right=.985, top=.885, bottom=.075)
    fig.suptitle("The heaviest moon the viewer allows, parked in the ring for 20 periods", x=.05, y=.975, ha="left", fontsize=14, weight="bold")
    blues = LinearSegmentedColormap.from_list("b", ["white", "#9cc4f2", "#257de0", "#0b2f5e"])
    q = moon_at("parked", float(mass), round(20 * 2 * np.pi / DT) * DT)
    names = {"truth": "Reference", "engine": "The engine today", "fix": "With the proposed fix"}
    for i, (k, r) in enumerate(runs.items()):
        ax = fig.add_subplot(grid[0, 2 * i:2 * i + 2])
        keep = ~r.lost[0]
        h = np.histogram2d(r.y[0][keep], r.x[0][keep], bins=300, range=[[-1.25, 1.25]] * 2)[0]
        ax.imshow(h, origin="lower", extent=[-1.25, 1.25] * 2, cmap=blues, norm=PowerNorm(.6, 0, 14), interpolation="nearest")
        ax.plot(*q, "o", ms=6, mfc="#f2a600", mec="white", mew=1)
        ax.set(xticks=[], yticks=[]); ax.spines[:].set_visible(False)
        n = r.lost[0].size
        ax.set_title(f"{names[k]}\n", fontsize=11, weight="bold")
        ax.text(0, 1.015, f"thrown out for good: {100 * r.lost[0].mean():.1f}%, scattered far: {100 * r.far[0].mean():.1f}%", transform=ax.transAxes, color=SOFT)
    ax = fig.add_subplot(grid[1, :3])
    begin = np.histogram(starts_of(big), EDGES)[0]
    # The start is even in area: extend it past the ring's edges.
    even = begin[5:15].sum() / (EDGES[15]**2 - EDGES[5]**2) * np.diff(EDGES**2)
    for k, r in runs.items():
        y = r.bins(0) / even
        ax.stairs(y, EDGES, color=COLOUR[k], lw=3.2 if k == "truth" else 1.8, ls="--" if k == "fix" else "-", label={"truth": "reference", "engine": "engine today", "fix": "with the proposed fix"}[k])
    ax.axhline(1, color=SOFT, lw=.8, ls=":")
    ax.set(xlabel="distance from the planet", xlim=(.5, .9), ylim=(0, 1.45))
    ax.set_title("Particles left, against an undisturbed ring", fontsize=11, weight="bold")
    ax.grid(axis="y", color=GRID, lw=.8); ax.set_axisbelow(True)
    ax.legend(frameon=False, loc="upper left", ncols=3, fontsize=9)
    ax = fig.add_subplot(grid[1, 3:])
    for s, c, name in (("parked", "#f47230", "parked"), ("throw", "#257de0", "throw"), ("drop", "#00b894", "steep drop")):
        y = [100 * load(main, s, m, "engine").lost[1].mean() for m in MASSES]
        ax.plot([float(m) for m in MASSES], y, "-o", color=c, lw=2, ms=6, label=f"engine, {name}")
    truth = [max(100 * load(main, s, m, "ref-12").lost[1].mean() for s in ("parked", "throw", "drop")) for m in MASSES]
    ax.plot([float(m) for m in MASSES], truth, "-", color=INK, lw=2, label="reference, the worst of the three")
    ax.axvline(1e-5, color=SOFT, lw=.8, ls=":"); ax.text(9e-6, 11, "the ring's\nown moon", color=SOFT, fontsize=9, ha="right")
    ax.set(xscale="log", xlabel="moon's mass / planet's mass", ylabel="%")
    ax.set_title("Thrown out for good after 100 periods", fontsize=11, weight="bold")
    ax.grid(axis="y", color=GRID, lw=.8); ax.set_axisbelow(True); ax.legend(frameon=False, loc="upper left", fontsize=9)
    fig.savefig(out, dpi=110)


def starts_of(d):
    return Run(os.path.join(d, "home_1e-5_start.bin"), "home", "1e-5").r[0]


if __name__ == "__main__":
    if sys.argv[1] == "table":
        _, _, d, ref, hows, *more = sys.argv
        table(d, ref, hows.split(","), more[0].split(",") if more else SETUPS, more[1].split(",") if len(more) > 1 else MASSES)
    else:
        figure(*sys.argv[2:])
