# Exploratory: a moon on an eccentric orbit crossing the ring.
# 16-step Wisdom-Holman (f64, the shipped step) against RK4 at `sub` substeps per step.
#   python moon-throw.py run OUT [--jobs 12]    writes one .npz per setup
#   python moon-throw.py show OUT               prints the tables
#   python moon-throw.py run2 OUT [--jobs 12]   second part: ten new seeds per setup
#   python moon-throw.py show2 OUT              remove or keep close tracers, against the reference
#
# Pass levels for the second part, written before it was run. Keeping close tracers is good
# enough for an exploratory picture if, after 20 periods:
#   P1  every 0.02-wide radial bin from 0.50 to 0.90 is within 10% of the reference count
#       (bins with at least 1,000 reference tracers);
#   P2  the share of tracers that have left the ring (orbit size outside 0.5 to 0.9) is within
#       1 percentage point of the reference;
#   P3  the 90th-percentile change in orbit size of close tracers is within a factor of 1.5.
# The 100-period runs have no pass level.
import os
os.environ.setdefault("OMP_NUM_THREADS", "1")
import sys, time
from concurrent.futures import ProcessPoolExecutor
import numpy as np

TAU = 2 * np.pi
DT = TAU * 0.55**1.5 / 16
RADII = (0.5, 1, 2, 3)


def kepler(r, v, dt):
    """Unit-mass Kepler drift of many bound particles (NaN if unbound)."""
    R = np.hypot(*r); ia = 2 / R - (v**2).sum(0); ok = ia > 0
    a = 1 / np.where(ok, ia, 1); n = a**-1.5; ec = 1 - R / a; es = (r * v).sum(0) / (n * a * a)
    M = n * dt; E = M.copy()
    for _ in range(30):
        s, c = np.sin(E), np.cos(E)
        E = E - (E - ec * s + es * (1 - c) - M) / (1 - ec * c + es * s)
    s, c = np.sin(E), np.cos(E); R1 = a * (1 - ec * c + es * s)
    f = 1 - a / R * (1 - c); g = dt - (E - s) / n; fd = -np.sqrt(a) * s / (R1 * R); gd = 1 - a / R1 * (1 - c)
    r2, v2 = f * r + g * v, fd * r + gd * v
    r2[:, ~ok] = np.nan; v2[:, ~ok] = np.nan
    return r2, v2


def moon_at(a, e, m, sense, t):
    """Moon relative to the planet, at apocentre on +x at t = 0."""
    t = np.atleast_1d(np.asarray(t, float))
    M = np.sqrt((1 + m) / a**3) * t + np.pi; E = M + e * np.sin(M)
    for _ in range(40):
        E = E - (E - e * np.sin(E) - M) / (1 - e * np.cos(E))
    return np.array([-a * (np.cos(E) - e), -sense * a * np.sqrt(1 - e * e) * np.sin(E)])


def chord(a, b):
    """Closest distance to the origin on the segment a-b, and where on it."""
    e = b - a
    s = np.clip(-(a * e).sum(0) / np.maximum((e**2).sum(0), 1e-300), 0, 1)
    return np.hypot(*(a + s * e)), s


def run(job):
    name, a, e, m, sense, periods, n, seed, sub, ref = job
    t0 = time.time()
    rng = np.random.default_rng(seed)
    rad = np.sqrt(rng.uniform(.55**2, .85**2, n)); th = rng.uniform(0, TAU, n)
    r0 = np.array([rad * np.cos(th), rad * np.sin(th)]); v0 = np.array([-np.sin(th), np.cos(th)]) / np.sqrt(rad)
    hill = (m / 3) ** (1 / 3)  # times the moon's present distance
    steps = int(periods * TAU / DT)

    def acc(r, q):
        d = q[:, None] - r
        return m * (d / (d**2).sum(0) ** 1.5 - (q / (q @ q) ** 1.5)[:, None])

    def full(r, q):
        return -r / (r**2).sum(0) ** 1.5 + acc(r, q)

    q = moon_at(a, e, m, sense, np.arange(steps + 1) * DT)
    rw, vw = r0.copy(), v0.copy(); rr, vr = r0.copy(), v0.copy()
    # Closest approach: in Hill radii of the moon's distance at that moment, and absolute.
    cw = np.full(n, 99.); cr = np.full(n, 99.); dw = np.full(n, 99.); dr = np.full(n, 99.)
    first = np.full((len(RADII), n), -1, int)
    h = DT / sub
    with np.errstate(all="ignore"):
        for k in range(steps):
            before = q[:, k, None] - rw
            vw = vw + acc(rw, q[:, k]) * DT / 2
            rw, vw = kepler(rw, vw, DT)
            vw = vw + acc(rw, q[:, k + 1]) * DT / 2
            d, s = chord(before, q[:, k + 1, None] - rw)
            dist = np.hypot(*q[:, k]) * (1 - s) + np.hypot(*q[:, k + 1]) * s
            cw = np.fmin(cw, d / (hill * dist)); dw = np.fmin(dw, d)
            for i, R in enumerate(RADII):
                first[i, (first[i] < 0) & (cw < R)] = k + 1
            if not ref:
                continue
            fine = moon_at(a, e, m, sense, k * DT + np.arange(2 * sub + 1) * h / 2)
            for j in range(sub):
                qa, qb, qc = fine[:, 2 * j], fine[:, 2 * j + 1], fine[:, 2 * j + 2]
                before = qa[:, None] - rr
                k1v = full(rr, qa); k1r = vr
                k2v = full(rr + h / 2 * k1r, qb); k2r = vr + h / 2 * k1v
                k3v = full(rr + h / 2 * k2r, qb); k3r = vr + h / 2 * k2v
                k4v = full(rr + h * k3r, qc); k4r = vr + h * k3v
                rr = rr + h / 6 * (k1r + 2 * k2r + 2 * k3r + k4r); vr = vr + h / 6 * (k1v + 2 * k2v + 2 * k3v + k4v)
                d, _ = chord(before, qc[:, None] - rr)
                cr = np.fmin(cr, d / (hill * np.hypot(*qb))); dr = np.fmin(dr, d)
    return name, dict(a=a, e=e, m=m, sense=sense, periods=periods, sub=sub, ref=ref, steps=steps, rad=rad,
                      cw=cw, cr=cr, dw=dw, dr=dr, first=first, rw=rw, vw=vw, rr=rr, vr=vr, secs=time.time() - t0)


