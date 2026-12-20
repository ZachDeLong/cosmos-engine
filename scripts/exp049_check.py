"""EXP-049 criteria, classification and decision.

Implements docs/validation/phase-wrap-fix-registration.md (sealed with the
proposal docs/validation/phase-wrap-fix-protocol.md). Reads one run
directory written by scripts/exp049-run.ps1 and writes check.json and
check.md beside it. Deterministic: no thresholds other than the registered
ones, no retries.

    python -I scripts/exp049_check.py --run DIR
    python -I scripts/exp049_check.py --run DIR --p2-escalation   # prints cells to escalate
"""

import argparse
import json
import os
import statistics
import struct
import sys

WRAP = 1 << 32
MAX_NEWTON = 16


def load(path):
    with open(path, encoding="utf-8-sig") as f:
        return json.load(f)


def read_bytes(path):
    with open(path, "rb") as f:
        return f.read()


# ------------------------------------------------------------------ raw

def split_raw(b, n):
    """state, pos, vel, diag, emin regions of a wrapcmp raw dump."""
    q = n * 16
    st, pos, vel = b[0:q], b[q:2 * q], b[2 * q:3 * q]
    diag = b[3 * q:3 * q + n * 32]
    emin = b[3 * q + n * 32:]
    assert len(emin) == n * 4, "raw dump size"
    return st, pos, vel, diag, emin


def counters012(diag, n):
    """Diagnostic words 0-2 (iteration sum, worst count, failures) per tracer."""
    out = bytearray()
    for i in range(n):
        out += diag[i * 32:i * 32 + 12]
    return bytes(out)


def tracers_changed(a, b, n):
    """Number of tracers whose state (4 words) differs between two dumps."""
    return sum(1 for i in range(n) if a[i * 16:(i + 1) * 16] != b[i * 16:(i + 1) * 16])


# ------------------------------------------------------------------- R1

def spec_key(spec):
    return (spec["n"], tag_of(spec), spec["s0"], sched_name(spec), spec["fault"], spec.get("radius_r0"))


def tag_of(spec):
    return {"eccentric": "ecc", "fixture": "fix"}[spec["pop"]] + "-" + spec["moon"]


def sched_name(spec):
    return spec["id"].split("-s%d-" % spec["s0"])[1].split("-n1skip")[0].split("-n4extra")[0]


def control_s0(s0):
    """Controls for a boundary offset (registration: same residue)."""
    r = s0 % WRAP
    if r == WRAP - 1:
        return [(1 << 30) - 1, (1 << 31) - 1]
    return [(1 << 30) - 8, (1 << 31) - 8]


BOUNDARY = {WRAP - 8, WRAP - 1, 2 * WRAP - 8}
CONTROLS = {(1 << 30) - 8, (1 << 31) - 8, (1 << 30) - 1, (1 << 31) - 1}


def r1_eval(rdir, label):
    """Per-build R1 tables: index runs and load the raw comparisons."""
    rep = load(os.path.join(rdir, "r1.json"))
    runs = {}
    for r in rep["runs"]:
        runs[spec_key(r["spec"])] = r
    return rep, runs


def raw_of(rdir, name, n):
    return split_raw(read_bytes(os.path.join(rdir, name)), n)


