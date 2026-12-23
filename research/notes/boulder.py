# Exploratory: the runs behind boulder.md, their means, and the same throw in REBOUND. Needs numpy, and rebound for
# the last one (a venv outside the repo).
#   python boulder.py jobs NAME DIR > jobs.txt    throws for `boulder many jobs.txt THREADS`; DIR holds the patches
#   python boulder.py table FILE [KEY ...]        means over the places in the patch, with the standard error
#   python boulder.py rebound PATCH key=value ... the same throw in REBOUND
#   python boulder.py picture DIR TOOL OUT        the picture in docs/BOULDER.md (needs pillow)
import re
import sys
import numpy as np

TAU = 2 * np.pi


def jobs(name, where):
    """One line per throw."""
    even = f"{where}/even-0.5.bin"
    out = []
    if name == "steps":
        # The same 200 radii of path, with moves of 10 down to 0.075 radii.
        for dive, speed in ((0, 100), (0, 300), (0, 1000), (25, 300)):
            for move in (10, 5, 2.5, 1.25, 0.6, 0.3, 0.15, 0.075):
                for sweep in (1, 0):
                    for seed in (1, 2, 3, 4):
                        out.append(f"{even} radius=10 speed={speed} dive={dive} steps={round(speed * TAU / move)} sweep={sweep} orbits=1 stop=200 seed={seed}")
    # From here on moves of at most 0.6 radii, which `steps` found to be short enough.
    base = "reach=0.6 steps=500"
    if name == "sizes":
        for radius in (5, 10, 20, 30):
            for speed in (30, 100, 300):
                for dive in (0, 10, 25):
                    for seed in (1, 2, 3):
                        out.append(f"{even} radius={radius} speed={speed} dive={dive} {base} orbits=1.1 seed={seed}")
    if name == "dives":
        for dive in (0, 5, 10, 25, 45, 90):
            for speed in (100, 200, 300):
                for seed in (1, 2, 3):
                    out.append(f"{even} radius=20 speed={speed} dive={dive} {base} orbits=0.6 seed={seed}")
    if name == "depths":
        for tau in (0.1, 0.2, 0.5, 1, 2):
            for radius in (10, 20):
                for speed in (100, 300):
                    for seed in (1, 2, 3):
                        out.append(f"{where}/even-{tau}.bin radius={radius} speed={speed} {base} orbits=0.6 seed={seed}")
    if name == "headings":
        for heading in (0, 90, 180, 270):
            for seed in (1, 2, 3):
                out.append(f"{even} radius=20 speed=100 heading={heading} {base} orbits=2.2 seed={seed}")
    if name == "bounce":
        for eps in (0.1, 0.25, 0.5, 0.6):
            for seed in (1, 2, 3):
                out.append(f"{even} radius=20 speed=200 eps={eps} {base} orbits=0.6 seed={seed}")
    if name == "gravity":
        # With and without gravity, from the same patch with wakes. A ball of ice with R = 10 pulls things down at 36.
        for radius, dive, orbits in ((10, 0, 0.3), (20, 10, 0.6)):
            for speed in (30, 100, 200, 300):
                for hill in (0.81, 0):
                    for seed in (1, 2, 3):
                        out.append(f"{where}/wakes-0.5.bin radius={radius} speed={speed} dive={dive} hill={hill} {base} orbits={orbits} seed={seed} threads=3")
    if name == "rest":
        # Long steps while the boulder is out of the ring, although spray is still falling back.
        for rest in (0, 1):
            for seed in (1, 2, 3):
                out.append(f"{even} radius=20 speed=300 dive=10 {base} rest={rest} orbits=1.1 energy=1 seed={seed}")
    if name == "more":
        # Added after the first results: the step test for the size the design picks, the case REBOUND had and `steps`
        # did not, and where the energy goes.
        for move in (5, 2.5, 1.25, 0.6, 0.3):
            for sweep in (1, 0):
                for seed in (1, 2, 3):
                    out.append(f"{even} radius=20 speed=300 steps={round(300 * TAU / move)} sweep={sweep} orbits=1 stop=200 seed={seed}")
        for seed in (1, 2, 3, 4):
            out.append(f"{even} radius=10 speed=100 dive=25 steps={round(100 * TAU / 0.3)} orbits=1 stop=200 seed={seed}")
        for seed in (1, 2, 3):
            out.append(f"{even} radius=20 speed=250 {base} orbits=0.25 energy=1 seed={seed}")
    print("\n".join(out))


def read(line):
    """`key=value` pairs; a cut is width/density."""
    d = {}
    for k, v in re.findall(r"(\S+?)=(\S+)", line.replace("momentum off", "off")):
        try:
            if "/" in v:
                d[k], d[k + "in"] = map(float, v.split("/"))
            else:
                d[k] = float(v.rstrip(","))
        except ValueError:
            pass
    return d


GROUP = ("tau", "hill", "eps", "radius", "speed", "dive", "heading", "steps", "sub", "reach", "rest", "sweep")


