"""Verdicts of EXP-060 (docs/validation/black-hole-spin-protocol.md) from what
`hole_proof` wrote, the table behind RELLINE, GYOTO's pictures and the CIE's curves.

    python exp060_judge.py FOLDER --relline rel_table_v0.5a.fits --cie CIE_xyz_1931_2deg.csv

FOLDER holds the files of `hole_proof` and gyoto-0.fits, gyoto-1.fits and so on.
Offline evidence. Needs numpy and astropy. It shares no code with the program: the
disc's heat is integrated and its colours are summed up here again.
"""
import argparse, csv, json, math, os
import numpy as np

A = argparse.ArgumentParser()
A.add_argument('folder')
A.add_argument('--relline')
A.add_argument('--cie')
A = A.parse_args()
at = lambda name: os.path.join(A.folder, name)
results = []


def lines(name):
    return [json.loads(l) for l in open(at(name))]


def table(name):
    return list(csv.DictReader(open(at(name))))


def num(x):
    return float(x) if x not in ('', None) else math.nan


def verdict(gate, what, value, good, close, unit=''):
    """Pass at or below `good`, close at or below `close`, else fail."""
    v = 'pass' if value <= good else 'close' if value <= close else 'FAIL'
    results.append(dict(gate=gate, what=what, value=value, good=good, close=close, verdict=v))
    print(f'{gate:4} {v:5} {what}: {value:.3g}{unit} (pass {good:g}, close {close:g})')


def note(what):
    print('          ' + what)


# ------------------------------------------------------------------- the rays

def rays(name, who):
    own = [r for r in table(name) if r['who'] == who]
    wrong = [r for r in own if r['end'] == 'wrong']
    far = [r for r in wrong if r['edge'] == '0']
    get = lambda key, ends: np.abs(np.array([num(r[key]) for r in own
                                             if r['end'] in ends and r['edge'] == '0']))
    pick = lambda v: v[np.isfinite(v)]
    return dict(n=len(own), wrong=len(wrong), far=len(far),
                pixels=pick(get('pixels', ('disc', 'sky'))),
                shift=pick(get('shift', ('disc', 'sky'))),
                when=pick(get('when', ('disc',))), r=pick(get('r', ('disc',))),
                slant=pick(get('slant', ('disc',))))


def tell(name, d):
    q = lambda v: f'{np.median(v):.1e} / {np.quantile(v, .99):.1e} / {v.max():.1e}'
    note(f"{name}: {d['n']} rays, {d['wrong']} end elsewhere ({d['far']} of them not at an edge); "
         f"median / 99% / most: pixels {q(d['pixels'])}, shift {q(d['shift'])}, "
         f"radius {q(d['r'])}, time {q(d['when'])}, slant {q(d['slant'])}")


drift = max(num(r['pixels']) for r in table('rays.csv') if r['who'] == 'drift')
loose = rays('rays.csv', 'loose')
verdict('R1', 'reference: change of what stays the same along a ray', drift, 1e-7, 1e-6)
verdict('R2', 'reference: pixels moved by a hundred times looser steps', loose['pixels'].max(), 1e-3, 1e-2)
for who in ('f64-short', 'f64', 'f32'):
    tell(who, rays('rays.csv', who))
short = rays('rays.csv', 'f64-short')
verdict('B1', 'equations: pixels off with short steps in f64, 99%', np.quantile(short['pixels'], .99), .001, .01)
if os.path.exists(at('card.csv')):
    card = rays('card.csv', 'card')
    tell('card', card)
    verdict('B2', 'card: rays that end elsewhere and are not at an edge', card['far'], 0, 2)
    verdict('B3', 'card: pixels off, median', np.median(card['pixels']), .05, .1)
    verdict('B4', 'card: pixels off, 99%', np.quantile(card['pixels'], .99), .5, 1)
    verdict('B5', 'card: shift off, 99%', np.quantile(card['shift'], .99), .0025, .005)
    verdict('B6', 'card: time off, 99%', np.quantile(card['when'], .99), .1, .5)
