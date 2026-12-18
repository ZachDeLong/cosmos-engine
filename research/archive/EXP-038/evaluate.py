"""EXP-038 evaluator. Written AFTER the confirmatory runs (post-freeze), applying
the frozen criteria H1-H16 of docs/validation/input-corrector-protocol.md to the
committed producer outputs. Operationalisations needed where the protocol text
was not literal are marked OP and listed in RESULTS.md.

    python evaluate.py   (writes evaluation.md)
"""
import csv, math, re, sys, pathlib

D = pathlib.Path(__file__).parent
SEEDS = ["20261217", "83001737", "70707071", "11235813"]
EPOCHS = ["500.0", "1000.37", "2000.0", "4000.61", "8000.0", "8000.29"]
LATE = ["8000.0", "8000.29"]

rows = list(csv.DictReader(open(D / "main/main.csv", encoding="utf-8")))


def f(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return math.nan


def ep(e):
    return str(float(e))


R = {}  # (seed, set, series, epoch) -> row
A8 = {}
for r in rows:
    if r["set"] == "A8":
        A8[(r["seed"], r["series"])] = r
    else:
        R[(r["seed"], r["set"], r["series"], ep(r["epoch"]))] = r


def g(seed, series, epoch, col, s="ref"):
    return f(R[(seed, s, series, ep(epoch))][col])


out = []
verdict = {}


def report(hid, ok, detail):
    verdict[hid] = ok
    out.append(f"### {hid}: **{'pass' if ok else 'FAIL'}**\n\n{detail}\n")


def table(head, lines):
    s = "| " + " | ".join(head) + " |\n|" + "---|" * len(head) + "\n"
    for l in lines:
        s += "| " + " | ".join(l) + " |\n"
    return s


def fmt(x):
    return "–" if isinstance(x, float) and math.isnan(x) else (f"{x:.3g}" if isinstance(x, float) else str(x))


# H11 first: it gates H10 and labels A8.
lines, ok11 = [], True
for s in SEEDS:
    for e in EPOCHS:
        da, dl = g(s, "FULL64", e, "da_p99"), g(s, "FULL64", e, "dl_p99")
        good = da <= 1e-8 and dl <= 1e-6
        ok11 &= good
        lines.append([s, e, fmt(da), fmt(dl), "ok" if good else "violated"])
report("H11", ok11, "FULL64 against Radau, p99 |Δa|/a ≤ 1e-8 and p99 |Δλ| ≤ 1e-6 at every epoch.\n\n" + table(["seed", "epoch", "p99 Δa/a", "p99 Δλ", ""], lines)
       + ("" if ok11 else "\nH11 failed, so per the protocol H10 is **not scored** and the S density and A8 comparisons are labelled **reference-limited**.\n"))
REFLIM = "" if ok11 else " (reference-limited per H11)"


def ratio_check(hid, desc, a, b, k, epochs, col, extra=None):
    lines, ok = [], True
    for s in SEEDS:
        for e in epochs:
            x, y = g(s, a, e, col), g(s, b, e, col)
            good = x <= k * y and (extra is None or x <= extra)
            ok &= good
            lines.append([s, e, fmt(x), fmt(y), fmt(x / y), "ok" if good else "violated"])
    report(hid, ok, desc + "\n\n" + table(["seed", "epoch", a, b, "ratio", ""], lines))
    return ok


# H1
ratio_check("H1", "IN16 p99 |Δλ| ≤ 0.1 × WH16 at 8000 and 8000.29.", "IN16", "WH16", 0.1, LATE, "dl_p99")
# H2
ratio_check("H2", "IN16 p99 |Δa|/a ≤ 0.3 × WH16 and ≤ 2e-5 at 8000 and 8000.29.", "IN16", "WH16", 0.3, LATE, "da_p99", 2e-5)
# H3
ok_a = ratio_check("H3a", "FULL16 p99 |Δa|/a ≤ 0.05 × WH16 at 8000 and 8000.29.", "FULL16", "WH16", 0.05, LATE, "da_p99")
lines, ok_b = [], True
for s in SEEDS:
    for e in EPOCHS:
        vals = [g(s, "FULL16", e, c) for c in ["e32", "e43", "ectl", "e21"]]
        good = all(v <= 1e-3 for v in vals)
        ok_b &= good
        lines.append([s, e] + [fmt(v) for v in vals] + ["ok" if good else "violated"])
out.append("FULL16 band-mean ē relative to Radau (≤ 1e-3 in every band and epoch):\n\n" + table(["seed", "epoch", "3:2", "4:3", "ctl", "2:1", ""], lines))
verdict["H3"] = ok_a and ok_b
verdict.pop("H3a")
out.append(f"**H3 overall: {'pass' if verdict['H3'] else 'FAIL'}**\n")
# H4
a1 = ratio_check("H4a", "IN12 p99 |Δλ| ≤ 0.5 × WH16 at 8000 and 8000.29.", "IN12", "WH16", 0.5, LATE, "dl_p99")
a2 = ratio_check("H4b", "IN12 p99 |Δa|/a ≤ 1.0 × WH16 at 8000 and 8000.29.", "IN12", "WH16", 1.0, LATE, "da_p99")
a3 = ratio_check("H4c", "FULL12 p99 |Δa|/a ≤ 0.3 × WH16 at 8000 and 8000.29.", "FULL12", "WH16", 0.3, LATE, "da_p99")
for k in ["H4a", "H4b", "H4c"]:
    verdict.pop(k)
verdict["H4"] = a1 and a2 and a3
out.append(f"**H4 overall: {'pass' if verdict['H4'] else 'FAIL'}**\n")
# H5. OP: U for each quantity = median (p50) of the Radau 1e-9 vs 1e-10 difference at that epoch.
lines, ok5 = [], True
for s in SEEDS:
    for e in EPOCHS:
        for col in ["dl_p50", "da_p50"]:
            u = g(s, "radau1e-10", e, col, "U")
            w16, w32 = g(s, "WH16", e, col), g(s, "WH32", e, col)
            if w32 > 100 * u:
                r = w16 / w32
                good = 3 <= r <= 5
                ok5 &= good
                lines.append([s, e, col, fmt(w16), fmt(w32), fmt(u), fmt(r), "ok" if good else "violated"])
            else:
                lines.append([s, e, col, fmt(w16), fmt(w32), fmt(u), "–", "below 100×U"])
lines2 = []
for s in SEEDS:
    x, y = g(s, "IN16", "8000.29", "dl_p99"), g(s, "WH32", "8000.29", "dl_p99")
    good = x < y
    ok5 &= good
    lines2.append([s, fmt(x), fmt(y), "ok" if good else "violated"])
report("H5", ok5, "WH16/WH32 median ratio in [3, 5] where WH32 > 100 × U (OP: U = Radau 1e-9 vs 1e-10 median of the same quantity).\n\n"
       + table(["seed", "epoch", "quantity", "WH16", "WH32", "U", "ratio", ""], lines) + "\nIN16 p99 |Δλ| < WH32 at 8000.29:\n\n" + table(["seed", "IN16", "WH32", ""], lines2))
# H6
lines, ok6 = [], True
for s in SEEDS:
    x, y = g(s, "WH8", "8000.29", "da_p99"), g(s, "WH16", "8000.29", "da_p99")
    good = x >= 3 * y
    ok6 &= good
    a6 = [R[(s, "ref", "WH8", ep(e))]["a6_ref"] for e in EPOCHS]
    lines.append([s, fmt(x), fmt(y), fmt(x / y), "ok" if good else "violated", " ".join("p" if v == "true" else "F" for v in a6)])
report("H6", ok6, "WH8 p99 |Δa|/a ≥ 3 × WH16 at 8000.29. A6 vs Radau per epoch recorded without prediction.\n\n" + table(["seed", "WH8", "WH16", "ratio", "", "A6 vs Radau by epoch"], lines))
# H7, H8
for hid, col, series in [("H7", "a6_wh16", ["IN16", "FULL16", "IN16-B", "IN12", "FULL12", "WH32"]),
                         ("H8", "a6_ref", ["WH16", "IN16", "FULL16", "IN16-B", "IN12", "FULL12", "WH32"])]:
    lines, ok = [], True
    for se in series:
        for s in SEEDS:
            vals = [R[(s, "ref", se, ep(e))][col] == "true" for e in EPOCHS]
            ok &= all(vals)
            lines.append([se, s, " ".join("p" if v else "F" for v in vals)])
    report(hid, ok, f"A6 formulas {'against CPU WH16' if hid == 'H7' else 'against Radau'} at every epoch (p = pass, F = fail; epochs in order).\n\n" + table(["series", "seed", "by epoch"], lines))
# H9 (A8 on S)
lines, ok9 = [], True
mx = {(s, n): f(r["da_p50"]) for (s, n), r in A8.items()}
p99 = {(s, n): f(r["da_p99"]) for (s, n), r in A8.items()}
rat = {(s, n): f(r["da_p999"]) for (s, n), r in A8.items()}
wh_fail = 0
for s in SEEDS:
    w = mx[(s, "WH16")]
    conds = {
        "WH16 in [0.8e-8, 1.5e-8]": 0.8e-8 <= w <= 1.5e-8,
        "IN16 ≤ 5e-9": mx[(s, "IN16")] <= 5e-9,
        "FULL16 ≤ 1e-10": mx[(s, "FULL16")] <= 1e-10,
        "IN12 ≤ 1e-8": mx[(s, "IN12")] <= 1e-8,
        "FULL12 ≤ 1e-9": mx[(s, "FULL12")] <= 1e-9,
        "IN16-B ≥ 0.5 × WH16": mx[(s, "IN16-B")] >= 0.5 * w,
    }
    wh_fail += w >= 1e-8
    for k, v in conds.items():
        ok9 &= v
        lines.append([s, k, "ok" if v else "violated"])
    bad = [n for (ss, n) in rat if ss == s and not rat[(ss, n)] <= 2]
    named = [n for n in bad if n in ["WH16", "IN16", "FULL16", "IN12", "FULL12", "IN16-B"]]
    ok9 &= not bad
    lines.append([s, "ratio ≤ 2 for every series", "ok" if not bad else "violated by " + ", ".join(f"{n} ({rat[(s, n)]:.2f}, median {mx[(s, n)]:.2g})" for n in bad)])
ok9 &= wh_fail >= 3
lines.append(["all", f"WH16 fails CPU clause on ≥ 3 of 4 seeds ({wh_fail})", "ok" if wh_fail >= 3 else "violated"])
tab = table(["seed", "condition", ""], lines)
A8tab = table(["seed", "series", "max median", "max p99", "ratio", "median < 1e-8"],
              [[s, n, fmt(mx[(s, n)]), fmt(p99[(s, n)]), fmt(rat[(s, n)]), "yes" if mx[(s, n)] < 1e-8 else "no"] for s in SEEDS for n in ["WH16", "IN16", "FULL16", "IN16-B", "IN12", "FULL12", "WH32", "WH8", "IN64", "FULL64"]])
report("H9", ok9, f"A8 on S{REFLIM}. 'Every series' is read literally: every series in the A8 table, including WH32, WH8, IN64 and FULL64.\n\n" + tab + "\nFull A8 table:\n\n" + A8tab)
# H10
if ok11:
    lines, ok10 = [], True
    for s in SEEDS:
        bw, bi = g(s, "WH16", "8000.29", "binchg"), g(s, "IN16", "8000.29", "binchg")
        ok10 &= bw >= 3 * bi
        lines.append([s, "bin change WH16 ≥ 3 × IN16", fmt(bw), fmt(bi), "ok" if bw >= 3 * bi else "violated"])
    report("H10", ok10, table(["seed", "condition", "a", "b", ""], lines))
else:
    verdict["H10"] = None
    lines = []
    for s in SEEDS:
        for se in ["WH16", "IN16", "FULL16", "IN12", "FULL12", "WH32", "WH8"]:
            lines.append([s, se, fmt(g(s, se, "8000.29", "binchg"))] + [fmt(g(s, se, "8000.29", c)) for c in ["dc21", "dd21", "dc32", "dd32", "dc43", "dd43"]])
    out.append("### H10: **not scored** (H11 failed; reference-limited)\n\nValues reported for information only, at 8000.29: fraction of S tracers whose radial bin differs from FULL64; lane centre shift (bins) and depth difference (pp) against FULL64. 5:4 lies outside the ring (deviation D2).\n\n"
               + table(["seed", "series", "bin chg", "Δc 2:1", "Δd 2:1", "Δc 3:2", "Δd 3:2", "Δc 4:3", "Δd 4:3"], lines))

# H12 (polar)
prow = list(csv.DictReader(open(D / "polar/polar.csv", encoding="utf-8")))
lines, ok12 = [], True
for r in prow:
    if r["variant"] not in ("Pb", "Pc"):
        continue
    lim = 1e-7 if r["angle"] == "32-bit" else 5e-7
    c1 = f(r["dn_rep_rms"]) <= 0.1 * f(r["dn_corr_rms"])
    c2 = f(r["rt_dr_p99"]) <= lim
    ok12 &= c1 and c2
    lines.append([r["seed"], r["variant"], r["angle"], fmt(f(r["dn_rep_rms"])), fmt(f(r["dn_corr_rms"])), fmt(f(r["rt_dr_p99"])), fmt(lim), "ok" if c1 and c2 else "violated"])
report("H12", ok12, table(["seed", "variant", "angle", "RMS Δn_rep", "RMS Δn_corr", "p99 rt |Δr|/r₀", "limit", ""], lines))

# H13 (edits): CSV for errors; jumps parsed from the Markdown.
erows = list(csv.DictReader(open(D / "edits/edits.csv", encoding="utf-8")))
E = {(r["seed"], r["series"], r["mode"], r["check"]): r for r in erows}
lines, ok13 = [], True
for s in ["20261217", "70707071"]:
    wh = E[(s, "WH16", "Naive", "2000")]
    checks = [
        ("IN16 Remap Δλ ≤ 0.2 × WH16", f(E[(s, "IN16", "Remap", "2000")]["dl_p99"]), 0.2 * f(wh["dl_p99"])),
        ("IN16 Naive Δλ ≤ 1.0 × WH16", f(E[(s, "IN16", "Naive", "2000")]["dl_p99"]), 1.0 * f(wh["dl_p99"])),
        ("FULL16 Remap Δa ≤ 0.1 × WH16", f(E[(s, "FULL16", "Remap", "2000")]["da_p99"]), 0.1 * f(wh["da_p99"])),
        ("IN12 Remap Δλ ≤ 0.5 × WH16", f(E[(s, "IN12", "Remap", "2000")]["dl_p99"]), 0.5 * f(wh["dl_p99"])),
    ]
    for name, x, lim in checks:
        good = x <= lim
        ok13 &= good
        lines.append([s, name, fmt(x), fmt(lim), "ok" if good else "violated"])
    for se in ["WH16", "IN16", "FULL16", "IN16-B", "IN12", "FULL12"]:
        z = f(E[(s, se, "zero-moon", "2000")]["da_p99"])
        good = z <= 1e-10
        ok13 &= good
        lines.append([s, f"zero-moon {se} max |Δr|/r₀ ≤ 1e-10", fmt(z), "1e-10", "ok" if good else "violated"])
md = (D / "edits/edits.md").read_text(encoding="utf-8")
sec = re.split(r"## Seed ", md)[1:]
for block in sec:
    s = block.split(",")[0].strip()
    for line in block.splitlines():
        m = re.match(r"\| (IN16|IN12) \| (Naive|Remap) \| [\d.]+ \| ([^|]+) \| 2000 \|", line)
        if m:
            j = [float(x) for x in m.group(3).split("/")]
            if m.group(2) == "Remap":
                good = all(x <= 1e-12 for x in j)
                name = f"{m.group(1)} Remap jumps ≤ 1e-12"
            else:
                good = all(1e-10 <= x <= 1e-6 for x in j)
                name = f"{m.group(1)} Naive jumps in [1e-10, 1e-6]"
            ok13 &= good
            lines.append([s, name, " / ".join(fmt(x) for x in j), "", "ok" if good else "violated"])
report("H13", ok13, table(["seed", "condition", "value", "limit", ""], lines))

# H14 (costs)
cm = (D / "costs/costs.md").read_text(encoding="utf-8")
def cost_row(name):
    for line in cm.splitlines():
        if line.startswith(f"| {name} |"):
            return [x.strip() for x in line.strip("|").split("|")]
be = {}
for line in cm.split("Break-even")[1].splitlines():
    m = re.match(r"\| (\S+) \| ([^|]+) \| ([^|]+) \|", line)
    if m and m.group(1) not in ("Config", "---"):
        be[m.group(1)] = (f(m.group(2).replace("∞", "inf")), f(m.group(3).replace("∞", "inf")))
wh_int = float(cost_row("WH16")[2])
in16_int = float(cost_row("16-A")[2])
c1 = be["12-A"][1] <= 2
c2 = be["12-A"][0] <= 5
c3 = abs(in16_int / wh_int - 1) <= 0.02
report("H14", c1 and c2 and c3, table(["condition", "value", ""], [
    ["GPU-weighted break-even IN12 ≤ 2 periods", fmt(be["12-A"][1]), "ok" if c1 else "violated"],
    ["CPU break-even IN12 ≤ 5 periods", fmt(be["12-A"][0]), "ok" if c2 else "violated"],
    ["IN16 integration per period within 2% of WH16", f"{in16_int:.3f} / {wh_int:.3f} µs ({100 * (in16_int / wh_int - 1):+.1f}%)", "ok" if c3 else "violated"]]))

# H15 (scan)
sm = (D / "scan/scan.md").read_text(encoding="utf-8")
alias12 = re.search(r"Predicted alias radii at 12 spp: (.*)", sm).group(1)
radii12 = [float(x) for x in re.findall(r"(\d\.\d{4}) \(j=", alias12)]
flags = re.findall(r"Localised excesses[^:]*: (.*)", sm)
bad = []
for fl in flags:
    for item in fl.split(";"):
        m = re.match(r"\s*(IN12|FULL12) r₀ ([\d.]+)–", item)
        if m and float(m.group(2)) >= 0.57:
            bad.append(item.strip())
ok15 = not bad and radii12 and max(radii12) <= 0.6105
report("H15", ok15, f"Predicted 12-spp alias radii (computed by the producer): {len(radii12)}, range {min(radii12):.4f}–{max(radii12):.4f}. IN12/FULL12 localised excesses at r₀ ≥ 0.57: {bad if bad else 'none'}. All flags: " + " || ".join(flags))

# H16
ratio_check("H16a", "IN16-B p99 |Δλ| ≤ 0.2 × WH16 at 8000.29.", "IN16-B", "WH16", 0.2, ["8000.29"], "dl_p99")
ratio_check("H16b", "IN16-B p99 |Δa|/a ≤ 0.3 × WH16 at 8000.29.", "IN16-B", "WH16", 0.3, ["8000.29"], "da_p99")
verdict["H16"] = verdict.pop("H16a") and verdict.pop("H16b")
out.append(f"**H16 overall: {'pass' if verdict['H16'] else 'FAIL'}**\n")

# Decision rule
dec = verdict.get("H1") and verdict.get("H2") and verdict.get("H8") and verdict.get("H12")
head = "# EXP-038 evaluation (post-freeze evaluator applying frozen criteria)\n\n| ID | Verdict |\n|---|---|\n"
for k in sorted(verdict, key=lambda x: int(x[1:])):
    v = verdict[k]
    head += f"| {k} | {'not scored' if v is None else ('pass' if v else 'FAIL')} |\n"
head += f"\nDecision rule (H1, H2, H8 and H12 all hold → propose the GPU experiment): **{'met' if dec else 'not met'}**.\n\n"
(D / "evaluation.md").write_text(head + "\n".join(out), encoding="utf-8")
