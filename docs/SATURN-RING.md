# Saturn's ring, and what it is made from

23 December 2026 · Claude · for [ADR-059](../decisions/ADR-059.json) · [how it was built, checked and what it costs](../research/notes/saturn-ring.md)

The ring that one can fly to is worked out in each pixel from how much ice is there. The ice, its brightness and its colour were measured by four spacecraft. The program says the short form itself, one click away from Saturn.

![Where a flight to Saturn ends](images/saturn-ring.jpg)

*22 December 2026 of the program's calendar. The Sun stands 9° over the ring's south side.*

## Sources

Everything came from the archive that keeps it, on 23 December 2026. Terms were read at the source before a file was used.

| What | Source | Seen on | Credit |
|---|---|---|---|
| **How thick the ice is,** for each kilometre | [Cassini UVIS](https://pds-rings.seti.org/holdings/volumes/COUVIS_8xxx/COUVIS_8001/): the star Beta Centauri behind the ring | 8 December 2008, the F ring 18 August 2008 | NASA PDS Ring-Moon Systems Node; [Colwell and others 2010](https://doi.org/10.1088/0004-6256/140/6/1569) |
| **How bright the side in the Sun is,** each 2 km, sharp to 5 | [Voyager 2's narrow camera](https://pds-rings.seti.org/holdings/volumes/VG_28xx/VG_2810/) | 25 August 1981 | Showalter and Gordon, VG1/VG2 SR ISS Ring Profiles V1.0, VG_2810, NASA PDS, 2004 |
| **How much light comes through** to the other side | The same, Voyager 1 | 12 November 1980 | The same |
| **Colour,** sharp to some 500 km | [Hubble, four filters](https://mast.stsci.edu/): 395, 467, 502 and 631 nm | 6 June 2018 | NASA, ESA, STScI, program 15262 (PI: A. Simon) |
| **How much of the sunlight a count in these pictures is** | [Hubble OPAL's maps of Saturn](https://archive.stsci.edu/hlsp/opal) from the same hours | 6 June 2018 | OPAL: NASA, ESA, A.A. Simon, M.H. Wong, [doi:10.17909/T9G593](https://doi.org/10.17909/T9G593) |
| **Where the moons are** | [JPL Horizons](https://ssd.jpl.nasa.gov/horizons/), ephemeris SAT441 | | NASA/JPL |
| **Edges and gaps,** for the tests only | [Table of the Ring-Moon Systems Node](https://pds-rings.seti.org/saturn/saturn_tables.html) | | The same node |

**Terms.** Data of NASA's missions are [CC0](https://science.data.nasa.gov/about/license) unless a file says otherwise, and none here does. "[Most data hosted at MAST are in the public domain](https://archive.stsci.edu/publishing/data-use)", Hubble's pictures among them. OPAL's maps are CC BY 4.0. We used them for four numbers.

## What was done to it

- **Thickness** is Cassini's, as it is. In gaps, where neither Voyager saw light, it is set to zero: the counts tremble there, and low over the ring that would be a mist. Ice thinner than 0.05 is the mean of 5 km.
- **Brightness** is Voyager 2's light over what [Chandrasekhar's formula](../crates/cosmos-viewer/src/ring_map.rs) gives for white ice of that thickness. The F ring is a guess: half as bright as the A ring.
- **What comes through** follows from the same formula. In the thick parts, where Voyager 1 saw more than that, the rest is added.
- **Colour** is worked out from Hubble's four filters as for Saturn itself.

**The check.** Voyager 1 looked at the dark side. From Voyager 2's bright side and Cassini's star alone the formula gives it like this:

| Thin parts | Voyager 1 | Formula |
|---|---:|---:|
| C ring | 0.0184 | 0.0167 |
| Its bright rim | 0.0353 | 0.0293 |
| Cassini Division | 0.0244 | 0.0221 |
| Its bright rim | 0.0393 | 0.0331 |

These are shares of sunlight. In the thick rings the formula alone is far too dark (A ring 0.0048 for 0.0120), because light goes from piece to piece and through gaps that no star has shown.

**Brighter with the Sun behind you:** Hubble looked from 2.2° beside the Sun and saw the B ring 3.3 times and the A ring 3.1 times as bright as Voyager 2 from 47°. The curve between and beyond is by a published rule (Dones, Cuzzi and Showalter 1993, from memory) and one more term for the brightest few degrees, set to give 3.2 there.

## What is by eye

| | |
|---|---|
| **Film** | The side in the Sun is exposed like film, up to twice as bright beside Saturn as it is, and dark parts darker |
| **Stronger colour** | Hubble's is a very pale cream. Ours is that to the power 1.7 |
| **Longer exposure** | From above the night side, Saturn and ring are taken up to eight times as bright |
| **Glow against the Sun** | Dust between the pieces, 2% of the ice, in the F ring 14 times that. Nothing here measures it |
| **Light in Saturn's shadow** | A hint. In truth the planet's night side, lit by the ring, gives a little |
| **Fewer asteroids** | Behind Saturn the belt has 6% of its light, or it would drown the ring |
| **Grooves finer than a kilometre** | Ours. The screen says so when they show |

**Missing:** the dust rings D, E and G, the spokes, and everything that is not the same all round: the B ring's oval edge, the waves' true phases, the F ring's knots. It is one slice, taken where the star went by.

## To make it again

Put each file into the folder named below, under `RAW`, and run

```sh
cargo run --release -p cosmos-viewer --example saturn_ring -- RAW crates/cosmos-viewer/assets/saturn-ring.bin
```

The tool refuses any other file. It writes 204,436 bytes, SHA-256 `516ff68f7ff3d5c880fd2349af0c4d51a305923174dd8d519068dd4206117e67`, and prints the tables above. They are in the program itself, not beside it.

## Files

PDS is `https://pds-rings.seti.org/holdings/volumes/`, MAST `https://mast.stsci.edu/api/v0.1/Download/file?uri=mast:HST/product/`, OPAL `https://archive.stsci.edu/missions/hlsp/opal/cycle25/saturn/`.

| Folder | From | Bytes | SHA-256 |
|---|---|---:|---|
| uvis-2008-343 | PDS COUVIS_8xxx/COUVIS_8001/data/`UVIS_HSP_2008_343_BETCEN_I_TAU01KM.TAB` | 10,028,964 | `09e672ee912d6b5e1b350dc30cba95fdede7c3e03b0e1ad83bb64ecf4895c7f3` |
| uvis-2008-231 | PDS COUVIS_8xxx/COUVIS_8001/data/`UVIS_HSP_2008_231_BETCEN_I_TAU01KM.TAB` | 9,542,302 | `107e00dc9ced58202e89c843427a75758172cb211516607a428f704813715881` |
| voyager-2-iss | PDS VG_28xx/VG_2810/DATA/`IS2_P0001_V01_KM002.TAB` | 938,179 | `6a7c0b684fd5926f442e23903509bc85d0ad2ce72ff67f88d5c720810b91cce6` |
| voyager-1-iss | PDS VG_28xx/VG_2810/DATA/`IS1_P0001_V01_KM002.TAB` | 965,729 | `15af230cb141650651f56852cb036d6c632aa9354352161d9539d853916ceb9f` |
| hst-f395n | MAST `idg230l6q_drc.fits` | 53,902,080 | `525e2ab4bcd578a409dc8ad8cfe9691f566e495a6b6310977aef9f332c4ed114` |
| hst-f467m | MAST `idg230laq_drz.fits` | 13,553,280 | `5146c70f619f383adc322874c88da7ace66f2dc49b9b648144f0add6a6d0d35b` |
| hst-f502n | MAST `idg230l5q_drc.fits` | 53,876,160 | `99f7b9648fc94a54c80c9f9300a6a4016d6b48f61b51a52a77e9f1587a1defa7` |
| hst-f631n | MAST `idg230l4q_drc.fits` | 53,876,160 | `445ae9a22ae07bec10c61bad742b0a85b6940f34fe6473801b19020363027aef` |
| opal-2018a-f395n | OPAL `hlsp_opal_hst_wfc3-uvis_saturn-2018a_f395n_v1_globalmap.fits` | 6,482,880 | `08db57b181afd873c7f270aeb318bfc3cab4ae63b8a812c6e58981b6a645edb9` |
| opal-2018a-f467m | OPAL `hlsp_opal_hst_wfc3-uvis_saturn-2018a_f467m_v1_globalmap.fits` | 6,482,880 | `eebc80fa60ed948856dc81486d476783a7c3916288acc098bc2a6a28a59da0fa` |
| opal-2018a-f502n | OPAL `hlsp_opal_hst_wfc3-uvis_saturn-2018a_f502n_v1_globalmap.fits` | 6,482,880 | `21ec2383004cf5d1ac0e83228f34bf614387395d34787133153ebe730f83d252` |
| opal-2018a-f631n | OPAL `hlsp_opal_hst_wfc3-uvis_saturn-2018a_f631n_v1_globalmap.fits` | 6,482,880 | `6b3e57b0a5ee3e465f491bce4c1cacf8305b6ae1ae41b2a2a22e65f40dafaabd` |
