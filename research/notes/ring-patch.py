# Exploratory: checks the patch model in ring-patch.rs against published numbers and against REBOUND.
# Needs `pip install rebound numpy matplotlib` in a venv outside the repo.
#   python ring-patch.py compare FILE...            study output against Rein & Latter (2013), Figure 1
#   python ring-patch.py rebound TAU [SEED] [STEPS] [ORBITS]   the same patch in REBOUND
#   python ring-patch.py wakes PAIRS POSITIONS PNG  wake angles and spacing, and a picture
import sys
import numpy as np

# Rein & Latter 2013 (arXiv:1210.3358v2) Figure 1, read from the vector drawing: optical depth, then
# simulation and kinetic theory for the velocity dispersion c^2 and the total viscosity.
# Restitution 0.5, no self-gravity, 25 x 25 particle radii. Units: particle radius and orbital frequency.
PUBLISHED = {
    0.3: ((3.646, 3.790), (0.609, 0.683)),
    0.5: ((2.713, 2.939), (0.825, 0.943)),
    1.0: ((1.724, 1.735), (1.221, 1.359)),
    1.5: ((1.314, 1.325), (1.629, 1.809)),
    2.0: ((1.198, 1.159), (2.135, 2.338)),
}


def read(line):
    d = dict(w.split("=") for w in line.lstrip("# ").split())
    out = {}
    for k, v in d.items():
        try:
            out[k] = tuple(map(float, v.split("~"))) if "~" in v else float(v)
        except ValueError:
            out[k] = v
    return out


def compare(files):
    print("tau   contact   steps seed  c2 (err)        vs sim  vs theory | nu (err)       vs sim  vs theory | FF0   rate shared deepest")
    for f in files:
        for d in map(read, open(f)):
            pub = PUBLISHED.get(d["tau"]) if d["eps"] == 0.5 else None
            row = []
            for k, (name, i) in enumerate((("c2", 0), ("nu", 1))):
                m, e = d[name]
                gap = "  ".join(f"{100 * (m / p - 1):+6.1f}%" for p in pub[i]) if pub else "     -       - "
                row.append(f"{m:6.3f} ({e:.3f})  {gap}")
            extra = "".join(f" {k}={d[k]}" for k in ("split", "touch") if k in d)
            print(f"{d['tau']:<5} {d['contact']:<9} {int(d['steps']):5d} {int(d['seed'])}  " + " | ".join(row)
                  + f" | {d['FF0'][0]:.3f} {d['rate']:5.1f} {d['shared']:.3f} {d['deepest']:.2f}"
                  + f"  halves {d['halves']} n={int(d['n'])} eps={d['eps']} f{int(d['real'])}{extra}")


def rebound_run(tau, seed=1, steps=1000, orbits=300, settle=50, size=25.0):
    import rebound
    n = int(round(tau * size**2 / np.pi))
    rng = np.random.default_rng(seed)
    sim = rebound.Simulation()
    sim.integrator = "sei"
    sim.OMEGA = 1.0
    sim.dt = 2 * np.pi / steps
    sim.gravity = "none"
    sim.boundary = "shear"
    sim.root_size = size
    sim.N_ghost_x = sim.N_ghost_y = 1
    sim.collision = "tree"
    sim.collision_resolve = "hardsphere"
    sim.coefficient_of_restitution = lambda r, v: 0.5
    sim.rand_seed = seed
    for _ in range(n):
        x, y = rng.uniform(-size / 2, size / 2, 2)
        sim.add(m=1.0, r=1.0, x=x, y=y, z=2 * rng.normal(), vx=2 * rng.normal(), vy=-1.5 * x + rng.normal(), vz=2 * rng.normal())
    got = []
    xyz, vel = np.empty((n, 3)), np.empty((n, 3))
    sim.integrate(settle * 2 * np.pi)
    for k in range(orbits * 50):
        sim.integrate((settle + (k + 1) / 50) * 2 * np.pi, exact_finish_time=0)
        sim.serialize_particle_data(xyz=xyz, vxvyvz=vel)
        w = vel.copy()
        w[:, 1] += 1.5 * xyz[:, 0]
        w -= w.mean(0)
        c = w.T @ w / (n - 1)
        got.append([np.trace(c) / 3, c[0, 0], c[1, 1], c[2, 2], c[0, 1], np.pi * np.clip(1 - xyz[:, 2]**2, 0, None).sum() / size**2])
    blocks = np.array(got).reshape(20, -1, 6).mean(1)
    m, e = blocks.mean(0), blocks.std(0, ddof=1) / 20**0.5
    names = ("c2", "Wxx", "Wyy", "Wzz", "Wxy", "FF0")
    print(f"REBOUND {rebound.__version__} tau={tau} n={n} seed={seed} steps={steps} orbits={orbits} "
          + " ".join(f"{k}={a:.4f}~{b:.4f}" for k, a, b in zip(names, m, e)), flush=True)


def ridge(x, ti, to, xb):
    """Michikoshi et al. 2015, equation 13, in units of the critical wavelength."""
    from math import erf
    cot = lambda a: 1 / np.tan(np.radians(a))
    return -cot(to) * x + (cot(to) - cot(ti)) * xb * np.vectorize(erf)(np.pi**0.5 * x / (2 * xb))


