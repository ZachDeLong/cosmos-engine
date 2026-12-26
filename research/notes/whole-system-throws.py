"""Four throws against REBOUND's IAS15 (research/notes/whole-system.md, W3).

cargo run --release -p cosmos-reference --example whole_system -- throws > throws.txt
~/.venvs/cosmos-rebound python whole-system-throws.py throws.txt [merge]

`merge`, added after the judged comparison: what comes to within the Sun's radius goes into
it, as it does here. Without it the reference lets it pass through the Sun.
"""
import sys
import rebound

KM = 5.2044 * 149_597_870.7
states, met, long = {}, [], None
for line in open(sys.argv[1]):
    f = line.split()
    if f[0] == "time":
        long = float(f[1])
    elif f[0] == "met":
        met.append(line.strip())
    else:
        states.setdefault((f[1], f[0]), {})[f[2]] = [float(x) for x in f[3:]]


SUN = 695_700 / KM


def run(start, epsilon):
    sim = rebound.Simulation()
    sim.integrator = "ias15"
    sim.integrator.epsilon = epsilon
    for m, *x in start.values():
        sim.add(m=m, x=x[0], y=x[1], z=x[2], vx=x[3], vy=x[4], vz=x[5])
    if "merge" not in sys.argv:
        sim.integrate(long, exact_finish_time=1)
        sun = sim.particles[0]
        return dict(zip(start, ([p.x - sun.x, p.y - sun.y, p.z - sun.z] for p in sim.particles)))
    who = list(start)
    while sim.t < long:
        sim.steps(1)
        if sim.t > long:
            sim.integrate(long, exact_finish_time=1)
        sun = sim.particles[0]
        for k in range(len(who) - 1, 0, -1):
            p = sim.particles[k]
            far = ((p.x - sun.x) ** 2 + (p.y - sun.y) ** 2 + (p.z - sun.z) ** 2) ** 0.5
            if far < SUN:
                m = sun.m + p.m
                for a in ("x", "y", "z", "vx", "vy", "vz"):
                    setattr(sun, a, (sun.m * getattr(sun, a) + p.m * getattr(p, a)) / m)
                sun.m = m
                print(f"  {who[k]} went into the Sun of the reference at {sim.t / long * 10:.5f} years")
                sim.remove(k)
                del who[k]
    sun = sim.particles[0]
    return dict(zip(who, ([p.x - sun.x, p.y - sun.y, p.z - sun.z] for p in sim.particles)))


def off(a, b):
    return sum((x - y) ** 2 for x, y in zip(a, b)) ** 0.5 * KM


print("met on the way:", met or "nothing")
for name in ["star", "second-sun", "slow-jupiter", "heavy-jupiter"]:
    start, end = states[name, "start"], states[name, "end"]
    fine, coarse = run(start, 1e-10), run(start, 1e-8)
    for who in start:
        if who == "sun" or who not in end or who not in fine:
            continue
        ours = off(end[who][1:4], fine[who])
        print(f"{name:14} {who:>4}  off {ours:12.1f} km   reference against itself {off(fine[who], coarse[who]):10.1f} km")