def check_r1(fixed_dir, frozen_dir, n2_path):
    res = {}
    harness = []
    _, F = r1_eval(fixed_dir, "fixed")
    _, Z = r1_eval(frozen_dir, "frozen")

    # --- R1a and its preconditions (fixed, eccentric population, moon off)
    r1a_fail, r1a_cmp, pre_fail = [], 0, []
    for key, run in F.items():
        n, tag, s0, sn, fault, rad = key
        if tag != "ecc-off" or fault != "none" or rad is not None or s0 not in BOUNDARY:
            continue
        ctl = F.get((n, tag, control_s0(s0)[0], sn, "none", None))
        if ctl is None:
            harness.append("R1a control missing for %s" % run["spec"]["id"])
            continue
        b0 = raw_of(fixed_dir, run["raw_s0"], n)
        c0 = raw_of(fixed_dir, ctl["raw_s0"], n)
        if b0[0] != c0[0]:
            pre_fail.append("initial state differs: %s" % run["spec"]["id"])
        for cap, ccap in zip(run["captures"], ctl["captures"]):
            if cap["raw"] is None or ccap["raw"] is None:
                continue
            b = raw_of(fixed_dir, cap["raw"], n)
            c = raw_of(fixed_dir, ccap["raw"], n)
            r1a_cmp += 1
            if b[0] != c[0] or counters012(b[3], n) != counters012(c[3], n):
                r1a_fail.append("%s after %d steps" % (run["spec"]["id"], cap["claimed"]))
    # Observability: single-step control, every tracer changes every step.
    for n in sorted({k[0] for k in F}):
        ctl = F.get((n, "ecc-off", (1 << 30) - 8, "ones16", "none", None))
        if ctl is None:
            pre_fail.append("observability control missing at N=%d" % n)
            continue
        prev = raw_of(fixed_dir, ctl["raw_s0"], n)[0]
        for cap in ctl["captures"]:
            cur = raw_of(fixed_dir, cap["raw"], n)[0]
            ch = tracers_changed(prev, cur, n)
            if ch != n:
                pre_fail.append("N=%d step %d: %d of %d tracers changed" % (n, cap["claimed"], ch, n))
            prev = cur
    res["R1a"] = {
        "pass": not r1a_fail and not pre_fail and r1a_cmp > 0,
        "comparisons": r1a_cmp,
        "failures": r1a_fail[:50],
        "precondition_failures": pre_fail[:50],
    }
    if pre_fail:
        harness.append("R1a preconditions failed")

    # --- R1b (moon on): boundary error <= 10x controls' max, per capture
    def r1b(runs, label):
        fails, n_checked, worst = [], 0, 0.0
        for key, run in runs.items():
            n, tag, s0, sn, fault, rad = key
            if tag not in ("fix-nominal", "fix-heavy") or fault != "none" or rad is not None or s0 not in BOUNDARY:
                continue
            ctls = [runs.get((n, tag, c, sn, "none", None)) for c in control_s0(s0)]
            if any(c is None for c in ctls):
                fails.append("control missing for %s" % run["spec"]["id"])
                continue
            for i, cap in enumerate(run["captures"]):
                bp = 10 * max(c["captures"][i]["max_dpos"] for c in ctls)
                bv = 10 * max(c["captures"][i]["max_dvel"] for c in ctls)
                n_checked += 1
                worst = max(worst, cap["max_dpos"] / bp if bp > 0 else float("inf"))
                if not (cap["max_dpos"] <= bp and cap["max_dvel"] <= bv):
                    fails.append("%s after %d: |dr| %.3e > %.3e or |dv| %.3e > %.3e"
                                 % (run["spec"]["id"], cap["claimed"], cap["max_dpos"], bp, cap["max_dvel"], bv))
        return fails, n_checked, worst

    f, k, w = r1b(F, "fixed")
    res["R1b"] = {"pass": not f and k > 0, "checks": k, "worst_ratio_to_bound": w, "failures": f[:50]}

    # --- R1c counter-specific (moon on), and exact moon-off via R1a
    def r1c(runs):
        fails, k = [], 0
        for key, run in runs.items():
            n, tag, s0, sn, fault, rad = key
            if tag not in ("fix-nominal", "fix-heavy") or fault != "none" or s0 not in BOUNDARY:
                continue
            if not run["all_bound_at_s0"]:
                fails.append("%s: a tracer is unbound at S0 (min energy %.3e)"
                             % (run["spec"]["id"], run["min_specific_energy"]))
            for cap in run["captures"]:
                c, m = cap["counters"], cap["claimed"]
                k += 1
                bad = []
                if c["fails_max"] != 0:
                    bad.append("failures +%d" % c["fails_max"])
                if c["it_sum_min"] < m or c["it_sum_max"] > MAX_NEWTON * m:
                    bad.append("iterations +%d..%d for %d steps" % (c["it_sum_min"], c["it_sum_max"], m))
                if c["it_max_max"] > MAX_NEWTON:
                    bad.append("worst iteration count %d" % c["it_max_max"])
                if c["nonfinite"]:
                    bad.append("%d non-finite" % c["nonfinite"])
                if rad == 10.0:
                    if cap["max_moon_distance"] >= 10.0:
                        bad.append("radius not above the largest distance (%.3f)" % cap["max_moon_distance"])
                    if not (c["enc_min"] == c["enc_max"] == m):
                        bad.append("encounter steps +%d..%d for %d steps" % (c["enc_min"], c["enc_max"], m))
                if rad == 1e-9 and not (c["enc_min"] == c["enc_max"] == 0):
                    bad.append("encounter steps +%d..%d at 1e-9 r0" % (c["enc_min"], c["enc_max"]))
                if bad:
                    fails.append("%s after %d: %s" % (run["spec"]["id"], m, "; ".join(bad)))
        return fails, k

    f, k = r1c(F)
    res["R1c"] = {"pass": not f and k > 0 and res["R1a"]["pass"], "checks": k,
                  "moon_off_exact_via_R1a": res["R1a"]["pass"], "failures": f[:50]}

    # --- R1d split
    def r1d(runs):
        fails, k = [], 0
        for run in runs.values():
            if run["spec"]["fault"] != "none":
                continue
            for cap in run["captures"]:
                k += 1
                if cap["gpu_dispatches"] != len(cap["core_split"]):
                    fails.append("%s: %d dispatches, dispatches() %d"
                                 % (run["spec"]["id"], cap["gpu_dispatches"], len(cap["core_split"])))
        return fails, k

    f, k = r1d(F)
    res["R1d"] = {"pass": not f and k > 0, "checks": k, "failures": f[:50]}

    # --- Negative controls
    def r1a_detects(runs, rdir, key):
        n, tag, s0, sn, fault, rad = key
        run = runs[key]
        ctl = runs.get((n, tag, (1 << 30) - 8 if s0 % WRAP != WRAP - 1 else (1 << 30) - 1, sn, "none", None))
        a = raw_of(rdir, run["captures"][-1]["raw"], n) if run["captures"][-1]["raw"] else None
        c = raw_of(fixed_dir, ctl["captures"][-1]["raw"], n) if ctl and ctl["captures"][-1]["raw"] else None
        if a is None or c is None:
            return None
        return a[0] != c[0] or counters012(a[3], n) != counters012(c[3], n)

    def r1b_detects(runs, key):
        n, tag, s0, sn, fault, rad = key
        run = runs[key]
        ctls = [F.get((n, tag, c, sn, "none", None)) for c in control_s0(s0)]
        cap = run["captures"][-1]
        bp = 10 * max(c["captures"][-1]["max_dpos"] for c in ctls)
        bv = 10 * max(c["captures"][-1]["max_dvel"] for c in ctls)
        return cap["max_dpos"] > bp or cap["max_dvel"] > bv

    neg = {"N1": [], "N4": []}
    for key, run in F.items():
        n, tag, s0, sn, fault, rad = key
        if fault == "skip":
            if tag == "ecc-off":
                neg["N1"].append(("R1a", run["spec"]["id"], r1a_detects(F, fixed_dir, key)))
            if tag == "fix-heavy":
                neg["N1"].append(("R1b", run["spec"]["id"], r1b_detects(F, key)))
        if fault == "extra" and tag == "ecc-off":
            neg["N4"].append(("R1a", run["spec"]["id"], r1a_detects(F, fixed_dir, key)))
    # N3: the comparator build at the boundary.
    n3 = {"R1a": [], "R1b": [], "R1c": []}
    for key, run in Z.items():
        n, tag, s0, sn, fault, rad = key
        if fault != "none" or rad is not None or s0 not in BOUNDARY:
            continue
        if tag == "ecc-off":
            ctl = F.get((n, tag, control_s0(s0)[0], sn, "none", None))
            b = raw_of(frozen_dir, run["captures"][-1]["raw"], n)
            c = raw_of(fixed_dir, ctl["captures"][-1]["raw"], n)
            n3["R1a"].append((run["spec"]["id"], b[0] != c[0] or counters012(b[3], n) != counters012(c[3], n)))
        else:
            n3["R1b"].append((run["spec"]["id"], r1b_detects(Z, key)))
            c = run["captures"][-1]["counters"]
            m = run["captures"][-1]["claimed"]
            n3["R1c"].append((run["spec"]["id"], c["it_sum_min"] < m or c["fails_max"] != 0))
    # N2.
    n2 = load(n2_path)
    n2_rows = []
    for r in n2["runs"]:
        if not r["faulty"]:
            continue
        ok = [x for x in n2["runs"] if not x["faulty"] and x["schedule"] == r["schedule"]]
        bp = 10 * max(x["max_dpos"] for x in ok)
        bv = 10 * max(x["max_dvel"] for x in ok)
        n2_rows.append({"s0": r["s0"], "schedule_len": len(r["schedule"]),
                        "detected_by_R1b": r["max_dpos"] > bp or r["max_dvel"] > bv,
                        "max_dpos": r["max_dpos"], "bound": bp,
                        "R1c_descriptive": {"it_sum_delta": [r["it_sum_delta_min"], r["it_sum_delta_max"]],
                                             "fails_delta_max": r["fails_delta_max"]}})
    negs = {
        "N1": {"fires": bool(neg["N1"]) and all(d is True for _, _, d in neg["N1"]),
               "cases": [{"by": a, "run": b, "detected": d} for a, b, d in neg["N1"]]},
        "N2": {"fires": bool(n2_rows) and all(r["detected_by_R1b"] for r in n2_rows), "cases": n2_rows},
        "N3": {"fires": all(any(d for _, d in v) for v in n3.values()) and all(v for v in n3.values()),
               "by_criterion": {k: {"detected": sum(1 for _, d in v if d), "of": len(v)} for k, v in n3.items()}},
        "N4": {"fires": bool(neg["N4"]) and all(d is True for _, _, d in neg["N4"]),
               "cases": [{"by": a, "run": b, "detected": d} for a, b, d in neg["N4"]]},
    }
    for k, v in negs.items():
        if not v["fires"]:
            harness.append("negative control %s did not fire" % k)
    res["negative_controls"] = negs

    # --- B1 offset controls: fixed vs comparator, raw after every batch
    b1c = {"compared": 0, "differing": []}
    for key, run in F.items():
        n, tag, s0, sn, fault, rad = key
        if s0 not in CONTROLS:
            continue
        other = Z.get(key)
        if other is None:
            b1c["differing"].append("missing in comparator: %s" % run["spec"]["id"])
            continue
        names = [run["raw_s0"]] + [c["raw"] for c in run["captures"]]
        onames = [other["raw_s0"]] + [c["raw"] for c in other["captures"]]
        for a, b in zip(names, onames):
            if a is None or b is None:
                continue
            b1c["compared"] += 1
            if read_bytes(os.path.join(fixed_dir, a)) != read_bytes(os.path.join(frozen_dir, b)):
                b1c["differing"].append(a)
    res["B1_offset_controls"] = {"pass": not b1c["differing"] and b1c["compared"] > 0, **b1c}
    return res, harness


