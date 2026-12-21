"""EXP-050 criteria, classification and decision.

Implements docs/validation/phase-wrap-guard-protocol.md (registered 5c70e0f)
with the pre-run deviations in docs/validation/phase-wrap-guard-deviations.md.
Reads one run directory written by scripts/exp050-run.ps1 and writes
check.json and check.md beside it. Deterministic: no thresholds other than
the registered ones, no retries. The B1/B3 records, P1 and P2 evaluation is
EXP-049's (scripts/exp049_check.py at 0f620af), unchanged.

    python -I scripts/exp050_check.py --run DIR [--base DIR]
    python -I scripts/exp050_check.py --run DIR --p2-escalation
"""

import argparse
import json
import os
import re
import statistics
import sys

L = (1 << 32) - 2
LIM = 100003
SCALES = ("10000", "1000000")
SPEEDS = ("300", "100")
MODES = ("incumbent", "A2", "D", "F", "qualified")


def load(path):
    with open(path, encoding="utf-8-sig") as f:
        return json.load(f)


def read_bytes(path):
    with open(path, "rb") as f:
        return f.read()


def text(path):
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            return f.read()
    except FileNotFoundError:
        return None


# ------------------------------------------------ B1/B3, P1, P2 (EXP-049)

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


# --------------------------------------------------------------------- K

def check_k(at, harness):
    k1 = load(at("k", "k1.json"))
    k1kn = load(at("k", "k1-kn.json"))
    k2 = load(at("k", "k2.json"))
    k2kn = load(at("k", "k2-kn.json"))
    cand = load(at("k", "k2_candidate.json"))
    cmpr = load(at("k", "k2_comparator.json"))
    ref = load(at("k", "k2_refusal.json"))
    out = {}
    out["K1"] = {"pass": k1["identical"] and k1["production_limit_is_constant"],
                 "cube_items": k1["cube_items"], "differing": k1["differing_items"],
                 "missing": k1["missing_items"], "added": k1["added_items"],
                 "host_files": k1["files"], "production_limit_is_constant": k1["production_limit_is_constant"]}
    sched_equal = (cand["phases"] == cmpr["phases"] and cand["schedule_dispatches"] == cmpr["schedule_dispatches"]
                   and cand["schedule_step"] == cmpr["schedule_step"] and cand["schedule_dispatches"] > 0
                   and all(p["dispatches"] > 0 for p in cand["phases"]))
    if not k2["complete"]:
        harness.append("K2 shader capture incomplete or empty: %s" % k2)
    out["K2"] = {"pass": k2["identical"] and sched_equal, "kernels": k2["kernels"], "names": k2["names"],
                 "complete": k2["complete"], "differing_source": k2["differing_source"],
                 "only_in_candidate": k2["only_in_a"], "only_in_comparator": k2["only_in_b"],
                 "matched_schedule": sched_equal, "schedule_dispatches": cand["schedule_dispatches"],
                 "schedule_checksum_equal": cand["checksum"] == cmpr["checksum"]}
    lb = ref.get("log_bytes_before_and_after_refusals") or [None, None]
    out["K2_refusal"] = {
        "pass": (bool(ref["refusals"]) and all(r["refused"] for r in ref["refusals"])
                 and ref["dispatches_added_by_refusals"] == 0 and ref["state_unchanged_by_refusals"] is True
                 and lb[0] is not None and lb[0] == lb[1]),
        "refusals": ref["refusals"], "dispatches_added": ref["dispatches_added_by_refusals"],
        "log_bytes_before_after": lb, "state_unchanged": ref["state_unchanged_by_refusals"]}
    kn_fires = ((not k1kn["identical"]) and any(d.endswith("::wh_polar") for d in k1kn["differing_items"])
                and (not k2kn["identical"]) and any("WhPolar" in d and "Replay" not in d for d in k2kn["differing_source"]))
    out["KN"] = {"fires": kn_fires, "k1_differing": k1kn["differing_items"], "k2_differing": k2kn["differing_source"]}
    if not kn_fires:
        harness.append("KN negative control did not fire")
    return out


# -------------------------------------------------------------------- G1

