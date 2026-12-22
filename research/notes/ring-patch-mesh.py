# Exploratory: do two ways of adding up gravity give the same wakes? Needs numpy and scipy.
#   python ring-patch-mesh.py TAU DIR METHOD METHOD    compares DIR/METHOD-TAU-SEED.txt and -pairs.txt, all seeds
#   python ring-patch-mesh.py large DIR FILE...        compares DIR/a10-* and s10-* with the direct sums printed in FILE...
#                                                      (ring-patch-gravity-results.txt and -wakes.txt)
#   python ring-patch-mesh.py design STATE M           the pull as docs/RING-PATCH-MESH.md states it, M nodes a side, against
#                                                      STATE.exact64 (made by `ring-patch-mesh force STATE`)
# The angle measures are copied from ring-patch.py in commit 087a514, except that the fit reaches 1.5 wavelengths
# instead of 2.5, because these patches are only 4 to 6 wavelengths wide.
import glob
import re
import sys
import numpy as np
from scipy.optimize import minimize
from scipy.special import erf, erfc

REACH, SMOOTH = 1.5, 1.0


def read(line):
    d = dict(w.split("=", 1) for w in line.lstrip("# ").split() if "=" in w)
    return {k: float(v.split("~")[0]) for k, v in d.items() if v[:1].isdigit() or v[:1] == "-"}


def fit(at):
    cot = lambda a: 1 / np.tan(np.radians(a))
    x = np.concatenate([np.linspace(0, 0.3, 1201)[:-1], np.linspace(0.3, 6, 2401)])

    def total(p):
        ti, to, xb = p
        if not (3 < ti < 85 and 2 < to < 85 and 0.01 < xb < 2):
            return 0.0
        y = -cot(to) * x + (cot(to) - cot(ti)) * xb * erf(np.pi**0.5 * x / (2 * xb))
        far, s = np.hypot(x, y), np.linspace(0, REACH, 801)
        return at(np.interp(s, far, x), np.interp(s, far, y)).mean()

    found = [minimize(lambda p: -total(p), q, method="Nelder-Mead", options=dict(xatol=1e-3, fatol=1e-8, maxiter=3000))
             for q in ((25, 15, 0.3), (20, 10, 0.1), (45, 20, 0.5))]
    return min(found, key=lambda r: r.fun).x


def periodic(xi, size, lam):
    m = len(xi)

    def at(x, y):
        i, j = (np.asarray(x) * lam / size + 0.5) * m - 0.5, (np.asarray(y) * lam / size + 0.5) * m - 0.5
        a, b = np.floor(i).astype(int), np.floor(j).astype(int)
        s, t = i - a, j - b
        g = lambda p, q: xi[p % m, q % m]
        return (1 - s) * ((1 - t) * g(a, b) + t * g(a, b + 1)) + s * ((1 - t) * g(a + 1, b) + t * g(a + 1, b + 1))
    return at


def lean(at, y):
    x = np.linspace(-1.2, 0.5, 1701)
    c = at(x, np.full_like(x, y))
    k = c > 0.9 * c.max()
    return np.degrees(np.arctan(-(x[k] * c[k]).sum() / c[k].sum() / y))


def one(file):
    d = read(open(file).readline())
    count = np.loadtxt(file.replace(".txt", "-pairs.txt"))
    m, n, size = len(count), d["n"], d["size"]
    lam = 48 * np.pi * d["hill"]**3 * d["tau"]
    xi = count / (n * (n - 1) * d["shots"] / m**2) - 1
    k = np.fft.fftfreq(m, size / m) * 2 * np.pi
    xi = np.fft.ifft2(np.fft.fft2(xi) * np.exp(-0.5 * SMOOTH**2 * (k[:, None]**2 + k[None]**2))).real  # smoothed over one radius
    at = periodic(xi, size, lam)
    ti, to, _ = fit(at)
    return dict(c2=d["c2"], Wxx=d["Wxx"], Wyy=d["Wyy"], Wzz=d["Wzz"], viscosity=d["nu"], lean_half=lean(at, 0.5), lean_one=lean(at, 1.0),
                inner=ti, outer=to, peak=xi.max(), ridge=at(np.linspace(-1.2, 0.5, 1701), np.full(1701, 0.5)).max())