falls = rays('falls-rays.csv', 'f32')
tell('falling eye, f32', falls)
tell('falling eye, f64', rays('falls-rays.csv', 'f64'))
way = lines('falls.jsonl')
verdict('B7', 'falling eye: its place off', max(w['place_off'] for w in way), 1e-3, 1e-2)
note(f"{len(way)} falls to {min(w['to'] / w['horizon'] for w in way):.2f} to "
     f"{max(w['to'] / w['horizon'] for w in way):.2f} of the horizon's radius, reference drift "
     f"{max(w['reference_drift'] for w in way):.1e}")
verdict('B8', 'falling eye: rays that end elsewhere and are not at an edge', falls['far'], 0, 2)
verdict('B9', 'falling eye: pixels off, 95%', np.quantile(falls['pixels'], .95), .5, 1)

# ------------------------------------------------------------------ the shadow

if os.path.exists(at('shadow.jsonl')):
    s = lines('shadow.jsonl')
    verdict('S1', f'shadow: farthest wrong pixel from Bardeen\'s outline, {len(s)} pictures',
            max(x['farthest'] for x in s), .71, 1)
    verdict('S2', 'shadow: radius of its area, share off',
            max(abs(x['radius'] / x['known_radius'] - 1) for x in s), 1e-3, 3e-3)
    note(f"{sum(x['wrong'] for x in s)} wrong pixels of {len(s) * 1200 ** 2:,}")

# ------------------------------------------------------------------ circles

c = lines('circles.jsonl')
light = [x for x in c if x['what'] == 'light circle']
last = [x for x in c if x['what'] == 'last stable circle']
bend = [x for x in c if x['what'] == 'bend']
verdict('C1', 'circle of light, both ways, f32', max(abs(x['f32'] / x['known'] - 1) for x in light), 1e-4, 1e-3)
verdict('C2', 'circle of light, both ways, f64', max(abs(x['f64'] / x['known'] - 1) for x in light), 1e-6, 1e-5)
verdict('C3', 'last stable circle, both ways, against the metric',
        max(abs(x['formula'] / x['reference'] - 1) for x in last), 1e-6, 1e-5)
# Near the circle of light the angle says little: there it counts what l is off.
off = lambda x, key: min(abs(x[key] - x['paper']), abs((x[key] - x['paper']) / x['slope'] / x['l']) * 10)
verdict('C4', 'bending, f32: angle, or ten times the share of l', max(off(x, 'f32') for x in bend), 5e-5, 2e-4)
verdict('C5', 'bending, f64 with short steps: angle', max(abs(x['f64_short'] - x['paper']) for x in bend), 1e-6, 1e-5)

# --------------------------------------------------------------------- heat

h = lines('heat.jsonl')
verdict('H1', 'heat against the integral of Page and Thorne',
        max(abs(x['formula'] / x['integral'] - 1) for x in h if x['what'] == 'flux'), 1e-3, 1e-2)
eff = [x for x in h if x['what'] == 'efficiency']
for x in eff:
    note(f"spin {x['a']}: {x['binding']:.4f} is bound ({x['known']} in Thorne 1974), "
         f"{x['sum_caught']:.4f} gets away ({x['known_caught']})")
verdict('H2', 'efficiency without what is swallowed', max(abs(x['binding'] - x['known']) for x in eff), 6e-4, 2e-3)
verdict('H3', 'efficiency with it', max(abs(x['sum_caught'] - x['known_caught']) for x in eff), 2e-3, 5e-3)

# -------------------------------------------------------------- without spin

st = [r for r in table('still.csv') if num(r['edge']) > .5]
sky = np.array([num(r['sky_pixels']) for r in st])
verdict('T1', f"without spin: pixels off from the trial's rays, {len(st)} rays",
        np.inf if np.isnan(sky).any() else sky.max(), .01, .1)

# ----------------------------------------------------- rings and lines, RELLINE

