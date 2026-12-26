"""The pictures of docs/FLIGHT.md, put together from what flight-sun.rs and flight-saturn.rs draw.
    python research/notes/flight-pictures.py DIR OUT
DIR holds the two programs, built as their first lines say. Pictures drawn once are kept in DIR.
Needs numpy, Pillow and matplotlib. Uses three threads. Nothing is downloaded."""
import os
import subprocess
import sys

from PIL import Image, ImageDraw, ImageFont

DIR, OUT = sys.argv[1], sys.argv[2]
INK, DIM, DARK = (235, 225, 205), (176, 170, 156), (12, 12, 15)


def font(size, bold=False):
    return ImageFont.truetype(f"C:/Windows/Fonts/segoeui{'b' if bold else ''}.ttf", size)


def drawn(name, program, scene, w, h, *more):
    path = os.path.join(DIR, name + ".ppm")
    if not os.path.exists(path):
        subprocess.run([os.path.join(DIR, program), scene, path, str(w), str(h), *more], check=True)
    return Image.open(path).convert("RGB")


def sun(name, scene, w, h, *more):
    return drawn("sun-" + name, "flight-sun", scene, w, h, *more)


def text(im, at, s, size=24, fill=INK, anchor="la", bold=False):
    d = ImageDraw.Draw(im)
    for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1), (1, 1)):
        d.text((at[0] + dx, at[1] + dy), s, font=font(size, bold), fill=(0, 0, 0), anchor=anchor)
    d.text(at, s, font=font(size, bold), fill=fill, anchor=anchor)


def strip(im, s, size=21):
    """The picture with a line of text below it."""
    o = Image.new("RGB", (im.width, im.height + size + 17), DARK)
    o.paste(im)
    ImageDraw.Draw(o).text((10, im.height + 5), s, font=font(size), fill=INK)
    return o


def sheet(rows, gap=6):
    w = max(sum(i.width for i in r) + gap * (len(r) - 1) for r in rows)
    h = sum(max(i.height for i in r) for r in rows) + gap * (len(rows) - 1)
    o = Image.new("RGB", (w, h), (40, 40, 44))
    y = 0
    for r in rows:
        x = 0
        for i in r:
            o.paste(i, (x, y))
            x += i.width + gap
        y += max(i.height for i in r) + gap
    return o


