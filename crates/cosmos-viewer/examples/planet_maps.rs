//! Makes the planets' maps from the archives' files (ADR-056, docs/PLANET-MAPS.md).
//!
//! ```text
//! cargo run --release -p cosmos-viewer --example planet_maps -- RAW OUT [--large] [NAME...]
//! ```
//!
//! `RAW` holds one folder for each source, as in [`SOURCES`]; a file that is not
//! the one listed there is refused. `OUT` gets one file for each body. `--large`
//! makes them twice as sharp where the source is. `--small FILE` makes the small
//! ones that the program carries in itself.
//!
//! What is done to the pictures is said beside each body below, and in the table.

#[path = "natural/bared.rs"]
mod bared;
#[path = "natural/cassini.rs"]
mod cassini;
#[path = "natural/craters.rs"]
mod craters;
#[path = "natural/ground.rs"]
mod ground;
#[path = "natural/moons.rs"]
mod moons;
#[path = "natural/mod.rs"]
mod natural;
#[path = "../src/noise.rs"]
mod noise;
#[allow(dead_code)]
#[path = "../src/planet_map.rs"]
mod planet_map;
#[path = "natural/rows.rs"]
mod rows;
#[path = "natural/shading.rs"]
mod shading;

/// What the tests of `planet_map.rs` take from the program.
#[cfg(test)]
mod render {
    pub mod planet_draw {
        use crate::planet_map::{Body, Map};
        pub const SMALL: &[u8] = include_bytes!("../assets/planets-small.bin");

        pub fn read(folder: &std::path::Path, body: impl Into<Body>) -> Result<Map, String> {
            let path = folder.join(body.into().file());
            Map::decode(&std::fs::read(path).map_err(|e| e.to_string())?)
        }
    }
}

use cosmos_core::Vec3;
use cosmos_reference::planets::{World, place};
use cosmos_reference::turning::{axes, radii_km};
use ground::{Edge, Ground, left_edge};
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use natural::{eye, seen_by};
use planet_map::{BODIES, Body, Kind, Layer, Map, way};
use rows::rows;
use sha2::{Digest, Sha256};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use tiff::decoder::{Decoder, DecodingResult, Limits};

type Any = Box<dyn std::error::Error>;