if A.relline:
    from astropy.io import fits
    T = fits.open(A.relline)
    spins, mus = T[1].data['a'], T[2].data['mu0'].ravel()
    grid = np.linspace(0, 1, 40)

    def ring(a, mu):
        i, j = np.argmin(abs(spins - a)), np.argmin(abs(mus - mu))
        assert abs(spins[i] - a) < 1e-5 and abs(mus[j] - mu) < 1e-5
        return T[f'{i + 1}_{j + 1}'].data
    worst, all_off = 0, []
    for x in lines('rings.jsonl'):
        d = ring(x['a'], x['mu'])
        order = np.argsort(d['r'])
        r = d['r'][order]
        for key, col in (('least', 'gmin'), ('most', 'gmax')):
            # A cubic through the table's nearest radii, in 1/r.
            from numpy.polynomial import polynomial as P
            k = np.clip(np.searchsorted(r, x['r']) - 2, 0, len(r) - 4)
            u = 1 / r[k:k + 4]
            v = P.polyval(1 / x['r'] - u.mean(), P.polyfit(u - u.mean(), d[col][order][k:k + 4].astype(float), 3))
            all_off.append(abs(x[key] / v - 1))
            if all_off[-1] > 2e-3:
                note(f"spin {x['a']} mu {x['mu']:.3f} r {x['r']:.3f} {key}: {x[key]:.5f}, table {v:.5f}")
    verdict('L1', f'rings: least and most shift, {len(all_off)} of the table of RELLINE, median', np.median(all_off), 1e-3, 5e-3)
    verdict('L2', 'the same, most', max(all_off), 5e-3, 2e-2)

    # Lines: equation 26 of Dauser and others 2010 with the table's functions.
    rows = table('lines.csv')
    cases = sorted({(num(r['a']), num(r['mu'])) for r in rows})
    for a, mu in cases:
        own = [r for r in rows if num(r['a']) == a and num(r['mu']) == mu]
        low = np.array([num(r['low']) for r in own])
        high = np.array([num(r['high']) for r in own])
        ours = np.array([num(r['light']) for r in own])
        d = ring(a, mu)
        order = np.argsort(d['r'])
        r = d['r'][order].astype(float)
        z1 = 1 + np.cbrt(1 - a * a) * (np.cbrt(1 + a) + np.cbrt(1 - a))
        z2 = math.sqrt(3 * a * a + z1 * z1)
        inner = 3 + z2 - math.sqrt((3 - z1) * (3 + z1 + 2 * z2))
        want = np.zeros(len(own))
        edges = np.append(low, high[-1])
        # Radii close together. Across a ring the light goes as 1/sqrt(g* (1 - g*)).
        fine = np.exp(np.linspace(math.log(inner), math.log(50), 3001))
        mid = np.sqrt(fine[1:] * fine[:-1])
        x = 0.5 - 0.5 * np.cos(np.pi * (np.arange(400) + .5) / 400)
        # The table leaves out both ends of g*.
        star = np.linspace(2e-3, 1 - 2e-3, 40)
        cols = {k: np.array(d[k], float)[order] for k in ('gmin', 'gmax', 'trff1', 'trff2', 'cosne1', 'cosne2')}
        for rr, dr in zip(mid, np.diff(fine)):
            k = int(np.clip(np.searchsorted(r, rr) - 1, 0, len(r) - 2))
            t = np.clip((1 / rr - 1 / r[k]) / (1 / r[k + 1] - 1 / r[k]), 0, 1)
            mix = lambda v: v[k] * (1 - t) + v[k + 1] * t
            lo, hi = mix(cols['gmin']), mix(cols['gmax'])
            g = lo + (hi - lo) * x
            for one, cos in (('trff1', 'cosne1'), ('trff2', 'cosne2')):
                f = np.interp(x, star, mix(cols[one]))
                mu_e = np.interp(x, star, mix(cols[cos]))
                # d g* / sqrt(g* (1 - g*)) is an even step in the angle above.
                light = np.pi * rr * g ** 3 / g * f * rr ** -3.0 * (1 + 2.06 * mu_e) * (np.pi / len(x)) * dr
                want += np.histogram(g, edges, weights=light)[0]
        p, q = ours / ours.sum(), want / want.sum()
        ks = abs(np.cumsum(p) - np.cumsum(q)).max()
        ratio = ours.sum() / want.sum()
        verdict('L3', f'line shape, spin {a:.4f}, {math.degrees(math.acos(mu)):.0f} degrees: largest gap of the sums', ks, .01, .03)
        note(f'light in all over the table\'s: {ratio:.4f}')

# --------------------------------------------------------------------- GYOTO