def table(file, keys):
    rows = {}
    for line in open(file):
        if "radius=" in line:
            d = read(line)
            rows.setdefault(tuple(d.get(k, 0) for k in GROUP), []).append(d)
    keys = keys or ["hits", "touched", "given", "rise20", "rise50", "highest", "path", "loop"]
    vary = [i for i in range(len(GROUP)) if len({k[i] for k in rows}) > 1]
    print("  ".join(f"{GROUP[i]:>7}" for i in vary) + "   n  " + "  ".join(f"{k:>14}" for k in keys))
    for g, r in sorted(rows.items()):
        cells = []
        for k in keys:
            q = np.array([d.get(k, np.nan) for d in r])
            e = q.std(ddof=1) / len(q)**0.5 if len(q) > 1 else np.nan
            cells.append(f"{q.mean():>8.4g}~{e:<5.2g}")
        print("  ".join(f"{g[i]:>7g}" for i in vary) + f"  {len(r):>2}  " + "  ".join(cells))


def patch(file):
    q = np.fromfile(file)
    n = int(q[0])
    return q[4:4 + 6 * n].reshape(n, 6), q[1], q[2], q[3], q[4 + 6 * n:]


def rebound_throw(file, args):
    import rebound
    t = dict(radius=10, speed=100, dive=0, heading=0, eps=0.5, steps=8000, stop=200, seed=1, orbits=1)
    t.update({k: float(v) for k, v in (a.split("=") for a in args)})
    body, size, slid, tau, _ = patch(file)
    rng = np.random.default_rng(int(t["seed"]))
    # Another place in the patch for every seed.
    x, y = body[:, 0] + (t["seed"] > 1) * rng.random() * size, body[:, 1] + (t["seed"] > 1) * rng.random() * size
    k = np.round(x / size)
    x, y = x - k * size, y + k * slid
    y -= size * np.round(y / size)
    z = body[:, 2]
    r, h, d = t["radius"], np.radians(t["heading"]), np.radians(t["dive"])
    u = t["speed"] * np.array([np.cos(d) * np.cos(h), np.cos(d) * np.sin(h), -np.sin(d)])
    start = np.zeros(3)
    keep = np.ones(len(x), bool)
    if t["dive"]:
        start[2] = r + 1 + np.abs(z).max()
        start[:2] = -start[2] / np.tan(d) * np.array([np.cos(h), np.sin(h)])
    else:
        keep = x**2 + y**2 + z**2 >= (r + 1)**2
    sim = rebound.Simulation()
    sim.integrator = "sei"
    sim.OMEGA = 1.0
    sim.dt = TAU / t["steps"]
    sim.gravity = "none"
    sim.boundary = "shear"
    sim.root_size = size
    sim.N_ghost_x = sim.N_ghost_y = 1
    sim.collision = "tree"
    sim.collision_resolve = "hardsphere"
    eps = t["eps"]
    sim.coefficient_of_restitution = lambda r, v: eps
    sim.rand_seed = int(t["seed"])
    # REBOUND's copies slide from 0 at t = 0, so start it when they have slid as far as here.
    sim.t = slid / (1.5 * size)
    for i in np.flatnonzero(keep):
        sim.add(m=1.0, r=1.0, x=x[i], y=y[i], z=z[i], vx=body[i, 3], vy=body[i, 4] - 1.5 * x[i], vz=body[i, 5])
    m = r**3
    sim.add(m=m, r=r, x=start[0], y=start[1], z=start[2], vx=u[0], vy=u[1] - 1.5 * start[0], vz=u[2])
    n = keep.sum()
    path, t0 = 0.0, sim.t
    while path < t["stop"] and sim.t - t0 < t["orbits"] * TAU:
        sim.steps(1)
        b = sim.particles[int(n)]
        path += np.hypot(b.vx, b.vy) * sim.dt
    b = sim.particles[int(n)]
    end = np.array([b.vx, b.vy + 1.5 * b.x, b.vz, b.z])
    amp = lambda q: np.sqrt(q[0]**2 + 4 * q[1]**2 + q[2]**2 + q[3]**2)
    # What an undisturbed boulder would have by now.
    s, c = np.sin(sim.t - t0), np.cos(sim.t - t0)
    free = np.array([u[0] * c + 2 * u[1] * s, u[1] * c - 0.5 * u[0] * s, u[2] * c - start[2] * s])
    xyz, vel = np.empty((sim.N, 3)), np.empty((sim.N, 3))
    sim.serialize_particle_data(xyz=xyz, vxvyvz=vel)
    rise = np.hypot(xyz[:-1, 2], vel[:-1, 2])
    print(f"REBOUND {rebound.__version__} radius={r:g} speed={t['speed']:g} dive={t['dive']:g} tau={tau} n={n} seed={int(t['seed'])} steps={int(t['steps'])}"
          f" | gone={np.linalg.norm(end[:3] - free) / t['speed']:.4f} rise10={(rise > 10).sum()} rise20={(rise > 20).sum()} rise50={(rise > 50).sum()} rise100={(rise > 100).sum()}"
          f" highest={rise.max():.1f} | orbits={(sim.t - t0) / TAU:.3f} path={path:.0f} loop={amp(end) / amp([*u, start[2]]):.3f} at {end[0]:.1f} {end[1]:.1f} {end[2]:.1f}", flush=True)


