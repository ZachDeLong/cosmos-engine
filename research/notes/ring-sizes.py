# A patch of ring whose pieces differ in size, in REBOUND (research/notes/ring-sizes.md).
# Needs `pip install rebound numpy` in a venv outside the repo.
#   python ring-sizes.py run OUT.npz RATIO TAU N SEED STEPS SETTLE ORBITS [HILL]
#   python ring-sizes.py table FILE.npz...                       REBOUND alone, by size
#   python ring-sizes.py judge FOLDER    REBOUND's NAME-SEED.npz against NAME-SEED.csv of examples/ring_sizes.rs
# Units: root mean square radius 1, orbital rate 1, and a piece of radius 1 has mass 1.
# The radii are those of crates/cosmos-gpu/src/sizes.rs: as many of radius a as a^-3.
import sys
import time

import numpy as np

BINS = 4


def radii(n, ratio):
    """Of the pieces with numbers 0 to n - 1."""
    if ratio == 1:
        return np.ones(n)
    mean = 2 * np.log(ratio) / (1 - ratio**-2.0)
    turn = (np.arange(n, dtype=np.uint64) * 2654435769) % 2**32
    share = (turn >> np.uint64(8)) / 2**24
    return 1 / np.sqrt(mean * (ratio**-2.0 + (1 - ratio**-2.0) * share))


def bins(a, ratio):
    """Which quarter of the range, in the logarithm: each has about as much area."""
    if ratio == 1:
        return np.zeros(len(a), int)
    share = np.log(a / a.min()) / np.log(ratio)
    return np.clip((share * BINS).astype(int), 0, BINS - 1)


def measure(z, vel, kind):
    """Height and speed of each kind, root mean square, about the mean motion of all."""
    w = vel - vel.mean(0)
    rows = []
    for k in range(BINS):
        of = kind == k
        if of.sum() == 0:
            rows.append([np.nan] * 5)
            continue
        c = (w[of] ** 2).mean(0)
        rows.append([np.sqrt((z[of] ** 2).mean()), np.sqrt(c.mean()), *np.sqrt(c)])
    return rows


def start(n, size, a, rng, thick, speed):
    """Places without overlaps, the largest first."""
    wide = 2 * a.max()
    m = max(int(size / wide), 1)
    cells = {}
    pos = np.zeros((n, 3))
    for i in np.argsort(-a):
        for _ in range(500):
            p = np.array([*rng.uniform(-size / 2, size / 2, 2), thick * rng.normal()])
            c = np.minimum(((p[:2] / size + 0.5) * m).astype(int), m - 1)
            near = [j for dx in {-1, 0, 1} for dy in {-1, 0, 1}
                    for j in cells.get(((c[0] + dx) % m, (c[1] + dy) % m), ())]
            if near:
                d = pos[near] - p
                d[:, :2] -= size * np.round(d[:, :2] / size)
                if ((d**2).sum(1) < (a[near] + a[i]) ** 2).any():
                    continue
            break
        pos[i] = p
        cells.setdefault((c[0], c[1]), []).append(i)
    vel = speed * rng.normal(size=(n, 3)) * [1, 0.5, 1]
    return pos, vel


