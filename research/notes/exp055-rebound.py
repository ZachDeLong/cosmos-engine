# EXP-055's outside check: the cases that `exp055 export DIR` wrote, with REBOUND's
# IAS15. Needs only the rebound package.
#   python exp055-rebound.py DIR
import glob, math, multiprocessing, os, struct, sys, time

BATCH = 20      # massless tracers that share one simulation's steps


def run(job):
    import rebound
    first, spans, moons, tracers = job
    sim = rebound.Simulation()
    sim.integrator = "ias15"
    # The states are relative to the planet, so it starts at rest.
    sim.add(m=1.0)
    for m, x, y, vx, vy in moons:
        sim.add(m=m, x=x, y=y, vx=vx, vy=vy)
    for x, y, vx, vy in tracers:
        sim.add(m=0.0, x=x, y=y, vx=vx, vy=vy)
    sim.N_active = 1 + len(moons)
    sim.testparticle_type = 0
    out = []
    for span in spans:
        sim.integrate(span, exact_finish_time=1)
        p, now = sim.particles, []
        for k in range(len(tracers)):
            q = p[1 + len(moons) + k]
            now += [q.x - p[0].x, q.y - p[0].y, q.vx - p[0].vx, q.vy - p[0].vy]
        out.append(now)
    return first, out


def groups(words, size):
    return [words[i:i + size] for i in range(0, len(words), size)]


if __name__ == "__main__":
    import rebound
    print("REBOUND", rebound.__version__)
    folder = sys.argv[1]
    for path in sorted(glob.glob(os.path.join(folder, "*.start"))):
        clock = time.time()
        raw = open(path, "rb").read()
        words = struct.unpack(f"<{len(raw) // 8}d", raw)
        # Looks, their times; moons, their states; tracers, their states.
        at = 1 + int(words[0])
        spans, end = words[1:at], at + 1 + 5 * int(words[at])
        moons, n = groups(words[at + 1:end], 5), int(words[end])
        tracers = groups(words[end + 1:], 4)
        assert len(tracers) == n
        jobs = [(k * BATCH, spans, moons, some) for k, some in enumerate(groups(tracers, BATCH))]
        with multiprocessing.Pool(8) as pool:
            done = sorted(pool.imap_unordered(run, jobs, chunksize=4), key=lambda d: d[0])
        flat = [x for look in range(len(spans)) for d in done for x in d[1][look]]
        assert len(flat) == 4 * n * len(spans) and not any(math.isnan(x) for x in flat)
        with open(path[:-len(".start")] + ".rebound", "wb") as f:
            f.write(struct.pack(f"<{len(flat)}d", *flat))
        print(f"{os.path.basename(path)} {n} tracers, {time.time() - clock:.0f} s", flush=True)