/// Folder, file, and SHA-256 of what was fetched on 23 December 2026. Where from
/// is in docs/PLANET-MAPS.md.
#[rustfmt::skip]
const SOURCES: &[(&str, &str, &str)] = &[
    ("mercury-color", "Mercury_MESSENGER_MDIS_Basemap_MD3Color_Mosaic_Global_665m.tif",
     "1f7af8fe53a02e46d9dca74b68b4eead8a451bf2578845a5a303a695bfd1c666"),
    ("mercury-height", "Mercury_Messenger_USGS_DEM_Global_665m_v2.tif",
     "defce776241dcaf44cb0f081ee508c17dbea28aa5a22880bf7a5e8c25f96cbea"),
    ("venus-color", "Venus_Magellan_C3-MDIR_Colorized_Global_Mosaic_4641m.tif",
     "6bfcd1ccaa79bad8b6d6943a86b6c77b65c7cf48a6ecbf900e429e334f584f43"),
    ("earth-land-dec", "world.200412.3x21600x10800.jpg",
     "b0ffc9d12205689aeaec66116bbae2c4c263fcd98a0cbadba8d5488567b53278"),
    ("earth-relief", "ETOPO_2022_v1_60s_N90W180_surface.tif",
     "9d27d4b8ea8e76977e2988bca667d7c8fa68b927355feffcddd6b4875a7fd08e"),
    ("earth-night-gray", "BlackMarble_2016_3km_gray.jpg",
     "3fbc8aae3529dc1ebfcf3aa9361bd3dfc11d19950a6af6d8ed2df61bd8b0134d"),
    ("moon-color-16k", "lroc_color_16bit_srgb_16k.tif",
     "b98fdc430a210018dbeb0da708af186b8e55bfe70d0275f1e901d92837999746"),
    ("moon-height-64", "ldem_64_uint.tif",
     "0f40bce8b42864deddb6943a38474879e691d5b20647aa5e54c2612b23106499"),
    ("mars-color", "Mars_Viking_ClrMosaic_global_925m.tif",
     "5b3c6bea36cec0ec65b9ce5927db6b1c555c5fae60a227c774f9fcaecdf5bb33"),
    ("mars-height", "megt90n000fb.img",
     "09ae1c0956afcdc869bd82c55993849f67c16ef0efe73f38cb1ea204c186ad8b"),
    ("jupiter-cassini", "PIA07782.tif",
     "f92ffc7a2fa0235c47ec8f1f168dd36bffeb6acc318292b237878a00a48cf7d9"),
    ("jupiter-hst-2025a-f395n", "hlsp_opal_hst_wfc3-uvis_jupiter-2025a_f395n_v1_globalmap.fits",
     "7c524df5d3ebcadb202b2d8c63e59e0ae2ae555bf4eaf1c1c24d0d4d33b4687d"),
    ("jupiter-hst-2025a-f467m", "hlsp_opal_hst_wfc3-uvis_jupiter-2025a_f467m_v1_globalmap.fits",
     "a64b462c8eb8aa5b034c2e63541ce63fc617cfc04cad1512e81fd9c000666fb7"),
    ("jupiter-hst-2025a-f502n", "hlsp_opal_hst_wfc3-uvis_jupiter-2025a_f502n_v1_globalmap.fits",
     "ad018dd9c1e11dd040fad11e5e6c00e680841643b2ae2e3934fa387af75c2ef4"),
    ("jupiter-hst-2025a-f631n", "hlsp_opal_hst_wfc3-uvis_jupiter-2025a_f631n_v1_globalmap.fits",
     "376ebe3b3e25d1bf7a3968486c8952bd7e1a11e15504b74c4e9f6021e6f0a0bd"),
    ("saturn-hst-2026a-f395n", "hlsp_opal_hst_wfc3-uvis_saturn-2026a_f395n_v1_globalmap.fits",
     "63790f086f3d7ddbb9af2f4162554c55552a28f75788c18c4403e9e0bfd9f580"),
    ("saturn-hst-2026a-f467m", "hlsp_opal_hst_wfc3-uvis_saturn-2026a_f467m_v1_globalmap.fits",
     "9141e309620270569d5ea7aebef05e0983533780db57aff598a8310e091ae164"),
    ("saturn-hst-2026a-f502n", "hlsp_opal_hst_wfc3-uvis_saturn-2026a_f502n_v1_globalmap.fits",
     "fd89dbe5a6f0c7a6a0a7c69cb097828490d08f8f911310bfb20c37e1782913ae"),
    ("saturn-hst-2026a-f631n", "hlsp_opal_hst_wfc3-uvis_saturn-2026a_f631n_v1_globalmap.fits",
     "294350a13de4f013ddf16ba0811de2d9302a511ab98941fa91f82d6f0da6db70"),
    ("saturn-hst-2024a-f395n", "hlsp_opal_hst_wfc3-uvis_saturn-2024a_f395n_v1_globalmap.fits",
     "bd1f42fc89828ac0c79cee864f352e410b4f0a3b80249f434c72f57fbaabedf6"),
    ("saturn-hst-2024a-f467m", "hlsp_opal_hst_wfc3-uvis_saturn-2024a_f467m_v1_globalmap.fits",
     "2489aa3fac98741a703a864217caa20c813281a094c65318f40d529d3aed5210"),
    ("saturn-hst-2024a-f502n", "hlsp_opal_hst_wfc3-uvis_saturn-2024a_f502n_v1_globalmap.fits",
     "9ac6e010d71cc0120931b33dd8ab93bc236a25cac92cb66a8ce702ca4c8354b0"),
    ("saturn-hst-2024a-f631n", "hlsp_opal_hst_wfc3-uvis_saturn-2024a_f631n_v1_globalmap.fits",
     "1b3d80e102621e64f666bafbac3bd11d3b07dfc925b6220e10308661891c9baa"),
    ("uranus-hst-2026a-f467m", "hlsp_opal_hst_wfc3-uvis_uranus-2026a_f467m_v1_globalmap.fits",
     "bb7116fe19d16e9fd7d05a7a3268022d99a9bade4afc462f2181d217065ae381"),
    ("uranus-hst-2026a-f547m", "hlsp_opal_hst_wfc3-uvis_uranus-2026a_f547m_v1_globalmap.fits",
     "93559b39bd23aa3cd83b3e44a598920fbc92ed45182097cdf6c5ba10889524e4"),
    ("uranus-hst-2026a-fq619n", "hlsp_opal_hst_wfc3-uvis_uranus-2026a_fq619n_v1_globalmap.fits",
     "0d8d9b29d57b59da8df5653724b19cbf9c8e42a03c983c7b4ab253cb6c74a9f5"),
    ("uranus-hst-2026a-f657n", "hlsp_opal_hst_wfc3-uvis_uranus-2026a_f657n_v1_globalmap.fits",
     "17ef070fe2844f3d798a4a415dd5c7ba8139f86d5343ee850bcc4c27259c244f"),
    ("neptune-hst-2026a-f467m", "hlsp_opal_hst_wfc3-uvis_neptune-2026a_f467m_v1_globalmap.fits",
     "ab81fe3510c351691b632cc1979c0f16dd2aa8f692ad98b9e2a2ba31b29789a5"),
    ("neptune-hst-2026a-f547m", "hlsp_opal_hst_wfc3-uvis_neptune-2026a_f547m_v1_globalmap.fits",
     "aa856b3833b0b3cdd1ba7e474c1c55eec6b28b57d65537141cd5e0be09a414a2"),
    ("neptune-hst-2026a-fq619n", "hlsp_opal_hst_wfc3-uvis_neptune-2026a_fq619n_v1_globalmap.fits",
     "61336968753903bb6b89deb23cd42b049336f4c1244c68f9550e53d7cdf2a53c"),
    ("neptune-hst-2026a-f657n", "hlsp_opal_hst_wfc3-uvis_neptune-2026a_f657n_v1_globalmap.fits",
     "a23dada9000bba139139bb141c033d7ced1d275dbc1930377759e214ef296418"),
    ("earth-clouds-NOAA20-2026-09-22", "nw.jpg",
     "f314abf28e09e8a00dc2ea4eaedf146150dea3a479af7d453756ef6608580ea7"),
    ("earth-clouds-NOAA20-2026-09-22", "ne.jpg",
     "1a15d5551e56c674088da6ae156888c49e457b801a7bc6378c920ca48401fa06"),
    ("earth-clouds-NOAA20-2026-09-22", "sw.jpg",
     "67fcdc7be7f37806f031db0b20842251179da5494b916fe0fe933d4a30ee5b6b"),
    ("earth-clouds-NOAA20-2026-09-22", "se.jpg",
     "abacbc1ac29c7c5b55abe007e1bba7a0ba616710f23b067ad218313ab189db8e"),
    ("earth-clouds-SNPP-2026-09-22", "nw.jpg",
     "1ef6f159acb4dcf45695905e61484c14c86dafae84469c6ff9a63e913c55f903"),
    ("earth-clouds-SNPP-2026-09-22", "ne.jpg",
     "f3bc2e35e7bde74b0f0a370774e3d6ec97256f0b9d37d4c415476367c5766b79"),
    ("earth-clouds-SNPP-2026-09-22", "sw.jpg",
     "302e551e24ae49a2c9544c304de6b17b21db8f692143dafbb58273b083a92bca"),
    ("earth-clouds-SNPP-2026-09-22", "se.jpg",
     "ba8958e390cf5947643f68b5f3495de5dfb5276509ee72836446da7314f3f31f"),
    ("earth-clouds-NOAA21-2026-09-22", "nw.jpg",
     "8f8cc30fa2620002cdea1d0053edccac8fc690b983cca1fe189196b6e02b25ce"),
    ("earth-clouds-NOAA21-2026-09-22", "ne.jpg",
     "09552d820e3702f9f3b8df19550c6607e42347deb53651011e87a16d60e4f7f0"),
    ("earth-clouds-NOAA21-2026-09-22", "sw.jpg",
     "06c5fbbadf935cbaf5fffe0f132c701815d804308e88bdf70b7b1def3e126db5"),
    ("earth-clouds-NOAA21-2026-09-22", "se.jpg",
     "7b7bf5bdb5b60401bc450d5a9696720a3c5b627950cc629348324dd118cae1aa"),
    ("earth-clouds-NOAA20-2026-09-23", "ne.jpg",
     "f5d1dae651e3dfa37731f59dbe2c4650a58c04c6f37eb6a5e3df1c648a390d5a"),
    ("earth-clouds-NOAA20-2026-09-23", "se.jpg",
     "7f5d6c85d0a8a78898ef9d5a1e33ca99916485ef8885654616d327289c83f428"),
    ("earth-clouds-SNPP-2026-09-23", "ne.jpg",
     "7cdc17f6002384a3e14521258707b6fa2954975cc2ff4b5b4c6ec929bbd29fa1"),
    ("earth-clouds-SNPP-2026-09-23", "se.jpg",
     "50399b36ef67765effac4f2432ca07a834d30648f4f07ceaaf935ddc48a46014"),
    ("earth-clouds-NOAA21-2026-09-23", "ne.jpg",
     "1fbc6382cd8c8f912bc643083cdf932f2664a62b4fb7b7731dfffce041d4bda0"),
    ("earth-clouds-NOAA21-2026-09-23", "se.jpg",
     "221122edb49b992e70fa04a103a3cb1bdfba6bff179d1fe426bf4cc204ba1055"),
    ("enceladus-dem", "Enceladus_Cassini_DEM_global_200m_schenk2024.tif",
     "7c08c46238cde6528c9143f0c667d42cd3bc6ac60c572595a7e6cad2d6775f91"),
    ("tethys-mosaic", "Tethys_Cassini_mosaic_global_293m.tif",
     "40723c3ebfaaa52a657827b37309bc84234811db1cf26a21d086e26aba2b3640"),
    ("dione-mosaic", "Dione_Cassini_Voyager_mosaic_global_154m.tif",
     "5c5d796c02e3c99fde5dd034e01dd1f25905699a4885843aed445ded955e08b5"),
    ("rhea-mosaic", "Rhea_Cassini_Voyager_mosaic_global_417m.tif",
     "ce537c3c93670a0d4ea5a64b99bffb76ff308727eb3eabeee0a38cf9f6f1abc7"),
    ("iapetus-mosaic", "Iapetus_Cassini_Voyager_mosaic_global_783m.tif",
     "eb8acdbed3af495102b6ec6d3efce1f03dc6bc39bb43323c23231ce590494d6e"),
    ("europa-mosaic", "Europa_Voyager_GalileoSSI_global_mosaic_500m.tif",
     "a323f0c9ccb47d5af9902ea8297fe81f9a9708795645b80801f103c3f7c9a624"),
    ("ganymede-mosaic", "Ganymede_Voyager_GalileoSSI_global_mosaic_1km.tif",
     "c2c8d9506b8cf8f7a0a90d823d9052e91c8d9885cf7267fdce8de8216f4df888"),
    ("ganymede-color", "Ganymede_Voyager_GalileoSSI_Global_ClrMosaic_1435m.tif",
     "da47087e75bc530456d8206d5100ad3c687706353700b0cb44a8400957005a33"),
    ("callisto-mosaic", "Callisto_Voyager_GalileoSSI_global_mosaic_1km.tif",
     "e1f0bd2e0e05de605d067d6b5f5ededddaf31ca6c064562a1ca770f15a7dbaa3"),
    ("io-color", "Io_GalileoSSI-Voyager_Global_Mosaic_ClrMerge_1km.tif",
     "135f88cb645bfdb4e045b380971ab2ba14e230590c96c9c86cfe7310fda881ac"),
    ("enceladus-mosaic", "Enceladus_Cassini_mosaic_global_100m_schenk2024.tif",
     "1738c5cf8e856c7ae262d858261af0fbb32503a68a524884d36194afb23afcc5"),
    ("titan-iss", "Titan_ISS_P19658_Mosaic_Global_4km.tif",
     "ca0fe5f6f9bdba1b6d03245969a42336a010ddc17d636e5e06fffa939d10ca83"),
    ("triton-color", "Triton_Voyager2_ClrMosaic_GlobalFill_600m.tif",
     "f20ed332e85df469725629b81d3a73ad026897fe561ec59d6245d249a09507db"),
    ("phobos-viking", "Phobos_Viking_Mosaic_40ppd_DLRcontrol.tif",
     "d7934d5b209e5f31ed26297e1e85a4713d8d0aa2906111ffe4b3d60d02ae0ccb"),
    ("charon-mosaic", "Charon_NewHorizons_Global_Mosaic_300m_Jul2017_8bit.tif",
     "4a874809e0a33a851cd026b8e4647f5875ed15807e677d413812367509564b00"),
    ("charon-dem", "Charon_NewHorizons_Global_DEM_300m_Jul2017_16bit.tif",
     "4496de98a9b682fd3440da616ef7f5adfbc315b438e4d18833ae3a843eb41bcc"),
    ("pluto-mosaic", "Pluto_NewHorizons_Global_Mosaic_300m_Jul2017_8bit.tif",
     "592b7fb0f88cafa0bedf9f33bb71e983952a250ee8577edf2abfe814b473356b"),
    ("pluto-dem", "Pluto_NewHorizons_Global_DEM_300m_Jul2017_16bit.tif",
     "259b3e962540285f9833b13b4ad28c6b38aadb68300a52d733990b4b8870a640"),
    // From here to Ceres: fetched on 25 December 2026.
    ("pluto-color", "PIA11707.jpg",
     "e5a2717a8c8baaa580ab64b87ed5f30a9a1d91456538eb130b8ee6af6163a8e5"),
    ("vesta-mosaic", "Vesta_Dawn_FC_HAMO_Mosaic_Global_74ppd.tif",
     "e7a5dab2924ed590947230e70b11fd42e61e6582f94c01180ddb64b3a9f86ff4"),
    ("vesta-dem", "Vesta_Dawn_HAMO_DTM_DLR_Global_48ppd.tif",
     "a5d7b2a4101a31900b205ccfd12a4bdb84ad44bc5ac77de78dd89d6237bc5da8"),
    ("ceres-mosaic-20", "Ceres_Dawn_FC_DLR_global_20ppd_Oct2015.tif",
     "920f65e7d0718c9f8d5e86783f35e0b466096251a8c1f2d01a7748a6d534c154"),
    ("ceres-dem", "Ceres_Dawn_FC_HAMO_DTM_DLR_Global_60ppd_Oct2016.tif",
     "81da73151b4353c03d7ca18fa85972d1cb9c8530b3c5496df9ade7cb75af1915"),
    // Out of Cassini_DLR_Mimas.zip.
    ("mimas-dlr", "MI_170630_DLR_basemap_degrees.tif",
     "d54ef02aa7b6eb95ba98903e80a60ea0bcadcdc941e68ff5401f0b0423e1ef8e"),
    ("mimas-herschel", "PIA12570.tif",
     "c2ce1c6dc84c8f069fb6f06dcc43cbc4220f78921caeb7982a6c037b457f1904"),
    ("mimas-colour", "PIA18437.tif",
     "d83bbd210d4636709c1d125f50c2da4030f552fd518bade6ad71bbd80ac5dd64"),
    ("tethys-colour", "PIA18439.tif",
     "d3abc0734022c5cd8c26dedc902b8358a97b1e5bff4aa604d244d04112e80389"),
    ("rhea-colour", "PIA18438.tif",
     "9df0ccc8163f521ecf53e3f94777722a1e6144732d5f6c33780c060a21f09f44"),
    ("dione-colour", "PIA18434.tif",
     "cc8d961e0eba4392a4dc51ad7705d96354a6019d72033fdefc86db77644ae341"),
    ("iapetus-colour", "PIA18436.tif",
     "7cb905224d0800917ddbaab40ae672ff170cbed1001ef1d93f202c5b1a80c1ce"),
    ("enceladus-colour", "PIA18435.tif",
     "ce5605473dc6005e6394bd2877626e5cd43400d7266453baf2b63c98ecf64208"),
    ("phobos-shape", "phobos_2014_09_22.bds",
     "8f8fe4ea2dc97355d37279ee8136a974015a0d1b5f1199f43678ba5ad03fd2b6"),
];