def design(p, size, shift, m, layers=16):
    """Written from the text of the design, not from the Rust code. In units of G. p: positions, one row each."""
    h = size / m
    a = 0.65 / h
    cut, s, end = 2.2 / a, shift / size - np.round(shift / size), layers / 2 - 2

    def points(g):
        t = g - np.floor(g)
        w = np.stack([(1 - t)**3, 3 * t**3 - 6 * t**2 + 4, -3 * t**3 + 3 * t**2 + 3 * t + 1, t**3], 1) / 6
        d = np.stack([-(1 - t)**2, 3 * t**2 - 4 * t, -3 * t**2 + 2 * t + 1, t**2], 1) / 2
        return np.floor(g).astype(int)[:, None] + np.arange(-1, 3), w, d

    x, y, z = p.T
    lean = y + s * x
    (ix, wx, dx), (iy, wy, dy), (iz, wz, dz) = (points(g) for g in (
        (x / size + 0.5) * m, (lean / size - np.round(lean / size) + 0.5) * m, np.clip(z / h, -end, end) + (layers - 1) / 2))
    at = np.broadcast_arrays(ix[:, :, None, None] % m, iy[:, None, :, None] % m, np.minimum(iz, layers - 1)[:, None, None, :])
    mix = lambda u, v, w: u[:, :, None, None] * v[:, None, :, None] * w[:, None, None, :]
    rho = np.zeros((m, m, layers))
    np.add.at(rho, tuple(at), np.round(2**24 * mix(wx, wy, wz)))
    rho = np.fft.fft2(rho / 2**24, axes=(0, 1))

    # T and Z, with the spline in z divided out on a ring of 128 layers.
    ring = np.arange(128)
    far = np.minimum(ring, 128 - ring)[:, None] * h
    k = np.maximum(np.arange(4097) * 9 * a / 4096, 1e-6 * a)
    T = np.pi * (np.exp(np.minimum(k * far, 700)) * erfc(k / (2 * a) + a * far) + np.exp(-k * far) * erfc(k / (2 * a) - a * far))
    Z = -2 * np.pi * (far * erf(a * far) + np.exp(-(a * far)**2) / (a * np.pi**0.5))
    T, Z = (np.fft.ifft(np.fft.fft(q, axis=0) / ((4 + 2 * np.cos(2 * np.pi * ring / 128)) / 6)[:, None]**2, axis=0).real for q in (T, Z))

    i = np.fft.fftfreq(m, 1 / m)
    b = (6 / (4 + 2 * np.cos(2 * np.pi * i / m)))**2
    k = np.hypot(2 * np.pi * (i[:, None] + s * i) / size, 2 * np.pi * i / size)
    q = k / (9 * a / 4096)
    low = np.minimum(q.astype(int), 4095)
    scale = np.where((k > 0) & (k < 9 * a), b[:, None] * b / (size**2 * np.where(k > 0, k, 1)), 0)
    phi = np.zeros_like(rho)
    for c in range(layers):
        for d in range(layers):
            row = T[abs(c - d)]
            phi[:, :, c] += scale * (row[low] + (q - low) * (row[low + 1] - row[low])) * rho[:, :, d]
            phi[0, 0, c] += Z[abs(c - d), 0] / size**2 * rho[0, 0, d]
    phi = np.fft.ifft2(phi, axes=(0, 1)).real[tuple(at)] * m**2  # the design's way back is not scaled
    ay = (mix(wx, dy, wz) * phi).sum((1, 2, 3)) / h
    pull = np.stack([(mix(dx, wy, wz) * phi).sum((1, 2, 3)) / h + s * ay, ay, (mix(wx, wy, dz) * phi).sum((1, 2, 3)) / h], 1)
    for n in range(len(p)):
        dx, dy, dz = (p[n] - p).T
        turn = np.round(dx / size)
        dx, dy = dx - turn * size, dy + turn * shift
        d = np.stack([dx, dy - size * np.round(dy / size), dz], 1)
        r2 = (d**2).sum(1)
        near = (r2 < cut**2) & (np.arange(len(p)) != n)
        r = np.maximum(r2[near], 0.25)**0.5
        S = np.maximum(r2[near], 4)**-1.5 - (1 - erfc(a * r) - 2 * a * r / np.pi**0.5 * np.exp(-(a * r)**2)) / r**3
        pull[n] -= S @ d[near]
    return pull


