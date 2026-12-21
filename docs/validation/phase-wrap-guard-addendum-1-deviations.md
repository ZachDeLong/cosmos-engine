# EXP-050 addendum 1: deviation log

[Addendum 1](phase-wrap-guard-addendum-1.md) was registered at `3c6a957` and run at `e00141e` (`run/addendum1-e00141edb575-20261220-185832`, 53 GPU-min).

## A1 — the hide-flag scan had an invalid control (harness failure, production exclusion)

**What happened.** The addendum requires that the validation viewer *contain* `--validation-hide-limit-notice`. The scan searched both executables for the whole string and found it in neither, so its control did not fire. Under protocol §5 that is a harness failure, and the production-exclusion stage has **no result** from that run. The stage's other parts passed with their controls firing: the inverted feature probes and the original three-marker scan.

**Cause.** The flag is only ever compared, never printed. The compiler turns such a comparison into 16-byte constants, so the text is not stored whole. The same is true of the shipped `--screenshot`, which a whole-string search does not find either. This is a fault in the scan, not in the exclusion.

**Diagnosis, before the rerun.**
- The flag's first 16 and last 16 bytes are both in the validation viewer, and neither is in the release viewer.
- Given the flag, the release viewer exits with `unknown argument --validation-hide-limit-notice`. The validation viewer accepts it.

**Fix.** `scan` now requires both of these, each with a control:
- **Bytes:** neither 16-byte piece is in the release viewer; both are in the validation viewer.
- **Behaviour:** the release viewer refuses the flag as unknown. The validation viewer, given the flag and then `--bogus`, refuses only `--bogus`.

**Rerun, once.** The whole production-exclusion stage: feature probes, binary scan and flag scan, through `scripts/exp050-addendum1-exclusion.ps1`. It uses the run's own binaries, verified against its `binaries.json`, with nothing rebuilt and no GPU stage. The first result is kept in the run directory as `exclusion-first/`. No other stage is repeated and no criterion changes.

## A2 — clarifications, not changes to a criterion

- **Comparator viewer.** P2 used run 1's comparator viewer, verified by SHA-256 in the carry gate, instead of rebuilding it.
- **More images are inspected than required.** Complete G2 takes its own two default-window screenshots. V1 and V2 cover these as well as the 12 registered captures, 14 in all.
