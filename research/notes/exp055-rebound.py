# EXP-055's outside check: the cases that `exp055 export DIR` wrote, with REBOUND's
# IAS15. Needs only the rebound package.
#   python exp055-rebound.py DIR
# Cases that have a .rebound file already are left as they are.
# Changed while the study ran (docs/validation/near-moon-results.md, deviations):
# a batch in which the time stands still is followed again, tracer by tracer.
import glob, math, multiprocessing, os, struct, sys, time

BATCH = 20      # massless tracers that share one simulation's steps
STAND = 100     # times 10,000 steps without getting on: it never will


def follow(spans, moons, tracers):
    """The tracers' states at each look, or None if the time stands still. That
    happens when a tracer meets a moon's centre to within rounding: the steps of
    IAS15 then sink below what the time can resolve."""
    import rebound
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
    steps, stood, last = 0, 0, 0.0

    # Looks at the time only, so that the steps stay the same to the last bit.
    def heartbeat(pointer):
        nonlocal steps, stood, last
        steps += 1
        if steps % 10_000 == 0:
            now = pointer.contents.t
            stood = stood + 1 if now - last < 1e-9 else 0
            last = now
            if stood >= STAND:
                pointer.contents.stop()

    sim.heartbeat = heartbeat
    out = []
    for span in spans:
        sim.integrate(span, exact_finish_time=1)
        if stood >= STAND:
            return None
        p, now = sim.particles, []
        for k in range(len(tracers)):
            q = p[1 + len(moons) + k]
            now += [q.x - p[0].x, q.y - p[0].y, q.vx - p[0].vx, q.vy - p[0].vy]
        out.append(now)
    return out


def run(job):
    first, spans, moons, tracers = job
    out, notes = follow(spans, moons, tracers), []
    if out is None:
        notes.append(f"tracers {first} to {first + len(tracers) - 1} one by one")
        out = [[] for _ in spans]
        for k, tracer in enumerate(tracers):
            alone = follow(spans, moons, [tracer])
            if alone is None:
                # Not finite: lost, by the protocol.
                notes.append(f"tracer {first + k} NOT FINISHED")
                alone = [[math.nan] * 4 for _ in spans]
            for now, there in zip(out, alone):
                now += there
    return first, out, notes


def groups(words, size):
    return [words[i:i + size] for i in range(0, len(words), size)]


if __name__ == "__main__":
    import rebound
    print("REBOUND", rebound.__version__)
    folder = sys.argv[1]
    for path in sorted(glob.glob(os.path.join(folder, "*.start"))):
        if os.path.exists(path[:-len(".start")] + ".rebound"):
            print(f"{os.path.basename(path)} is done", flush=True)
            continue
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
        notes = [x for d in done for x in d[2]]
        open_ends = sum("NOT FINISHED" in x for x in notes)
        assert len(flat) == 4 * n * len(spans)
        assert sum(math.isnan(x) for x in flat) == 4 * open_ends * len(spans)
        with open(path[:-len(".start")] + ".rebound", "wb") as f:
            f.write(struct.pack(f"<{len(flat)}d", *flat))
        print(f"{os.path.basename(path)} {n} tracers, {time.time() - clock:.0f} s", flush=True)
        for x in notes:
            print("  " + x, flush=True)
