# Lane-depth trust study (EXP-046)

[Protocol](../../../docs/validation/lane-depth-protocol.md) · [Catalog entry](../../CATALOG.md#exp-046)

This directory holds the study's independent reference and its exploratory pilot. The main analysis is in the main workspace:
- `cosmos_reference::lane_depth` defines the metrics, the snapshot format and the bootstrap.
- `cosmos-bench lane-depth` runs the CPU simulations and the evaluator.

## reference/

A standalone workspace, like the EXP-035 one it reuses. It includes the frozen EXP-035 Gauss–Radau modules by path, unchanged; their hashes are in `../physical-scalability-001/independent-reference/FREEZE.md`, and `#[rustfmt::skip]` keeps formatting off them. New code adds three things:
- tracer selection in the lane windows;
- a three-body system for mass edits, with planet and moon integrated as point masses;
- snapshot output.

```sh
cargo build --release --offline
./target/release/lane-depth-reference verify --seed S --out DIR   # V-R1–V-R3
./target/release/lane-depth-reference suite --out DIR             # confirmatory reference runs
./target/release/lane-depth-reference run --config static-q1e-5 --seed S --nref N --out DIR
```

## pilot/

Exploratory pilot on the development seed 20261217, which the ring-lanes study used. It covered 100,000 tracers, the static moon at three masses, the 4×10⁻⁵ edit, a 25,000-tracer 64-step prefix and a massless control.
- **Scoring.** It is not scored, and the protocol lists every choice it informed.
- **Reports.** `report.md` is its evaluation with 100 bootstrap replicates. The reference sample was only two 320-tracer timing runs and had no `verify.json` beside it, so the report shows no reference comparisons.
- **Verification.** `verify.md` holds the reference checks (V-R1–V-R3) on the development seed.
- **Timing (Apple M2, 8 threads).**

| Run | Cost |
|---|---|
| CPU WH, 16 steps, 100,000 tracers to 2000.29 periods | 100–120 s |
| Gauss–Radau, static | 21 tracers/s |
| Gauss–Radau, three-body | 12 tracers/s |
