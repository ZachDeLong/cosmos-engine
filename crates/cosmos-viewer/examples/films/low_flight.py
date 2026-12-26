"""Writes the shots that fly low over Saturn's ring: their speed follows their height,
so that the ground goes by at an even pace however far below it is.

    python low_flight.py FOLDER
"""
import json, math, sys

def mono(keys, t, log=False):
    """A curve through keys without overshoot, as the film tool has it."""
    k = [(a, math.log(b)) if log else (a, b) for a, b in keys]
    n = len(k)
    if t <= k[0][0]: v = k[0][1]
    elif t >= k[-1][0]: v = k[-1][1]
    else:
        rise = lambda i: (k[i+1][1]-k[i][1])/(k[i+1][0]-k[i][0])
        def slope(i):
            if i in (0, n-1): return 0.0
            d, e = rise(i-1), rise(i)
            return 0.0 if d*e <= 0 else 2*d*e/(d+e)
        i = max(j for j in range(n-1) if k[j][0] <= t)
        l = k[i+1][0]-k[i][0]; u = (t-k[i][0])/l
        v = (2*u**3-3*u*u+1)*k[i][1]+(u**3-2*u*u+u)*l*slope(i)+(3*u*u-2*u**3)*k[i+1][1]+(u**3-u*u)*l*slope(i+1)
    return math.exp(v) if log else v

def fly(path, start, seconds, high, pace, heading, **more):
    """start: km out and degrees round. high: km. pace: heights a second.
    heading: degrees from the way to the planet, as `turn` counts."""
    x, y = start[0]*math.cos(math.radians(start[1])), start[0]*math.sin(math.radians(start[1]))
    out, rnd, hi = [], [], []
    n = 200
    steps = int(round((seconds+1.0)*n))
    # A second before and after, so that the ends are not flat.
    t = -0.5
    pre = []
    pos = []
    while t <= seconds+0.5:
        h = mono(high, t, True); v = h*mono(pace, t, True); a = math.radians(mono(heading, t))
        r = math.hypot(x, y); ux, uy = -x/r, -y/r
        dx, dy = ux*math.cos(a)-uy*math.sin(a), ux*math.sin(a)+uy*math.cos(a)
        pos.append((t, r, math.degrees(math.atan2(y, x)), h, v))
        x += dx*v/n; y += dy*v/n; t += 1/n
    # So that the start is where it was asked for: shift by what the half second took.
    at0 = min(pos, key=lambda p: abs(p[0]))
    dr, da = start[0]-at0[1], start[1]-at0[2]
    keys = pos[::20]
    tr = dict(out=["moving"]+[[round(p[0],4), p[1]+dr] for p in keys]+["moving"],
              round=["moving"]+[[round(p[0],4), p[2]+da] for p in keys]+["moving"],
              high=["moving"]+[[round(p[0],4), p[3]] for p in keys]+["moving"])
    tr.update(more.pop("tracks"))
    json.dump(dict(world="Saturn", places="ring", seconds=seconds, soft=0.3, tracks=tr, **more), open(path, "w"), indent=None)
    for s in range(int(seconds)+1):
        p = min(pos, key=lambda p: abs(p[0]-s))
        print(f"  {s}: out {p[1]+dr:.0f}, round {p[2]+da:.1f}, high {p[3]:.0f}, {p[4]:.0f} km/s")

if __name__ == "__main__":
    F = sys.argv[1]
    print("saturn-low")
    fly(F + "/saturn-low.json", (120330, 66), 10.0,
        high=[(-0.5, 78), (0.8, 110), (2.3, 330), (4.6, 2500), (7.3, 14500), (10, 33000)],
        pace=[(-0.5, 1.9), (2.3, 1.5), (3.6, 1.05), (4.8, 0.8), (6, 0.45), (7.5, 0.2), (10, 0.05)],
        heading=[(-0.5, -50), (3, -44), (6, -75), (10, -115)],
        date=2461397.5, mist=0, shutter=0.8,
        tracks=dict(turn=[[0, -46], [3, -42], [9.9, -20]], tilt=[[0, -14], [2.5, -12], [6, -9], [9.9, -11]],
                    roll=[[0, -7], [3, -4], [8, 0]], fov=[[0, 66], [9.9, 58]]))
