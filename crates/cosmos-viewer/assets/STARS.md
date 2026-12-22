# stars.bin

**Star data: Bright Star Catalogue, 5th Revised Ed. (Hoffleit & Warren 1991), via VizieR, CDS Strasbourg.** Please keep this credit with the table.

**This table is not covered by the repo's MIT licence.** The catalogue states no licence, and [NASA's HEASARC](https://heasarc.gsfc.nasa.gov/W3Browse/star-catalog/bsc5p.html) warns that Yale or the authors may still hold rights. The table holds only positions, magnitudes and colours. The catalogue itself is not in this repo. More in [docs/REAL-STARS.md](../../../docs/REAL-STARS.md).

- **Contents:** 9,096 stars of 8 bytes, 72,768 bytes. The format is in [src/stars.rs](../src/stars.rs). 310 stars have no B−V in the catalogue: theirs is the median of their spectral class.
- **SHA-256:** `859babb63da64b40d52570d34babb80a096b0d3135e197c305c630f4b70853b4`

## Making it again

1. Download [catalog.gz](https://vizier.cfa.harvard.edu/ftp/cats/V/50/catalog.gz) (573,921 bytes). [ybsc5.gz](http://tdc-www.harvard.edu/catalogs/ybsc5.gz) is the same file; both were fetched and compared on 21 December 2026.
   - Zipped: `3dc44b1e90be8fbe5bcc7656032560f51275f985c7e3f783c9028e1838ec7bed`
   - Unzipped: `69797549cc1605aad7ff94e9325e29a1661f2a253917faaa056d9bf20b809afd`
2. Unzip it outside the repo with `gzip -dk catalog.gz`.
3. `cargo run --release -p cosmos-viewer --example star_table -- path/to/catalog`
