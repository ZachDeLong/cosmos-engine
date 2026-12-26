# known-asteroids.bin

**Orbits: Minor Planet Center (MPCORB), International Astronomical Union.** Please keep this credit and [KNOWN-ASTEROIDS.txt](../../../packaging/KNOWN-ASTEROIDS.txt) with the file.

**The file is not in this repo and not covered by its MIT licence.** The Minor Planet Center lets programs ship its orbit file if its header, the credit and the way to a newer copy go along: the header says so itself. [Its policy](https://www.minorplanetcenter.net/iau/WWWPolicy.html): "Data files are copyrighted entities and may be redistributed as long as the source for the data is clearly specified." Read on 23 December 2026.

- **Contents:** 1,462,378 asteroids as they are on 23 December 2026, 0 h TDB, in 14,809,373 bytes. The format is in [known.rs](../../cosmos-reference/src/known.rs).
- **SHA-256:** `d9a6012dc7598741749467059cc9ab86e16797d00e41410cdaae9673ac296974` known-asteroids.bin
- **Where the program looks:** beside itself, then in `target/data/mpc` of a folder above it, or where `COSMOS_ASTEROID_FILE` points. Without the file the belt is made up, and the screen says so.

## Making it again

1. Download [MPCORB.DAT.gz](https://www.minorplanetcenter.net/iau/MPCORB/MPCORB.DAT.gz) into `target/data/mpc`. It changes every day. The one used is of 22 December 2026, 12:47 UTC, 95,732,633 bytes.
   - Zipped: `89c489bea183ace81d3d95cf4e36338d3ca7e19b8cb7005922c1fb35921eb033`
   - Unzipped: `78f4780eb23863c67f745599683e0cbc3642c1875bf701da1284bce811ed0198`
2. `gzip -dk MPCORB.DAT.gz`, then `touch -r MPCORB.DAT.gz MPCORB.DAT`: the file's date goes into ours.
3. `cargo run --release -p cosmos-viewer --example known_belt -- make MPCORB.DAT 2026-12-23 known-asteroids.bin`
4. A new file needs its numbers here and in `KNOWN-ASTEROIDS.txt`, and a release that has it cannot replay runs of the old one: a run names its file by a checksum.