# ---------------------------------------------------------------- B1/B3

def check_records(fixed_dir, frozen_dir):
    out = {"runs": [], "checksum_frames": 0, "byte_compared_end_states": 0}
    fails, b3_fails, harness = [], [], []
    for fn in sorted(os.listdir(fixed_dir)):
        if not (fn.startswith("records-") and fn.endswith(".json")):
            continue
        F = load(os.path.join(fixed_dir, fn))
        Z = load(os.path.join(frozen_dir, fn))
        zr = {(r["record"], r["mode"]): r for r in Z["runs"]}
        for r in F["runs"]:
            z = zr.get((r["record"], r["mode"]))
            row = {"set": F["set"], "record": os.path.basename(r["record"]), "mode": r["mode"],
                   "tracers": r["tracers"], "frames": r["frames"]}
            if z is None:
                harness.append("comparator run missing: %s %s" % (r["record"], r["mode"]))
                continue
            a = read_bytes(os.path.join(fixed_dir, r["checksums"]))
            b = read_bytes(os.path.join(frozen_dir, z["checksums"]))
            row["checksums_equal"] = a == b
            row["checksum_frames"] = len(a) // 16
            out["checksum_frames"] += len(a) // 16
            row["first_mismatch_tick"] = r.get("first_mismatch_tick")
            if r["raw_end"] and z["raw_end"]:
                row["end_bytes_equal"] = (read_bytes(os.path.join(fixed_dir, r["raw_end"]))
                                          == read_bytes(os.path.join(frozen_dir, z["raw_end"])))
                out["byte_compared_end_states"] += 1
            else:
                row["end_bytes_equal"] = None
            if not row["checksums_equal"] or row["end_bytes_equal"] is False or row["first_mismatch_tick"]:
                fails.append(row)
            row["live_match"] = r["live_match"]
            row["frozen_live_match"] = z["live_match"]
            if r["live_match"] is None:
                # No live digest to judge against (D2): harness, not B3.
                harness.append("no live digest: %s %s %s" % (F["set"], row["record"], r["mode"]))
            elif r["live_match"] is not True:
                b3_fails.append(row)
            out["runs"].append(row)
    out["B1_pass"] = not fails and bool(out["runs"])
    out["B1_failures"] = fails
    out["B3_pass"] = not b3_fails and len(out["runs"]) == 60
    out["B3_failures"] = b3_fails
    return out, harness