def check_g1(steps, at, harness):
    def cases(name):
        return {(c["start"], c["steps"]): c for c in load(at("g1", name))["cases"]}
    c, z = cases("gn-candidate.json"), cases("gn-comparator.json")
    want_ok = [(L - 2, 2)]
    want_refused = [(L - 2, 3), (L - 2, 4), (L, 1)]
    cand_ok = (all(c[k]["executed"] for k in want_ok)
               and all(not c[k]["executed"] and c[k]["dispatches_added"] == 0 and c[k]["step_after"] == k[0]
                       for k in want_refused))
    gn_fires = z[(L - 2, 3)]["executed"] and z[(L - 2, 3)]["dispatches_added"] > 0
    if not gn_fires:
        harness.append("GN negative control did not fire (the comparator refused)")
    return {"pass": steps.get("g1_core") == 0 and steps.get("g1_gpu") == 0 and cand_ok,
            "core_tests": steps.get("g1_core"), "gpu_tests": steps.get("g1_gpu"),
            "gn_candidate_refuses_exactly": cand_ok, "GN": {"fires": gn_fires, "comparator": list(z.values())}}


# -------------------------------------------------------------------- G2

def check_g2(steps, at, logdir):
    def log(name):
        return text(os.path.join(logdir, name + ".log")) or ""
    digest_re = re.compile(r"final state digest (0x[0-9a-f]+) at tick (\d+)")
    items = {str(i): [] for i in range(1, 7)}
    live = {}
    for n in SCALES:
        for sp in SPEEDS:
            name = "g2_%s_live%s" % (n, sp)
            t = log(name)
            m = digest_re.search(t)
            rep_path = at("g2", "report-%s-%s.json" % (n, sp))
            rep = load(rep_path) if os.path.exists(rep_path) else {}
            shot = at("g2", "limit-%s.png" % n)
            shot_ok = (steps.get("g2_%s_screenshot" % n) == 0 and os.path.exists(shot)
                       and os.path.getsize(shot) > 0)
            ok = (steps.get(name) == 0 and m is not None and int(m.group(2)) == LIM
                  and ("limit: Simulation limit: tick %d" % LIM) in t
                  and ("limit reached: Some(%d); halted: None" % LIM) in t
                  and ("run ended at tick %d" % LIM) in t
                  and rep.get("tick") == LIM and rep.get("edited_epoch") is True
                  and str(rep.get("status", "")).startswith("Simulation limit")
                  and (sp != "300" or shot_ok))
            items["1"].append({"run": name, "pass": ok, "digest": m.group(1) if m else None,
                               "end_tick": int(m.group(2)) if m else None, "report_tick": rep.get("tick"),
                               "edit_at_limit": rep.get("edited_epoch"), "exit": steps.get(name)})
            if m:
                live[(n, sp)] = m.group(1)
            for mode in MODES + ("validation",):
                rn = "g2_%s_%s_reopen_%s" % (n, sp, mode)
                rt = log(rn)
                rm = digest_re.search(rt)
                okr = (steps.get(rn) == 0 and rm is not None and int(rm.group(2)) == LIM
                       and live.get((n, sp)) == rm.group(1) and ("replay finished at tick %d" % LIM) in rt)
                items["2"].append({"run": rn, "pass": okr, "digest": rm.group(1) if rm else None,
                                   "live": live.get((n, sp)), "exit": steps.get(rn)})
        s = "g2_%s_seeks" % n
        st = log(s)
        land = re.findall(r"seek to tick (\d+) landed at (\d+)", st)
        landed = {int(a): int(b) for a, b in land}
        oks = (steps.get(s) == 0 and landed.get(LIM) == LIM and landed.get(0) == 0
               and 0 < landed.get(50000, -1) <= 50000)
        items["3"].append({"run": s, "pass": oks, "landings": land, "exit": steps.get(s)})
        c = "g2_%s_cancel" % n
        ct = log(c)
        okc = steps.get(c) == 0 and "cancelled at" in ct and ("landed at %d" % LIM) in ct
        items["3"].append({"run": c, "pass": okc, "cancelled": re.findall(r"cancelled at (\d+)", ct),
                           "exit": steps.get(c)})
        cm = "g2_%s_compare" % n
        cmt = log(cm)
        twins = re.findall(r"(control|unedited) digest (0x[0-9a-f]+) at tick (\d+)", cmt)
        okm = (steps.get(cm) == 0 and len(twins) == 2 and all(int(t[2]) == LIM for t in twins)
               and "lockstep lost" not in cmt and "comparison error" not in cmt)
        items["4"].append({"run": cm, "pass": okm, "twins": twins, "exit": steps.get(cm)})
        u = "g2_%s_unrecorded" % n
        ut = log(u)
        oku = (("limit: Simulation limit: tick %d" % LIM) in ut and "It is not recorded" in ut
               and ("run ended at tick %d" % LIM) in ut and ("limit reached: Some(%d); halted: None" % LIM) in ut
               and "save failed" in ut and "not recorded" in ut)
        items["5"].append({"run": u, "pass": oku, "exit": steps.get(u),
                           "save_refused": "save failed" in ut})
        for kind in ("g2rec", "m3"):
            ov, orl = "g2_%s_overlong_%s_validation" % (n, kind), "g2_%s_overlong_%s_release" % (n, kind)
            ovt = log(ov)
            oko = (steps.get(ov) not in (None, 0) and "simulation limit" in ovt and steps.get(orl) == 0)
            items["6"].append({"run": [ov, orl], "pass": oko, "exits": [steps.get(ov), steps.get(orl)]})
    sv_path = at("g2", "seek-verify.json")
    sv = load(sv_path) if os.path.exists(sv_path) else {"pass": False, "runs": []}
    items["2"].append({"run": "g2_seek_verify", "pass": bool(sv.get("pass")) and steps.get("g2_seek_verify") == 0
                       and len(sv.get("runs", [])) == 4})
    res = {k: {"pass": bool(v) and all(x["pass"] for x in v), "cases": v} for k, v in items.items()}
    return res


