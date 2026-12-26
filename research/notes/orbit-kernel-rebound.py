"""The belt's kernel on the card against REBOUND's IAS15 (orbit-kernel.md).
`belt_card outside FOLDER N` first, then: python orbit-kernel-rebound.py FOLDER [THREADS]
Needs only the rebound package. Planets, star and asteroids are all REBOUND's own."""
import glob, multiprocessing, os, struct, sys, time

AU, BATCH = 5.2044, 50


def read(path):
    raw = open(path, 'rb').read(); w = struct.unpack(f'<{len(raw) // 8}d', raw)
    nb, n = int(w[0]), int(w[1]); at = 3
    def rows(k, size):
        nonlocal at
        out = [w[at + i * size:at + (i + 1) * size] for i in range(k)]; at += k * size; return out
    return dict(t=w[2], bodies=rows(nb, 7), bodies_end=rows(nb, 7), start=rows(n, 6), card=rows(n, 6))


def run(job):
    import rebound
    t, bodies, some = job
    sim = rebound.Simulation(); sim.integrator = 'ias15'; sim.add(m=1.0)
    for m, x, y, z, vx, vy, vz in bodies:
        sim.add(m=m, x=x, y=y, z=z, vx=vx, vy=vy, vz=vz)
    for x, y, z, vx, vy, vz in some:
        sim.add(m=0.0, x=x, y=y, z=z, vx=vx, vy=vy, vz=vz)
    sim.N_active = 1 + len(bodies); sim.testparticle_type = 0
    sim.integrate(t, exact_finish_time=1)
    p = sim.particles; s = p[0]
    get = lambda q: (q.x - s.x, q.y - s.y, q.z - s.z, q.vx - s.vx, q.vy - s.vy, q.vz - s.vz)
    return [get(p[i]) for i in range(1, sim.N)]


def judge(q, bodies):
    x, y, z, vx, vy, vz = q
    r = (x * x + y * y + z * z) ** .5; e = .5 * (vx * vx + vy * vy + vz * vz) - 1 / r
    if not e == e: return 'gone', True, float('nan')
    if e >= 0:
        near = any(((x - b[1]) ** 2 + (y - b[2]) ** 2 + (z - b[3]) ** 2) ** .5
                   < (b[0] / 3) ** (1 / 3) * (b[1] ** 2 + b[2] ** 2 + b[3] ** 2) ** .5 for b in bodies)
        return 'with' if near else 'gone', True, r * AU
    return 'in', not 1.8 < -.5 / e * AU < 3.8, r * AU


def rings(all_, pick=lambda i: True):
    b = [0] * 40
    for i, (what, _, r) in enumerate(all_):
        if pick(i) and what != 'gone' and 1 <= r < 5: b[int((r - 1) * 10)] += 1
    return b


if __name__ == '__main__':
    import rebound
    print('REBOUND', rebound.__version__, 'IAS15 | card / REBOUND')
    for path in sorted(glob.glob(os.path.join(sys.argv[1], '*.f64'))):
        c = read(path); t0 = time.time(); n = len(c['start']); nb = len(c['bodies'])
        jobs = [(c['t'], c['bodies'], c['start'][i:i + BATCH]) for i in range(0, n, BATCH)]
        with multiprocessing.Pool(int(sys.argv[2]) if len(sys.argv) > 2 else 1) as pool:
            out = pool.map(run, jobs, 1)
        true = [q for o in out for q in o[nb:]]
        planets = max(sum((a - b) ** 2 for a, b in zip(o[:3], e[1:4])) ** .5 for o, e in zip(out[0], c['bodies_end'])) * AU
        ends = [(b[0],) + tuple(o) for b, o in zip(c['bodies'], out[0])]
        A, B = [judge(q, ends) for q in c['card']], [judge(q, ends) for q in true]
        share = lambda X, f: 100 * sum(map(f, X)) / n
        gone, with_, far = (lambda j: j[0] == 'gone'), (lambda j: j[0] == 'with'), (lambda j: j[1])
        a, b = rings(A), rings(B); h = rings(B, lambda i: i % 2), rings(B, lambda i: i % 2 == 0)
        used = [i for i in range(40) if b[i] > n / 60]
        worst = max((100 * abs(a[i] / b[i] - 1) for i in used), default=0)
        chance = max((100 * abs(h[0][i] / h[1][i] - 1) / 2 ** .5 for i in used), default=0)
        off = sorted(sum((x - y) ** 2 for x, y in zip(p[:3], q[:3])) ** .5 * AU for p, q in zip(c['card'], true))
        print(f"{os.path.basename(path)[:-4]:8} gone {share(A, gone):6.2f} / {share(B, gone):6.2f}  with it {share(A, with_):6.2f} / {share(B, with_):6.2f}"
              f"  gone or far {share(A, far):6.2f} / {share(B, far):6.2f} %  worst ring {worst:4.1f} % (chance {chance:4.1f})"
              f"  place off by {off[n // 2]:.1e} (half) {off[n * 9 // 10]:.1e} au (90%)  bodies off by {planets:.0e} au  {time.time() - t0:.0f} s", flush=True)