def save(im, name):
    path = os.path.join(OUT, name)
    im.save(path, quality=88, optimize=True, progressive=True, subsampling=0)
    print(name, im.size, os.path.getsize(path) // 1000, "KB")


# ------------------------------------------------------------------ the Sun, and stars
large = {n: sun(n, n, 1600, 900, "ss=3") for n in ("full", "edge", "grain", "half", "wind", "eye")}
for n, name in (("full", "sun"), ("edge", "sun-edge"), ("grain", "sun-spot"), ("half", "star-half"), ("wind", "star-wind")):
    save(large[n], f"flight-{name}.jpg")
W, H = 319, 240
dots = Image.new("RGB", (W, H))
for k, au in enumerate(("22", "1", "0.25")):
    one = sun("dot-" + au, "dot", 200, 450, "ss=4", "of=1080", "au=" + au)
    dots.paste(one.crop((47, 105, 153, 345)), (k * 106 + 1, 0))
    text(dots, (k * 106 + 53, 208), f"{au} au", 17, DIM, "ma")


def part(n, wide):
    """The middle of a picture, `wide` of its pixels across."""
    h = wide * H // W
    return large[n].crop((800 - wide // 2, 450 - h // 2, 800 - wide // 2 + wide, 450 - h // 2 + h)).resize((W, H), Image.LANCZOS)


fit = lambda im, w: im.resize((w, w * 9 // 16), Image.LANCZOS)
save(
    sheet([
        [strip(fit(large["full"], 804), "1  The Sun, as proposed"), strip(fit(large["edge"], 805), "2  At its edge, from 59,000 km")],
        [strip(part("grain", 1100), "3  A spot, from 74,000 km", 19), strip(part("half", 1150), "4  Half a Sun, 3,660 K", 19),
         strip(part("wind", 1190), "5  Wolf-Rayet, 52,000 K", 19), strip(part("eye", 1150), "6  The Sun to the eye", 19),
         strip(dots, "7  From dot to disc", 19)],
    ]),
    "flight-stars.jpg",
)

# ------------------------------------------------------------------ the flight
belt = drawn("belt", "flight-saturn", "belt", 1600, 900)
sunward = drawn("sunward", "flight-saturn", "sunward", 1600, 900)
ice = drawn("ice", "flight-saturn", "ice", 1600, 900)


def clock(im, date, pace, size):
    d = ImageDraw.Draw(im, "RGBA")
    s = f"{date}   ·   {pace}"
    half = d.textlength(s, font=font(size)) / 2 + size
    y = 900 - 1.7 * size
    d.rounded_rectangle((800 - half, y - size, 800 + half, y + size), 8, fill=(0, 0, 0, 150))
    d.text((800, y), s, font=font(size), fill=INK, anchor="mm")


# The small ones are shown at a third of their size, so their words are larger.
belt = belt.crop((0, 0, 1600, 900))
x, y = 1600 * 0.878, 900 * 0.427
ImageDraw.Draw(belt).ellipse((x - 17, y - 17, x + 17, y + 17), outline=INK, width=3)
text(belt, (x + 30, y - 34), "Saturn", 48, INK, "rd")
text(belt, (1575, y + 30), "double-click to fly there", 40, DIM, "ra")
text(belt, (1600 * 0.318 + 12, 900 * 0.363 - 66), "Jupiter", 48)
clock(belt, "22 December 2026", "1 year a second", 44)
text(sunward, (1600 * 0.584 + 26, 900 * 0.242 - 52), "Sun", 32)
text(sunward, (1600 * 0.275 + 10, 900 * 0.573 - 42), "Tethys", 26, DIM)
text(sunward, (1600 * 0.041 + 10, 900 * 0.668 - 42), "Mimas", 26, DIM)
clock(sunward, "4 May 2027", "3 hours a second", 28)
clock(ice, "9 May 2027", "1 hour a second", 44)
side = sheet([[strip(fit(belt, 536), "1  Over the belt")], [strip(fit(ice, 536), "3  In the ring")]])
large = strip(fit(sunward, 1072).crop((0, 0, 1072, side.height - 38)), "2  Beside Saturn, looking back: the belt is a band around the Sun")
save(sheet([[large, side]]), "flight-moments.jpg")

# ------------------------------------------------------------------ the seam
seam = drawn("seam", "flight-saturn", "seam", 1600, 900, "20").crop((0, 190, 1600, 805))
d = ImageDraw.Draw(seam)
for y in (0, 575):
    d.line((800, y, 800, y + 40), fill=INK, width=2)
text(seam, (784, 0), "painted", 22, INK, "ra")
text(seam, (816, 0), "20 million particles", 22)
save(seam, "flight-seam.jpg")

# ------------------------------------------------------------------ what draws the picture, by distance
import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

SIM, PAINT = "#3987e5", "#c98500"
plt.rcParams.update({"font.family": "Segoe UI", "font.size": 13, "text.color": "#ebe1cd", "xtick.color": "#b9b2a4"})
f, a = plt.subplots(figsize=(12.8, 3.55), facecolor="#0c0c0f")
a.set_facecolor("#0c0c0f")
AU = 1.496e8
bars = [  # row, from, to (km to the ring), colour, what
    (4, 22 * AU, 0.35 * AU, SIM, "belt, live"),
    (4, 0.27 * AU, 0.004, PAINT, "belt and planets as a picture of the sky, renewed every few seconds"),
    (3, 22 * AU, 4.7e7, PAINT, "Saturn, a dot"),
    (3, 4.7e7 * 0.8, 0.004, PAINT, "Saturn, its map"),
    (2, 2.1e7, 4.0e5, PAINT, "ring, painted"),
    (1, 6.0e5, 1.0e5, SIM, "ring"),
    (2, 1.0e5, 12, PAINT, "ring, painted: finer grooves made up"),
    (1, 15, 0.004, SIM, "single pieces of ice"),
]
for row, x0, x1, c, s in bars:
    a.barh(row, x1 - x0, left=x0, height=0.62, color=c, edgecolor="#0c0c0f", linewidth=2)
    mid = (x0 * x1) ** 0.5
    a.text(mid, row, s, ha="center", va="center", color="#ffffff" if c == SIM else "#0c0c0f", fontsize=12)
a.set_xscale("log")
a.set_xlim(22 * AU, 0.004)
a.set_ylim(0.45, 5.75)
for x0, x1, s in ((22 * AU, 1.2e7, "1 year a second"), (1.2e7, 6e5, "slows down"), (6e5, 0.004, "3 hours a second, 1 hour among the ice")):
    a.annotate("", (x1, 4.72), (x0, 4.72), arrowprops={"arrowstyle": "|-|,widthA=0.25,widthB=0.25", "color": "#8f897b", "lw": 1})
    a.text((x0 * x1) ** 0.5, 4.86, s, ha="center", va="bottom", color="#b9b2a4", fontsize=12)
a.set_xticks([22 * AU, AU, 1e7, 1e6, 1e5, 1e4, 1e3, 100, 10, 1, 0.1, 0.01])
a.set_xticklabels(["22 au", "1 au", "10 million", "1 million", "100,000", "10,000", "1,000", "100", "10", "1 km", "100 m", "10 m"])
a.minorticks_off()
a.set_yticks([])
a.set_xlabel("distance to the ring, km", color="#b9b2a4")
for s in ("top", "right", "left"):
    a.spines[s].set_visible(False)
a.spines["bottom"].set_color("#55575f")
a.tick_params(length=3)
from matplotlib.patches import Patch

a.legend(handles=[Patch(color=SIM, label="simulated"), Patch(color=PAINT, label="painted")], loc="lower left",
         bbox_to_anchor=(0.0, 0.0), frameon=False, fontsize=12, ncols=1, labelcolor="#ebe1cd", borderaxespad=0.1)
f.tight_layout(pad=0.6)
path = os.path.join(OUT, "flight-ladder.png")
f.savefig(path, dpi=125, facecolor=f.get_facecolor())
print("flight-ladder.png", os.path.getsize(path) // 1000, "KB")
