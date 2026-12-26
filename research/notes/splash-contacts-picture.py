"""The picture in splash-contacts.md, from `splash_contacts picture DEPTH DIR/dDEPTH.bin`:
python splash-contacts-picture.py DIR OUT.png DEPTH..."""
import sys, numpy as np, matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt

folder, out, depths = sys.argv[1], sys.argv[2], sys.argv[3:]
fig, ax = plt.subplots(2, len(depths), figsize=(7 * len(depths), 9), facecolor='k', squeeze=False)
for col, d in enumerate(depths):
    p = np.fromfile(f'{folder}/d{d}.bin', '<f4').reshape(-1, 4)
    t = p[:, 3].astype(int)
    moon, still = t & 1 > 0, t == 0
    knocked = (t & 2 > 0) & ~moon
    for row, (a, b) in enumerate(((0, 1), (0, 2))):
        A = ax[row, col]
        A.scatter(p[still, a], p[still, b], s=.05, c='#998866', lw=0)
        A.scatter(p[moon, a], p[moon, b], s=.4, c='#ffffff', lw=0)
        A.scatter(p[knocked, a], p[knocked, b], s=.4, c='#ff9944', lw=0)
        A.add_patch(plt.Circle((0, 0), 1, color='#cccccc'))
        A.set_aspect('equal'); A.set_xlim(-3, 3.5); A.set_ylim(-2.2, 2.2); A.axis('off')
        name = 'today' if float(d) == 0 else f'optical depth {d}'
        A.set_title(name + (', from above' if row == 0 else ', from the side'), color='w')
plt.tight_layout()
plt.savefig(out, dpi=70)
