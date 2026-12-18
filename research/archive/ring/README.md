# Reproducing the ring experiment

These standalone CPU research scripts use Python 3.14, NumPy 2.4.3 and SciPy 1.18.1. They do not belong to the Rust engine. All arrays are generated in memory. Run these commands from the extracted directory and compare stdout with the files on the right.

| Command | Saved output |
|---|---|
| python check.py | results.txt |
| python local.py 0.00001 | long.txt |
| python local.py 0.0001 | heavy.txt |
| python repeat.py 0.00001 | repeat.txt |
| python frequency.py 0.00001 | freq.txt |
| python frequency.py 0.0001 | freqheavy.txt |

The first script uses a fitted spline. SciPy floors the tighter relative tolerance to machine limits for its refinement check, so a warning is expected. The others use local 4 × 4 cubic Lagrange interpolation. The scripts print fractions. Multiply by 100 for percentages. The no_moon row evaluates unperturbed circular motion. The raw row interpolates full Cartesian positions. The residual row interpolates perturbations in the rotating basis. The column RMS_error_over_RMS_moon_signal is a ratio of vector norms across the entire sample. The frequency test changes grid aspect ratio as well as spacing. All runs are position-only tests at selected times. See Cosmos-GPU-research.md for interpretation.