g = table('gyoto-rays.csv')
views = sorted({int(r['view']) for r in g})
if all(os.path.exists(at(f'gyoto-{v}.fits')) for v in views):
    from astropy.io import fits
    miss, total, dg, dr, dg32 = 0, 0, [], [], []
    for v in views:
        own = [r for r in g if int(r['view']) == v]
        n = int(own[0]['n'])
        h = fits.open(at(f'gyoto-{v}.fits'))
        # GYOTO counts lines the other way.
        red = h[0].data[1][::-1]
        rad = h[1].data[::-1, :, 1]
        for r in own:
            i, j = int(r['i']), int(r['j'])
            s, q = red[j, i], num(r['shift'])
            there = 0 < s < 1e10
            total += 1
            if there != math.isfinite(q):
                miss += 1
            elif there:
                dg.append(abs(q / s - 1)), dr.append(abs(num(r['r']) / rad[j, i] - 1))
                dg32.append(abs(num(r['shift_f32']) / s - 1))
    dg, dr, dg32 = map(np.array, (dg, dr, dg32))
    note(f'GYOTO: {total} rays, {miss} differ in whether they meet the disc, {len(dg)} do for both')
    verdict('G1', 'GYOTO: rays that differ in what they meet, share', miss / total, .005, .01)
    verdict('G2', 'GYOTO: shift by the reference off, 99%', np.quantile(dg, .99), 1e-3, 5e-3)
    verdict('G3', 'GYOTO: shift by the shader in f32 off, 99%', np.quantile(dg32[np.isfinite(dg32)], .99), 1e-3, 5e-3)
    note(f'shift: median {np.median(dg):.1e}, most {dg.max():.1e}; radius: median {np.median(dr):.1e}, most {dr.max():.1e}')

# ----------------------------------------------------------- the film's paper

f = lines('film.jsonl')
ca = {(x['r'], x['order']): x for x in f if x['what'] == 'caustic'}
one, two = ca[(6.03, 1)], ca[(6.03, 2)]
verdict('F1', 'first caustic from 6.03: widths off from 0.45 degrees',
        max(abs(one['latitudes'] - .45), abs(one['longitudes'] - .45)), .05, .1)
verdict('F2', 'second caustic from 6.03: longitudes off from 263 degrees', abs(two['longitudes'] - 263), 2, 5)
verdict('F3', 'the same: latitudes off from 72 degrees', abs(two['latitudes'] - 72), 1, 3)
note(f"from 2.60: second {ca[(2.6, 2)]['longitudes'] / 360:.2f} times around (the paper: one full circuit), "
     f"third {ca[(2.6, 3)]['longitudes'] / 360:.2f} times (more than six)")
sp = next(x for x in f if x['what'] == 'speeds')
verdict('F4', 'speeds at 2.60 off from -0.546 and -0.813',
        max(abs(sp['hovering'] + .546), abs(sp['standing'] + .813)), 6e-4, 2e-3)
black = {x['eye']: x['share'] for x in f if x['what'] == 'black sky'}
verdict('F5', 'share of the sky that is black for one that stands still, less than half by', .5 - black['standing'], 0, .02)
note(f'black sky: {black}')
for x in f:
    if x['what'] in ('film disc', 'images'):
        note(json.dumps(x))

# ------------------------------------------------------------------- colours

