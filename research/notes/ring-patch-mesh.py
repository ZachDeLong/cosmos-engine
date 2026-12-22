# Exploratory: do two ways of adding up gravity give the same wakes? Needs numpy and scipy.
#   python ring-patch-mesh.py TAU DIR METHOD METHOD    compares DIR/METHOD-TAU-SEED.txt and -pairs.txt, all seeds
# The angle measures are copied from ring-patch.py in commit 087a514, except that the fit reaches 1.5 wavelengths
# instead of 2.5, because these patches are only 4 to 6 wavelengths wide.
import glob
import sys
import numpy as np
from scipy.optimize import minimize
from scipy.special import erf

REACH = 1.5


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
    xi = np.fft.ifft2(np.fft.fft2(xi) * np.exp(-0.5 * (k[:, None]**2 + k[None]**2))).real  # smoothed over one radius
    at = periodic(xi, size, lam)
    ti, to, _ = fit(at)
    return dict(c2=d["c2"], Wxx=d["Wxx"], Wyy=d["Wyy"], Wzz=d["Wzz"], viscosity=d["nu"], lean_half=lean(at, 0.5), lean_one=lean(at, 1.0),
                inner=ti, outer=to, peak=xi.max(), ridge=at(np.linspace(-1.2, 0.5, 1701), np.full(1701, 0.5)).max())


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
    a, b = (np.array([r[k] for r in rows]) for rows in (got[0], got[-1]))
    e = (a.var(ddof=1) / len(a) + b.var(ddof=1) / len(b))**0.5
    d = b.mean() - a.mean()
    text = f"{d:+6.2f} deg ± {e:.2f}" if k[:4] in ("lean", "inne", "oute") else f"{100 * d / a.mean():+6.2f}% ± {100 * e / a.mean():.2f}"
    print(f"{k:10} {a.mean():8.3f}~{a.std(ddof=1):.3f} {b.mean():9.3f}~{b.std(ddof=1):.3f}   {text}  {d / e:+.1f}")
