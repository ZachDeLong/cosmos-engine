"""The fall into the black hole (movie look): python hole_fall.py FOLDER

The eye is let go at FROM and falls freely. What is chosen is how fast that is shown:
the radius at each second, from which the eye's own time follows (the cycloid of a free
fall; near the hole's middle the spin changes it a little). It stops above the inner
horizon, close to which the drawing no longer holds."""
import json, math, sys

FROM = 24.0
RADII = [(0, 14), (1.2, 12.7), (2.4, 11.0), (3.5, 8.9), (4.5, 6.2), (5.3, 3.9), (6.0, 2.7), (6.6, 2.0), (7.2, 1.45), (7.9, 1.08), (8.4, 1.0)]


def own(r):
    eta = math.acos(2 * r / FROM - 1)
    return math.sqrt(FROM**3 / 8) * (eta + math.sin(eta))


def main():
    after = [[t, round(own(r), 3)] for t, r in RADII]
    shot = {
        "seconds": 8.4, "soft": 0.25, "spin": 0.6, "r": FROM, "above": 9, "round": 205,
        "time": 1560, "shift": 0.6, "kelvin": 4300, "shutter": 0.6,
        "tracks": {
            "after": ["moving", *after],
            "passed": [[0, 0], [8.4, 0]],
            "fov": [[0, 46], [4.5, 58], [6.2, 74], [8, 74]],
            "exposure": [[0, 0.5], [3, 0.34], [5, 0.18], [8, 0.12]],
            "soft_light": [[0, 0.6], [8, 0.6]],
            "look": [[0, 4], [4, 1], [6, 0], [8, 0]],
            "lean_over": [[0, 7], [5, -3], [8, -8]],
        },
    }
    with open(f"{sys.argv[1]}/hole-fall.json", "w", newline="\n") as f:
        json.dump(shot, f)
        f.write("\n")


main()