# --------------------------------------------------------------- decide

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--run", required=True)
    ap.add_argument("--base")
    ap.add_argument("--p2-escalation", action="store_true")
    a = ap.parse_args()
    run, base = a.run, a.base
    if not base and os.path.exists(os.path.join(run, "rerun.json")):
        raise SystemExit("this run is a rerun: pass --base")

    def at(*rel):
        p = os.path.join(run, *rel)
        if base and not os.path.exists(p):
            return os.path.join(base, *rel)
        return p

    if a.p2_escalation:
        rows = p2_eval(at("p2"))
        print(" ".join(r["cell"].replace(" ", ":") for r in rows if r["escalate"]))
        return 0
    harness = []
    steps = dict(load(os.path.join(base, "steps.json"))) if base else {}
    steps.update(load(os.path.join(run, "steps.json")))
    out = {"schema": "exp050-check/v1", "run": run, "base": base, "steps": steps}
    tool = ("build_", "comparator_", "kn_", "k1", "k2_", "gn_", "records_", "p1_", "p2_", "binary_scan")
    for k, v in steps.items():
        if isinstance(v, int) and v != 0 and k.startswith(tool) and k != "k1_kn":
            harness.append("step %s exited %d" % (k, v))
    if steps.get("k1_kn") not in (0, None):
        harness.append("step k1_kn exited %s" % steps.get("k1_kn"))

    # Production exclusion (3.3).
    scan = load(at("binary-scan.json"))
    probes = load(at("feature-probes.json"))
    if steps.get("feature_probe_control") != 0 or not scan["control_fires"]:
        harness.append("production-exclusion probe control did not fire")
    out["exclusion"] = {"pass": steps.get("feature_exclusion") == 0 and scan["release_clean"],
                        "feature_probes": probes, "binary_scan": scan}

    out.update(check_k(at, harness))
    out["G1"] = check_g1(steps, at, harness)
    g2 = check_g2(steps, at, os.path.join(run, "logs"))
    out["G2"] = {"pass": all(v["pass"] for v in g2.values()), "items": g2}

    rec, h = check_records(at("records", "fixed"), at("records", "frozen"))
    harness += h
    out["B1_records"] = rec
    out["B1"] = {"pass": rec["B1_pass"]}
    acc = load(at("b2", "accuracy", "accuracy.json"))
    b2_ref = load(os.path.join("research", "archive", "EXP-044", "accuracy.json"))
    out["B2"] = {"pass": acc.get("gates") == b2_ref.get("gates") and acc.get("scales") == b2_ref.get("scales")}
    rows = p2_eval(at("p2"))
    stress_replays = []
    pd = at("p2")
    for build in ("fixed",):
        bdir = os.path.join(pd, build)
        for sub in sorted(os.listdir(bdir)) if os.path.isdir(bdir) else []:
            rj = os.path.join(bdir, sub, "results.json")
            if os.path.exists(rj):
                for tr in load(rj)["trials"]:
                    if str(tr.get("workload", "")).startswith("stress"):
                        stress_replays.append(tr.get("replay_digest_match"))
    out["B3"] = {"pass": rec["B3_pass"] and bool(stress_replays) and all(x is True for x in stress_replays),
                 "records_runs": len(rec["runs"]), "p2_stress_replays": stress_replays}
    v = load(at("b4", "verify.json"))
    out["B4"] = {"pass": v["pass"] and steps.get("b4_replay_modes") == 0 and steps.get("b4_core") == 0,
                 "runs": len(v["runs"]), "captures": sum(x["candidate_captures"] for x in v["runs"]),
                 "mismatches": sum(len(x["mismatches"]) for x in v["runs"])}
    out["P1"], h = p1_eval(at("p1"))
    harness += h
    out["P2"] = {"pass": not any(r["escalate"] for r in rows), "cells": rows,
                 "escalated": load(at("p2", "escalated.json")) if os.path.exists(at("p2", "escalated.json")) else []}

    kernel = not (out["K1"]["pass"] and out["K2"]["pass"] and out["K2_refusal"]["pass"])
    divergence = not (out["B1"]["pass"] and out["B2"]["pass"])
    replay = not (out["B3"]["pass"] and out["B4"]["pass"] and g2["2"]["pass"] and g2["3"]["pass"] and g2["4"]["pass"])
    guard = not (out["G1"]["pass"] and g2["1"]["pass"] and g2["5"]["pass"] and g2["6"]["pass"] and out["exclusion"]["pass"])
    perf = not (out["P1"]["pass"] and out["P2"]["pass"])
    out["harness_failures"] = harness
    out["classes"] = {"kernel_change": kernel, "divergence": divergence, "replay_failure": replay,
                      "guard_failure": guard, "harness_failure": bool(harness), "performance_regression": perf}
    if harness:
        d = "No result for the affected stage(s): harness failure (protocol section 5)."
    elif kernel:
        d = "Stop: a kernel changed; the candidate is not W-H."
    elif divergence or replay:
        d = "Stop and report: shipped behaviour is implicated."
    elif guard:
        d = "Not adopted as is: guard failure; a corrected guard needs a dated addendum."
    elif perf:
        d = "Not adopted as is: performance regression in host code; investigate under a new addendum."
    else:
        d = "All of K, G, B and P pass: ADR-035 is drafted as proposed (W-H mitigates EXP-048); acceptance needs review."
    out["decision"] = d
    with open(os.path.join(run, "check.json"), "w", encoding="utf-8") as f:
        json.dump(out, f, indent=1)
    where = "Run `%s`." % run if not base else "Run `%s`, base `%s`." % (run, base)
    lines = ["# EXP-050 check", "", where, "", "**Decision:** " + d, "", "| Criterion | Pass |", "|---|---|"]
    for k in ("exclusion", "K1", "K2", "K2_refusal", "G1", "G2", "B1", "B2", "B3", "B4", "P1", "P2"):
        lines.append("| %s | %s |" % (k, "pass" if out[k]["pass"] else "FAIL"))
    lines += ["", "G2 items: " + ", ".join("%s %s" % (k, "pass" if v["pass"] else "FAIL") for k, v in g2.items()),
              "", "Negative controls: KN %s, GN %s, probe control %s" % (
                  "fires" if out["KN"]["fires"] else "DID NOT FIRE",
                  "fires" if out["G1"]["GN"]["fires"] else "DID NOT FIRE",
                  "fires" if (steps.get("feature_probe_control") == 0 and scan["control_fires"]) else "DID NOT FIRE"),
              "", "Harness failures: %s" % (harness or "none")]
    with open(os.path.join(run, "check.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    print("\n".join(lines).encode("ascii", "replace").decode())
    return 0


if __name__ == "__main__":
    sys.exit(main())
