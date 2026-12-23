# EXP-055 evidence

[Protocol](../../../docs/validation/near-moon-protocol.md) (registered at bc0e64c) and [results](../../../docs/validation/near-moon-results.md). One run on 22 December 2026, with the programs built at 18afa77. There was one deviation, in the REBOUND script.

| Path | Contents |
|---|---|
| `check.txt` | R1, R2, C1 and L1 to L4 on the RTX 5060 Ti: a line for each case and time |
| `amd/check.txt` | The same on the built-in AMD graphics (A) |
| `logs/fine.log` | The reference, 40 cases, and 10 again with half the step |
| `logs/outside-1.log`, `logs/outside-2.log` | REBOUND: two cases with the first version of the script, three with the changed one |
| `logs/card.log`, `logs/amd.log` | The runs on the two cards |
| `logs/exact.log`, `logs/large.log` | X1 and X2, and X3 |
| `logs/long.log` | Z |
| `logs/time.log`, `logs/top.log` | Frame times and top speed, not judged |
| `logs/check.log` | What the comparison printed: both tables |
| `files/` | The 31 run files of X1 to X3 |
| `programs-sha256.txt` | The study's program, the new viewer, the one before the change (bfacfe3) and v0.2.0's, both with the one line that keeps their window from taking the keyboard |
| `raw-sha256.txt` | Checksums of the raw states, which are 1.2 GB and not in Git |

`bash scripts/exp055.sh` with the parts in the protocol makes all of it again.
