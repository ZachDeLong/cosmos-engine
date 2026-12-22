# Exploratory: several moons against REBOUND. Needs `pip install rebound numpy` in a venv outside the repo.
#   python several-moons.py moons DIR     the moon mover (E1 to E3)
#   python several-moons.py merges DIR    when moons touch, against REBOUND's own collisions
#   python several-moons.py tracers DIR   the project's RK4 with several moons (E5)
# DIR comes from `cargo run --release -p cosmos-reference --example several_moons -- moons|tracers DIR`.
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import numpy as np


def load(d, name, width):
    return np.fromfile(Path(d) / f"{name}.f64").reshape(-1, width)


def simulation(moons, tracers=(), epsilon=1e-9):
    """The planet at rest at the origin plus moons given relative to it: (mass, x, y, vx, vy)."""
    import rebound
    s = rebound.Simulation()
    s.add(m=1.0)
    for m, x, y, vx, vy in moons:
        s.add(m=m, x=x, y=y, vx=vx, vy=vy)
    for x, y, vx, vy in tracers:
        s.add(m=0.0, x=x, y=y, vx=vx, vy=vy)
    s.N_active, s.testparticle_type = 1 + len(moons), 0
    s.integrator = "ias15"
    s.integrator.epsilon = epsilon
    return s


def relative(s):
    n = s.N
    xyz, vel = np.empty((n, 3)), np.empty((n, 3))
    s.serialize_particle_data(xyz=xyz, vxvyvz=vel)
    return np.hstack([(xyz - xyz[0])[1:, :2], (vel - vel[0])[1:, :2]])


def moons(d):
    steps = np.fromfile(Path(d) / "steps.f64")
    dt, at = steps[0], steps[1:]
    print("Largest distance from REBOUND over the moons, by periods", *[f"{k * dt / 2 / np.pi:.0f}" for k in at])
    for name in ("apart", "eight", "swap", "pass", "thrown"):
        init = load(d, f"{name}_init", 5)
        ref, tight = [], []
        for out, eps in ((ref, 1e-9), (tight, 1e-12)):
            s = simulation(init, epsilon=eps)
            for k in at:
                s.integrate(k * dt, exact_finish_time=1)
                out.append(relative(s)[:, :2])
        gap = lambda x: " ".join(f"{np.hypot(*(x[i] - ref[i]).T).max():.1e}" for i in range(len(at)))
        print(f"{name:7} REBOUND itself {gap(np.array(tight))}")
        for way in ("mover", "alone", "kdk1", "kdk16"):
            print(f"{name:7} {way:14} {gap(load(d, f'{name}_{way}', 5).reshape(len(at), -1, 5)[:, :, 1:3])}")


def merges(d):
    """The same runs with REBOUND's own collision detection and merging. Radii as dense as the planet (0.26)."""
    steps = np.fromfile(Path(d) / "steps.f64")
    dt, at = steps[0], steps[1:]
    for name in ("pass", "thrown"):
        init = load(d, f"{name}_init", 5)
        s = simulation(init, epsilon=1e-9)
        for k, p in enumerate(s.particles):
            p.r, p.name = 0.26 * p.m ** (1 / 3), f"moon{k}"
        s.collision, s.collision_resolve = "direct", "merge"
        s.integrator.min_dt = 0
        n, ours = s.N, load(d, f"{name}_mover", 5).reshape(len(at), -1, 5)
        for i, k in enumerate(at):
            while s.t < k * dt and s.N == n:
                s.steps(1)
            if s.N < n:
                print(f"{name}: REBOUND merges at step {s.t / dt:.2f}")
                n = s.N
            s.integrate(k * dt, exact_finish_time=1)
            s.dt = abs(s.dt)  # going back to an output time turns it round
            left = ours[i][~np.isnan(ours[i, :, 0])]
            r = relative(s)
            if len(r) == len(left):
                off = max(np.hypot(*(r[:, :2] - x[1:3]).T).min() for x in left)
                print(f"{name}: {k * dt / 2 / np.pi:5.0f} periods, {len(r)} moons, {off:.1e} from REBOUND")
            else:
                print(f"{name}: {k * dt / 2 / np.pi:5.0f} periods, {len(left)} moons here, {len(r)} in REBOUND")


def batch(job):
    m, tr, t = job
    s = simulation(m, tr)
    s.integrate(t, exact_finish_time=1)
    return relative(s)[len(m):]


def tracers(d):
    t = np.fromfile(Path(d) / "t_time.f64")[0]
    size = lambda s: 1 / (2 / np.hypot(s[:, 0], s[:, 1]) - s[:, 2]**2 - s[:, 3]**2)
    with ProcessPoolExecutor(8) as pool:
        for f in sorted(Path(d).glob("t_*_moons.f64")):
            name = f.stem[2:-6]
            m, init = load(d, f"t_{name}_moons", 5), load(d, f"t_{name}_init", 4)
            ref = np.concatenate(list(pool.map(batch, [(m, p, t) for p in np.array_split(init, 40)])))
            near = np.fromfile(Path(d) / f"t_{name}_near.f64") * 3
            far = near >= 3
            for label, s in (("outside 3 r_H", far), ("inside", ~far)):
                rk, wh = (np.abs(size(load(d, f"t_{name}_{w}", 4)) - size(ref))[s] for w in ("rk4", "method"))
                q = lambda x: f"{np.nanpercentile(x, 50):.1e} p95 {np.nanpercentile(x, 95):.1e}"
                print(f"{name:12} {label:14} {s.sum():4}: orbit size, RK4 - REBOUND {q(rk)} | f64 method - REBOUND {q(wh)}")


if __name__ == "__main__":
    {"moons": moons, "merges": merges, "tracers": tracers}[sys.argv[1]](sys.argv[2])
