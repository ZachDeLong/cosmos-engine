# Periodic-orbit and Floquet reconstruction

Final bounded study of reconstruction for [independent review 001](../README.md), following [region-split](../region-split/README.md). Standalone CPU f64 research code. No engine code, registry or GPU was touched.

Read in this order:

1. [RESULTS.md](RESULTS.md) — verdict against the pre-registered decision rule, the sealed scorecard, where the method breaks down, and the end-to-end economics (measured and modelled kept apart).
2. [PROTOCOL.md](PROTOCOL.md) — registered before any code (commit 3cb282f); gate, sealed cases, decision rule, predictions; amendments and the frozen configuration added before any sealed seed (commit 50db68e). Hashes in [FREEZE.txt](FREEZE.txt).
3. [DESIGN.md](DESIGN.md) — the method as built and the exploratory log, including every bug and abandoned step.

Outcome: the gate passed (12 % of tracers integrated directly against 30 %), the decision rule failed on all three counts, and the recommendation is to close reconstruction for the first engine milestone and keep this as research.

Reproduce:

```sh
cd proto && cargo build --release
./target/release/po-recon.exe selftest
./target/release/po-recon.exe bench          # unit costs
./target/release/po-recon.exe potest 1e-5    # cheap winding test, three models
cd .. && bash run_sealed.sh                  # sealed suite, about 2.5 hours on 8 threads
awk -f summarize.awk runs/P1.tsv             # scorecard for one case
awk -f edge.awk runs/f1-edge-po1.tsv         # gate edge measurement
awk -f econ.awk                              # modelled GPU frame cost and D2 thresholds
```

Layout: `proto/` Rust crate (`po.rs` is new: periodic orbits, variational equations, Floquet mode, tables; the rest is the region-split prototype with a model switch); `runs/` raw output (`f0`, `f1`, `g2`, `g3`, `t-*` tuning; `P*` sealed; `bench`, `cost`, `econ` costs). `proto/target/` is ignored.
