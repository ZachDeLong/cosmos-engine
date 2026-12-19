"""EXP-041 evaluator, written during the confirmatory runs (after the freeze),
applying the frozen criteria of docs/validation/gpu-corrector-protocol.md to
main/ (seed 20261217), main-resume/ (the other four seeds, deviation D1),
scan/ and timing/. Writes evaluation.md.  python evaluate.py
"""
import csv, math, re, pathlib

D = pathlib.Path(__file__).parent
SEEDS = ["20261217", "83001737", "70707071", "11235813", "90210417"]
EPOCHS = ["500.0", "1000.37", "2000.0", "4000.61", "8000.0", "8000.29"]


def f(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return math.nan


rows, cpuj, runs, md = [], [], [], ""
for sub in ["main", "main-resume"]:
    p = D / sub
    if (p / "main.csv").exists():
        rows += list(csv.DictReader(open(p / "main.csv", encoding="utf-8")))
        cpuj += list(csv.DictReader(open(p / "cpu-jacobi.csv", encoding="utf-8")))
        runs += list(csv.DictReader(open(p / "runs.csv", encoding="utf-8")))
        md += (p / "main.md").read_text(encoding="utf-8")
R = {}
for r in rows:
    R[(r["seed"], r["series"], r["ref"], str(float(r["epoch"])))] = r
seeds = [s for s in SEEDS if (s, "XDE16-GB", "Radau", "8000.29") in R]


def g(s, se, e, c, ref="Radau"):
    return f(R[(s, se, ref, e)][c])


def b(s, se, e, c, ref="Radau"):
    return R[(s, se, ref, e)][c] == "true"


out, verdict = [], {}


def table(head, lines):
    t = "| " + " | ".join(head) + " |\n|" + "---|" * len(head) + "\n"
    return t + "".join("| " + " | ".join(str(x) for x in l) + " |\n" for l in lines)


def fm(x):
    return "–" if isinstance(x, float) and math.isnan(x) else (f"{x:.3g}" if isinstance(x, float) else str(x))


def report(hid, ok, text, gating=True):
    verdict[hid] = (ok, gating)
    out.append(f"### {hid}: **{'pass' if ok else 'FAIL'}**{'' if gating else ' (experimental, not gating)'}\n\n{text}\n")


# Completeness and failures.
fails = [r for r in runs if "newton_failures: 0" not in r["summary"] or "non_finite_tracers: 0" not in r["summary"]]
nonfin = [(r["seed"], r["series"], r["epoch"]) for r in rows if r["ref"] == "Radau" and r["nonfinite"] not in ("0", "")]
out.append(f"Seeds evaluated: {', '.join(seeds)} ({len(seeds)} of 5). GPU runs with Newton failures or non-finite tracers: {len(fails)}; non-finite outputs: {len(nonfin)}.\n")

for hid, col, k in [("G1", "dl_p99", 0.5), ("G2", "dl_p50", 0.2)]:
    lines, ok = [], len(seeds) == 5
    for s in seeds:
        x, y = g(s, "XDE16-GB", "8000.29", col), g(s, "XDE16", "8000.29", col)
        good = x <= k * y
        ok &= good
        lines.append([s, fm(x), fm(y), fm(x / y), "ok" if good else "violated"])
    report(hid, ok, f"XDE16-GB {col} against Radau at 8000.29 ≤ {k} × XDE16.\n\n" + table(["seed", "XDE16-GB", "XDE16", "ratio", ""], lines))

# Ratios at every epoch for context (not scored).
ctx = []
for s in seeds:
    for e in EPOCHS:
        ctx.append([s, e] + [fm(g(s, "XDE16-GB", e, c) / g(s, "XDE16", e, c)) for c in ["dl_p50", "dl_p99", "da_p99"]]
                   + [fm(g(s, "WP16-GB", e, "dl_p99") / g(s, "WP16", e, "dl_p99"))])
out.append("Context (not scored): ratios against Radau at every epoch.\n\n" + table(["seed", "epoch", "GB/XDE med Δλ", "GB/XDE p99 Δλ", "GB/XDE p99 Δa", "WP-GB/WP p99 Δλ"], ctx))

# G3
lines, ok = [], len(seeds) == 5
for s in seeds:
    a6w = all(b(s, "XDE16-GB", e, "a6_wh16") for e in EPOCHS)
    a6f = all(b(s, "XDE16-GB", e, "a6_full16") for e in EPOCHS)
    jm = [g(s, "XDE16-GB", e, "jac_med") for e in EPOCHS]
    jp = [g(s, "XDE16-GB", e, "jac_p99") for e in EPOCHS]
    a8 = all(m < 1e-6 for m in jm) and all(p < 1e-5 for p in jp) and jm[4] <= 2 * jm[1]
    good = a6w and a6f and a8
    ok &= good
    lines.append([s, "pass" if a6w else "FAIL", fm(max(g(s, "XDE16-GB", e, "a6_wh16_p99") for e in EPOCHS)), "pass" if a6f else "FAIL",
                  fm(max(g(s, "XDE16-GB", e, "a6_full16_p99") for e in EPOCHS)), fm(max(jm)), fm(max(jp)), fm(jm[4] / jm[1]), "ok" if good else "violated"])
report("G3", ok, "XDE16-GB: A6 against CPU WH16 and against CPU FULL16, and the A8 GPU clauses, at every epoch.\n\n"
       + table(["seed", "A6 vs WH16", "max p99 Δa", "A6 vs FULL16", "max p99 Δa", "max Jac median", "max Jac p99", "growth", ""], lines))
# Same table for every series, for information.
info = []
for s in seeds:
    for se in ["WP16", "XDE16", "XDE16-GB", "WP16-GB", "XDE12-GB"]:
        jm = [g(s, se, e, "jac_med") for e in EPOCHS]
        info.append([s, se, "pass" if all(b(s, se, e, "a6_wh16") for e in EPOCHS) else "FAIL", "pass" if all(b(s, se, e, "a6_full16") for e in EPOCHS) else "FAIL", fm(max(jm)), fm(jm[4] / jm[1])])
out.append("All series (information): A6 and A8 by seed.\n\n" + table(["seed", "series", "A6 vs WH16", "A6 vs FULL16", "max Jac median", "growth"], info))

# G4
C = {(r["seed"], r["ref"], str(float(r["epoch"]))): f(r["subset_jac_med"]) for r in cpuj}
lines, ok = [], len(seeds) == 5
for s in seeds:
    full = max(C[(s, "CPU FULL16", e)] for e in EPOCHS)
    wh = max(C[(s, "CPU WH16", e)] for e in EPOCHS)
    ok &= full < 1e-8
    lines.append([s, fm(full), "ok" if full < 1e-8 else "violated", fm(wh), "passes" if wh < 1e-8 else "fails"])
report("G4", ok, "A8 CPU clause (256-subset median < 1e-8 at every epoch) with CPU FULL16; CPU WH16 reported without prediction.\n\n" + table(["seed", "FULL16 max median", "", "WH16 max median", "WH16 clause"], lines))

# Timing (G5, G6 cost, G8, G9)
tm = (D / "timing/timing.md").read_text(encoding="utf-8") if (D / "timing/timing.md").exists() else ""
m = re.search(r"G5: XDE16-GB / XDE16 per-step time ratio (\d+\.\d+)", tm)
r5 = float(m.group(1)) if m else math.nan
report("G5", abs(r5 - 1) <= 0.02, f"Per-step time ratio XDE16-GB / XDE16 = {fm(r5)} (bound ±2%).")
per = dict(re.findall(r"\| (\S+) \| [\d.]+ \| [^|]+ \| ([\d.]+) \|", tm))
# G6
lines, ok6 = [], len(seeds) == 5
for s in seeds:
    x, y = g(s, "XDE12-GB", "8000.29", "dl_p99"), g(s, "XDE16", "8000.29", "dl_p99")
    ok6 &= x <= y
    lines.append([s, fm(x), fm(y), fm(x / y), "ok" if x <= y else "violated"])
cost = float(per.get("XDE12-GB", "nan")) / float(per.get("XDE16", "nan")) if per else math.nan
ok6 &= cost <= 0.8
sc = (D / "scan/scan.md").read_text(encoding="utf-8") if (D / "scan/scan.md").exists() else ""
scanlines = [l for l in sc.splitlines() if l.startswith(("XDE16 ", "XDE16-GB", "XDE12-GB"))]
report("G6", ok6, "XDE12-GB p99 Δλ ≤ 1.0 × XDE16 at 8000.29, and device time per moon period ≤ 0.8 × XDE16 (measured ratio "
       + fm(cost) + ").\n\n" + table(["seed", "XDE12-GB", "XDE16", "ratio", ""], lines) + "\nScan (alias band r₀ < 0.62 and localised excesses):\n\n" + "\n".join("- " + l for l in scanlines), gating=False)

# G7
g7 = re.findall(r"G7 representation for XDE16-GB \(seed (\d+),.*?round trip p99 \|Δr\|/r₀ ([\de.+-]+) \(32-bit clock\), ([\de.+-]+) \(24-bit kernel angle\); RMS Δn_rep ([\de.+-]+), RMS Δn_corr ([\de.+-]+).*?zero-step.*?p99 \|Δr\|/r₀ ([\de.+-]+), max ([\de.+-]+)", md)
lines, ok7 = [], len(g7) == 5
for s, r32, r24, dnr, dnc, z99, zmx in g7:
    r32, r24, dnr, dnc, z99 = map(float, (r32, r24, dnr, dnc, z99))
    good = r32 <= 1e-7 and r24 <= 5e-7 and dnr <= 0.1 * dnc and z99 <= 8e-7
    ok7 &= good
    lines.append([s, fm(r32), fm(r24), fm(dnr / dnc), fm(z99), "ok" if good else "violated"])
report("G7", ok7, table(["seed", "rt 32-bit (≤1e-7)", "rt 24-bit (≤5e-7)", "Δn_rep/Δn_corr (≤0.1)", "zero-step p99 (≤8e-7)", ""], lines))

# G8
rowsT = dict((l.split("|")[1].strip(), (f(l.split("|")[2]), f(l.split("|")[3]))) for l in tm.splitlines() if l.startswith("| ") and len(l.split("|")) == 5 and not l.startswith("| Component") and not l.startswith("| Series"))
tr = next((v for k, v in rowsT.items() if k.startswith("G-B transform,") and "1 thread" not in k), (math.nan, math.nan))
nx = next((v for k, v in rowsT.items() if k.startswith("RingSim::new_x")), (math.nan, math.nan))
ee = next((v for k, v in rowsT.items() if k.startswith("End to end")), (math.nan, math.nan))
c1, c2 = tr[0] <= 1.0, (ee[0] - nx[0]) <= 1.5
report("G8", c1 and c2, f"G-B transform at 10⁶, 16 threads: {fm(tr[0])} s (≤ 1.0). Added end-to-end latency: {fm(ee[0])} − {fm(nx[0])} = {fm(ee[0] - nx[0])} s (≤ 1.5).")
out.append("### G9 (reported)\n\nSee [timing/timing.md](timing/timing.md) for steady-state ns per tracer-step, device ms per moon period, initialisation components and break-even.\n")

# Recommendation rule.
v = {k: x[0] for k, x in verdict.items()}
if v.get("G1") and v.get("G3") and v.get("G5") and v.get("G7"):
    rec = "G-B with X-D+X-E at 16 spp is recommended for architectural review as an opt-in mode" + (" (strengthened: G2 holds)." if v.get("G2") else ".")
elif not v.get("G1") or not v.get("G3"):
    rec = "G1 or G3 failed: G-B is recommended only for CPU references (not as a GPU mode)."
else:
    rec = "G1 and G3 hold but G5 or G7 failed: no recommendation under the protocol's rule; see the failing criterion."
head = "# EXP-041 evaluation (post-freeze evaluator applying frozen criteria)\n\n| ID | Verdict |\n|---|---|\n" + "".join(
    f"| {k} | {'pass' if x[0] else 'FAIL'}{'' if x[1] else ' (experimental)'} |\n" for k, x in verdict.items()) + f"| G9 | reported |\n\n**Recommendation rule:** {rec} 12 spp is not recommended in any case (protocol).\n\n"
(D / "evaluation.md").write_text(head + "\n".join(out), encoding="utf-8")
print(head)