// ------------------------------------------------------------------ reading

/// A picture of a whole body: rows from north to south, columns to the east from
/// longitude `left`, numbers as they stand for light or metres.
#[derive(Clone)]
struct Plate {
    wide: usize,
    high: usize,
    values: usize,
    data: Vec<f32>,
    left: f64,
    /// Rows count the angle at the body's middle, not that of the ground. They
    /// differ on a body that is flattened by this.
    middle: Option<f64>,
}

/// The only file in `folder`, or `folder/name`.
fn source(raw: &Path, folder: &str) -> Result<PathBuf, Any> {
    let (folder, file) = folder.split_once('/').unwrap_or((folder, ""));
    let of = SOURCES
        .iter()
        .find(|s| s.0 == folder && s.1.starts_with(file));
    let (_, name, sum) = of.ok_or_else(|| format!("{folder} is not listed"))?;
    let path = raw.join(folder).join(name);
    let mut file = File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (mut h, mut part) = (Sha256::new(), vec![0; 1 << 20]);
    loop {
        match file.read(&mut part)? {
            0 => break,
            n => h.update(&part[..n]),
        }
    }
    let is: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if is != *sum {
        return Err(format!("{} is another file: SHA-256 {is}", path.display()).into());
    }
    Ok(path)
}

/// A screen's value from 0 to 1 as light, and back.
fn light(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn screen(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// A TIFF, chunk by chunk, each `by` times `by` of its pixels made one.
fn tiff(path: &Path, by: usize, edge: Edge, of: impl Fn(f64) -> f32) -> Result<Plate, Any> {
    tiff_as(path, by, edge, of, None)
}

/// The same, with its red, green and blue made one by these shares if `mix` has them:
/// some of the moons' maps would not fit into memory with all three.
fn tiff_as(
    path: &Path,
    by: usize,
    edge: Edge,
    of: impl Fn(f64) -> f32,
    mix: Option<[f32; 3]>,
) -> Result<Plate, Any> {
    let mut limits = Limits::default();
    limits.decoding_buffer_size = 1 << 30;
    let mut d = Decoder::new(BufReader::new(File::open(path)?))?.with_limits(limits);
    let (w, h) = d.dimensions()?;
    if w > 50_000 || h > 25_000 {
        return Err("too many pixels".into());
    }
    let left =
        left_edge(&Ground::of(&mut d)?, w, edge).map_err(|e| format!("{}: {e}", path.display()))?;
    let samples = d.colortype()?;
    let samples = match samples {
        tiff::ColorType::RGB(_) => 3,
        tiff::ColorType::Gray(_) => 1,
        // Planes one after the other.
        tiff::ColorType::Multiband { num_samples, .. } => num_samples as usize,
        other => return Err(format!("{other:?} is not foreseen").into()),
    };
    let planes = d.find_tag_unsigned::<u16>(tiff::tags::Tag::PlanarConfiguration)? == Some(2);
    let (cw, ch) = d.chunk_dimensions();
    let (across, down) = (w.div_ceil(cw), h.div_ceil(ch));
    let (pw, ph) = (w as usize / by, h as usize / by);
    if mix.is_some() && samples != 3 {
        return Err("no three colours to make one of".into());
    }
    let values = if mix.is_some() { 1 } else { samples };
    let mut data = vec![0.0f32; pw * ph * values];
    let share = 1.0 / (by * by) as f32;
    let each = if planes { 1 } else { samples };
    for plane in 0..if planes { samples as u32 } else { 1 } {
        for k in 0..across * down {
            let chunk = plane * across * down + k;
            let (dw, dh) = d.chunk_data_dimensions(chunk);
            let part: Vec<f64> = match d.read_chunk(chunk)? {
                DecodingResult::U8(v) => v.into_iter().map(f64::from).collect(),
                DecodingResult::U16(v) => v.into_iter().map(f64::from).collect(),
                DecodingResult::I16(v) => v.into_iter().map(f64::from).collect(),
                DecodingResult::F32(v) => v.into_iter().map(f64::from).collect(),
                _ => return Err("numbers of a kind that is not foreseen".into()),
            };
            let row = part.len() / dh as usize / each;
            let (x0, y0) = ((k % across * cw) as usize, (k / across * ch) as usize);
            for y in 0..dh as usize {
                for x in 0..dw as usize {
                    let (px, py) = ((x0 + x) / by, (y0 + y) / by);
                    if px >= pw || py >= ph {
                        continue;
                    }
                    for v in 0..each {
                        let one = of(part[(y * row + x) * each + v]) * share;
                        let v = v + plane as usize;
                        match mix {
                            Some(mix) => data[py * pw + px] += one * mix[v],
                            None => data[(py * pw + px) * values + v] += one,
                        }
                    }
                }
            }
        }
    }
    Ok(Plate {
        wide: pw,
        high: ph,
        values,
        data,
        left,
        middle: None,
    })
}

/// A JPEG of all of Earth or a quarter of it. It cannot say where it begins: NASA's
/// pages have the Blue and the Black Marble from 180° west, and the clouds were asked
/// for by their edges (`BBOX` in docs/PLANET-MAPS.md).
fn jpeg(path: &Path, by: usize, colour: bool) -> Result<Plate, Any> {
    use zune_jpeg::zune_core::{
        bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions,
    };
    let bytes = std::fs::read(path)?;
    let to = if colour {
        ColorSpace::RGB
    } else {
        ColorSpace::Luma
    };
    let options = DecoderOptions::default()
        .set_max_width(30_000)
        .set_max_height(16_000)
        .jpeg_set_out_colorspace(to);
    let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(&bytes[..]), options);
    let all = d.decode().map_err(|e| format!("{}: {e}", path.display()))?;
    let info = d.info().ok_or("no header")?;
    let (w, h) = (info.width as usize, info.height as usize);
    let values = if colour { 3 } else { 1 };
    let (pw, ph) = (w / by, h / by);
    let table: Vec<f32> = (0..256).map(|v| light(v as f32 / 255.0)).collect();
    let mut data = vec![0.0f32; pw * ph * values];
    let share = 1.0 / (by * by) as f32;
    for y in 0..ph * by {
        for x in 0..pw * by {
            for v in 0..values {
                let from = all[(y * w + x) * values + v] as usize;
                data[(y / by * pw + x / by) * values + v] += table[from] * share;
            }
        }
    }
    Ok(Plate {
        wide: pw,
        high: ph,
        values,
        data,
        left: -PI,
        middle: None,
    })
}

/// MOLA's heights: big-endian metres, 32 for each degree, from longitude 0, as the
/// label beside the file has it (`WESTERNMOST_LONGITUDE`).
fn mola(path: &Path) -> Result<Plate, Any> {
    let bytes = std::fs::read(path)?;
    let (wide, high) = (11_520, 5_760);
    if bytes.len() != wide * high * 2 {
        return Err("MOLA's file has another length".into());
    }
    let metres = |b: &[u8; 2]| i16::from_be_bytes(*b) as f32;
    Ok(Plate {
        wide,
        high,
        values: 1,
        data: bytes.as_chunks::<2>().0.iter().map(metres).collect(),
        left: 0.0,
        middle: None,
    })
}

/// One picture of the Hubble archive, as reflectance: rows from the north. 0 where
/// nothing was seen. Neither the file nor its page says at which longitude it begins:
/// 0 to the east is a guess. Bands look alike from every side, and no spot on these
/// bodies stays at its longitude.
fn fits(path: &Path, scale: f32) -> Result<Plate, Any> {
    let bytes = std::fs::read(path)?;
    let mut head = std::collections::HashMap::new();
    let mut at = 0;
    'all: loop {
        let block = bytes.get(at..at + 2880).ok_or("no end of the header")?;
        at += 2880;
        for card in block.as_chunks::<80>().0 {
            let card = String::from_utf8_lossy(card);
            if card.starts_with("END") {
                break 'all;
            }
            if let Some((k, v)) = card.split_once('=') {
                let v = v.split('/').next().unwrap_or("").trim().to_string();
                head.insert(k.trim().to_string(), v);
            }
        }
    }
    let of = |k: &str| head.get(k).and_then(|v| v.parse::<i64>().ok());
    let (Some(-32), Some(w), Some(h)) = (of("BITPIX"), of("NAXIS1"), of("NAXIS2")) else {
        return Err("not a picture of 32-bit numbers".into());
    };
    if !(1..=8000).contains(&w) || !(1..=4000).contains(&h) {
        return Err("a size that is not foreseen".into());
    }
    let (wide, high) = (w as usize, h as usize);
    let data = bytes.get(at..at + wide * high * 4).ok_or("cut off")?;
    let one = |b: &[u8; 4]| f32::from_be_bytes(*b) * scale;
    let clean = |x: f32| if x.is_finite() && x > 0.0 { x } else { 0.0 };
    Ok(Plate {
        wide,
        high,
        values: 1,
        data: data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| clean(one(b)))
            .collect(),
        left: 0.0,
        middle: None,
    })
}

