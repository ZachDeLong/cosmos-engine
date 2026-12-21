# Exploratory: the engine's ring against REBOUND. Needs `pip install rebound numpy` in a venv outside the repo.
#   python rebound-comparison.py run DIR [DIR ...]     integrate with REBOUND from each exported initial state
#   python rebound-comparison.py report DIR [DIR ...]  print the tables (several DIRs are pooled as seeds)
# Each DIR comes from `cargo run --release -p cosmos-gpu --example rebound_export -- DIR SEED N LAST_STEP`.
import sys, time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import numpy as np

MOON_PERIOD = 2 * np.pi / np.sqrt(1 + 1e-5)
HILL = (1e-5 / 3) ** (1 / 3)
SAMPLE = 1024
RESONANCES = {"2:1": 0.62996, "3:2": 0.76314, "4:3": 0.82548}


def load(d, name, width):
    a = np.fromfile(Path(d) / f"{name}.f64")
    return a.reshape(len(steps(d)[1]), -1, width) if width else a


def steps(d):
    s = np.fromfile(Path(d) / "steps.f64")
    return s[0], s[1:].astype(np.int64)


def initial(d):
    a = np.fromfile(Path(d) / "init.f64")
    return a[:-2].reshape(-1, 4), a[-2:]


def integrate(job):
    """One batch of massless tracers with the planet and moon, in REBOUND's inertial frame."""
    import rebound
    d, idx, kind, sub = job
    state, mass = initial(d)
    dt, at = steps(d)
    sim = rebound.Simulation()
    for k in range(2):
        x, y, vx, vy = state[k]
        sim.add(m=mass[k], x=x, y=y, vx=vx, vy=vy)
    for x, y, vx, vy in state[2 + idx]:
        sim.add(m=0.0, x=x, y=y, vx=vx, vy=vy)
    sim.N_active, sim.testparticle_type = 2, 0
    if kind == "whfast":
        sim.integrator = "whfast"
        sim.integrator.safe_mode, sim.integrator.corrector = 0, 17
        sim.dt = dt / sub
    else:
        sim.integrator = "ias15"
        sim.integrator.epsilon = 1e-9 if kind == "ias15" else 1e-12
        sim.dt = dt / 16
    out, done, n = [], 0, len(idx) + 2
    xyz, vel = np.empty((n, 3)), np.empty((n, 3))
    for k in at:
        if kind == "whfast":
            sim.steps(int(k * sub - done)); sim.synchronize(); done = k * sub
        else:
            sim.integrate(k * dt, exact_finish_time=1)
        sim.serialize_particle_data(xyz=xyz, vxvyvz=vel)
        out.append(np.hstack([(xyz - xyz[0])[2:, :2], (vel - vel[0])[2:, :2]]))
    return np.array(out)


def run(dirs):
    import rebound
    print("REBOUND", rebound.__version__, rebound.__build__, rebound.__githash__)
    with ProcessPoolExecutor(8) as pool:
        for d in dirs:
            n = len(initial(d)[0]) - 2
            sample = np.arange(min(SAMPLE, n)) * n // min(SAMPLE, n)
            for kind, sub, idx in [("ias15", 0, np.arange(n)), ("ias15_tight", 0, sample),
                                   ("whfast", 32, sample), ("whfast", 64, sample)]:
                t = time.time()
                parts = np.array_split(idx, 8)
                r = np.concatenate(list(pool.map(integrate, [(d, p, kind, sub) for p in parts])), axis=1)
                name = f"rebound_{kind}{sub or ''}"
                np.save(Path(d) / f"{name}.npy", r)
                print(f"{d} {name}: {len(idx)} tracers, {time.time() - t:.0f} s", flush=True)


def kepler(d, t):
    """Exact no-moon circular orbits, planet-centred."""
    s, _ = initial(d)
    s = s[2:] - s[0]
    r0, th = np.hypot(s[:, 0], s[:, 1]), np.arctan2(s[:, 1], s[:, 0])
    a = th + np.outer(t, r0**-1.5)
    return r0, np.stack([r0 * np.cos(a), r0 * np.sin(a)], -1)