def wakes(pairs, positions, png):
    head = read(open(pairs).readline())
    count = np.loadtxt(pairs)
    n, size, shots = int(head["n"]), head["size"], head["shots"]
    m = len(count)
    lam = 48 * np.pi * head["hill"]**3 * head["tau"]  # 4 pi^2 G Sigma / Omega^2, in particle radii
    xi = count / (n * (n - 1) * shots / m**2) - 1  # excess of pairs over a uniform patch
    from numpy.fft import fft2, ifft2, fftfreq
    k = fftfreq(m, size / m) * 2 * np.pi
    soft = np.exp(-0.5 * (k[:, None]**2 + k[None]**2) * 1.0**2)  # smooth over one particle radius
    xi = np.real(ifft2(fft2(xi) * soft))
    axis = (np.arange(m) + 0.5) * size / m - size / 2

    def at(x, y):
        i, j = (x / size + 0.5) * m - 0.5, (y / size + 0.5) * m - 0.5
        a, b = np.floor(i).astype(int), np.floor(j).astype(int)
        s, t = i - a, j - b
        g = lambda p, q: xi[p % m, q % m]
        return (1 - s) * ((1 - t) * g(a, b) + t * g(a, b + 1)) + s * ((1 - t) * g(a + 1, b) + t * g(a + 1, b + 1))

    print(f"tau {head['tau']} hill {head['hill']} n {n} lambda_cr {lam:.2f} radii, patch {size / lam:.1f} lambda_cr, "
          f"largest excess {xi.max():.2f}, deepest overlap {head['deepest']}")
    # The angles that carry the most excess along the ridge, out to a stated length, as in their equation 14.
    for reach in (1.0, 1.5, 2.0):
        best = (-1, None)
        for ti in np.arange(8, 60, 1.0):
            for to in np.arange(5, 30, 1.0):
                for xb in (0.05, 0.1, 0.15, 0.2, 0.25, 0.3, 0.4, 0.5):
                    x = np.linspace(1e-4, reach, 400)
                    y = ridge(x, ti, to, xb)
                    r = np.hypot(x, y)
                    keep = (r < reach) & (r > 2.5 / lam)  # inside 2.5 radii there are only touching pairs
                    dl = np.hypot(np.gradient(x), np.gradient(y))
                    s = (at(x[keep] * lam, y[keep] * lam) * dl[keep]).sum()
                    if s > best[0]:
                        best = (s, (ti, to, xb))
        print(f"  ridge out to {reach} lambda_cr: inner {best[1][0]:.0f}, outer {best[1][1]:.0f} degrees, break at {best[1][2]} lambda_cr")
    # Plainer, added after the first results because the fit above moves with the length: where the excess peaks across
    # the wakes at each y, and a straight line through that near and far from the centre.
    ys = np.arange(0.12, 1.6, 0.04)
    peak = []
    for y in ys:
        x = np.linspace(-1.5, 0.8, 921)
        cut = at(x * lam, np.full_like(x, y * lam))
        top = cut > 0.8 * cut.max()
        peak.append((x[top] * cut[top]).sum() / cut[top].sum())
    peak = np.array(peak)
    for name, a, b in (("near", 0.12, 0.5), ("far", 0.7, 1.6)):
        k = (ys >= a) & (ys <= b)
        slope = np.polyfit(ys[k], peak[k], 1)[0]
        print(f"  peak line {name} (|y| {a} to {b} lambda_cr): {np.degrees(np.arctan(-slope)):.1f} degrees")
    # Spacing: the first side peak across the wakes, following cuts at fixed y (Daisaka & Ida 1999, Figure 14).
    for y in (0.0, 0.5, 1.0):
        x = np.linspace(-3, 3, 1201)
        cut = at(x * lam, np.full_like(x, y * lam))
        main = x[np.argmax(np.where(np.abs(x) < 0.5, cut, -9))]
        side = [q for q in range(1, len(x) - 1) if cut[q] > cut[q - 1] and cut[q] >= cut[q + 1] and abs(x[q] - main) > 0.4]
        near = sorted(side, key=lambda q: -cut[q])[:3]
        print(f"  cut at y={y}: ridge at x={main:+.2f} (excess {cut.max():.2f}), side peaks at distance "
              + ", ".join(f"{abs(x[q] - main):.2f} ({cut[q]:+.3f})" for q in near))
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    p = np.loadtxt(positions)
    fig, ax = plt.subplots(1, 2, figsize=(11, 5.3))
    ax[0].set_facecolor("#111")
    fig.canvas.draw()
    ax[0].set(xlim=(-size / 2, size / 2), ylim=(-size / 2, size / 2), aspect="equal", title=f"{n:,} particles, last orbit",
              xlabel="away from the planet (particle radii)", ylabel="along the orbit")
    order = np.argsort(p[:, 2])
    from matplotlib.collections import EllipseCollection
    ax[0].add_collection(EllipseCollection(2, 2, 0, units="xy", offsets=p[order, :2], transOffset=ax[0].transData, facecolors="#e8dcc8", edgecolors="none"))
    e = size / lam / 2
    im = ax[1].imshow(xi.T, origin="lower", extent=(-e, e, -e, e), vmin=-0.5, vmax=1.0, cmap="RdBu_r")
    ax[1].set(xlim=(-2, 2), ylim=(-2, 2), title="How often particles sit at each separation", xlabel="separation / critical wavelength")
    fig.colorbar(im, label="excess over a uniform ring", fraction=0.046)
    fig.tight_layout()
    fig.savefig(png, dpi=90)


if __name__ == "__main__":
    what, args = sys.argv[1], sys.argv[2:]
    if what == "compare":
        compare(args)
    elif what == "rebound":
        rebound_run(float(args[0]), *map(int, args[1:]))
    elif what == "wakes":
        wakes(*args)
