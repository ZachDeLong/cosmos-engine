"""The chart of orbit sizes in research/notes/real-belt.md.
    cargo run --release -p cosmos-viewer --example known_belt -- sizes known-asteroids.bin > sizes.csv
    python research/notes/real-belt.py sizes.csv docs/images/real-belt-gaps.svg
Needs nothing but Python. Orbits: Minor Planet Center."""
import sys

STEP, LEFT, RIGHT = 0.01, 1.75, 5.45
JUPITER = 5.2044
W, H, X0, X1, Y0, Y1 = 1200, 520, 74, 1176, 96, 452
INK, SOFT, GRID, FILL, SURFACE = "#0b0b0b", "#52514e", "#e4e3df", "#2a78d6", "#fcfcfb"

n = round((RIGHT - LEFT) / STEP)
count = [0] * n
total = 0
with open(sys.argv[1]) as rows:
    next(rows)
    for row in rows:
        total += 1
        k = int((float(row.split(",", 1)[0]) - LEFT) / STEP)
        if 0 <= k < n:
            count[k] += 1

top = 25_000
x = lambda a: X0 + (a - LEFT) / (RIGHT - LEFT) * (X1 - X0)
y = lambda c: Y1 - c / top * (Y1 - Y0)
out = [
    f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" font-family="Segoe UI, Helvetica, Arial, sans-serif">',
    f'<rect width="{W}" height="{H}" fill="{SURFACE}"/>',
    f'<text x="{X0}" y="34" font-size="20" font-weight="600" fill="{INK}">Where the known asteroids are, by the size of their orbit</text>',
    f'<text x="{X0}" y="58" font-size="14" fill="{SOFT}">{total:,} orbits of the Minor Planet Center, in steps of 0.01 au. '
    "Dashed: where one goes round 3 times to Jupiter’s 1, and so on.</text>",
]
for c in range(0, top + 1, 5000):
    out.append(f'<line x1="{X0}" x2="{X1}" y1="{y(c):.1f}" y2="{y(c):.1f}" stroke="{GRID}"/>')
    out.append(f'<text x="{X0 - 8}" y="{y(c) + 4:.1f}" font-size="12" text-anchor="end" fill="{SOFT}">{c:,}</text>')
path = f"M{x(LEFT):.1f} {Y1}"
for k, c in enumerate(count):
    path += f"V{y(c):.1f}H{x(LEFT + (k + 1) * STEP):.1f}"
out.append(f'<path d="{path}V{Y1}Z" fill="{FILL}"/>')
for name, ratio, what in [
    ("4:1", 4, ""), ("3:1", 3, "gap"), ("5:2", 2.5, "gap"), ("7:3", 7 / 3, "gap"), ("2:1", 2, "gap"),
    ("3:2", 1.5, "Hildas"), ("1:1", 1, "Jupiter’s companions"),
]:
    a = JUPITER * ratio ** (-2 / 3)
    out.append(f'<line x1="{x(a):.1f}" x2="{x(a):.1f}" y1="{Y0 - 4}" y2="{Y1}" stroke="{INK}" stroke-width="1" stroke-dasharray="3 4" opacity="0.55"/>')
    label = name if what in ("", "gap") else f"{name} {what}"
    out.append(f'<text x="{x(a):.1f}" y="{Y0 - 10}" font-size="13" text-anchor="middle" fill="{INK}">{label}</text>')
for k in range(4, 11):
    a = k / 2
    out.append(f'<text x="{x(a):.1f}" y="{Y1 + 20}" font-size="12" text-anchor="middle" fill="{SOFT}">{a:g}</text>')
out.append(f'<line x1="{X0}" x2="{X1}" y1="{Y1}" y2="{Y1}" stroke="{SOFT}"/>')
out.append(f'<text x="{(X0 + X1) / 2}" y="{Y1 + 44}" font-size="13" text-anchor="middle" fill="{SOFT}">Size of the orbit, in distances of Earth from the Sun (au)</text>')
out.append("</svg>")
with open(sys.argv[2], "w", encoding="utf-8", newline="\n") as f:
    f.write("\n".join(out) + "\n")
print(max(count), "in the fullest step")
