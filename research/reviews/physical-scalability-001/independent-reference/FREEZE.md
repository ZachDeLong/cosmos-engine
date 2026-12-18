# Freeze record

The [protocol](PROTOCOL.md) and the code that will execute it were frozen at **2026-12-18T11:37:31Z**. Repository HEAD at that time was `56f28dd43f427ff9d6b07615a49945ae0ccb279a`. The files are uncommitted. The hashes below are SHA-256 of the working-tree bytes (LF line endings as written).

```
3d690fa97aa48ac32b9985258540bc6b5b9cb4110dfbeeafe76c6560e4ccccb2  PROTOCOL.md
edcb5dc66859dd0f618a691ef60c04d231840e00d5064ef2aae8e7057b60f3bd  Cargo.toml
f744d9594cde30ce504b32315a1f844d91801e85032db7fa812efb0c7189821a  Cargo.lock
caafbabd6d9f826eb9c14a1fcf2556753900e1ad77d1e7d52a08d8d2412e2cc1  src/gbs.rs
f315af7a43fc94809aef8cdc18ab7e17c455b565d3022167bd0f60130f81da37  src/integrate.rs
b819d77e7501e96c124f58f06e2c2159a12eae0d83314f39e68158fb58279721  src/lane.rs
81de5deff17ada3540851851df20308effe7f9d4e9143a07520558fb6899308b  src/main.rs
48895b79cd3fef907f94bb1d060ec56fc7296cb3ceb0592adcfe578cc481e520  src/orbit.rs
93ccec8d764cdb16166fe6cbeb3e0085da693e8a434bb31f75ec1e4a4ab4ca1f  src/problem.rs
b99d5f4c86a2727350d07690650395530ae880cc82047cbc2ec210fded44c357  src/radau.rs
0294cd403956390dca87a04926a756b1d47b1045dfe46733857cb5aced393a8a  src/report.rs
```

**Before the confirmatory run:**

1. Commit these files unchanged. This makes the pre-registration verifiable from Git, as the research README requires.
2. Check the hashes with `sha256sum -c` against this list. Git may convert line endings on Windows checkouts; if it does, compare with `git diff` against the commit instead.
3. List any edit made after this freeze as a deviation in the results, with its reason.

**Pilot outputs.** The pilot outputs in `runs/` were produced before the freeze, from the same `compare` and `setup-check` code. They are exploratory ([PILOT.md](PILOT.md)). Only one source change was made between the pilot and the freeze: the default `--refs` of `verify`, which the pilot command overrode explicitly.