# ------------------------------------------------------------------- P

def p1_eval(pdir):
    cells, harness = {}, []
    for fn in sorted(os.listdir(pdir)):
        if not fn.endswith(".json"):
            continue
        build = "fixed" if fn.startswith("fixed") else "frozen"
        doc = load(os.path.join(pdir, fn))
        if "slope" not in doc.get("method", ""):
            harness.append("P1 file %s does not use the D3 slope method" % fn)
        for c in doc["cells"]:
            if any(x <= 0 for x in c["device_ms"]):
                harness.append("P1 nonpositive per-dispatch time: %s %s" % (fn, c["cell"]))
            cells.setdefault(c["cell"], {"fixed": [], "frozen": []})[build] += c["device_ms"]
    rows = []
    for name, v in cells.items():
        mf, mz = statistics.median(v["fixed"]), statistics.median(v["frozen"])
        rows.append({"cell": name, "fixed_median_ms": mf, "frozen_median_ms": mz, "ratio": mf / mz,
                     "repeats": [len(v["fixed"]), len(v["frozen"])], "pass": mf / mz <= 1.02})
    return {"pass": bool(rows) and all(r["pass"] for r in rows)
            and all(r["repeats"] == [30, 30] for r in rows), "cells": rows,
            "method": "slope of profiled windows of 2 and 34 dispatches (D3)"}, harness


