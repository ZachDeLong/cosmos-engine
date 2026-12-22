# The picture for docs/NEAR-MOON.md, from `near_cost pictures DIR`.
#   python near-moon-picture.py DIR OUT.png
import sys
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

SIDE = 1100
INK, SOFT = "#efefef", "#9c9c9c"


def image(path):
    """Light of unmarked (warm white) and marked (blue) tracers, as the viewer tints them."""
    a = np.fromfile(path, "<u4").reshape(2, SIDE, SIDE).astype(float)
    # The mean light of a covered pixel is the same in every picture.
    a /= 16 * 20e6 / (np.pi * (.85**2 - .55**2)) * (2 / .8 / SIDE)**2
    lit = 1 - np.exp(-1.1 * a)
    plain, marked = np.array([1, .93, .82]), np.array([.36, .62, 1])
    rgb = lit[0, ..., None] * plain + lit[1, ..., None] * marked
    return np.clip(rgb, 0, 1) ** .8


def main(folder, out):
    plt.rcParams.update({"font.size": 12, "text.color": INK})
    fig, axes = plt.subplots(1, 2, figsize=(13, 7.2), facecolor="#101014")
    fig.subplots_adjust(left=.01, right=.99, top=.86, bottom=.01, wspace=.02)
    fig.suptitle("The heaviest moon parked in the ring, after 20 moon periods", x=.012, y=.975, ha="left", fontsize=16, weight="bold")
    for ax, kind, title, text in (
            (axes[0], "today", "Today", LINES[0]), (axes[1], "trial", "With steps about the moon", LINES[1])):
        ax.imshow(image(f"{folder}/parked-{kind}.u32"), interpolation="lanczos")
        # Where the moon is: up on the screen is +y.
        x, y = .31679, .62422
        to = lambda v, s: (1 + s * v * .8) / 2 * SIDE
        ax.plot(to(x, 1), to(y, -1), "o", ms=9, mfc="#f2a600", mec="white", mew=1)
        ax.set_axis_off()
        ax.set_title(title, loc="left", fontsize=14, weight="bold", color=INK, pad=22)
        ax.text(0, 1.012, text, transform=ax.transAxes, color=SOFT, fontsize=11.5)
    fig.savefig(out, dpi=100, facecolor=fig.get_facecolor())


LINES = ("1.6 of 20 million particles thrown out for good", "92 of 20 million particles thrown out for good")
if __name__ == "__main__":
    main(*sys.argv[1:])
