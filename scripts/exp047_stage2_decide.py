"""EXP-047 Stage 2 decision under the frozen rules.

    python -I scripts/exp047_stage2_decide.py --run target/exp-047/stage2/<run> --pin <F1>

Reads what scripts/qualify-4a.ps1 -Step confirm wrote: rc/results.json and
rc/accuracy/accuracy.json (release candidate, scored by the frozen analyzer),
verify/ (V1-V8), steps.json (exit codes) and control-*/results.json (the
same-day incumbent control, descriptive only). Writes decision.json and
decision.md into the run directory.

Rules (docs/validation/seek-performance-protocol.md, "Criteria fixed before
the run" and "Decision"; Amendment 2):
- A0: the gates and scales objects equal research/archive/EXP-044/accuracy.json.
- Release rule (Milestone 3, unchanged): full = A0 and every N, K (H and G)
  and T workload passes all trials at the scale; limited = A0 and all five
  N workloads.
- O1-O6 as registered. O5: C did not ship, so O5 reports the Stage 1
  evidence and the reason; seek-evict is gated by O5 only.
- Decision per scale. An O4 failure blocks any release change at every scale.

Refuses (exit 2) unless the run's analyzer output records a passing freeze
check for this pin. Exit 0 when a decision was written, whatever it is.
"""

import argparse
import json
import pathlib
import sys

SCALES = [10000, 100000, 1000000]
NORMAL = ["live", "playback", "compare1", "compare2", "edited"]
STRESS = ["stress100", "stress300"]
SEEK_FAMILY_O = ["seek", "seek-long", "seek-cold", "seek-compare2"]
SEEK_FAMILY_ALL = SEEK_FAMILY_O + ["seek-evict"]
NEW_SEEK_GATED = ["seek-long", "seek-cold", "seek-compare2"]
TRIALS = 5
K1_MS = 33.3
STALL_MS = 100.0
O6_TOL = 0.01
ROOT = pathlib.Path(__file__).resolve().parent.parent


def load(p):
    with open(p, encoding="utf-8") as f:
        return json.load(f)