P2_CELLS = [("10000", "seek"), ("1000000", "live"), ("1000000", "stress300"),
            ("1000000", "seek-long"), ("1000000", "seek-compare2")]


def p2_trials(pdir):
    """Trials per (build, tracers, workload) from every qualify results.json."""
    t = {}
    for build in ("fixed", "frozen"):
        bdir = os.path.join(pdir, build)
        if not os.path.isdir(bdir):
            continue
        for sub in sorted(os.listdir(bdir)):
            rj = os.path.join(bdir, sub, "results.json")
            if not os.path.exists(rj):
                continue
            for tr in load(rj)["trials"]:
                t.setdefault((build, str(tr["tracers"]), tr["workload"]), []).append(tr)
    return t


def p2_eval(pdir):
    t = p2_trials(pdir)
    rows = []
    for n, w in P2_CELLS:
        F, Z = t.get(("fixed", n, w), []), t.get(("frozen", n, w), [])
        if not F or not Z:
            rows.append({"cell": "%s %s" % (n, w), "missing": True, "escalate": True})
            continue
        med = lambda xs, k: statistics.median([x[k] for x in xs if x.get(k) is not None])
        row = {"cell": "%s %s" % (n, w), "trials": [len(F), len(Z)],
               "p95": [med(F, "frame_ms_p95"), med(Z, "frame_ms_p95")]}
        cond = []
        if row["p95"][0] > row["p95"][1] * 1.05 + 0.1:
            cond.append("frame p95")
        if w.startswith("seek"):
            row["seek_rate"] = [med(F, "seek_rate_median"), med(Z, "seek_rate_median")]
            if row["seek_rate"][0] < row["seek_rate"][1] * 0.95:
                cond.append("seek rate")
        else:
            row["periods_per_s"] = [med(F, "moon_periods_per_s"), med(Z, "moon_periods_per_s")]
            if row["periods_per_s"][0] < row["periods_per_s"][1] * 0.99:
                cond.append("periods/s")
        zpass = {k for k in (Z[0].get("checks") or {}) if all((x.get("checks") or {}).get(k) for x in Z)}
        newly = sorted({k for x in F for k, ok in (x.get("checks") or {}).items() if not ok and k in zpass})
        if newly:
            cond.append("checks: " + ", ".join(newly))
        row["conditions"] = cond
        row["escalate"] = bool(cond)
        rows.append(row)
    return rows