// ------------------------------------------------------------------ plates

impl Plate {
    fn at(&self, x: usize, y: usize) -> &[f32] {
        &self.data[(y * self.wide + x) * self.values..][..self.values]
    }

    /// Between its four nearest pixels, at a latitude and longitude in radians.
    fn look<const N: usize>(&self, lat: f64, lon: f64) -> [f32; N] {
        let lat = match self.middle {
            Some(f) => (lat.sin() * f * f).atan2(lat.cos()),
            None => lat,
        };
        let x = ((lon - self.left) / TAU).rem_euclid(1.0) * self.wide as f64 - 0.5;
        let y = ((0.5 - lat / PI) * self.high as f64 - 0.5).clamp(0.0, self.high as f64 - 1.0);
        let (fx, fy) = ((x - x.floor()) as f32, (y - y.floor()) as f32);
        let x0 = x.floor().rem_euclid(self.wide as f64) as usize % self.wide;
        let x1 = (x0 + 1) % self.wide;
        let y0 = y as usize;
        let y1 = (y0 + 1).min(self.high - 1);
        let (a, b, c, d) = (
            self.at(x0, y0),
            self.at(x1, y0),
            self.at(x0, y1),
            self.at(x1, y1),
        );
        std::array::from_fn(|v| {
            let up = a[v] + (b[v] - a[v]) * fx;
            let low = c[v] + (d[v] - c[v]) * fx;
            up + (low - up) * fy
        })
    }

    /// Each row smeared along itself where the meridians come together, so that a
    /// pixel is as wide as it is high.
    fn round_poles(mut self) -> Self {
        let (w, n) = (self.wide, self.values);
        let high = self.high;
        rows(&mut self.data, w * n, |y, row| {
            let lat = (0.5 - (y as f64 + 0.5) / high as f64) * PI;
            let reach = ((0.5 / lat.cos().max(1e-6)) as usize).min(w / 2);
            if reach == 0 {
                return;
            }
            let was = row.to_vec();
            for v in 0..n {
                let get = |x: isize| was[x.rem_euclid(w as isize) as usize * n + v] as f64;
                let r = reach as isize;
                let mut sum: f64 = (-r..=r).map(get).sum();
                for x in 0..w as isize {
                    row[x as usize * n + v] = (sum / (2 * r + 1) as f64) as f32;
                    sum += get(x + r + 1) - get(x - r);
                }
            }
        });
        self
    }

    /// Fill what `seen` calls unseen from what is around it, wide gaps from far
    /// around.
    fn fill(&mut self, seen: impl Fn(usize, usize, &[f32]) -> bool) {
        let n = self.values;
        let mut stack: Vec<(usize, usize, Vec<f32>, Vec<f32>)> = vec![];
        let mut weight = vec![0.0f32; self.wide * self.high];
        for y in 0..self.high {
            for x in 0..self.wide {
                let good = seen(x, y, self.at(x, y));
                weight[y * self.wide + x] = if good { 1.0 } else { 0.0 };
            }
        }
        let mut data = std::mem::take(&mut self.data);
        for (k, c) in data.chunks_exact_mut(n).enumerate() {
            c.iter_mut().for_each(|c| *c *= weight[k]);
        }
        let (mut w, mut h) = (self.wide, self.high);
        while w > 1 && h > 1 {
            let (nw, nh) = (w.div_ceil(2), h.div_ceil(2));
            let (mut d2, mut w2) = (vec![0.0f32; nw * nh * n], vec![0.0f32; nw * nh]);
            for y in 0..h {
                for x in 0..w {
                    let (from, to) = (y * w + x, y / 2 * nw + x / 2);
                    w2[to] += weight[from];
                    for v in 0..n {
                        d2[to * n + v] += data[from * n + v];
                    }
                }
            }
            // As much as one pixel of the finer picture counts fully.
            for (k, m) in w2.iter_mut().enumerate() {
                let by = 1.0 / m.max(1.0);
                *m *= by;
                (0..n).for_each(|v| d2[k * n + v] *= by);
            }
            stack.push((w, h, data, weight));
            (w, h, data, weight) = (nw, nh, d2, w2);
        }
        let mean = |d: &mut [f32], m: &mut [f32]| {
            for (k, m) in m.iter_mut().enumerate().filter(|m| *m.1 > 0.0) {
                (0..n).for_each(|v| d[k * n + v] /= *m);
                *m = 1.0;
            }
        };
        mean(&mut data, &mut weight);
        while let Some((fw, fh, mut fine, fw8)) = stack.pop() {
            for y in 0..fh {
                for x in 0..fw {
                    let lack = 1.0 - fw8[y * fw + x];
                    if lack <= 0.0 {
                        continue;
                    }
                    let (cx, cy) = ((x as f32 - 0.5) * 0.5, (y as f32 - 0.5) * 0.5);
                    let (x0, fx) = (cx.floor(), cx - cx.floor());
                    let (y0, fy) = (cy.max(0.0).floor(), cy.max(0.0).fract());
                    let col = |x: f32| (x as isize).rem_euclid(w as isize) as usize;
                    let row = |y: f32| (y as usize).min(h - 1);
                    for v in 0..n {
                        let g = |x: f32, y: f32| data[(row(y) * w + col(x)) * n + v];
                        let up = g(x0, y0) * (1.0 - fx) + g(x0 + 1.0, y0) * fx;
                        let low = g(x0, y0 + 1.0) * (1.0 - fx) + g(x0 + 1.0, y0 + 1.0) * fx;
                        fine[(y * fw + x) * n + v] += lack * (up * (1.0 - fy) + low * fy);
                    }
                }
            }
            (w, h, data) = (fw, fh, fine);
        }
        self.data = data;
    }

    /// Every pixel made anew from what it was.
    fn change<const N: usize>(&mut self, of: impl Fn(usize, usize, &[f32]) -> [f32; N] + Sync) {
        let mut out = vec![0.0f32; self.wide * self.high * N];
        let (w, from) = (self.wide, &*self);
        rows(&mut out, w * N, |y, row| {
            for (x, to) in row.as_chunks_mut::<N>().0.iter_mut().enumerate() {
                to.copy_from_slice(&of(x, y, from.at(x, y)));
            }
        });
        (self.data, self.values) = (out, N);
    }

    fn lat_lon(&self, x: usize, y: usize) -> (f64, f64) {
        let lat = (0.5 - (y as f64 + 0.5) / self.high as f64) * PI;
        (lat, self.left + (x as f64 + 0.5) / self.wide as f64 * TAU)
    }
}

// ------------------------------------------------------------------ the cube

/// Looks for each texel, along each side.
const FINE: usize = 4;

fn face_of<const N: usize>(
    size: u32,
    face: usize,
    look: impl Fn(f64, f64, f64) -> [f32; N] + Sync,
) -> Vec<[f32; N]> {
    let mut out = vec![[0.0; N]; (size * size) as usize];
    rows(&mut out, size as usize, |y, row| {
        for (x, to) in row.iter_mut().enumerate() {
            let mut sum = [0.0f32; N];
            for k in 0..FINE * FINE {
                let of = |k: usize| (k as f64 + 0.5) / FINE as f64;
                let (px, py) = (x as f64 + of(k % FINE), y as f64 + of(k / FINE));
                let [dx, dy, dz] = way(face, px, py, size);
                let (lat, lon) = (dz.atan2(dx.hypot(dy)), dy.atan2(dx));
                let v = look(lat, lon, FRAC_PI_2 / size as f64);
                (0..N).for_each(|i| sum[i] += v[i]);
            }
            *to = sum.map(|s| s / (FINE * FINE) as f32);
        }
    });
    out
}