def jobs():
    out = []
    grid = [(.7, 0.), (.7, .05), (.7, .1), (.7, .2), (.7, .35), (.8, .3), (1., .3), (1., .5), (1.3, .5)]
    for a, e in grid:
        out.append((f"a{a}_e{e}_m1e-05", a, e, 1e-5, 1, 20, 4000, 1, 64, True))
    for m in (1e-6, 1e-4):
        for a, e in [(.7, .1), (.7, .2), (1., .5)]:
            out.append((f"a{a}_e{e}_m{m:g}", a, e, m, 1, 20, 4000, 1, 64, True))
    for a, e in [(.7, 0.), (.7, .2)]:
        out.append((f"retro_a{a}_e{e}_m1e-05", a, e, 1e-5, -1, 20, 4000, 1, 64, True))
    # A second seed, and the reference at four times the resolution.
    out.append(("seed2_a0.7_e0.2_m1e-05", .7, .2, 1e-5, 1, 20, 4000, 2, 64, True))
    out.append(("fine_a0.7_e0.2_m1e-05", .7, .2, 1e-5, 1, 20, 4000, 1, 256, True))
    out.append(("fine_a0.7_e0.0_m1e-05", .7, 0., 1e-5, 1, 20, 4000, 1, 256, True))
    # How much of the ring the removal rule takes over a long run (16-step method only).
    for a, e in grid[:8]:
        out.append((f"long_a{a}_e{e}_m1e-05", a, e, 1e-5, 1, 200, 4000, 1, 64, False))
    return out


SECOND = [(.7, 0., 1e-5, 20), (.7, .2, 1e-5, 20), (.643, .3, 1e-5, 20), (.8, .3, 1e-4, 20), (.7, .2, 1e-6, 20),
          (.7, .1, 3e-4, 20), (.7, 0., 1e-5, 100), (.7, .2, 1e-5, 100)]


def second_name(a, e, m, p):
    return f"b_a{a}_e{e}_m{m:g}_p{p}"


def second_jobs():
    return [(f"{second_name(a, e, m, p)}_s{s}", a, e, m, 1, p, 4000, s, 64, True)
            for a, e, m, p in SECOND for s in range(11, 21 if p == 20 else 17)]