def picture(where, tool, out):
    """The six pictures in docs/BOULDER.md. `tool` is boulder-picture.rs, compiled. The states come from two throws with
    radius=20 speed=250 heading=165 reach=0.6: one from the patch with clumps, with hill=0.81 orbits=5
    shots=0.002,0.08,0.12,1,5 out=DIR/L, and one from the even patch, with orbits=0.1 shots=0.08 out=DIR/s."""
    import subprocess
    from PIL import Image, ImageDraw, ImageFont
    wide, high, fine = 960, 540, 2
    behind = dict(yaw=-0.6, pitch=0.45, distance=300)
    far = dict(yaw=-0.6, pitch=0.62, distance=440)
    panels = [
        ("L-0.002", dict(behind, pitch=0.40), "1  Grab the boulder. Time stops, and a line shows its way."),
        ("L-0.08", behind, "2  Two thirds of a second later. In slow motion, 2 to 3 seconds."),
        ("L-0.12", dict(yaw=0.3, pitch=0.2, distance=260), "3  A little later, from lower down: the spray."),
        ("s-0.08", behind, "4  Like 2, with gravity off: no clumps, so the lane is clear."),
        ("L-1", far, "5  After one orbit, 8 seconds: everything is stirred up, the clumps are gone."),
        ("L-5", far, "6  After five orbits: a small moon that clears a gap of its own."),
    ]
    font = ImageFont.truetype("segoeui.ttf", 21 * fine)
    small = ImageFont.truetype("segoeui.ttf", 18 * fine)
    sheet = Image.new("RGB", (2 * wide, 3 * high))
    for k, (name, view, text) in enumerate(panels):
        ppm = f"{where}/{name}.ppm"
        keys = [f"{a}={b}" for a, b in view.items()]
        subprocess.run([tool, f"{where}/{name}.bin", ppm, f"width={wide * fine}", f"height={high * fine}", "samples=2", "threads=5", "follow=1", "exposure=0.8", *keys], check=True, stdout=subprocess.DEVNULL)
        im = Image.open(ppm)
        d = ImageDraw.Draw(im, "RGBA")
        if k == 0:
            # Its way as the exact orbit has it, seen as boulder-picture.rs sees it.
            *_, more = patch(f"{where}/{name}.bin")
            x0, y0, _, u, v, _, r = more[:7]
            t = np.linspace(0, 0.09 * TAU, 400)
            way = np.stack([x0 + 2 * v * (1 - np.cos(t)) + u * np.sin(t), y0 - 1.5 * (x0 + 2 * v) * t + 4 * v * np.sin(t) - 2 * u * (1 - np.cos(t)), 0 * t + 12], 1)
            c, s = np.cos, np.sin
            back = np.array([c(view["pitch"]) * c(view["yaw"]), c(view["pitch"]) * s(view["yaw"]), s(view["pitch"])])
            eye = np.array([x0, y0, 0]) + back * view["distance"]
            right = np.cross(-back, [0, 0, 1])
            right /= np.linalg.norm(right)
            up = np.cross(right, -back)
            pixel = 2 * np.tan(np.radians(19)) / (high * fine)
            q = way - eye
            z = q @ -back
            line = np.stack([0.5 * wide * fine + q @ right / z / pixel, 0.5 * high * fine - q @ up / z / pixel], 1)
            gone = np.hypot(*(way[:, :2] - [x0, y0]).T)
            keep = line[gone > r * 1.15]
            for a in range(0, len(keep) - 6, 12):
                d.line([tuple(p) for p in keep[a:a + 7]], fill=(255, 214, 120, 255), width=4 * fine)
            tip, was = keep[-1], keep[-14]
            e = (tip - was) / np.linalg.norm(tip - was)
            n = np.array([-e[1], e[0]])
            d.polygon([tuple(tip + e * 16 * fine), tuple(tip + n * 8 * fine), tuple(tip - n * 8 * fine)], fill=(255, 214, 120, 255))
            at = tip + np.array([18, -44]) * fine
            d.rounded_rectangle([*(at - 6 * fine), *(at + np.array([236, 30]) * fine)], 5 * fine, fill=(0, 0, 0, 190))
            d.text(tuple(at), "Speed 250: 5 cm a second", font=small, fill=(255, 214, 120))
        box = d.textbbox((14 * fine, (high - 42) * fine), text, font=font)
        d.rounded_rectangle([box[0] - 8 * fine, box[1] - 5 * fine, box[2] + 8 * fine, box[3] + 7 * fine], 5 * fine, fill=(0, 0, 0, 200))
        d.text((14 * fine, (high - 42) * fine), text, font=font, fill=(240, 240, 240))
        sheet.paste(im.resize((wide, high), Image.LANCZOS), (k % 2 * wide, k // 2 * high))
    sheet.save(out, quality=86)


if __name__ == "__main__":
    what, args = sys.argv[1], sys.argv[2:]
    if what == "jobs":
        jobs(*args)
    elif what == "table":
        table(args[0], args[1:])
    elif what == "rebound":
        rebound_throw(args[0], args[1:])
    elif what == "picture":
        picture(*args)