# --------------------------------------------------------------- decide

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--run", required=True)
    ap.add_argument("--p2-escalation", action="store_true")
    ap.add_argument("--base", help="earlier run whose stages stand where this rerun has none (D1-D4)")
    a = ap.parse_args()
    run = a.run
    base = a.base
    if not base and os.path.exists(os.path.join(run, "rerun.json")):
        raise SystemExit("this run is a rerun: pass --base")

    def at(*rel):
        # A rerun's own output wins; otherwise the base run's.
        p = os.path.join(run, *rel)
        if base and not os.path.exists(p):
            return os.path.join(base, *rel)
        return p
    if a.p2_escalation:
        rows = p2_eval(os.path.join(run, "p2"))
        print(" ".join(r["cell"].replace(" ", ":") for r in rows if r["escalate"]))
        return 0
    harness = []
    out = {"schema": "exp049-check/v2", "run": run, "base": base}
    steps = dict(load(os.path.join(base, "steps.json"))) if base else {}
    if base:
        # Stages rerun here replace the base run's steps wholesale.
        rerun = load(os.path.join(run, "rerun.json"))["stages"]
        prefixes = {"G1": ("g1_", "feature_"), "B1B3": ("records_",), "P1": ("p1_",)}
        drop = tuple(p for st in rerun for p in prefixes[st])
        steps = {k: v for k, v in steps.items() if not k.startswith(drop)}
        out["rerun_stages"] = rerun
    steps.update(load(os.path.join(run, "steps.json")))
    out["steps"] = steps
    # Tool and build steps: a nonzero exit means a test could not run
    # (harness failure). Result-carrying steps (tests, verifiers, accuracy)
    # are judged by their criteria instead.
    tool = ("build_", "cmp_", "comparator_patch_check", "n2", "r1_", "r3ref", "records_", "p1_", "p2_",
            "feature_probe")
    for k, v in steps.items():
        if isinstance(v, int) and v != 0 and k.startswith(tool):
            harness.append("step %s exited %d" % (k, v))

    # G1
    if "feature_probe" not in steps:
        # The first run's probe could not match (D1): no G1 result from it.
        harness.append("feature isolation probe not validated (D1)")
    out["G1"] = {"pass": steps.get("g1_gpu") == 0 and steps.get("g1_core") == 0
                 and steps.get("feature_probe") == 0 and steps.get("feature_isolation") == 0}
    # R1, N, B1 controls
    r1, h = check_r1(at("r1", "fixed"), at("r1", "frozen"), at("n2.json"))
    out.update(r1)
    harness += h
    # R2
    r2 = load(at("r2.json"))
    out["R2"] = {"pass": r2["pass"], "cases": r2["cases"]}
    # R3
    r3 = []
    for fn in sorted(os.listdir(at("r3"))):
        if fn.endswith(".json"):
            v = load(at("r3", fn))
            r3.append({"file": fn, "offset": v.get("offset"), "candidates": v["candidates"], "pass": v["pass"],
                       "runs": len(v["runs"]), "captures": sum(x["candidate_captures"] for x in v["runs"]),
                       "cancels": sum(x["v2_cancels"] for x in v["runs"]),
                       "rewinds": sum(x["rewinds"] for x in v["runs"]),
                       "rebuilds": sum(x["rebuilds"] for x in v["runs"]),
                       "mismatches": sum(len(x["mismatches"]) for x in v["runs"])})
    ref = load(at("r3ref.json"))
    item6 = []
    for r in ref["runs"]:
        if r["control"]:
            continue
        d = (r["s0"] + 705) - WRAP
        ctls = [x for x in ref["runs"] if x["control"] and (x["s0"] + 705) % (1 << 30) == d % (1 << 30)]
        bp = 10 * max(x["max_dpos"] for x in ctls)
        bv = 10 * max(x["max_dvel"] for x in ctls)
        item6.append({"s0": r["s0"], "edit_at": r["s0"] + 705, "max_dpos": r["max_dpos"], "bound": bp,
                      "edits_mirrored": r["edits_mirrored"],
                      "pass": r["max_dpos"] <= bp and r["max_dvel"] <= bv and r["edits_mirrored"] > 0})
    out["R3"] = {"pass": len(r3) == 15 and all(x["pass"] for x in r3) and all(x["pass"] for x in item6)
                 and len(item6) == 3, "seek_verify": r3, "item6": item6}
    # B1 records, B3
    rec, h = check_records(at("records", "fixed"), at("records", "frozen"))
    harness += h
    out["B1_records"] = rec
    out["B1"] = {"pass": rec["B1_pass"] and out["B1_offset_controls"]["pass"]}
    out["B3"] = {"pass": rec["B3_pass"]}
    # B2
    acc = load(at("b2", "accuracy", "accuracy.json"))
    b2_ref = load(os.path.join("research", "archive", "EXP-044", "accuracy.json"))
    out["B2"] = {"pass": acc.get("gates") == b2_ref.get("gates") and acc.get("scales") == b2_ref.get("scales")}
    # B4
    v = load(at("b4", "verify.json"))
    out["B4"] = {"pass": v["pass"] and steps.get("b4_replay_modes") == 0 and steps.get("b4_core") == 0,
                 "runs": len(v["runs"]), "captures": sum(x["candidate_captures"] for x in v["runs"]),
                 "mismatches": sum(len(x["mismatches"]) for x in v["runs"])}
    # P1, P2
    out["P1"], h = p1_eval(at("p1"))
    harness += h
    rows = p2_eval(at("p2"))
    out["P2"] = {"pass": not any(r["escalate"] for r in rows), "cells": rows,
                 "escalated": load(at("p2", "escalated.json"))
                 if os.path.exists(at("p2", "escalated.json")) else []}

    # Classification (registration §3).
    physical_boundary = not (out["R1a"]["pass"] and out["R1b"]["pass"] and out["R1d"]["pass"]
                             and all(x["pass"] for x in item6))
    rec_phys = any(r for r in rec["B1_failures"])
    physical_outside = (not out["B1_offset_controls"]["pass"]) or rec_phys or not out["B2"]["pass"]
    diagnostic = not out["R2"]["pass"] or not out["R1c"]["pass"]
    replay = not (all(x["pass"] for x in r3) and len(r3) == 15) or not out["B3"]["pass"] or not out["B4"]["pass"]
    perf = not out["P1"]["pass"] or not out["P2"]["pass"]
    guards = not out["G1"]["pass"]
    out["harness_failures"] = harness
    out["classes"] = {"physical_divergence_at_boundary": physical_boundary,
                      "physical_divergence_outside_boundary": physical_outside,
                      "diagnostic_discrepancy": diagnostic, "replay_failure": replay,
                      "harness_failure": bool(harness), "performance_regression": perf,
                      "guard_failure": guards}
    if harness:
        d = "No result for the affected stage(s): harness failure (registration §3)."
    elif physical_outside:
        d = "Stop: the change alters ordinary physics outside the boundary. Not a defect fix."
    elif physical_boundary or guards:
        d = "Not adopted; EXP-048 stays open; W-H proposed instead."
    elif replay:
        d = "Not adopted: replay failure."
    elif diagnostic:
        d = "Not adopted as is: diagnostic discrepancy; a corrected encoding needs a new addendum."
    elif perf:
        d = "Correct but not cost-neutral: ADR-033 seek timing would need re-qualification; W-H meanwhile."
    else:
        d = "All of R, B, G and P pass: ADR-034 proposes adoption; EXP-048 closes as fixed (after review)."
    out["decision"] = d
    with open(os.path.join(run, "check.json"), "w", encoding="utf-8") as f:
        json.dump(out, f, indent=1)
    where = "Run `%s`." % run
    if base:
        where = "Run `%s`, base `%s`, rerun stages %s." % (run, base, ", ".join(out["rerun_stages"]))
    lines = ["# EXP-049 check", "", where, "", "**Decision:** " + d, "",
             "| Criterion | Pass |", "|---|---|"]
    for k in ("G1", "R1a", "R1b", "R1c", "R1d", "R2", "R3", "B1", "B2", "B3", "B4", "P1", "P2"):
        lines.append("| %s | %s |" % (k, "pass" if out[k]["pass"] else "FAIL"))
    lines += ["", "Negative controls: " + ", ".join("%s %s" % (k, "fires" if v["fires"] else "DID NOT FIRE")
                                                      for k, v in out["negative_controls"].items()),
              "", "Harness failures: %s" % (harness or "none")]
    with open(os.path.join(run, "check.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
