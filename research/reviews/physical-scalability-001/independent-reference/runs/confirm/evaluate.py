"""Evaluate the frozen PROTOCOL.md tests on the confirmatory outputs.

Written after the freeze (deviation D1 in RESULTS.md): it only reads the
outputs of the frozen binary and applies the protocol's thresholds verbatim.
Run from this directory:  python -I evaluate.py
"""
import json
import re

V = json.load(open("verify/verify.json", encoding="utf8"))
C = json.load(open("ring/compare.json", encoding="utf8"))
S = open("setup-check.txt", encoding="utf8").read()

res = []  # (id, pass, detail)


def rec(tid, ok, detail):
    res.append({"id": tid, "pass": bool(ok), "detail": detail})


# ---------------- Part V
def kepler(e, method):
    for k in V["kepler"]:
        if abs(k["e"] - e) < 1e-12 and k["method"] == method:
            return k["checkpoints"][-1], k
    raise KeyError((e, method))


for tid, method, (ba, bl, be) in [
    ("V1", "radau-eps1e-9", (1e-11, 1e-6, 1e-11)),
    ("V2", "radau-eps1e-10", (1e-11, 1e-6, 1e-11)),
    ("V3", "gbs-tol1e-15", (1e-9, 1e-4, 1e-9)),
]:
    ok, parts = True, []
    for e in (0.0, 0.1, 0.5):
        c, _ = kepler(e, method)
        da, dl, de = c["da_over_a"], c["dlambda_rad"], c["max_rel_energy_error_so_far"]
        good = da <= ba and dl <= bl and de <= be
        ok &= good
        parts.append(f"e={e}: |da|/a {da:.2e}, |dlam| {dl:.2e}, energy {de:.2e}{'' if good else ' FAIL'}")
    rec(tid, ok, "; ".join(parts))

osc = V["oscillator_fixed_step_order"]
o34 = next(r["observed_order"] for r in osc if r["steps_per_period"] == 4.0)
rec("V4", o34 >= 12, f"observed order 3->4 steps/period {o34:.2f}")
for m in ("radau-eps1e-9", "gbs-tol1e-15"):
    c, _ = kepler(0.9, m)
    rec(f"V-report e=0.9 {m}", True, f"(reported) |da|/a {c['da_over_a']:.2e}, |dlam| {c['dlambda_rad']:.2e} at {c['orbits']} orbits")

# ---------------- Part S
rels = [float(x) for x in re.findall(r"rel ([0-9.e+-]+)", S)]
rec("S1", len(rels) == 18 and max(rels) <= 1e-12, f"{len(rels)} band/epoch values, worst relative difference {max(rels):.2e}")

# ---------------- Part R
PRIMARY = C["primary"]
epochs = C["per_epoch"]
all_regular = all(
    set(b["megno_classes"].keys()) == {"regular"} for pe in epochs for b in pe["bands"]
)
rec("regular-set", True, f"(reported) all tracers regular at every epoch: {all_regular}; R1/R2 statistics over all tracers are therefore the protocol's regular-tracer statistics")


def band_means(pe, label):
    return {b["band"]: b["mean_e"][label] for b in pe["bands"]}


for tid, label, (ba, be, bl, bm) in [
    ("R1a", "radau-eps1e-10", (1e-11, 1e-10, 1e-6, 1e-8)),
    ("R1b", "gbs-tol1e-15", (1e-9, 1e-8, 1e-3, 1e-6)),
]:
    ok, worst = True, {"da": 0, "de": 0, "dl": 0, "bm": 0}
    fails = []
    for pe in epochs:
        d = pe["all_tracers"][label]
        p = (d["da_rel"]["p99"], d["de"]["p99"], d["dlambda_rad"]["p99"])
        ref = band_means(pe, PRIMARY)
        oth = band_means(pe, label)
        bmr = max(abs(oth[b] - ref[b]) / abs(ref[b]) for b in ref)
        worst["da"] = max(worst["da"], p[0])
        worst["de"] = max(worst["de"], p[1])
        worst["dl"] = max(worst["dl"], p[2])
        worst["bm"] = max(worst["bm"], bmr)
        good = p[0] <= ba and p[1] <= be and p[2] <= bl and bmr <= bm
        if not good:
            fails.append(f"t={pe['epoch']['periods']}: p99 da {p[0]:.2e} de {p[1]:.2e} dlam {p[2]:.2e} band-mean rel {bmr:.2e}")
        ok &= good
    rec(tid, ok, f"worst over epochs: p99 |da|/a {worst['da']:.2e} (<= {ba:g}), p99 |de| {worst['de']:.2e} (<= {be:g}), p99 |dlam| {worst['dl']:.2e} rad (<= {bl:g}), band-mean e rel {worst['bm']:.2e} (<= {bm:g})" + ("; FAILS: " + "; ".join(fails) if fails else ""))

# R2 with both readings of "the R1 bound".
levels = ["wh16", "wh32", "wh64", "wh128"]
for tag, (fa, fl) in [("R2", (1e-11, 1e-6)), ("R2-alt (R1b bounds)", (1e-9, 1e-3))]:
    ok, rows, evaluated = True, [], 0
    for pe in epochs:
        for q, floor in (("da_rel", 100 * fa), ("dlambda_rad", 100 * fl)):
            for coarse, fine in zip(levels, levels[1:]):
                mc = pe["all_tracers"][coarse][q]["p50"]
                mf = pe["all_tracers"][fine][q]["p50"]
                if mf <= floor:
                    rows.append(f"t={pe['epoch']['periods']} {q} {coarse}/{fine}: below reference resolution")
                    continue
                r = mc / mf
                evaluated += 1
                good = 3.0 <= r <= 5.0
                ok &= good
                rows.append(f"t={pe['epoch']['periods']} {q} {coarse}/{fine}: {r:.3f}{'' if good else ' FAIL'}")
    rec(tag, ok, f"{evaluated} ratios evaluated; " + "; ".join(rows))

