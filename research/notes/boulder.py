# Exploratory: the runs behind boulder.md, their means, and the same throw in REBOUND. Needs numpy, and rebound for
# the last one (a venv outside the repo).
#   python boulder.py jobs NAME DIR > jobs.txt    throws for `boulder many jobs.txt THREADS`; DIR holds the patches
#   python boulder.py table FILE [KEY ...]        means over the places in the patch, with the standard error
#   python boulder.py rebound PATCH key=value ... the same throw in REBOUND
import re
import sys
import numpy as np

TAU = 2 * np.pi


def jobs(name, where):
    """One line per throw."""
    even = f"{where}/even-0.5.bin"
    out = []
    if name == "steps":
        # The same 200 radii of path, with moves of 10 down to 0.075 radii.
        for dive, speed in ((0, 100), (0, 300), (0, 1000), (25, 300)):
            for move in (10, 5, 2.5, 1.25, 0.6, 0.3, 0.15, 0.075):
                for sweep in (1, 0):
                    for seed in (1, 2, 3, 4):
                        out.append(f"{even} radius=10 speed={speed} dive={dive} steps={round(speed * TAU / move)} sweep={sweep} orbits=1 stop=200 seed={seed}")
    # From here on moves of at most 0.6 radii, which `steps` found to be short enough.
    base = "reach=0.6 steps=500"
    if name == "sizes":
        for radius in (5, 10, 20, 30):
            for speed in (30, 100, 300):
                for dive in (0, 10, 25):
                    for seed in (1, 2, 3):
                        out.append(f"{even} radius={radius} speed={speed} dive={dive} {base} orbits=1.1 seed={seed}")
    if name == "dives":
        for dive in (0, 5, 10, 25, 45, 90):
            for speed in (100, 200, 300):
                for seed in (1, 2, 3):
                    out.append(f"{even} radius=20 speed={speed} dive={dive} {base} orbits=0.6 seed={seed}")
    if name == "depths":
        for tau in (0.1, 0.2, 0.5, 1, 2):
            for radius in (10, 20):
                for speed in (100, 300):
                    for seed in (1, 2, 3):
                        out.append(f"{where}/even-{tau}.bin radius={radius} speed={speed} {base} orbits=0.6 seed={seed}")
    if name == "headings":
        for heading in (0, 90, 180, 270):
            for seed in (1, 2, 3):
                out.append(f"{even} radius=20 speed=100 heading={heading} {base} orbits=2.2 seed={seed}")
    if name == "bounce":
        for eps in (0.1, 0.25, 0.5, 0.6):
            for seed in (1, 2, 3):
                out.append(f"{even} radius=20 speed=200 eps={eps} {base} orbits=0.6 seed={seed}")
    if name == "gravity":
        # With and without gravity, from the same patch with wakes. A ball of ice with R = 10 pulls things down at 36.
        for radius, dive, orbits in ((10, 0, 0.3), (20, 10, 0.6)):
            for speed in (30, 100, 200, 300):
                for hill in (0.81, 0):
                    for seed in (1, 2, 3):
                        out.append(f"{where}/wakes-0.5.bin radius={radius} speed={speed} dive={dive} hill={hill} {base} orbits={orbits} seed={seed} threads=3")
    if name == "rest":
        # Long steps while the boulder is out of the ring, although spray is still falling back.
        for rest in (0, 1):
            for seed in (1, 2, 3):
                out.append(f"{even} radius=20 speed=300 dive=10 {base} rest={rest} orbits=1.1 energy=1 seed={seed}")
    print("\n".join(out))


def read(line):
    """`key=value` pairs; a cut is width/density."""
    d = {}
    for k, v in re.findall(r"(\S+?)=(\S+)", line.replace("momentum off", "off")):
        try:
            if "/" in v:
                d[k], d[k + "in"] = map(float, v.split("/"))
            else:
                d[k] = float(v.rstrip(","))
        except ValueError:
            pass
    return d


GROUP = ("tau", "hill", "eps", "radius", "speed", "dive", "heading", "steps", "sub", "reach", "rest", "sweep")


def table(file, keys):
    rows = {}
    for line in open(file):
        if "radius=" in line:
            d = read(line)
            rows.setdefault(tuple(d.get(k, 0) for k in GROUP), []).append(d)
    keys = keys or ["hits", "touched", "given", "rise20", "rise50", "highest", "path", "loop"]
    vary = [i for i in range(len(GROUP)) if len({k[i] for k in rows}) > 1]
    print("  ".join(f"{GROUP[i]:>7}" for i in vary) + "   n  " + "  ".join(f"{k:>14}" for k in keys))
    for g, r in sorted(rows.items()):
        cells = []
        for k in keys:
            q = np.array([d.get(k, np.nan) for d in r])
            e = q.std(ddof=1) / len(q)**0.5 if len(q) > 1 else np.nan
            cells.append(f"{q.mean():>8.4g}~{e:<5.2g}")
        print("  ".join(f"{g[i]:>7g}" for i in vary) + f"  {len(r):>2}  " + "  ".join(cells))