if sys.argv[1] == "design":
    size, shift = map(float, open(sys.argv[2]).readlines()[1].split())
    exact = np.loadtxt(sys.argv[2] + ".exact64")
    gap = (design(np.loadtxt(sys.argv[2], skiprows=2), size, shift, int(sys.argv[3]))[:len(exact)] - exact) / (exact**2).sum(1).mean()**0.5 * 100
    each = np.sort((gap**2).sum(1)**0.5)
    print(f"against periodic: all {(each**2).mean()**0.5:.4f} plane {(gap[:, :2]**2).sum(1).mean()**0.5:.4f} z {(gap[:, 2]**2).mean()**0.5:.4f} "
          f"median {each[len(each) // 2]:.4f} worst1% {each[len(each) * 99 // 100]:.4f} max {each[-1]:.4f}")
    sys.exit()


def differ(a, b, degrees):
    """b against a, with the standard error of the difference of their means."""
    a, b = np.array(a), np.array(b)
    e, d = (a.var(ddof=1) / len(a) + b.var(ddof=1) / len(b))**0.5, b.mean() - a.mean()
    text = f"{d:+6.2f} deg ± {e:.2f}" if degrees else f"{100 * d / a.mean():+6.2f}% ± {100 * e / a.mean():.2f}"
    return f"{a.mean():8.3f}~{a.std(ddof=1):.3f} {b.mean():9.3f}~{b.std(ddof=1):.3f}   {text}  {d / e:+.1f}"


if sys.argv[1] == "large":
    # The measures of ring-patch.py as they are: 2.5 wavelengths, not smoothed. Its direct sums ran on the CPU and the GPU.
    REACH, SMOOTH = 2.5, 0.0
    want = dict(c2=r"c2 ([\d.]+)", viscosity=r"nu ([\d.]+)", lean_half=r"at 0.5: ([\d.]+)", lean_one=r"at 1: ([\d.]+)", inner=r"inner ([\d.]+)", outer=r"outer ([\d.]+)")
    text = "\n".join(open(f, encoding="utf8").read() for f in sys.argv[3:])
    for name, tau in (("a10", 0.5), ("s10", 0.6)):
        direct = [{k: float(re.search(v, l)[1]) for k, v in want.items()} for l in text.splitlines() if re.match(name + r"-\d: ", l)]
        mesh = [one(f"{sys.argv[2]}/{name}-{tau}-{s}.txt") for s in (1, 2, 3, 4)]
        print(f"{name}: {len(direct)} direct, {len(mesh)} mesh   difference, its standard error, in standard errors")
        for r in mesh:
            print("   mesh", " ".join(f"{k}={r[k]:.3f}" for k in want))
        for k in want:
            print(f"{k:10}", differ([r[k] for r in direct], [r[k] for r in mesh], k[:4] in ("lean", "inne", "oute")))
    sys.exit()

tau, where, *methods = sys.argv[1:]
got = []
for m in methods:
    files = [f for f in sorted(glob.glob(f"{where}/{m}-{tau}-*.txt")) if f.count("-") - where.count("-") == 2 and open(f).readline()]
    rows = [one(f) for f in files]
    got.append(rows)
    for f, r in zip(files, rows):
        print(f.replace("\\", "/").split("/")[-1], " ".join(f"{k}={v:.3f}" for k, v in r.items()))
print(f"{'':10} {methods[0]:>16} {methods[-1]:>16}   difference, its standard error, in standard errors")
for k in got[0][0]:
    print(f"{k:10}", differ([r[k] for r in got[0]], [r[k] for r in got[-1]], k[:4] in ("lean", "inne", "oute")))
