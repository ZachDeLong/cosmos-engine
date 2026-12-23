"""Scratch trial for docs/COLLISIONS.md: does splashed ice hit the ring near the moon?

Moon at rest, radius 1. A flat sheet of ring flows past it at speed 1 along +x.
Particles that touch the moon leave by the splash rule (20 to 60%, cosine law).
Contacts by chance within cells: a pair in one cell and inside the layer |z| < H/2
meets with probability sigma * v_rel * dt / (c^2 H), then leaves with a share E of
its relative speed in a random direction, momentum kept.
"""
import sys, numpy as np, time

def run(tau, H, c, per, E=0.3, contacts=True, T=5.0, s=1.0, step=0.6, seed=3):
    rng = np.random.default_rng(seed)
    X0, X1, Y = -5.0, 2.0, 2.2
    n = int(per * (X1 - X0) * 2 * Y)
    r = np.stack([rng.uniform(X0, X1, n), rng.uniform(-Y, Y, n), rng.uniform(-H/2, H/2, n)], 1)
    ok = (r[:, 0]**2 + r[:, 1]**2) > 1.0
    # nothing starts inside, or behind in the wake
    ok &= ~((np.abs(r[:, 1]) < 1) & (r[:, 0] > 0))
    r = r[ok]; n = len(r)
    v = np.zeros((n, 3)); v[:, 0] = 1.0
    dt = step * c
    moon = np.zeros(n, bool); hit = np.zeros(n, np.int32); ejecta_hits = 0
    first = np.zeros(n, bool)          # of those splashed: hit a ring particle since
    sigma = s * tau / per
    steps = int(T / dt); ncol = 0
    nx, ny = int((X1 - X0 + 3) / c), int(2 * Y / c) + 1
    for k in range(steps):
        # moon contact, swept over the step
        a = (v**2).sum(1); b = (r * v).sum(1); q = (r**2).sum(1) - 1
        D = b*b - a*q
        near = (D > 0) & (b < 0) & (q > -0.05)
        i = np.nonzero(near)[0]
        t = (-b[i] - np.sqrt(D[i])) / a[i]
        t = np.maximum(t, 0)
        i, t = i[t < dt], t[t < dt]
        r += v * dt
        if len(i):
            p = r[i] - v[i] * (dt - t)[:, None]
            nn = p / np.linalg.norm(p, axis=1)[:, None]
            u = rng.normal(size=(len(i), 3)); u /= np.linalg.norm(u, axis=1)[:, None]
            o = nn + u; o /= np.linalg.norm(o, axis=1)[:, None]
            sp = np.linalg.norm(v[i], axis=1) * rng.uniform(.2, .6, len(i))
            v[i] = o * sp[:, None]
            r[i] = p + v[i] * (dt - t)[:, None]
            moon[i] = True
        if contacts:
            ins = np.nonzero((np.abs(r[:, 2]) < H/2) & (np.abs(r[:, 1]) < Y) & (r[:, 0] > X0) & (r[:, 0] < X1 + 2))[0]
            cx = ((r[ins, 0] - X0) / c).astype(int); cy = ((r[ins, 1] + Y) / c).astype(int)
            key = cx * ny + cy
            # one random pairing per cell and step: shuffle, sort by cell, pair neighbours
            order = rng.permutation(len(ins)); order = order[np.argsort(key[order], kind='stable')]
            ids, kk = ins[order], key[order]
            start = np.r_[0, np.nonzero(np.diff(kk))[0] + 1]; cnt = np.diff(np.r_[start, len(kk)])
            pos = np.arange(len(kk)) - np.repeat(start, cnt); size = np.repeat(cnt, cnt)
            m = (pos % 2 == 0) & (pos + 1 < size)
            j = np.nonzero(m)[0]; A, B = ids[j], ids[j + 1]
            # every particle has one partner, standing for all size-1 others
            g = v[A] - v[B]; vr = np.linalg.norm(g, axis=1)
            # pairs tried: size//2; pairs there are: size(size-1)/2
            weight = (size[j] - 1) * (size[j] / 2) / (size[j] // 2)
            P = sigma * vr * dt / (c * c * H) * weight
            h = rng.random(len(P)) < P
            A, B, vr = A[h], B[h], vr[h]; ncol += len(A)
            u = rng.normal(size=(len(A), 3)); u /= np.linalg.norm(u, axis=1)[:, None]
            com = (v[A] + v[B]) / 2
            v[A] = com + u * (E * vr / 2)[:, None]; v[B] = com - u * (E * vr / 2)[:, None]
            hit[A] += 1; hit[B] += 1
            first[A[moon[A]]] = True; first[B[moon[B]]] = True
            big = (P.max() if len(P) else 0)
    moved = np.linalg.norm(v - np.array([1., 0, 0]), axis=1) > 0.05
    out = dict(n=n, steps=steps, splashed=moon.sum(), again=first[moon].mean() if contacts else 0,
               knocked=(moved & ~moon).sum(), collisions=ncol,
               ahead=(-np.quantile(r[moved & ~moon & (r[:, 0] < 0), 0], .05) if contacts and (moved & ~moon & (r[:, 0] < 0)).any() else 0),
               z=np.quantile(np.abs(r[moved | moon, 2]), [.5, .9]))
    return out, (r, v, moon, moved)

if __name__ == '__main__':
    per = 6000.
    t0 = time.time()
    for tau in (0.1, 0.5, 1.5):
        for H, c in ((0.04, 0.05), (0.08, 0.05), (0.04, 0.1)):
            o, _ = run(tau, H, c, per)
            print(f"tau {tau}, layer {H}, cell {c}: splashed {o['splashed']}, of them {o['again']*100:.0f}% hit the ring, "
                  f"knocked on {o['knocked']} ({o['knocked']/o['splashed']:.2f} each), {o['collisions']} contacts, "
                  f"height p50 {o['z'][0]:.2f} p90 {o['z'][1]:.2f}  [{time.time()-t0:.0f} s]", flush=True)
    # how short must a step be, and does the seed matter
    for tau in (0.1, 0.5, 1.5):
        for step in (0.3, 0.6, 2.0):
            for seed in (3, 4):
                o, _ = run(tau, 0.04, 0.05, per, step=step, seed=seed)
                print(f"tau {tau}, steps of {step} cells, seed {seed}: {o['again']*100:.1f}% hit the ring, "
                      f"knocked on {o['knocked']/o['splashed']:.2f} each, height p50 {o['z'][0]:.3f} p90 {o['z'][1]:.3f}", flush=True)
    o, _ = run(0.5, 0.04, 0.05, per, contacts=False); print('no contacts:', o)
    import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
    fig, ax = plt.subplots(2, 2, figsize=(14, 9), facecolor='k')
    for col, con in enumerate((False, True)):
        o, (r, v, moon, moved) = run(0.7, 0.04, 0.05, per, contacts=con)
        for row, (a, b) in enumerate(((0, 1), (0, 2))):
            A = ax[row, col]; A.set_facecolor('k')
            still = ~moved & ~moon
            A.scatter(r[still, a], r[still, b], s=.05, c='#998866', lw=0)
            k = moved & ~moon; A.scatter(r[moon, a], r[moon, b], s=.4, c='#ffffff', lw=0)
            A.scatter(r[k, a], r[k, b], s=.4, c='#ff9944', lw=0)
            A.add_patch(plt.Circle((0, 0), 1, color='#cccccc')); A.set_aspect('equal'); A.set_xlim(-3, 3.5); A.set_ylim(-2.2, 2.2); A.axis('off')
            A.set_title(('with contacts' if con else 'today') + (', from above' if row == 0 else ', from the side'), color='w')
    plt.tight_layout(); plt.savefig('splash-contacts-trial.png', dpi=70)