# R5
ok, rows = True, []
for pe in epochs:
    ref = band_means(pe, PRIMARY)
    wh = band_means(pe, "wh16")
    for b in ("3:2", "4:3", "control"):
        tol = 0.2 * max(0.05 * abs(ref[b]), 2e-5)
        d = abs(wh[b] - ref[b])
        good = d <= tol
        ok &= good
        rows.append(f"t={pe['epoch']['periods']} {b}: {d:.2e} vs {tol:.2e} ({d / tol:.3f} of allowance){'' if good else ' FAIL'}")
    p99 = pe["a6_formula_vs_reference"]["wh16"]["per_tracer_da_rel_p99"]
    good = p99 <= 2e-5
    ok &= good
    rows.append(f"t={pe['epoch']['periods']} per-tracer p99 |da|/a {p99:.2e} vs 2e-5{'' if good else ' FAIL'}")
rec("R5", ok, "; ".join(rows))

# ---------------- reported (R3, R4, R6)
r3 = []
for pe in epochs:
    a6 = pe["a6_formula_vs_reference"]
    t = pe["epoch"]["periods"]
    for lab in levels:
        x = a6[lab]
        r3.append(f"t={t} {lab}: band means {'pass' if x['band_means_pass'] else 'FAIL'}, per-tracer p99 {x['per_tracer_da_rel_p99']:.2e} ({'pass' if x['per_tracer_pass'] else 'FAIL'})")
    gpu = [(b["band"], b["decomposition"]) for b in pe["bands"] if b["decomposition"]]
    r3.append(f"t={t} GPU band means vs reference: " + ", ".join(f"{bb} {'pass' if d['a6_formula_gpu_vs_ref'] else 'FAIL'} (rel {(d['gpu'] - d['reference']) / d['reference']:+.2%})" for bb, d in gpu)
              + f"; baseline GPU-vs-CPU-WH per-tracer p99 {a6.get('baseline_gpu_vs_cpuwh_da_rel_p99', float('nan')):.2e}")
rec("R3 (reported)", True, "; ".join(r3))

r4 = []
for pe in epochs:
    for b in pe["bands"]:
        d = b["decomposition"]
        if d:
            r4.append(f"t={pe['epoch']['periods']} {b['band']}: {d['attribution']} (D {d['total_gpu_minus_ref']:.2e}, F {d['fp_gpu_minus_cpuwh']:.2e}, T {d['truncation_cpuwh_minus_ref']:.2e}, U {d['reference_uncertainty']:.1e})")
rec("R4 (reported)", True, "; ".join(r4))

r6 = []
for pe in epochs:
    n_sens = sum(b["pointwise_sensitive"] for b in pe["bands"] if b["band"] != "2:1")
    n_a6 = sum(sum(b["megno_classes"].values()) for b in pe["bands"] if b["band"] != "2:1")
    amp_max = max(b["amp_a"]["max"] for b in pe["bands"])
    my = max(b["megno_mean_y"]["max"] for b in pe["bands"])
    label = "pointwise-unsuitable" if n_sens > 0.01 * n_a6 else "pointwise-suitable"
    r6.append(f"t={pe['epoch']['periods']}: {n_sens}/{n_a6} A6 tracers pointwise-sensitive -> {label}; max amp_a {amp_max:.1f}; max <Y> {my:.2f}")
ftle = sorted(r["radau-eps1e-9+tangent"]["ftle"] for r in C["tracers_final_epoch"])
r6.append(f"FTLE at 8000.29: median {ftle[len(ftle) // 2]:.2e}, max {ftle[-1]:.2e} per time unit")
rec("R6 (reported)", True, "; ".join(r6))

# ---------------- failure-handling checks
costs = {c["method"]: c for c in C["costs"]}
chk = []
for m, c in costs.items():
    if "steps" in c:
        frac = c["rejected"] / c["steps"]
        chk.append(f"{m}: steps {c['steps']}, rejected {c['rejected']} ({frac:.3%}), extra counter {c['extra_counter']}")
nonfinite = [r["slot"] for r in C["tracers_final_epoch"] if any(
    not (isinstance(v.get("a"), float) and v["a"] == v["a"]) for k, v in r.items() if isinstance(v, dict))]
chk.append(f"non-finite final states: {len(nonfinite)}")
rec("failure-handling (reported)", True, "; ".join(chk))

out = {"tests": res}
json.dump(out, open("evaluation.json", "w", encoding="utf8"), indent=1)
lines = ["# Evaluation of the frozen tests (generated by evaluate.py)\n", "| Test | Result | Detail |", "|---|---|---|"]
for r in res:
    gated = not ("report" in r["id"] or r["id"] == "regular-set")
    status = ("PASS" if r["pass"] else "FAIL") if gated else "reported"
    lines.append(f"| {r['id']} | {status} | {r['detail'].replace('|', '/')} |")
open("evaluation.md", "w", encoding="utf8").write("\n".join(lines) + "\n")
for r in res:
    gated = not ("report" in r["id"] or r["id"] == "regular-set")
    print(r["id"], ("PASS" if r["pass"] else "FAIL") if gated else "reported")