def run(out, ratio, tau, n, seed, steps, settle, orbits, hill=0.0):
    import rebound
    size = np.sqrt(n * np.pi / tau)
    rng = np.random.default_rng(seed)
    a = radii(n, ratio)
    kind = bins(a, ratio)
    sim = rebound.Simulation()
    sim.integrator = "sei"
    sim.OMEGA = 1.0
    sim.dt = 2 * np.pi / steps
    sim.boundary = "shear"
    sim.root_size = size
    sim.N_ghost_x = sim.N_ghost_y = 1
    sim.gravity = "none"
    if hill > 0:
        sim.G = 12 * hill**3
        sim.gravity = "tree"
        sim.opening_angle2 = 0.25
        # Resting pieces would sink into each other otherwise. As in REBOUND's own example.
        sim.minimum_collision_velocity = 0.001
    sim.collision = "tree"
    sim.collision_resolve = "hardsphere"
    sim.coefficient_of_restitution = lambda r, v: 0.5
    sim.rand_seed = seed
    speed = 2.0 if hill == 0 else max(1.0, 2 * 3.36 * 12 * hill**3 * tau / np.pi)
    pos, vel = start(n, size, a, rng, 2.0, speed)
    for i in range(n):
        x, y, z = pos[i]
        sim.add(m=a[i] ** 3, r=a[i], x=x, y=y, z=z, vx=vel[i, 0], vy=-1.5 * x + vel[i, 1], vz=vel[i, 2])
    begun = time.time()
    sim.integrate(settle * 2 * np.pi)
    rows = []
    xyz, v, own = np.empty((n, 3)), np.empty((n, 3)), np.empty(n)
    for k in range(orbits * 20):
        sim.integrate((settle + (k + 1) / 20) * 2 * np.pi, exact_finish_time=0)
        # The tree may change their order.
        sim.serialize_particle_data(xyz=xyz, vxvyvz=v, r=own)
        w = v.copy()
        w[:, 1] += 1.5 * xyz[:, 0]
        rows.append(measure(xyz[:, 2], w, bins(own, ratio)))
    np.savez(out, rows=np.array(rows), a=a, kind=kind, ratio=ratio, tau=tau, n=n, seed=seed, steps=steps,
             settle=settle, orbits=orbits, hill=hill, rebound=rebound.__version__)
    print(out, f"{time.time() - begun:.0f} s", flush=True)
    table([out])


def table(files):
    for f in files:
        d = np.load(f)
        blocks = d["rows"].reshape(10, -1, *d["rows"].shape[1:]).mean(1)
        m, e = blocks.mean(0), blocks.std(0, ddof=1) / 10**0.5
        for k in range(BINS):
            of = d["kind"] == k
            if of.any():
                print(f"{f} ratio={d['ratio']} tau={d['tau']} hill={d['hill']} seed={d['seed']} steps={d['steps']} "
                      f"mean radius {d['a'][of].mean():.3f} ({of.sum()}): height {m[k, 0]:.3f} ± {e[k, 0]:.3f}, "
                      f"speed {m[k, 1]:.3f} ± {e[k, 1]:.3f}")


def judge(folder):
    """Ours over REBOUND's, height and speed by size, and how far off by chance."""
    from pathlib import Path
    names = sorted({f.stem.rsplit("-", 1)[0] for f in Path(folder).glob("*.npz")})
    for name in names:
        def seeds(end, load):
            files = sorted(Path(folder).glob(f"{name}-*{end}"))
            return np.array([load(f).mean(0) for f in files if f.stem.rsplit("-", 1)[0] == name])
        theirs = seeds(".npz", lambda f: np.load(f)["rows"])
        ours = seeds(".csv", lambda f: np.loadtxt(f, delimiter=",", ndmin=2).reshape(-1, BINS, 5))
        if len(ours) == 0:
            continue
        a, b = ours.mean(0), theirs.mean(0)
        def chance(x):
            return x.std(0, ddof=1) / len(x) ** 0.5 / x.mean(0) if len(x) > 1 else np.full(x.shape[1:], np.nan)
        e = np.hypot(chance(ours), chance(theirs))
        print(f"{name}: {len(ours)} runs of ours, {len(theirs)} of REBOUND")
        for k in range(BINS):
            if np.isfinite(b[k, 0]):
                line = "  ".join(f"{what} {a[k, c]:.3f} / {b[k, c]:.3f} = {100 * (a[k, c] / b[k, c] - 1):+.1f}% ± {100 * e[k, c]:.1f}"
                                 for c, what in enumerate(("height", "speed")))
                print(f"  kind {k + 1}: {line}")


if __name__ == "__main__":
    what, args = sys.argv[1], sys.argv[2:]
    if what == "run":
        out, ratio, tau, n, seed, steps, settle, orbits, *more = args
        run(out, float(ratio), float(tau), int(n), int(seed), int(steps), int(settle), int(orbits), *map(float, more))
    elif what == "table":
        table(args)
    elif what == "judge":
        judge(args[0])
    else:
        sys.exit(__doc__)