def patch(file):
    q = np.fromfile(file)
    n = int(q[0])
    return q[4:4 + 6 * n].reshape(n, 6), q[1], q[2], q[3], q[4 + 6 * n:]


def rebound_throw(file, args):
    import rebound
    t = dict(radius=10, speed=100, dive=0, heading=0, eps=0.5, steps=8000, stop=200, seed=1, orbits=1)
    t.update({k: float(v) for k, v in (a.split("=") for a in args)})
    body, size, slid, tau, _ = patch(file)
    rng = np.random.default_rng(int(t["seed"]))
    # Another place in the patch for every seed.
    x, y = body[:, 0] + (t["seed"] > 1) * rng.random() * size, body[:, 1] + (t["seed"] > 1) * rng.random() * size
    k = np.round(x / size)
    x, y = x - k * size, y + k * slid
    y -= size * np.round(y / size)
    z = body[:, 2]
    r, h, d = t["radius"], np.radians(t["heading"]), np.radians(t["dive"])
    u = t["speed"] * np.array([np.cos(d) * np.cos(h), np.cos(d) * np.sin(h), -np.sin(d)])
    start = np.zeros(3)
    keep = np.ones(len(x), bool)
    if t["dive"]:
        start[2] = r + 1 + np.abs(z).max()
        start[:2] = -start[2] / np.tan(d) * np.array([np.cos(h), np.sin(h)])
    else:
        keep = x**2 + y**2 + z**2 >= (r + 1)**2
    sim = rebound.Simulation()
    sim.integrator = "sei"
    sim.OMEGA = 1.0
    sim.dt = TAU / t["steps"]
    sim.gravity = "none"
    sim.boundary = "shear"
    sim.root_size = size
    sim.N_ghost_x = sim.N_ghost_y = 1
    sim.collision = "tree"
    sim.collision_resolve = "hardsphere"
    eps = t["eps"]
    sim.coefficient_of_restitution = lambda r, v: eps
    sim.rand_seed = int(t["seed"])
    # REBOUND's copies slide from 0 at t = 0, so start it when they have slid as far as here.
    sim.t = slid / (1.5 * size)
    for i in np.flatnonzero(keep):
        sim.add(m=1.0, r=1.0, x=x[i], y=y[i], z=z[i], vx=body[i, 3], vy=body[i, 4] - 1.5 * x[i], vz=body[i, 5])
    m = r**3
    sim.add(m=m, r=r, x=start[0], y=start[1], z=start[2], vx=u[0], vy=u[1] - 1.5 * start[0], vz=u[2])
    n = keep.sum()
    path, t0 = 0.0, sim.t
    while path < t["stop"] and sim.t - t0 < t["orbits"] * TAU:
        sim.steps(1)
        b = sim.particles[int(n)]
        path += np.hypot(b.vx, b.vy) * sim.dt
    b = sim.particles[int(n)]
    end = np.array([b.vx, b.vy + 1.5 * b.x, b.vz, b.z])
    amp = lambda q: np.sqrt(q[0]**2 + 4 * q[1]**2 + q[2]**2 + q[3]**2)
    # What an undisturbed boulder would have by now.
    s, c = np.sin(sim.t - t0), np.cos(sim.t - t0)
    free = np.array([u[0] * c + 2 * u[1] * s, u[1] * c - 0.5 * u[0] * s, u[2] * c - start[2] * s])
    xyz, vel = np.empty((sim.N, 3)), np.empty((sim.N, 3))
    sim.serialize_particle_data(xyz=xyz, vxvyvz=vel)
    rise = np.hypot(xyz[:-1, 2], vel[:-1, 2])
    print(f"REBOUND {rebound.__version__} radius={r:g} speed={t['speed']:g} dive={t['dive']:g} tau={tau} n={n} seed={int(t['seed'])} steps={int(t['steps'])}"
          f" | gone={np.linalg.norm(end[:3] - free) / t['speed']:.4f} rise10={(rise > 10).sum()} rise20={(rise > 20).sum()} rise50={(rise > 50).sum()} rise100={(rise > 100).sum()}"
          f" highest={rise.max():.1f} | orbits={(sim.t - t0) / TAU:.3f} path={path:.0f} loop={amp(end) / amp([*u, start[2]]):.3f} at {end[0]:.1f} {end[1]:.1f} {end[2]:.1f}", flush=True)


if __name__ == "__main__":
    what, args = sys.argv[1], sys.argv[2:]
    if what == "jobs":
        jobs(*args)
    elif what == "table":
        table(args[0], args[1:])
    elif what == "rebound":
        rebound_throw(args[0], args[1:])