def check(trial, prefix):
    """The analyzer check whose name starts with prefix (None if absent)."""
    for k, v in trial["checks"].items():
        if k.startswith(prefix):
            return v
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--run", required=True)
    ap.add_argument("--pin", required=True)
    # Exercising the script on development data only: skips the freeze
    # refusal and labels every output exploratory. The Stage 2 runner never
    # passes it.
    ap.add_argument("--exploratory", action="store_true")
    a = ap.parse_args()
    run = pathlib.Path(a.run)
    res = load(run / "rc" / "results.json")
    if a.exploratory:
        res["freeze_check"] = f"EXPLORATORY (not a confirmatory run; analyzer said {res.get('freeze_check')!r})"
    elif res.get("freeze_check") != f"pass: pin {a.pin}":
        print(f"refusing: rc/results.json freeze_check is {res.get('freeze_check')!r}", file=sys.stderr)
        return 2
    scoring = load(ROOT / "research/archive/EXP-047/config/scoring.json")
    th = scoring["thresholds"]
    assert th["K1_seek_frame_p95_ms"] == K1_MS and th["stall_ms"] == STALL_MS
    assert th["O6_upload_relative_tolerance"] == O6_TOL
    assert scoring["trials"]["per_workload_and_scale"] == TRIALS

    trials = res["trials"]
    by = {}
    for t in trials:
        by.setdefault((t["tracers"], t["workload"]), []).append(t)
    summaries = {(s["tracers"], s["workload"]): s for s in res["workloads"]}

    def wl_pass(n, w):
        s = summaries.get((n, w))
        return bool(s and s["pass_all"] and s["trials"] == TRIALS)

    out = {"schema": "exp047-stage2-decision/v1", "run": str(run), "pin": a.pin,
           "freeze_check": res["freeze_check"], "revision": res["revision"]}

    # A0.
    acc_path = run / "rc" / "accuracy" / "accuracy.json"
    base = load(ROOT / "research/archive/EXP-044/accuracy.json")
    if acc_path.exists():
        acc = load(acc_path)
        a0 = acc.get("gates") == base.get("gates") and acc.get("scales") == base.get("scales")
        a0_detail = "gates and scales identical" if a0 else "gates or scales differ from EXP-044"
    else:
        a0, a0_detail = False, "no accuracy output"
    out["A0"] = {"pass": a0, "detail": a0_detail}

    # V1-V8 at the release candidate.
    steps = load(run / "steps.json") if (run / "steps.json").exists() else {}
    v = {"replay_modes_exit": steps.get("v6_v8"), "core_tests_exit": steps.get("core"),
         "seek_verify_exit": steps.get("v1_v3")}
    vpath = run / "verify" / "verify.json"
    if vpath.exists():
        vj = load(vpath)
        runs = vj.get("runs", [])
        prim = [r for r in runs if r["run"] == "primary"]
        v.update({"runs": len(runs), "runs_passing": sum(r["pass"] for r in runs),
                  "primary_v3_live_match": sum(r.get("v3_live_match") is True for r in prim),
                  "primaries": len(prim), "captures": sum(r["candidate_captures"] for r in runs),
                  "cancels": sum(r.get("v2_cancels", 0) for r in runs)})
        v_pass = (vj.get("pass") is True and len(runs) == 18 and v["runs_passing"] == 18
                  and v["primary_v3_live_match"] == len(prim) == 6)
    else:
        v_pass = False
    v_pass = v_pass and v["replay_modes_exit"] == 0 and v["core_tests_exit"] == 0 and v["seek_verify_exit"] == 0
    v["pass"] = v_pass
    out["V"] = v

    # Historical release rule per scale.
    hist = {}
    for n in SCALES:
        normal = all(wl_pass(n, w) for w in NORMAL)
        seek = wl_pass(n, "seek")
        stress = all(wl_pass(n, w) for w in STRESS)
        hist[n] = {"normal": normal, "seek_k_h_and_g": seek, "stress": stress,
                   "limited_release": a0 and normal, "full_release": a0 and normal and seek and stress}
    out["milestone3_rule"] = hist

    # O criteria.
    def ts(n, ws):
        return [t for w in ws for t in by.get((n, w), [])]

    o = {}
    for n in SCALES:
        row = {}
        fam_o = ts(n, SEEK_FAMILY_O)
        fam_all = ts(n, SEEK_FAMILY_ALL)
        complete = all(len(by.get((n, w), [])) == TRIALS for w in SEEK_FAMILY_ALL)
        # O1: 10k fixed overhead.
        if n == 10000:
            fails = [f"{t['workload']} trial {t['trial']}" for t in fam_o
                     if not (check(t, "K1 seek-frame") and check(t, "K1 (G)"))]
            row["O1"] = {"pass": complete and not fails, "failures": fails}
        # O2: 1M throughput.
        if n == 1000000:
            fails = [f"{t['workload']} trial {t['trial']}: {t['seek_rate_median']}" for t in fam_o
                     if not check(t, "K2")]
            row["O2"] = {"pass": complete and not fails, "failures": fails}
        # O3: stalls.
        over = [f"{t['workload']} trial {t['trial']}: H {t['seek_attribution']['h']['over_100ms']}, G {t['seek_attribution']['g']['over_100ms']}"
                for t in fam_all if t["seek_attribution"] is None
                or t["seek_attribution"]["h"]["over_100ms"] or t["seek_attribution"]["g"]["over_100ms"]]
        o3 = {"stall_failures": over}
        if n == 1000000:
            worst = [t["seek_attribution"]["rebuild_g"]["max"] for t in fam_all
                     if t["seek_attribution"] and t["seek_attribution"]["rebuild_g"]["max"] is not None]
            o3["worst_backward_seek_frame_g_ms"] = max(worst) if worst else None
            o3["pass"] = complete and not over and bool(worst) and max(worst) <= K1_MS
        else:
            o3["pass"] = complete and not over
        row["O3"] = o3
        # O4: exactness and cancellation (trial part; V and T4 below).
        k34 = [f"{t['workload']} trial {t['trial']}" for t in fam_all
               if not (check(t, "K3") and check(t, "K4"))]
        t4 = [t for w in STRESS for t in by.get((n, w), []) if t["trial"] == 1]
        t4_ok = len(t4) == 2 and all(check(t, "T4") for t in t4)
        row["O4"] = {"pass": complete and not k34 and t4_ok and v_pass, "k3_k4_failures": k34,
                     "t4": t4_ok, "v": v_pass}
        # O5: C did not ship.
        evict = by.get((n, "seek-evict"), [])
        row["O5"] = {"pass": True, "c_shipped": False,
                     "reason": "C was not selected in Stage 1 (rule 1 not evaluable when paired by target) and is not in the release candidate; Stage 1 evidence: docs/validation/seek-performance-stage1.md and research/archive/EXP-047/stage1/.",
                     "seek_evict_landing_mismatches": sum(t["landing_mismatches"] for t in evict),
                     "seek_evict_trials": len(evict)}
        # O6: upload counter.
        allt = [t for (m, _), v_ in by.items() if m == n for t in v_]
        wrapped = [f"{t['workload']} trial {t['trial']}" for t in allt if not t["upload_valid"]]
        model = [f"{t['workload']} trial {t['trial']}: {t['upload_analytic_rel_err']}" for t in fam_all
                 if t["upload_analytic_rel_err"] is None or t["upload_analytic_rel_err"] > O6_TOL]
        row["O6"] = {"pass": complete and not wrapped and not model, "wrapped_or_invalid": wrapped,
                     "outside_tolerance": model,
                     "max_rel_err": max((t["upload_analytic_rel_err"] or 0) for t in fam_all) if fam_all else None}
        row["new_seek_workloads"] = {w: wl_pass(n, w) for w in NEW_SEEK_GATED}
        o[n] = row
    out["objectives"] = o

    # Decision.
    o4_all = all(o[n]["O4"]["pass"] for n in SCALES)
    dec = {}
    for n in SCALES:
        h = hist[n]
        objs = [k for k in ("O1", "O2", "O3", "O4", "O5", "O6") if k in o[n]]
        failed_o = [k for k in objs if not o[n][k]["pass"]]
        failed_new = [w for w, ok in o[n]["new_seek_workloads"].items() if not ok]
        if not a0 or not v_pass or not o4_all:
            d = "No release change (A0, V or O4 failed); ADR-032 stands."
        elif h["full_release"] and not failed_o and not failed_new:
            d = "Fully qualified for Milestone 4A."
        elif h["full_release"]:
            d = "Full release under the unchanged Milestone 3 rule; Milestone 4A not fully qualified (limits: " + ", ".join(failed_o + failed_new) + ")."
        else:
            d = "Keeps its tier under the Milestone 3 rule (limited release: %s), with the measured limits." % ("yes" if h["limited_release"] else "no")
        dec[n] = {"decision": d, "failed_objectives": failed_o, "failed_new_seek_workloads": failed_new}
    out["decision"] = dec

    # Incumbent control (descriptive).
    ctrl = {}
    for name in ("archived", "confirmation"):
        p = run / f"control-{name}" / "results.json"
        if p.exists():
            cr = load(p)
            ctrl[name] = [{"tracers": s["tracers"], "workload": s["workload"], "trials": s["trials"],
                           "pass_all": s["pass_all"], "failed_checks": s["failed_checks"]}
                          for s in cr["workloads"]]
    out["incumbent_control"] = ctrl

    stem = "decision-exploratory" if a.exploratory else "decision"
    (run / f"{stem}.json").write_text(json.dumps(out, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    md = ["# EXP-047 Stage 2 decision", "", f"Run `{run}`, pin `{a.pin}`, {res['freeze_check']}.", "",
          f"- A0: {'pass' if a0 else 'FAIL'} ({a0_detail})",
          f"- V1-V8 at the release candidate: {'pass' if v_pass else 'FAIL'} ({v})", "",
          "| Tracers | M3 limited | M3 full | O1 | O2 | O3 | O4 | O5 | O6 | New seek workloads | Decision |",
          "|---|---|---|---|---|---|---|---|---|---|---|"]
    yn = lambda x: "pass" if x else "FAIL"
    for n in SCALES:
        r = o[n]
        cell = lambda k: yn(r[k]["pass"]) if k in r else "n/a"
        md.append(f"| {n} | {yn(hist[n]['limited_release'])} | {yn(hist[n]['full_release'])} | {cell('O1')} | {cell('O2')} | {cell('O3')} | {cell('O4')} | {cell('O5')} | {cell('O6')} | "
                  f"{', '.join(w + ' ' + yn(ok) for w, ok in r['new_seek_workloads'].items())} | {dec[n]['decision']} |")
    if a.exploratory:
        md.insert(1, "\n**EXPLORATORY: development data, not a Stage 2 result.**")
    (run / f"{stem}.md").write_text("\n".join(md) + "\n", encoding="utf-8")
    print("\n".join(md))
    return 0


if __name__ == "__main__":
    sys.exit(main())