if A.cie and os.path.exists(at('colours.csv')):
    H, C, K, SB = 6.62607015e-34, 299792458.0, 1.380649e-23, 5.670374419e-8
    cie = np.array([[float(x) for x in r[:4]] for r in csv.reader(open(A.cie))])
    lam = cie[:, 0] * 1e-9
    M = np.array([[3.2404542, -1.5371385, -.4985314], [-.9692660, 1.8760108, .0415560], [.0556434, -.2040259, 1.0572252]])

    def seen(kelvin):
        b = 2 * H * C * C / lam ** 5 / np.expm1(H * C / (lam * K * kelvin))
        xyz = 683.002 * 1e-9 * (cie[:, 1:] * b[:, None]).sum(0)
        rgb = np.maximum(M @ xyz, 0)
        return rgb / (rgb @ [.2126, .7152, .0722]), xyz[1]

    def circle(a, r):
        n = r ** 1.5 * np.sqrt(1 - 3 / r + 2 * a / r ** 1.5)
        return ((r ** 1.5 - 2 * r ** .5 + a) / n, (r * r - 2 * a * r ** .5 + a * a) / n * 1.0)

    def flux(a, inner, radii):
        # Page and Thorne's equation 12 by summing up. (E - w L) L' from the inner edge.
        x = np.linspace(math.sqrt(inner), math.sqrt(26), 400001)
        r = x * x
        E, L = circle(a, r)
        w = 1 / (r ** 1.5 + a)
        part = (E - w * L)[:-1] * 0 + 0.5 * ((E - w * L)[1:] + (E - w * L)[:-1]) * np.diff(L)
        total = np.append(0, np.cumsum(part))
        dw = 1.5 * r ** .5 / (r ** 1.5 + a) ** 2
        return np.interp(radii, r, dw / (E - w * L) ** 2 * total / (4 * np.pi * r))
    rows = table('colours.csv')
    off, edges = [], 0
    for v in sorted({r['view'] for r in rows}):
        own = [r for r in rows if r['view'] == v and r['edge'] == '0']
        a, suns, share, white = (num(own[0][k]) for k in ('a', 'suns', 'share', 'white'))
        z1 = 1 + np.cbrt(1 - a * a) * (np.cbrt(1 + a) + np.cbrt(1 - a))
        z2 = math.sqrt(3 * a * a + z1 * z1)
        inner = 3 + z2 - math.sqrt((3 - z1) * (3 + z1 + 2 * z2))
        r = np.array([num(q['r']) for q in own])
        length = suns * 1476.625
        rate = share * 1.2571e31 * suns / (1 - circle(a, inner)[0])
        T = (flux(a, inner, r) * rate / length ** 2 / SB) ** .25
        hard = np.where(T < 3e4, 1, np.where(T < 1e5, (np.maximum(T, 3e4) / 3e4) ** .82, (72 / (T * 8.617333e-8)) ** (1 / 9)))
        for q, t, k in zip(own, T, hard):
            c, y = seen(t * k / num(q['energy']))
            y *= k ** -4 * (.5 + .75 * num(q['slant'])) / white
            show = min(y, 1)
            m = c * show
            if m.max() > 1:
                m = show + (m - show) * (1 - show) / (m.max() - show)
            m = np.clip(m, 0, 1)
            byte = 255 * np.where(m <= .0031308, 12.92 * m, 1.055 * m ** (1 / 2.4) - .055)
            got = np.array([num(q[k]) for k in ('red', 'green', 'blue')])
            off.append(abs(got - byte).max())
    off = np.array(off)
    verdict('P1', f'colours of {len(off)} pixels, steps of 255 off, median', np.median(off), 1, 2)
    verdict('P2', 'the same, 99%', np.quantile(off, .99), 2, 4)
    note(f'most {off.max():.2f}')

# ------------------------------------------- added after run 3, not preregistered

if os.path.exists(at('seams.jsonl')):
    rows = [json.loads(q) for q in open(at('seams.jsonl'))]
    worst = max(rows, key=lambda q: q['darker'])
    few = min(q['places'] for q in rows)
    verdict('X1', f'POST HOC, dark line where the disc covers itself, {len(rows)} pictures: steps of 255', worst['darker'] if few > 1000 else math.nan, 3, 8)
    note(f"the worst: spin {worst['a']}, tilt {worst['tilt']}; at least {few} places a picture")

# --------------------------------------------------------------------- speed

if os.path.exists(at('pace.csv')):
    p = table('pace.csv')
    for look in ('true', 'false'):
        own = sorted((num(r['median']), i) for i, r in enumerate(p) if r['accurate'] == look)
        t, i = own[-1]
        name = 'accurate' if look == 'true' else 'movie'
        verdict('V1', f'{name} look: ms a frame at 1440p in the hardest of {len(own)} views', t, 16.6, 20)
        note(f"median {own[len(own) // 2][0]:.2f}; the hardest: spin {num(p[i]['a']):.3f} from {num(p[i]['r']):.2f}")

json.dump(results, open(at('verdicts.json'), 'w'), indent=1)
bad = [r for r in results if r['verdict'] != 'pass']
print(f"\n{len(results)} gates: {len(results) - len(bad)} pass, "
      f"{sum(r['verdict'] == 'close' for r in bad)} close, {sum(r['verdict'] == 'FAIL' for r in bad)} fail")