fn save_jpeg(data: &[u8], wide: u32, high: u32, colour: bool, quality: u8) -> Result<Vec<u8>, Any> {
    let mut out = vec![];
    let mut e = Encoder::new(&mut out, quality);
    e.set_progressive(true);
    e.set_optimized_huffman_tables(true);
    if colour && quality < 95 {
        e.set_sampling_factor(SamplingFactor::F_2_2);
    }
    let kind = if colour {
        ColorType::Rgb
    } else {
        ColorType::Luma
    };
    e.encode(data, wide as u16, high as u16, kind)?;
    Ok(out)
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// A layer of values from 0 to 1 that lie one above the other in the picture.
fn layer<const N: usize>(
    kind: Kind,
    size: u32,
    range: f32,
    quality: u8,
    look: impl Fn(f64, f64, f64) -> [f32; N] + Sync,
) -> Result<Layer, Any> {
    assert_eq!(kind.values(), N);
    let mut faces: [Vec<u8>; 6] = Default::default();
    for (k, to) in faces.iter_mut().enumerate() {
        let texels = face_of(size, k, &look);
        *to = if kind == Kind::Colour {
            let data: Vec<u8> = texels
                .iter()
                .flat_map(|c| c.map(|v| byte(screen(v))))
                .collect();
            save_jpeg(&data, size, size, true, quality)?
        } else {
            let of = |v: usize| texels.iter().map(move |t| byte(t[v]));
            let data: Vec<u8> = (0..N).flat_map(of).collect();
            save_jpeg(&data, size, size * N as u32, false, quality)?
        };
    }
    let bytes: usize = faces.iter().map(Vec::len).sum();
    println!(
        "  {kind:?}, {size} pixels a face, quality {quality}: {:.2} MB",
        bytes as f64 / 1e6
    );
    Ok(Layer {
        kind,
        face: size,
        range,
        faces,
    })
}

fn colour(plate: &Plate, size: u32, quality: u8) -> Result<Layer, Any> {
    layer(Kind::Colour, size, 1.0, quality, |lat, lon, _| {
        plate.look::<3>(lat, lon)
    })
}

/// How steep the ground is, from heights in metres. Where it is steeper than all
/// but a two-thousandth of the ground, it is cut.
fn slopes(plate: &Plate, world: World, size: u32, quality: u8) -> Result<Layer, Any> {
    let radius = radii_km(world).0 * 1e3;
    let steep = |lat: f64, lon: f64, wide: f64| -> [f32; 2] {
        // Half a texel to each side.
        let step = 0.5 * wide;
        let aside = step / lat.cos().max(step);
        let h = |lat: f64, lon: f64| -> f64 {
            let (lat, lon) = match lat {
                l if l > FRAC_PI_2 => (PI - l, lon + PI),
                l if l < -FRAC_PI_2 => (-PI - l, lon + PI),
                l => (l, lon),
            };
            plate.look::<1>(lat, lon)[0] as f64
        };
        let by = 1.0 / (2.0 * step * radius);
        [
            ((h(lat, lon + aside) - h(lat, lon - aside)) * by) as f32,
            ((h(lat + step, lon) - h(lat - step, lon)) * by) as f32,
        ]
    };
    let mut some: Vec<f32> = (0..400_000)
        .map(|k| {
            let z = 1.0 - (2 * k + 1) as f64 / 400_000.0;
            let [a, b] = steep(z.asin(), k as f64 * 2.399_963, FRAC_PI_2 / size as f64);
            a.abs().max(b.abs())
        })
        .collect();
    some.sort_by(f32::total_cmp);
    let range = some[some.len() - some.len() / 2000].max(0.01);
    println!(
        "  slopes: half below {:.3}, cut at {range:.3}",
        some[some.len() / 2]
    );
    // 128 is flat ground.
    let of = |s: f32| (s / range * 127.0 + 128.0) / 255.0;
    layer(Kind::Slopes, size, range, quality, |lat, lon, wide| {
        steep(lat, lon, wide).map(of)
    })
}

// ------------------------------------------------------------------ the bodies

/// What is made: pixels along a face, and how fine the JPEGs are.
#[derive(Clone, Copy, PartialEq)]
enum Size {
    /// Carried in the program.
    Small,
    /// In the download.
    Usual,
    /// To be made by whoever wants them.
    Large,
}

/// Pixels a face for a layer that has `usual` in the download, and a quality.
impl Size {
    fn face(self, usual: u32) -> u32 {
        match self {
            Size::Small => 256.min(usual),
            Size::Usual => usual,
            Size::Large => usual * 2,
        }
    }

    fn fine(self, usual: u8) -> u8 {
        match self {
            Size::Small => 85,
            Size::Usual => usual,
            Size::Large => 90,
        }
    }
}

fn close(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn same(v: f64) -> f32 {
    v as f32
}

/// 8 bits of a screen's picture as light.
fn eight(v: f64) -> f32 {
    light(v as f32 / 255.0)
}

/// MESSENGER's three filters, each evened out to the same mean by those who made
/// the map. We give them back the reddish slope that Mercury's light has (4.3, 7.4
/// and 9.3% thrown back at 430, 750 and 1000 nm) and work out what an eye would
/// see. The poles, which are missing, get the mean of what is around them.
fn mercury(raw: &Path, size: Size) -> Result<Vec<Layer>, Any> {
    let mut c = tiff(&source(raw, "mercury-color")?, 2, Edge::InFile, |v| {
        (v / 98.0) as f32
    })?;
    c.fill(|_, _, c| c.iter().all(|v| *v > 0.03));
    let eye = eye(&[430.0, 750.0]);
    c.change(|_, _, c| seen_by(&eye, |k| [0.043 * c[2], 0.074 * c[1]][k]).map(|v| v * 4.0));
    let c = c.round_poles();
    let mut out = vec![colour(&c, size.face(2048), size.fine(74))?];
    drop(c);
    // Half metres, as the file has it (GDAL_METADATA: SCALE 0.5). The deepest place,
    // in Rachmaninoff, is -5,381 m so.
    let h = tiff(&source(raw, "mercury-height")?, 2, Edge::InFile, |v| {
        (v * 0.5) as f32
    })?;
    let h = heights(h, -6000.0, 5000.0).round_poles();
    out.push(slopes(&h, World::Mercury, size.face(2048), size.fine(56))?);
    Ok(out)
}

/// Heights outside of what there is on the body are gaps.
fn heights(mut h: Plate, least: f32, most: f32) -> Plate {
    h.fill(|_, _, v| v[0] > least && v[0] < most);
    h
}

/// Magellan's radar picture in the colours that its makers gave it.
fn venus(raw: &Path, size: Size) -> Result<Vec<Layer>, Any> {
    let mut c = tiff(&source(raw, "venus-color")?, 1, Edge::InFile, eight)?;
    c.fill(|_, _, c| c.iter().sum::<f32>() > 0.003);
    let c = c.round_poles();
    Ok(vec![colour(&c, size.face(1024), size.fine(82))?])
}

fn moon(raw: &Path, size: Size) -> Result<Vec<Layer>, Any> {
    let by = if size == Size::Large { 1 } else { 2 };
    // The Moon Kit's page: "The map is centered on 0° longitude."
    let edge = Edge::Page(-180.0);
    let c = tiff(&source(raw, "moon-color-16k")?, by, edge, |v| {
        light((v / 65_535.0) as f32)
    })?;
    let c = c.round_poles();
    let mut out = vec![colour(&c, size.face(2048), size.fine(82))?];
    drop(c);
    // Half metres above 1,727.4 km.
    let h = tiff(&source(raw, "moon-height-64")?, 2, edge, |v| {
        (v * 0.5) as f32
    })?;
    let h = h.round_poles();
    out.push(slopes(&h, World::Moon, size.face(2048), size.fine(60))?);
    let over = |v: f32| (v - 10_000.0) / 1_737_400.0;
    out.push(moons::raised(&h, over, size.face(1024), size.fine(55))?);
    Ok(out)
}

/// Viking's picture has dark ground as blue, because its colours were laid over
/// one another from two filters. We keep how bright it is, with the contrast that
/// red light has, and give bright ground, dark ground and ice colours by eye.
fn mars(raw: &Path, size: Size) -> Result<Vec<Layer>, Any> {
    let by = if size == Size::Large { 1 } else { 2 };
    let mut c = tiff(&source(raw, "mars-color")?, by, Edge::InFile, eight)?;
    c.fill(|_, _, c| c.iter().sum::<f32>() > 0.004);
    c.change(|_, _, c| {
        let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let red = 0.98 * y.powf(0.72);
        let blue = c[2] / c[0].max(1e-3);
        let dark = close(0.12, 1.2, blue) * (1.0 - close(0.15, 0.4, y));
        let ice = close(0.35, 0.75, blue) * close(0.22, 0.5, y);
        let of = |bright: f32, dim: f32, white: f32| {
            let g = bright + (dim - bright) * dark;
            red * (g + (white - g) * ice)
        };
        [red, of(0.50, 0.62, 0.95), of(0.235, 0.42, 0.90)]
    });
    let c = c.round_poles();
    let mut out = vec![colour(&c, size.face(2048), size.fine(82))?];
    drop(c);
    let h = mola(&source(raw, "mars-height")?)?.round_poles();
    out.push(slopes(&h, World::Mars, size.face(2048), size.fine(66))?);
    Ok(out)
}

/// The Blue Marble's land; the sea by its depth, because the pictures have one
/// blue for all of it; the clouds of one day; lights at night.
fn earth(raw: &Path, size: Size) -> Result<Vec<Layer>, Any> {
    let mut land = jpeg(&source(raw, "earth-land-dec")?, 1, true)?;
    let mut deep = tiff(&source(raw, "earth-relief")?, 1, Edge::InFile, same)?;
    // Water is all but black in them, and nothing else is in red and green.
    let wet = |c: &[f32]| 1.0 - close(0.0018, 0.0042, c[0].max(0.8 * c[1]));
    let mut water = Plate {
        wide: land.wide,
        high: land.high,
        values: 1,
        data: vec![],
        left: land.left,
        middle: None,
    };
    water.data = land
        .data
        .as_chunks::<3>()
        .0
        .iter()
        .map(|c| wet(c))
        .collect();
    let high = land.high;
    land.change(|x, y, c| {
        let w = water.at(x, y)[0];
        if w <= 0.0 {
            return [c[0], c[1], c[2]];
        }
        // A lake lies above the sea, and nobody told us how deep it is.
        let high_up = deep.at(x, y)[0];
        let depth = if high_up > 25.0 {
            150.0
        } else {
            (-high_up).max(0.0)
        };
        // What a clear sea throws back, and over shallow ground what that does.
        // Sand banks shine in warm seas only.
        let lat = (0.5 - (y as f32 + 0.5) / high as f32) * 180.0;
        let warm = 1.0 - close(22.0, 42.0, lat.abs());
        let shoal = (-depth / 14.0).exp() * (0.12 + 0.88 * warm);
        let shelf = (-depth / 120.0).exp();
        let sea = [
            0.0025 + 0.004 * shelf + 0.05 * shoal,
            0.0085 + 0.016 * shelf + 0.17 * shoal,
            0.036 + 0.012 * shelf + 0.17 * shoal,
        ];
        std::array::from_fn(|i| c[i] * (1.0 - w) + sea[i] * w)
    });
    let blue = clouds(raw, &land, if size == Size::Large { 1 } else { 2 })?;
    let land = land.round_poles();
    let mut out = vec![colour(&land, size.face(2048), size.fine(82))?];
    drop(land);
    // The sea is level, whatever its ground does.
    for (h, w) in deep.data.iter_mut().zip(&water.data) {
        *h = h.max(0.0) * (1.0 - w);
    }
    let deep = deep.round_poles();
    out.push(slopes(&deep, World::Earth, size.face(2048), size.fine(80))?);
    drop(deep);
    out.push(layer(
        Kind::Clouds,
        size.face(2048),
        1.0,
        size.fine(74),
        |lat, lon, _| blue.look::<1>(lat, lon),
    )?);
    drop(blue);
    let lights = jpeg(&source(raw, "earth-night-gray")?, 1, false)?.round_poles();
    let water = water.round_poles();
    out.push(layer(
        Kind::Night,
        // For films: as sharp as its source.
        if size == Size::Large {
            4096
        } else {
            size.face(1024)
        },
        1.0,
        size.fine(84),
        |lat, lon, _| {
            let [a] = lights.look::<1>(lat, lon);
            [a.sqrt(), water.look::<1>(lat, lon)[0]]
        },
    )?);
    Ok(out)
}

/// How much of the ground clouds hid on 22 September 2026: what is brighter in
/// blue than the ground should be. The darkest of three satellites that flew over
/// half an hour apart, because each has the Sun's glitter somewhere else. Over snow
/// and ice there is no telling, and there are none.
///
/// A day's picture begins and ends at the date line, and there it is a day older on
/// one side than on the other. Over 28° west of it the next day's clouds take over.
fn clouds(raw: &Path, land: &Plate, by: usize) -> Result<Plate, Any> {
    let mut first = clouds_on(raw, land, "22", &["nw", "ne", "sw", "se"], by)?;
    let next = clouds_on(raw, land, "23", &["", "ne", "", "se"], by)?;
    let wide = first.wide;
    for (k, (a, b)) in first.data.iter_mut().zip(&next.data).enumerate() {
        let lon = (k % wide) as f32 / wide as f32 * 360.0 - 180.0;
        match (*a >= 0.0, *b >= 0.0) {
            (true, true) => *a += (b - *a) * close(151.0, 179.0, lon),
            (false, true) if lon > 165.0 => *a = *b,
            _ => (),
        }
    }
    first.fill(|_, _, v| v[0] >= 0.0);
    Ok(first.round_poles())
}

/// The clouds of a day in September 2026 from these quarters of the picture, below
/// zero where nothing was seen.
fn clouds_on(
    raw: &Path,
    land: &Plate,
    day: &str,
    quarters: &[&str],
    by: usize,
) -> Result<Plate, Any> {
    let (wide, high) = (16_384 / by, 8192 / by);
    let mut least = vec![f32::INFINITY; wide * high];
    for sat in ["NOAA20", "SNPP", "NOAA21"] {
        for (k, q) in quarters.iter().enumerate().filter(|q| !q.1.is_empty()) {
            let path = source(raw, &format!("earth-clouds-{sat}-2026-09-{day}/{q}"))?;
            let p = jpeg(&path, by, true)?;
            for y in 0..p.high {
                for x in 0..p.wide {
                    let c = p.at(x, y);
                    // Nothing was seen there.
                    if c.iter().sum::<f32>() < 1e-4 {
                        continue;
                    }
                    let to = &mut least[(y + k / 2 * p.high) * wide + x + k % 2 * p.wide];
                    *to = to.min(c[2].min(c[0] * 1.15));
                }
            }
        }
    }
    let mut out = Plate {
        wide,
        high,
        values: 1,
        data: least,
        left: -PI,
        middle: None,
    };
    let ground = |x: usize, y: usize| {
        let (lat, lon) = out.lat_lon(x, y);
        land.look::<3>(lat, lon)[2]
    };
    let mut data = vec![0.0; wide * high];
    rows(&mut data, wide, |y, row| {
        for (x, to) in row.iter_mut().enumerate() {
            let (b, g) = (out.at(x, y)[0], ground(x, y).max(0.035));
            // Snow of December that was not there in September is ground too.
            let g = if g > 0.3 { g } else { g.min(0.2) };
            *to = match b.is_finite() {
                true => ((b - g) / (0.80 - g).max(0.25)).clamp(0.0, 1.0),
                false => -1.0,
            };
        }
    });
    out.data = data;
    Ok(out)
}

/// What a plate shows on the whole, from 60° south to 60° north.
fn mean(p: &Plate) -> [f32; 3] {
    let mut sum = [0.0f64; 4];
    for y in p.high / 6..p.high * 5 / 6 {
        let w = p.lat_lon(0, y).0.cos();
        for x in 0..p.wide {
            let c = p.at(x, y);
            (0..3).for_each(|i| sum[i] += w * c[i] as f64);
            sum[3] += w;
        }
    }
    std::array::from_fn(|i| (sum[i] / sum[3]) as f32)
}

/// Cassini's map, with the latitudes of its middle turned into those of the
/// clouds. Its whites are a little blue. Hubble has measured the light of all of
/// Jupiter, so each colour is made as strong as that says.
fn jupiter(raw: &Path, size: Size) -> Result<Vec<Layer>, Any> {
    let filters = [
        ("f395n", 395.0, 0.00365),
        ("f467m", 467.0, 0.00376),
        ("f502n", 502.0, 0.00386),
        ("f631n", 631.0, 0.00383),
    ];
    let hst = hubble(raw, "jupiter-hst-2025a", &filters, |lat| lat.abs() < 76.0)?;
    if std::env::var_os("HUBBLE").is_some() {
        return Ok(vec![colour(&hst, size.face(1024), size.fine(86))?]);
    }
    // Its page does not say where it begins. All that one sees there are clouds, and
    // they have moved since.
    let edge = Edge::Page(-180.0);
    let mut c = tiff(&source(raw, "jupiter-cassini")?, 1, edge, eight)?;
    let (is, be) = (mean(&c), mean(&hst));
    println!("  Cassini {is:.3?}, Hubble {be:.3?}");
    // As bright as Cassini's makers had it, or a little more.
    let by: [f32; 3] = std::array::from_fn(|i| 1.12 * be[i] / be[1] * is[1] / is[i]);
    // Its makers made colours and contrast stronger than Hubble finds them. A part
    // of that is taken back: its light bands were pale blue.
    let bright = |c: &[f32]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let whole: [f32; 3] = std::array::from_fn(|i| is[i] * by[i]);
    let usual = bright(&whole);
    c.change(|_, _, c| {
        let c: [f32; 3] = std::array::from_fn(|i| c[i] * by[i]);
        let y = bright(&c).max(1e-4);
        let less = usual * (y / usual).powf(0.88);
        std::array::from_fn::<f32, 3, _>(|i| {
            let (tone, mean) = (c[i] / y, whole[i] / usual);
            (less * (mean + (tone - mean) * 0.62)).clamp(0.0, 1.0)
        })
    });
    c.middle = Some(flat(World::Jupiter));
    let c = c.round_poles();
    Ok(vec![colour(&c, size.face(1024), size.fine(86))?])
}

/// How flat a body is: its radius at the poles over that at the equator.
fn flat(world: World) -> f64 {
    let (a, b) = radii_km(world);
    b / a
}

/// A picture from Hubble's filters, each a wavelength and the reflectance that its
/// numbers stand for, as an eye would see it. `seen`: latitudes that were in view
/// and not behind the ring.
fn hubble(
    raw: &Path,
    rotation: &str,
    filters: &[(&str, f64, f32)],
    seen: impl Fn(f64) -> bool,
) -> Result<Plate, Any> {
    let one = |(name, _, scale): &(&str, f64, f32)| {
        fits(&source(raw, &format!("{rotation}-{name}"))?, *scale)
    };
    let all = filters.iter().map(one).collect::<Result<Vec<_>, _>>()?;
    let at: Vec<f64> = filters.iter().map(|f| f.1).collect();
    // Methane takes a narrow bite out of the light at 619 nm. Beside it things
    // are as if it was not there.
    let bite = filters.iter().position(|f| f.0 == "fq619n");
    let mut points = at.clone();
    if let Some(k) = bite {
        points.insert(k, 602.0);
        points.insert(k + 2, 636.0);
    }
    let eye = eye(&points);
    let mut out = Plate {
        wide: all[0].wide,
        high: all[0].high,
        values: 3,
        data: vec![],
        left: 0.0,
        middle: None,
    };
    let whole = |k: usize| all.iter().all(|p| p.data[k] > 0.0);
    out.data = (0..out.wide * out.high)
        .flat_map(|k| match whole(k) {
            true => {
                let v = |i: usize| all[i].data[k];
                seen_by(&eye, |i| match bite {
                    Some(b) if i == b || i == b + 2 => {
                        let t = (points[i] - at[b - 1]) / (at[b + 1] - at[b - 1]);
                        v(b - 1) + (v(b + 1) - v(b - 1)) * t as f32
                    }
                    Some(b) if i == b + 1 => v(b),
                    Some(b) if i > b + 2 => v(i - 2),
                    _ => v(i),
                })
            }
            false => [0.0; 3],
        })
        .collect();
    let lat = |y: usize| (0.5 - (y as f64 + 0.5) / out.high as f64) * 180.0;
    let good: Vec<bool> = (0..out.high).map(|y| seen(lat(y))).collect();
    out.fill(|_, y, c| good[y] && c.iter().sum::<f32>() > 0.0);
    Ok(out.round_poles())
}

/// A filter: its name, its wavelength, the reflectance that a map's numbers stand for,
/// Minnaert's exponent that the map was evened out with (both from its README), and
/// Barkstrom's exponent that Saturn's light has there (research/notes/saturn-planet.md).
type Filter = (&'static str, f64, f32, f64, f64);

/// Saturn's brightness at each latitude in Hubble's map of a year, for each filter,
/// for ground that has the Sun and the eye overhead; 0 where it was not seen. The maps
/// were evened out with another exponent for each filter, which made the poles pink:
/// the light that Hubble really saw at noon is worked out again, and evened out with
/// the law that the program puts back. `date`: the day (JD).
fn latitudes(raw: &Path, year: &str, date: f64, all: &[Filter]) -> Result<Vec<Vec<f64>>, Any> {
    let [_, _, north] = axes(World::Saturn, date);
    let saturn = place(World::Saturn, date);
    let tilt = |to: Vec3| {
        let way = to - saturn;
        (way.dot(north) / way.norm()).asin()
    };
    let sun = tilt(Vec3::default());
    let eye = tilt(place(World::Earth, date));
    let one = |(name, _, scale, k, b): &Filter| -> Result<Vec<f64>, Any> {
        let p = fits(&source(raw, &format!("saturn-hst-{year}-{name}"))?, *scale)?;
        let row = |y: usize| {
            let mut v: Vec<f32> = p.data[y * p.wide..][..p.wide].to_vec();
            v.retain(|v| *v > 0.0);
            if v.len() < p.wide * 6 / 10 {
                return 0.0;
            }
            let half = v.len() / 2;
            let mean = *v.select_nth_unstable_by(half, f32::total_cmp).1 as f64;
            let lat = p.lat_lon(0, y).0;
            let (mu0, mu) = ((lat - sun).cos().max(0.05), (lat - eye).cos().max(0.05));
            let seen = mean * mu0.powf(*k) * mu.powf(k - 1.0);
            seen * mu / (2.0 * mu * mu0 / (mu + mu0)).powf(*b)
        };
        Ok((0..p.high).map(row).collect())
    };
    all.iter().map(one).collect()
}

/// Saturn's belts and colours stand out from a grey as on film: to this power. Its
/// ring has 1.7, and beside it the planet was dull.
const FILM: f32 = 1.35;
const GREY: f32 = 0.6;

/// The colour of each latitude: Hubble in September 2026, and August 2024 where the
/// ring or the night was in the way then. Rows from the north, as in the maps.
fn saturn_colours(raw: &Path) -> Result<Vec<[f32; 3]>, Any> {
    // Barkstrom's exponents between those of Cassini's filters, close to the Sun.
    let new: [Filter; 4] = [
        ("f395n", 395.0, 0.00225, 0.40, 1.25),
        ("f467m", 467.0, 0.00496, 0.86, 1.41),
        ("f502n", 502.0, 0.00278, 0.65, 1.48),
        ("f631n", 631.0, 0.00378, 0.80, 1.60),
    ];
    let scales = [0.00236, 0.00518, 0.00291, 0.00371];
    let mut old = new;
    old.iter_mut().zip(scales).for_each(|(f, s)| f.2 = s);
    let now = latitudes(raw, "2026a", 2_461_298.05, &new)?;
    let before = latitudes(raw, "2024a", 2_460_544.95, &old)?;
    let high = now[0].len();
    let row = |lat: f64| (((90.0 - lat) / 180.0 * high as f64) as usize).min(high - 1);
    let whole: Vec<Vec<f64>> = now
        .iter()
        .zip(&before)
        .map(|(now, before)| {
            // How much brighter a stretch of latitudes is now than it was.
            let more = |from: f64, to: f64| {
                let some = row(from)..=row(to);
                now[some.clone()].iter().sum::<f64>() / before[some].iter().sum::<f64>()
            };
            let (north, above, below) = (more(72.0, 69.0), more(19.0, 16.0), more(1.4, 0.2));
            let mut all: Vec<f64> = (0..high)
                .map(|y| {
                    let lat = 90.0 - (y as f64 + 0.5) / high as f64 * 180.0;
                    match lat {
                        l if l > 72.0 => before[row(l.min(84.0))] * north,
                        l if l > 16.0 => now[y],
                        l if l > 1.4 => {
                            let t = (l - 1.4) / 14.6;
                            before[y] * (below + (above - below) * t)
                        }
                        l => now[row(l.max(-86.0))],
                    }
                })
                .collect();
            all = cassini::bell(&all, cassini::SPLIT / 180.0 * high as f64);
            all
        })
        .collect();
    let eye = eye(&new.map(|f| f.1));
    let film = |v: f32| GREY * (v / GREY).powf(FILM);
    Ok((0..high)
        .map(|y| seen_by(&eye, |k| whole[k][y] as f32).map(film))
        .collect())
}

/// Hubble says what colour a latitude has, Cassini what clouds there are: how much
/// brighter each place is than its latitude, in red and in blue, as logarithms.
fn saturn(raw: &Path, size: Size) -> Result<Vec<Layer>, Any> {
    let rows = saturn_colours(raw)?;
    let of = |lat: f64, _: f64, _: f64| -> [f32; 3] {
        let y = ((0.5 - lat / PI) * rows.len() as f64 - 0.5).clamp(0.0, rows.len() as f64 - 1.001);
        let (k, f) = (y as usize, y.fract() as f32);
        std::array::from_fn(|i| rows[k][i] + (rows[k + 1][i] - rows[k][i]) * f)
    };
    let mut out = vec![layer(Kind::Colour, size.face(512), 1.0, size.fine(96), of)?];
    if size == Size::Small {
        return Ok(out);
    }
    let clouds = cassini::Clouds::new(raw)?;
    const RANGE: f32 = 0.16;
    out.push(layer(
        Kind::Slopes,
        size.face(2048),
        RANGE,
        size.fine(62),
        |lat, lon, _| {
            let of = |v: f32| (v / RANGE * 127.0 + 128.0) / 255.0;
            clouds.look(lat, lon).map(of)
        },
    )?);
    Ok(out)
}

/// The bands, caps and clouds of an ice giant against its mean colour, `by` times as strong
/// as Hubble measured (as a power, for each colour), and below what Hubble could tell apart
/// faint streaks along the wind, up to `fine` of the light, that are made up. `marks`: what
/// else is there at a latitude and longitude, as strong as it was measured.
fn livelier(
    c: Plate,
    by: f32,
    fine: f32,
    seed: u32,
    marks: impl Fn(f64, f64) -> Mark + Sync,
) -> Plate {
    // Noise of single pixels would be raised with the rest.
    let parts: Vec<Plate> = (0..3)
        .map(|k| {
            let mut one = c.clone();
            one.change(|_, _, c| [c[k].max(1e-4)]);
            bared::around(&one, 0.7f64.to_radians())
        })
        .collect();
    let (mut sum, mut all) = ([0.0f64; 3], 0.0);
    for y in 0..720 {
        let lat = (0.5 - (y as f64 + 0.5) / 720.0) * PI;
        for x in 0..180 {
            let lon = x as f64 / 180.0 * TAU;
            all += lat.cos();
            (0..3).for_each(|k| {
                sum[k] += lat.cos() * parts[k].look::<1>(lat, lon)[0].ln() as f64;
            });
        }
    }
    let mean = sum.map(|s| (s / all) as f32);
    let mut out = Plate {
        wide: 4096,
        high: 2048,
        values: 1,
        data: vec![0.0; 4096 * 2048],
        left: 0.0,
        middle: None,
    };
    let places = Plate {
        data: vec![],
        ..out.clone()
    };
    out.change(|x, y, _| {
        let (lat, lon) = places.lat_lon(x, y);
        let (s, co) = lat.sin_cos();
        let v = [co * lon.cos(), co * lon.sin(), s];
        // Long along the wind and narrow across it, bent a little, and not everywhere.
        let bend = 0.03 * noise::grown(v, (7.0, 40.0), 0.5, seed);
        let along = [v[0], v[1], 9.0 * (v[2] + bend)];
        let streaks = noise::grown(along, (26.0, 900.0), 0.72, seed + 40);
        let there = 0.35
            + 0.65
                * close(
                    -0.2,
                    0.5,
                    noise::grown(v, (3.0, 12.0), 0.6, seed + 80) as f32,
                );
        let more = fine * there * streaks as f32;
        let mark = marks(lat.to_degrees(), lon.to_degrees());
        std::array::from_fn::<f32, 3, _>(|k| {
            let v = parts[k].look::<1>(lat, lon)[0].ln();
            // Bright haze is whiter: red shows it most.
            let share = [1.5, 1.0, 0.7][k];
            // A dark spot is dark in blue, less in green, and past 700 nm it is gone. A white
            // cloud adds as much light in each colour.
            // Its darkness is raised and its colour is not, or it would be grey.
            let dark = |k: usize| (1.0 - mark.dark * [0.36, 0.68, 1.0][k]).ln();
            let white = (1.0 + mark.white * (mean[1] - v).exp()).ln();
            let off = v - mean[k] + dark(1) + white;
            (mean[k] + by * off + dark(k) - dark(1) + share * more).exp()
        })
    });
    out.round_poles()
}

/// What is at a place beside bands: how much darker it is in blue, and how much light white
/// clouds add there, against the planet's mean in green.
#[derive(Clone, Copy, Default)]
struct Mark {
    dark: f32,
    white: f32,
}

/// Neptune's spots and clouds as Voyager 2 saw them in August 1989. All are gone.
///
/// - **Great Dark Spot:** middle 20 degrees south, 30 degrees long (JPL, PIA00045), 13,000 x
///   6,600 km; 12 % darker in blue (Smith and others 1989). Green and red against blue: as
///   Hubble measured the spot of 2018 at 467 and 547 nm (Wong and others 2022, table 3), and
///   nothing beyond 700 nm (Irwin and others 2023).
/// - **Its white companion** lay on its southern edge all the time (PIA00045). How bright it is
///   was not found: by eye.
/// - **Dark Spot 2:** 53 degrees south, 22 degrees long, 3 % darker; clouds in its middle, 8
///   degrees long and up to 12 % brighter (Wong and others 2022, figure 6, clear filter). How
///   high it is from north to south: by eye.
/// - **"Scooter":** white clouds at 42 degrees south (NSSDC). Its size: by eye.
/// - **Streaks** at 29 degrees north, 50 to 200 km wide (PIA00058). Where each is, is ours.
///
/// How the three stood to each other changed by the day, as each has its own wind.
fn voyager(lat: f64, lon: f64) -> Mark {
    const GREAT: [f64; 2] = [-20.0, 20.0];
    const SECOND: [f64; 2] = [-53.0, 72.0];
    const SCOOTER: [f64; 2] = [-42.0, 48.0];
    let (s, c) = lat.to_radians().sin_cos();
    let v = [c * lon.to_radians().cos(), c * lon.to_radians().sin(), s];
    let from = |[a, o]: [f64; 2]| [(lon - o + 540.0).rem_euclid(360.0) - 180.0, lat - a];
    let ragged = noise::grown(v, (14.0, 160.0), 0.6, 871);
    // Threads along the wind, as cirrus has them.
    let threads = |lean: f64, seed: u32| {
        let along = [v[0], v[1], 14.0 * (v[2] + lean)];
        (0.55 + 0.75 * noise::grown(along, (22.0, 1500.0), 0.70, seed)).clamp(0.0, 1.5)
    };
    // 1 within an ellipse with these halves, 0 outside, with a soft edge.
    let within = |[x, y]: [f64; 2], [a, b]: [f64; 2], soft: f64, much: f64| {
        let q = (x / a).hypot(y / b) * (1.0 + much * ragged);
        close((1.0 + soft) as f32, (1.0 - soft) as f32, q as f32) as f64
    };
    let great = from(GREAT);
    // Pointed towards both ends.
    let lens = [
        great[0],
        great[1] * (1.0 + 0.45 * (great[0] / 15.0).powi(2)),
    ];
    let mut dark = 0.12 * within(lens, [15.6, 7.8], 0.24, 0.10);
    let second = from(SECOND);
    dark += 0.03 * within(second, [11.0, 3.6], 0.25, 0.05);
    let mut white = 0.0;
    // The companion follows the edge of the spot: thick below its middle, thin to both ends.
    if great[0].abs() < 22.0 && great[1].abs() < 16.0 {
        let edge = |x: f64, by: f64| -by * (1.0 - (x / 19.0).powi(2)).max(0.0).sqrt();
        let one = |x: f64, y: f64, long: f64, thick: f64, by: f64| {
            let far = (great[1] - edge(great[0], by) - y) / thick;
            (-far * far - ((great[0] - x) / long).powi(4)).exp()
        };
        let bend = 0.02 * (great[0] / 15.0).powi(2);
        let of = [
            0.34 * one(1.0, -0.4, 9.0, 1.15, 8.2),
            0.20 * one(5.0, -2.0, 7.0, 0.55, 8.2),
            0.16 * one(-8.0, 0.6, 5.0, 0.40, 8.2),
            // Smaller ones at its rim and over it.
            0.12 * one(-11.0, 13.6, 3.0, 0.40, 8.2),
            0.10 * one(9.0, 15.4, 4.0, 0.35, 8.2),
        ];
        white += of.iter().sum::<f64>() * threads(bend, 881);
    }
    // Thin ones that trail off to the east.
    if (4.0..46.0).contains(&great[0]) && great[1].abs() < 12.0 {
        let x = great[0] - 4.0;
        let one = |from: f64, falls: f64, thick: f64, long: f64| {
            let far = (great[1] - from + falls * x + 0.5 * ragged) / thick;
            (-far * far).exp() * close(0.0, 6.0, x as f32) as f64 * (1.0 - x / long).max(0.0)
        };
        let all = 0.15 * one(-6.5, 0.10, 0.30, 40.0)
            + 0.11 * one(-4.0, 0.03, 0.25, 32.0)
            + 0.11 * one(7.0, 0.12, 0.25, 36.0);
        white += all * threads(0.0, 931);
    }
    white += 0.15 * within(second, [4.2, 1.3], 0.7, 0.25) * threads(0.0, 891);
    let scooter = from(SCOOTER);
    if scooter[0].abs() < 12.0 && scooter[1].abs() < 6.0 {
        let part = |y: f64, x: f64, long: f64, thick: f64| {
            let [a, b] = [(scooter[0] - x) / long, (scooter[1] - y) / thick];
            (-a * a - b * b).exp()
        };
        let all =
            part(0.9, 0.8, 2.6, 0.45) + part(-0.1, 0.0, 3.8, 0.45) + part(-1.1, -0.8, 5.0, 0.5);
        white += 0.13 * all * threads(0.0, 901);
    }
    if (24.0..34.0).contains(&lat) {
        let there = noise::grown(v, (3.0, 9.0), 0.6, 911);
        let along = [v[0], v[1], 60.0 * v[2]];
        let peak = noise::grown(along, (9.0, 700.0), 0.8, 921);
        let wide = close(5.0, 2.0, (lat - 29.0).abs() as f32) as f64;
        white += 0.13
            * wide
            * close(0.1, 0.7, there as f32) as f64
            * close(0.6, 1.5, peak as f32) as f64;
    }
    Mark {
        dark: dark as f32,
        white: white as f32,
    }
}

fn uranus(raw: &Path, size: Size) -> Result<Vec<Layer>, Any> {
    let filters = [
        ("f467m", 467.0, 0.00315),
        ("f547m", 547.0, 0.00280),
        ("fq619n", 619.0, 0.00170),
        ("f657n", 657.0, 0.00437),
    ];
    // Its ring crossed the picture along the equator and left dots there.
    let c = hubble(raw, "uranus-hst-2026a", &filters, |lat| lat > 7.0)?;
    let c = livelier(c, 1.8, 0.030, 700, |_, _| Mark::default());
    Ok(vec![colour(&c, size.face(1024), 90)?])
}

fn neptune(raw: &Path, size: Size) -> Result<Vec<Layer>, Any> {
    let filters = [
        ("f467m", 467.0, 0.00495),
        ("f547m", 547.0, 0.00257),
        ("fq619n", 619.0, 0.00161),
        ("f657n", 657.0, 0.00413),
    ];
    let c = hubble(raw, "neptune-hst-2026a", &filters, |lat| lat < 22.0)?;
    let c = livelier(c, 2.6, 0.045, 800, voyager);
    Ok(vec![colour(&c, size.face(1024), 90)?])
}

fn of_a_world(raw: &Path, world: World, size: Size) -> Result<Vec<Layer>, Any> {
    match world {
        World::Mercury => mercury(raw, size),
        World::Venus => venus(raw, size),
        World::Earth => earth(raw, size),
        World::Moon => moon(raw, size),
        World::Mars => mars(raw, size),
        World::Jupiter => jupiter(raw, size),
        World::Saturn => saturn(raw, size),
        World::Uranus => uranus(raw, size),
        World::Neptune => neptune(raw, size),
    }
}

fn main() -> Result<(), Any> {
    let mut size = Size::Usual;
    let (mut paths, mut names, mut small) = (vec![], vec![], None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--large" => size = Size::Large,
            "--small" => {
                size = Size::Small;
                small = Some(args.next().ok_or("--small needs a file")?);
            }
            _ if paths.len() < 2 && small.is_none() || paths.is_empty() => paths.push(a),
            _ => names.push(a.to_lowercase()),
        }
    }
    let raw = PathBuf::from(
        paths
            .first()
            .ok_or("planet_maps RAW OUT [--large] [NAME...]")?,
    );
    let wanted = |b: &Body| {
        let name = b.name().to_lowercase();
        names.is_empty() || names.contains(&name)
    };
    let mut made = vec![];
    for body in (0..BODIES).filter_map(Body::of).filter(wanted) {
        println!("{}", body.name());
        let layers = match body.world() {
            None => match moons::made(&raw, body.name(), size) {
                Ok(layers) => layers,
                // Those that have no map yet are only missed if they were asked for.
                Err(e) if names.is_empty() => {
                    println!("  left out: {e}");
                    continue;
                }
                Err(e) => return Err(e),
            },
            Some(world) => of_a_world(&raw, world, size)?,
        };
        let map = Map { body, layers };
        if small.is_none() {
            let out = PathBuf::from(paths.get(1).ok_or("where to?")?);
            std::fs::create_dir_all(&out)?;
            let name = body.file();
            let bytes = map.encode();
            // Read back, as the program will.
            let again = Map::decode(&bytes)?;
            assert!(again == map);
            std::fs::write(out.join(&name), &bytes)?;
            let sum = Sha256::digest(&bytes);
            let sum: String = sum.iter().map(|b| format!("{b:02x}")).collect();
            println!("  {name}: {} bytes, SHA-256 {sum}", bytes.len());
        } else {
            made.push(map);
        }
    }
    if let Some(path) = small {
        let bytes = planet_map::join(&made);
        println!("{path}: {} bytes", bytes.len());
        std::fs::write(path, bytes)?;
    }
    Ok(())
}
