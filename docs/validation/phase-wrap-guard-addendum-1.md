# EXP-050 corrective addendum 1: a visible limit notification

**Status: registered 2026-12-20**, sealed in the commit that adds it, before any implementation or run. Codex accepted EXP-050's guard-failure classification and approved this addendum prospectively. It amends [the protocol](phase-wrap-guard-protocol.md) (registered `5c70e0f`) only where stated here.

## 1 · What it corrects, and what it does not change

EXP-050's registered run (`f246f06`, `research/archive/EXP-050/run1/`) failed G2 item 1: the limit message was scrolled out of view ([results](phase-wrap-guard-results.md)).

- **That verdict stands.** The results document, `run1/` with its `check.json` and `check.md`, the deviation log and the protocol are not edited. This addendum's outcome is reported separately, as run 2.
- **Scope.** Only the notification changes. There is no other HUD redesign, and no change to physics, kernels, the limit, the guards, the record format or the message in logs and exported reports.
- Thresholds, negative controls, failure classes and the GPU budget are those of the protocol.

## 2 · The notification

| Property | Requirement |
|---|---|
| Placement | Its own foreground layer, bottom centre, outside every panel and scroll area. It is drawn above the panels, and also when the HUD is hidden (H key). |
| Wrapping | Wrapped text of bounded width: at most 620 points, and never wider than the window minus margins. The telemetry panel no longer shows the long message, so it keeps its ordinary width. |
| Persistence | Shown on every frame from reaching the limit until the run is replaced (reset, or another file opened). It does not depend on the error line, so an edit, a failed save or a resume attempt does not remove it. |
| Neighbours | The bottom panels stay above it, as they already do for the timeline. The timeline exists only in replays, which never show the notice. |

**Text.** The title is *Simulation limit reached*. The body depends on the session:

- **Recorded:** *Step N is the last step this version supports. The run is paused and intact. Save it to keep it; open the saved file to rewind or seek. Reset simulation starts a new run.*
- **Unrecorded:** *Step N is the last step this version supports. The run is paused and intact, and you can still inspect it. It is not recorded, so it cannot be saved or rewound. Reset simulation starts a new run.*

These actions are the ones G2 verifies: save, reopen, seek and rewind for recorded runs, and refusal of save for unrecorded runs.

**Validation-only control.** `--validation-hide-limit-notice` suppresses the notice. It exists only behind the `validation` feature and is covered by the production-exclusion proof (§4).

## 3 · Stages

### Rerun in full

1. **Production exclusion.** The protocol's probes and scan. The release viewer must also lack `--validation-hide-limit-notice`, and the validation viewer must contain it.
2. **K1**, with its negative control (KN's source tree).
3. **G2, complete.** Items 1–6 with the protocol's commands, plus the visibility criterion V below. V replaces item 1's sentence "a screenshot shows the HUD message".
4. **P2, complete,** with the protocol's cells, repeats, load gate and escalation rules. B3's P2 part (the stress300 replays) is judged from these new trials.

### Carried forward, only if the carry gate passes

K2, K2-refusal, G1, GN, B1, B2, B3's record part, B4 and P1 are carried from run 1. **The gate** runs before the GPU is claimed. All of these must hold:
- `git diff f246f06..HEAD` changes nothing under `crates/` except `crates/cosmos-viewer/src/` and the new test file of §3's supplementary test, and changes no `Cargo.toml`, `Cargo.lock`, toolchain or `.cargo` file.
- These measurement files are unchanged: `scripts/exp050-run.ps1`, `exp050_check.py`, `exp050_kernels.py`, `exp047-native.psm1` and `qualify.ps1`.
- `cosmos-bench`, which made every carried measurement except the cargo tests, does not depend on `cosmos-viewer`, and its rebuilt release binary has run 1's SHA-256.
- The comparator commit, the Rust toolchain and the GPU adapter and driver are those of run 1.

If any part fails, nothing is carried and the run stops for review before using the GPU.

### Supplementary test: standalone D

A new test file, `crates/cosmos-gpu/tests/limit_skip_draw.rs`, places a ring near the real L and checks that skip-draw alone (no shared window, not fused) refuses:
- a group with a valid prefix that passes L;
- a group ending at 2³²;
- a group whose total overflows u64.

The state, `checksum_live` and every counter must be unchanged, and a group ending exactly at L must then run. It uses public APIs only and changes no production code. It closes the disclosed coverage gap and is reported as supplementary: it is not part of run 1's G1. A failure would be a guard failure.

## 4 · V: visibility

**Captures**, all from the validation viewer at stress300 with the reduced limit 100,003, taken at least 1,000 frames after the limit is reached. The window size is given with `--window`.

| Set | Runs |
|---|---|
| Required (8) | 1600×960 and 1280×720 × 10k and 1M × recorded and unrecorded (`--kernel baseline`) |
| Worst-case layout (2) | 10k, recorded, both sizes, with the inspection panel open and a moon edit applied at the limit |
| Hidden control (2) | 10k, recorded, both sizes, with `--validation-hide-limit-notice` |

**V1, automated pixel check.** It must accept the first 10 captures and reject both hidden controls and both of run 1's failed screenshots. In a PNG of exactly the requested size, it looks for the notice's solid fill colour and requires:
- a bounding box at least 400 px wide and 60 px high, lying at least 4 px inside the image on every side;
- fill colour over at least half of that box;
- at least three separate rows of light text inside the box.

If a hidden control or a run 1 screenshot is accepted, the check cannot be believed: harness failure.

**V2, visual inspection.** I open every archived capture, all 12, and record for each its SHA-256, what is visible, the notice's text as read from the image, and a verdict. A required or worst-case capture passes only if:
- the title and the whole body are readable, unclipped and not covered by another panel;
- the text matches the session type and names step 100,003;
- the telemetry panel is not widened by the message.

A hidden control passes only if no notice is visible.

**The check cannot report a pass without V2.** It reads `visual-inspection.json`, requires an entry whose SHA-256 matches each capture, and otherwise reports "pending visual inspection". V passes only if V1 and V2 both pass for every capture. If they disagree, V2 decides the product verdict and the disagreement is reported.

**V3, unit tests.** Headless layout tests at both sizes show that the notice lies on screen and wraps for both session types, that it is drawn with the HUD hidden, and that it is absent below the limit.

## 5 · Classification and decision

The classes are those of protocol §5. V, the supplementary test and the exclusion of the new flag count as guard criteria.

| Outcome | Consequence |
|---|---|
| Everything rerun passes and the gate held | The corrected guard meets every criterion of EXP-050. ADR-035 is drafted as *proposed*. EXP-048's record is not changed until review. Run 1's failed verdict stays on record. |
| V or another guard criterion fails | Not adopted. No further correction without another addendum. |
| Harness failure | No result for that stage. Logged deviation, fix, and one rerun of the whole stage; a second failure stops the experiment. |
| Any other failure | As in protocol §5 |

**Development captures** may be taken to settle the layout. They are disclosed and are never used as registered evidence.

## 6 · Budget

| Stage | GPU estimate |
|---|---|
| Supplementary test | 1 min |
| G2, complete | 14 min |
| V captures (12) | 5 min |
| P2, 3 rounds | 36 min |
| **Nominal** | **about 55 min** |
| With every P2 cell escalated | about 1 h 55 min |

**Ceiling.** The protocol's 3.5 h still applies in total: run 1 used 65.5 min, so 144.5 min remain. Agent time is about 2–3 h.

## 7 · Stop

After results, archiving (`research/archive/EXP-050/run2-addendum1/`) and reporting: no ADR acceptance, merge or push.
