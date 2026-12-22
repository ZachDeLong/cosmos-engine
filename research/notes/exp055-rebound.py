# EXP-055's outside check: the cases that `exp055 export DIR` wrote, with REBOUND's
# IAS15. Needs only the rebound package.
#   python exp055-rebound.py DIR
import glob, math, multiprocessing, os, struct, sys, time

BATCH = 20      # massless tracers that share one simulation's steps


def run(job):
    import rebound
    first, words = job
    looks = int(words[0])
    spans, words = words[1:1 + looks], words[looks:]
    moons = int(words[1])
    sim = rebound.Simulation()
    sim.integrator = "ias15"
    # The states are relative to the planet, so it starts at rest.
    sim.add(m=1.0)
    for k in range(moons):
        m, x, y, vx, vy = words[2 + 5 * k:7 + 5 * k]
        sim.add(m=m, x=x, y=y, vx=vx, vy=vy)
    at = 2 + 5 * moons
    n = int(words[at])
    some = range(first, min(first + BATCH, n))
    for i in some:
        x, y, vx, vy = words[at + 1 + 4 * i:at + 5 + 4 * i]
        sim.add(m=0.0, x=x, y=y, vx=vx, vy=vy)
    sim.N_active = 1 + moons
    sim.testparticle_type = 0
    out = []
    for span in spans:
        sim.integrate(span, exact_finish_time=1)
        p, now = sim.particles, []
        for k in range(len(some)):
            q = p[1 + moons + k]
            now += [q.x - p[0].x, q.y - p[0].y, q.vx - p[0].vx, q.vy - p[0].vy]
        out.append(now)
    return first, out


if __name__ == "__main__":
    import rebound
    print("REBOUND", rebound.__version__)
    folder = sys.argv[1]
    for path in sorted(glob.glob(os.path.join(folder, "*.start"))):
        clock = time.time()
        raw = open(path, "rb").read()
        words = struct.unpack(f"<{len(raw) // 8}d", raw)
        looks = int(words[0])
        n = int(words[looks + 2 + 5 * int(words[looks + 1])])
        jobs = [(first, words) for first in range(0, n, BATCH)]
        with multiprocessing.Pool(8) as pool:
            done = sorted(pool.map(run, jobs, chunksize=2), key=lambda d: d[0])
        flat = [x for look in range(looks) for d in done for x in d[1][look]]
        assert len(flat) == 4 * n * looks and not any(math.isnan(x) for x in flat)
        with open(path[:-len(".start")] + ".rebound", "wb") as f:
            f.write(struct.pack(f"<{len(flat)}d", *flat))
        print(f"{os.path.basename(path)} {n} tracers, {time.time() - clock:.0f} s", flush=True)