def show_second(out):
    for a, e, m, p in SECOND:
        ds = [np.load(os.path.join(out, f"{second_name(a, e, m, p)}_s{s}.npz")) for s in range(11, 21 if p == 20 else 17)]
        join = lambda k: np.concatenate([d[k] for d in ds], axis=-1)
        rad, cw, cr = join("rad"), join("cw"), join("cr")

        def size(r, v):
            x = 1 / (2 / np.hypot(*r) - (v**2).sum(0))
            return np.where(np.isfinite(x) & (x > 0), x, 99)

        aw, ar = size(join("rw"), join("vw")), size(join("rr"), join("vr"))
        out_w, out_r = ((x < .5) | (x > .9) for x in (aw, ar))
        close_w, close_r = cw < 3, cr < 3
        p90 = [np.percentile(np.abs(x - rad)[c], 90) for x, c in ((aw, close_w), (ar, close_r))]
        med = [np.median(np.abs(x - rad)[c]) for x, c in ((aw, close_w), (ar, close_r))]
        edges = np.linspace(.5, .9, 21)
        rw, rr = np.hypot(*join("rw")), np.hypot(*join("rr"))
        hist = lambda x: np.histogram(x, edges)[0]
        ref, keep, drop, still = hist(rr), hist(rw), hist(rw[~close_w]), hist(rad)
        big = ref >= 1000
        off = lambda h: np.abs(h[big] / ref[big] - 1).max()
        noise = 3 * np.sqrt(2 / ref[big].min())
        print(f"\n{second_name(a, e, m, p)}  {len(rad)} tracers, {big.sum()} bins")
        print(f"  close: {close_w.mean():.3f} (ref {close_r.mean():.3f}); of those, still in the ring: 16-step "
              f"{1 - out_w[close_w].mean():.3f} ref {1 - out_r[close_r].mean():.3f}; unbound {np.mean(aw == 99):.4f}/{np.mean(ar == 99):.4f}")
        print(f"  P1 worst bin: keep {off(keep):.3f}, remove {off(drop):.3f} (3 sigma of unpaired noise {noise:.3f})")
        print(f"  P2 left the ring: 16-step {out_w.mean():.4f} ref {out_r.mean():.4f}")
        print(f"  P3 orbit change of close tracers p90: 16-step {p90[0]:.4f} ref {p90[1]:.4f} ratio {p90[0] / p90[1]:.2f}; median {med[0]:.4f} / {med[1]:.4f}")
        print("  count / count with no moon, by bin. reference: " + " ".join(f"{x:.2f}" for x in (ref / np.maximum(still, 1))[3:17]))
        print("                                         keep: " + " ".join(f"{x:.2f}" for x in (keep / np.maximum(still, 1))[3:17]))
        print("                                       remove: " + " ".join(f"{x:.2f}" for x in (drop / np.maximum(still, 1))[3:17]))


def main():
    out = sys.argv[2]; os.makedirs(out, exist_ok=True)
    if sys.argv[1] == "show2":
        return show_second(out)
    if sys.argv[1] in ("run", "run2"):
        workers = int(sys.argv[4]) if len(sys.argv) > 4 else 12
        todo = sorted(jobs() if sys.argv[1] == "run" else second_jobs(), key=lambda j: -(j[5] * (j[8] if j[9] else 1)))
        with ProcessPoolExecutor(workers) as ex:
            for name, d in ex.map(run, todo):
                np.savez_compressed(os.path.join(out, name + ".npz"), **d)
                print(f"{name} {d['secs']:.0f} s", flush=True)
        return
    size = lambda r, v: 1 / (2 / np.hypot(*r) - (v**2).sum(0))
    bins = [(0, .3), (.3, 1), (1, 2), (2, 3), (3, 5), (5, 10), (10, 99)]
    for job in jobs():
        d = dict(np.load(os.path.join(out, job[0] + ".npz")))
        print(f"\n{job[0]}  pericentre {d['a'] * (1 - d['e']):.3f} apocentre {d['a'] * (1 + d['e']):.3f}")
        if not d["ref"]:
            for i, R in enumerate(RADII):
                f = d["first"][i]
                took = [np.mean((f >= 0) & (f <= p * TAU / DT)) for p in (1, 3, 10, 20, 50, 100, 200)]
                print(f"  inside {R} r_H after 1/3/10/20/50/100/200 periods: " + " ".join(f"{x:.3f}" for x in took))
            continue
        aw, ar = size(d["rw"], d["vw"]), size(d["rr"], d["vr"])
        err = np.abs(aw - ar); real = np.abs(ar - d["rad"]); pos = np.hypot(*(d["rw"] - d["rr"])) / d["rad"]
        for lo, hi in bins:
            s = (d["cw"] >= lo) & (d["cw"] < hi); k = s.sum()
            if k < 5:
                continue
            q = lambda x, p: np.nanpercentile(x[s], p)
            print(f"  {lo:>3}-{hi:<3} n={k:4d} size err {q(err, 50):.1e} p95 {q(err, 95):.1e} max {q(err, 100):.1e}"
                  f" | real {q(real, 50):.1e} p95 {q(real, 95):.1e} | pos err {q(pos, 50):.1e} p95 {q(pos, 95):.1e}"
                  f" | unbound {np.isnan(aw[s]).sum()}/{(~(ar[s] > 0)).sum()}")
        for R in RADII:
            x, y = d["cw"] < R, d["cr"] < R
            keep = ~x
            print(f"  inside {R} r_H: 16-step {x.mean():.3f} ref {y.mean():.3f} disagree {(x != y).mean():.4f}"
                  f" | kept: size err p95 {np.nanpercentile(err[keep], 95):.1e} p99 {np.nanpercentile(err[keep], 99):.1e}"
                  f" real p95 {np.nanpercentile(real[keep], 95):.1e}")


if __name__ == "__main__":
    main()