def elements(s):
    """Osculating (a, e) about the planet from (x, y, vx, vy)."""
    x, y, vx, vy = np.moveaxis(s, -1, 0)
    return polar_elements(np.stack([np.hypot(x, y), (x * vx + y * vy) / np.hypot(x, y),
                                    (x * vy - y * vx) / np.hypot(x, y)], -1))


def polar_elements(s):
    r, vr, vt = np.moveaxis(s, -1, 0)
    ec, es = r * vt * vt - 1, r * vr * vt
    return 1 / (2 / r - vr * vr - vt * vt), np.hypot(ec, es)


def sep(a, b):
    return np.hypot(a[..., 0] - b[..., 0], a[..., 1] - b[..., 1])


def q(v, ps=(50, 99, 100)):
    return " ".join(f"{np.percentile(v, p):.2e}" for p in ps)


def rms(v):
    return np.sqrt(np.mean(np.square(v)))


def report(dirs):
    dt, at = steps(dirs[0])
    P = at * dt / MOON_PERIOD
    show = [i for i, k in enumerate(at) if k in (39, 195, 390) or k > 390]
    cat = lambda f: np.concatenate([f(d) for d in dirs], axis=1)
    n = [len(initial(d)[0]) - 2 for d in dirs]
    pick = np.concatenate([np.arange(min(SAMPLE, m)) * m // min(SAMPLE, m) + sum(n[:i]) for i, m in enumerate(n)])
    r0 = np.concatenate([kepler(d, at * dt)[0] for d in dirs])
    free = cat(lambda d: kepler(d, at * dt)[1])
    R = cat(lambda d: np.load(Path(d) / "rebound_ias15.npy"))
    E = {k: cat(lambda d: load(d, k, 4)) for k in ("f32", "f32_control", "wh16", "wh16_rounded_start", "wh32", "wh64")}
    near = cat(lambda d: np.fromfile(Path(d) / "closest.f64").reshape(len(at), -1)) / HILL
    print(f"{len(r0)} tracers, {len(dirs)} seed(s), dt {dt:.6f}\n")

    print("REBOUND against itself, max |dr|/r0 (sample)")
    checks = {k: cat(lambda d: np.load(Path(d) / f"rebound_{k}.npy")) for k in ("ias15_tight", "whfast32", "whfast64")}
    for i in show:
        print(f"  {P[i]:7.1f} " + "  ".join(f"{k} {(sep(R[i, pick], v[i]) / r0[pick]).max():.2e}" for k, v in checks.items()))

    print("\nPosition error |dr|/r0: median p99 max   (moon's own displacement last)")
    pairs = {"f32 total": ("f32", R), "f64 total": ("wh16", R), "f32-f64": ("f32", E["wh16"]),
             "rounded start": ("wh16_rounded_start", E["wh16"]), "f64 32 steps": ("wh32", R), "f64 64 steps": ("wh64", R)}
    for i in show:
        print(f"  {P[i]:7.1f} periods")
        for k, (a, b) in pairs.items():
            print(f"    {k:14s} {q(sep(E[a][i], b[i]) / r0)}")
        print(f"    {'moon effect':14s} {q(sep(R[i], free[i]) / r0)}")

    print("\nMoon-effect RMS error / RMS effect, then the worst of it and of p99 |dr|/r0 at any output so far (f32, f64)")
    d0, worst = lambda i: R[i, :, :2] - free[i], np.zeros(4)
    for i in range(len(at)):
        f = sep(E["f32"][i, :, :2] - E["f32_control"][i, :, :2], d0(i))
        w = sep(E["wh16"][i, :, :2] - free[i], d0(i))
        s = rms(np.hypot(*d0(i).T))
        p99 = [np.percentile(sep(E[k][i], R[i]) / r0, 99) for k in ("f32", "wh16")]
        worst = np.maximum(worst, [rms(f) / s, rms(w) / s, *p99])
        if i in show:
            print(f"  {P[i]:7.1f}  f32 {rms(f) / s:.3e}  f64 {rms(w) / s:.3e}   rms effect {s:.2e}   worst {' '.join(f'{v:.3e}' for v in worst)}")

    ref = elements(R)
    el = {"f32": polar_elements(cat(lambda d: load(d, "f32_polar", 3))), "f64": elements(E["wh16"]), "f64 32 steps": elements(E["wh32"])}
    for j, name in enumerate(("Orbit size |da|/r0", "Eccentricity |de|")):
        print(f"\n{name} error: median p99 max   (real change last), then rms error / rms change")
        for i in show:
            real = np.abs(ref[0][i] - r0) / r0 if j == 0 else ref[1][i]
            line = lambda v: np.abs(v[j][i] - ref[j][i]) / (r0 if j == 0 else 1)
            print(f"  {P[i]:7.1f}  " + "  ".join(f"{k} {q(line(v))} ({rms(line(v)) / rms(real):.1e})" for k, v in el.items()) + f"  real {q(real)}")

    print("\nBy closest approach so far (r_H), f32 and f64 total |dr|/r0, and rms error / rms moon effect")
    i10 = list(at).index(390)
    for i in sorted({i10, len(at) - 1}):
        c = near[i]
        print(f"  {P[i]:.1f} periods: closest of all {c.min():.2f} r_H, inside 3 r_H: {(c < 3).sum()}")
        for lo, hi in [(0, 10.5), (10.5, 11), (11, 12), (12, 14), (14, 18), (18, 99)]:
            s = (c >= lo) & (c < hi)
            if s.any():
                e, w, m = sep(E["f32"][i], R[i]), sep(E["wh16"][i], R[i]), sep(R[i], free[i])
                print(f"    {lo:>4}-{hi:<4} n={s.sum():5d}  f32 {q((e / r0)[s])} ({rms(e[s]) / rms(m[s]):.1e})  f64 {q((w / r0)[s])} ({rms(w[s]) / rms(m[s]):.1e})")

    print("\nBy starting radius, f32 total and f32-f64 |dr|/r0")
    bands = {k: np.abs(r0 - v) < 0.004 for k, v in RESONANCES.items()}
    bands["elsewhere"] = ~np.any(list(bands.values()), axis=0)
    for i in sorted({i10, len(at) - 1}):
        for k, s in bands.items():
            print(f"  {P[i]:7.1f} {k:10s} n={s.sum():5d}  f32 total {q((sep(E['f32'][i], R[i]) / r0)[s])}  f64 total {q((sep(E['wh16'][i], R[i]) / r0)[s])}  f32-f64 {q((sep(E['f32'][i], E['wh16'][i]) / r0)[s])}")

    if at[-1] > 390:
        print("\nGrowth exponent of the error from the 10-period output to the last")
        for k in ("f32 total", "f64 total", "f32-f64"):
            a, b = pairs[k]
            g = [np.percentile(sep(E[a][i], b[i]) / r0, p) for p in (50, 99) for i in (i10, -1)]
            L = np.log(P[-1] / P[i10])
            print(f"  {k}: median {np.log(g[1] / g[0]) / L:.2f}, p99 {np.log(g[3] / g[2]) / L:.2f}")

    print("\nEXP-044's setup (its sample and metrics; the project's RK4 beside REBOUND), first ten outputs")
    T = range(i10 + 1)
    for j, d in enumerate(dirs):
        s = pick[(pick >= sum(n[:j])) & (pick < sum(n[: j + 1]))]
        rk = np.fromfile(Path(d) / "rk4.f64").reshape(len(T), -1, 4)
        for name, X in (("REBOUND", R[:, s]), ("RK4", rk)):
            p99 = max(np.sort(sep(E["f32"][i, s], X[i]) / r0[s])[int(np.ceil(0.99 * len(s))) - 1] for i in T)
            me = max(rms(sep(E["f32"][i, s, :2] - E["f32_control"][i, s, :2], X[i, :, :2] - free[i, s])) / rms(sep(X[i], free[i, s])) for i in T)
            print(f"  {d} vs {name}: f32 p99 {p99:.4e}, moon-effect RMS {me:.4e}")
        print(f"  {d} RK4 vs REBOUND: max |dr|/r0 {max((sep(rk[i], R[i, s]) / r0[s]).max() for i in T):.2e}")


if __name__ == "__main__":
    {"run": run, "report": report}[sys.argv[1]](sys.argv[2:])
