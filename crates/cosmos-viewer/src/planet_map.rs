//! The planets' maps as files, and how they are made ready for the graphics card
//! (ADR-056). Only bytes in and bytes out here: `planet_draw.rs` has the card.
//!
//! **A map lies on a cube** whose texels all cover the same angle, as the Sun's
//! do (ADR-055): six square pictures, with no seam and no pinched poles. A
//! texel's direction is the way that is up there, so its latitude is the one of
//! maps of Earth (planetographic) also on a body that is not round.
//!
//! **A file** has the pictures of one body as JPEG, and next to nothing else:
//!
//! ```text
//! "COSMAPS1", number of the body, how many layers
//! each layer: what it is, pixels along a face, the range of its values, and the
//!             lengths of its six pictures
//! the pictures
//! FNV-1a 64 of all that
//! ```
//!
//! All numbers are 32 bits and little-endian. Two values for each texel stand one
//! above the other in a grey picture. A file is refused whole if anything in it is
//! not as it should be.

use cosmos_core::hash::StableHasher;
use cosmos_reference::planets::World;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

const MAGIC: &[u8; 8] = b"COSMAPS1";
/// Pixels along a face.
pub const LEAST_FACE: u32 = 16;
pub const MOST_FACE: u32 = 4096;
/// Bytes of a file and of one picture in it.
pub const MOST_FILE: u64 = 250 << 20;
const MOST_PICTURE: u32 = 40 << 20;
const MOST_LAYERS: u32 = 4;

/// The bodies that have maps, in the order of their numbers.
pub const WORLDS: [World; 9] = [
    World::Mercury,
    World::Venus,
    World::Earth,
    World::Moon,
    World::Mars,
    World::Jupiter,
    World::Saturn,
    World::Uranus,
    World::Neptune,
];

/// The moons and other small worlds that have maps, in the order of their numbers, which go on after those of
/// [`WORLDS`]. New ones go to the end: files name a body by its number.
pub const MOONS: [&str; 60] = [
    "Mimas",
    "Enceladus",
    "Tethys",
    "Dione",
    "Rhea",
    "Titan",
    "Iapetus",
    "Io",
    "Europa",
    "Ganymede",
    "Callisto",
    "Triton",
    "Phobos",
    "Deimos",
    "Miranda",
    "Ariel",
    "Umbriel",
    "Titania",
    "Oberon",
    "Pluto",
    "Charon",
    // Of these the program makes a surface itself where there is no file (`made.rs`).
    "Ceres",
    "Vesta",
    "Pallas",
    "Hygiea",
    "Eris",
    "Juno",
    "Psyche",
    "Sylvia",
    "Davida",
    "Interamnia",
    "Phaethon",
    "Lutetia",
    "Ida",
    "Mathilde",
    "Eros",
    "Gaspra",
    "Itokawa",
    "Toutatis",
    "Donaldjohanson",
    "Dinkinesh",
    "Didymos",
    "Bennu",
    "Ryugu",
    "Arrokoth",
    "Kleopatra",
    "Hektor",
    "Patroclus",
    "Chariklo",
    "Hilda",
    "Achilles",
    "Chiron",
    "Eurybates",
    "Apophis",
    "Haumea",
    "Makemake",
    "Quaoar",
    "Sedna",
    "Orcus",
    "Gonggong",
];

/// How many bodies have numbers.
pub const BODIES: usize = WORLDS.len() + MOONS.len();

/// Its number in [`WORLDS`].
pub fn number(world: World) -> usize {
    WORLDS.iter().position(|w| *w == world).expect("listed")
}

/// A body that may have a map: one of [`WORLDS`] or of [`MOONS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Body(u8);

impl From<World> for Body {
    fn from(world: World) -> Self {
        Self(number(world) as u8)
    }
}

#[allow(dead_code)]
impl Body {
    /// The moon of this name.
    pub fn moon(name: &str) -> Option<Self> {
        let k = MOONS.iter().position(|m| *m == name)?;
        Some(Self((WORLDS.len() + k) as u8))
    }

    /// Any of them.
    #[allow(dead_code)]
    pub fn named(name: &str) -> Option<Self> {
        (0..BODIES).filter_map(Self::of).find(|b| b.name() == name)
    }

    pub fn of(number: usize) -> Option<Self> {
        (number < BODIES).then_some(Self(number as u8))
    }

    pub fn number(self) -> usize {
        self.0 as usize
    }

    /// `None`: a moon other than ours.
    pub fn world(self) -> Option<World> {
        WORLDS.get(self.number()).copied()
    }

    pub fn name(self) -> &'static str {
        match self.world() {
            Some(w) => w.facts().name,
            None => MOONS[self.number() - WORLDS.len()],
        }
    }

    pub fn file(self) -> String {
        format!("{}.map", self.name().to_lowercase())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Red, green and blue as a screen takes them (sRGB).
    Colour = 0,
    /// How steeply the ground rises to the east and to the north, as metres for
    /// each metre, from minus to plus the layer's range.
    Slopes = 1,
    /// How much of the ground clouds hide.
    Clouds = 2,
    /// Lights at night, and where there is water.
    Night = 3,
    /// How high the ground is, in radii, from minus to plus the layer's range. Eight
    /// bits are too few for shadows of low hills: the second picture has what is left
    /// over from the first in steps [`FINER`] times as fine.
    Heights = 4,
}

/// See [`Kind::Heights`].
pub const FINER: f32 = 16.0;

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Colour,
        Kind::Slopes,
        Kind::Clouds,
        Kind::Night,
        Kind::Heights,
    ];

    /// Values for each texel.
    pub fn values(self) -> usize {
        match self {
            Kind::Colour => 3,
            Kind::Slopes | Kind::Night | Kind::Heights => 2,
            Kind::Clouds => 1,
        }
    }

    /// Bytes on the card for a square of four by four texels, for those that are packed.
    pub fn block(self) -> usize {
        match self {
            Kind::Clouds => 8,
            _ => 16,
        }
    }

    /// Whether the card gets it packed, if it knows how. Heights have to be exact.
    pub fn packs(self) -> bool {
        self != Kind::Heights
    }

    /// Height of a picture, in faces.
    pub fn rows(self) -> u32 {
        match self {
            Kind::Slopes | Kind::Night | Kind::Heights => 2,
            _ => 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub kind: Kind,
    pub face: u32,
    pub range: f32,
    /// JPEG files in the order of a cube map: +x, -x, +y, -y, +z, -z.
    pub faces: [Vec<u8>; 6],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    pub body: Body,
    pub layers: Vec<Layer>,
}

// `encode`, `join` and `way` are for the tool that makes maps, which includes this
// file, and for tests.
#[allow(dead_code)]
impl Map {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        let mut put = |x: u32| out.extend(x.to_le_bytes());
        put(self.body.number() as u32);
        put(self.layers.len() as u32);
        for l in &self.layers {
            put(l.kind as u32);
            put(l.face);
            put(l.range.to_bits());
            l.faces.iter().for_each(|f| put(f.len() as u32));
        }
        for face in self.layers.iter().flat_map(|l| &l.faces) {
            out.extend(face);
        }
        out.extend(sum(&out).to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let short = || "it is cut off".to_string();
        if bytes.len() as u64 > MOST_FILE {
            return Err("it is too large".into());
        }
        let end = bytes.len().checked_sub(8).ok_or_else(short)?;
        let (inside, told) = bytes.split_at(end);
        if !inside.starts_with(MAGIC) {
            return Err("it is not a map of this program".into());
        }
        if sum(inside).to_le_bytes() != told {
            return Err("it is damaged: its checksum is wrong".into());
        }
        let mut at = MAGIC.len();
        let mut take = || {
            let four = inside.get(at..at + 4).ok_or_else(short)?;
            at += 4;
            Ok::<u32, String>(u32::from_le_bytes(four.try_into().expect("four")))
        };
        let body = Body::of(take()? as usize).ok_or("it is of no known body")?;
        let count = take()?;
        if !(1..=MOST_LAYERS).contains(&count) {
            return Err(format!("it has {count} layers"));
        }
        let mut heads = vec![];
        for _ in 0..count {
            let kind = take()?;
            let kind = *Kind::ALL.get(kind as usize).ok_or("an unknown layer")?;
            let face = take()?;
            if !face.is_power_of_two() || !(LEAST_FACE..=MOST_FACE).contains(&face) {
                return Err(format!("a face of {face} pixels"));
            }
            let range = f32::from_bits(take()?);
            if !(range > 0.0 && range < 100.0) {
                return Err("a range that cannot be".into());
            }
            let mut long = [0; 6];
            for l in &mut long {
                *l = take()?;
                if *l == 0 || *l > MOST_PICTURE {
                    return Err("a picture of a length that cannot be".into());
                }
            }
            if heads.iter().any(|h: &(Kind, _, _, _)| h.0 == kind) {
                return Err("a layer twice".into());
            }
            heads.push((kind, face, range, long));
        }
        let mut layers = vec![];
        for (kind, face, range, long) in heads {
            let mut faces: [Vec<u8>; 6] = Default::default();
            for (f, n) in faces.iter_mut().zip(long) {
                let to = at + n as usize;
                *f = inside.get(at..to).ok_or_else(short)?.to_vec();
                at = to;
            }
            layers.push(Layer {
                kind,
                face,
                range,
                faces,
            });
        }
        if at != inside.len() {
            return Err("there is more in it than it says".into());
        }
        Ok(Self { body, layers })
    }

    pub fn layer(&self, kind: Kind) -> Option<&Layer> {
        self.layers.iter().find(|l| l.kind == kind)
    }
}

fn sum(bytes: &[u8]) -> u64 {
    let mut h = StableHasher::default();
    h.bytes(bytes);
    h.finish()
}

/// Several maps in one file, each with its length before it.
#[allow(dead_code)]
pub fn join(maps: &[Map]) -> Vec<u8> {
    let mut out = vec![];
    for m in maps.iter().map(Map::encode) {
        out.extend((m.len() as u32).to_le_bytes());
        out.extend(m);
    }
    out
}

pub fn split(mut bytes: &[u8]) -> Result<Vec<Map>, String> {
    let mut maps = vec![];
    while let Some((long, rest)) = bytes.split_first_chunk() {
        let long = u32::from_le_bytes(*long) as usize;
        let one = rest.get(..long).ok_or("it is cut off")?;
        maps.push(Map::decode(one)?);
        bytes = &rest[long..];
    }
    Ok(maps)
}

// ------------------------------------------------------------------ the cube

/// The direction in the middle of texel `(x, y)` of `face`, not of length 1. As
/// graphics cards count a cube's faces, with even angles.
#[allow(dead_code)]
pub fn way(face: usize, x: f64, y: f64, size: u32) -> [f64; 3] {
    let even = |t: f64| ((2.0 * t / size as f64 - 1.0) * std::f64::consts::FRAC_PI_4).tan();
    let (s, t) = (even(x), even(y));
    match face {
        0 => [1.0, -t, -s],
        1 => [-1.0, -t, s],
        2 => [s, 1.0, t],
        3 => [s, -1.0, -t],
        4 => [s, -t, 1.0],
        _ => [-s, -t, -1.0],
    }
}

/// The face that a direction meets, and where on it, 0 to 1 across and down.
#[allow(dead_code)]
pub fn spot([x, y, z]: [f64; 3]) -> (usize, f64, f64) {
    let (ax, ay, az) = (x.abs(), y.abs(), z.abs());
    let (face, s, t, m) = if ax >= ay && ax >= az {
        if x > 0.0 {
            (0, -z, -y, ax)
        } else {
            (1, z, -y, ax)
        }
    } else if ay >= az {
        if y > 0.0 {
            (2, x, z, ay)
        } else {
            (3, x, -z, ay)
        }
    } else if z > 0.0 {
        (4, x, -y, az)
    } else {
        (5, -x, -y, az)
    };
    let even = |q: f64| 0.5 + (q / m).atan() / std::f64::consts::FRAC_PI_2;
    (face, even(s), even(t))
}

// ------------------------------------------------------------------ pictures

/// The texels of a face, value by value. The picture has to be of just the size
/// and kind that the layer has.
pub fn pixels(layer: &Layer, face: usize) -> Result<Vec<u8>, String> {
    let (wide, high) = (
        layer.face as usize,
        (layer.face * layer.kind.rows()) as usize,
    );
    let to = match layer.kind {
        Kind::Colour => ColorSpace::RGB,
        _ => ColorSpace::Luma,
    };
    let options = DecoderOptions::default()
        .set_max_width(wide)
        .set_max_height(high)
        .set_strict_mode(true)
        .jpeg_set_out_colorspace(to);
    let bytes = &layer.faces[face];
    let mut jpeg = JpegDecoder::new_with_options(ZCursor::new(bytes.as_slice()), options);
    let bad = |e| format!("a picture in it cannot be read: {e}");
    jpeg.decode_headers().map_err(bad)?;
    let same = |i: zune_jpeg::ImageInfo| (i.width as usize, i.height as usize) == (wide, high);
    if !jpeg.info().is_some_and(same) {
        return Err("a picture in it has the wrong size".into());
    }
    let data = jpeg.decode().map_err(bad)?;
    if data.len() != wide * high * to.num_components() {
        return Err("a picture in it has the wrong kind of pixels".into());
    }
    if layer.kind.rows() == 1 {
        return Ok(data);
    }
    // One above the other to side by side.
    let (a, b) = data.split_at(wide * wide);
    Ok(a.iter().zip(b).flat_map(|(a, b)| [*a, *b]).collect())
}

/// Half as many texels each way, `values` to a texel. Colours are averaged as
/// light, near enough as squares.
fn half(from: &[u8], size: usize, values: usize) -> Vec<u8> {
    let light = values == 3;
    let mut out = Vec::with_capacity(from.len() / 4);
    for y in (0..size).step_by(2) {
        let (a, b) = (&from[y * size * values..], &from[(y + 1) * size * values..]);
        for x in (0..size * values).step_by(2 * values) {
            for v in x..x + values {
                let four = [a[v], a[v + values], b[v], b[v + values]].map(u32::from);
                out.push(if light {
                    let mean = four.iter().map(|c| c * c).sum::<u32>() as f32 * 0.25;
                    (mean.sqrt() + 0.5) as u8
                } else {
                    ((four.iter().sum::<u32>() + 2) >> 2) as u8
                });
            }
        }
    }
    out
}

/// How many sizes a face of `size` pixels comes in, down to 4.
pub fn levels(size: u32) -> u32 {
    size.trailing_zeros() - 1
}

/// Bytes on the card for all six faces in all sizes.
pub fn room(kind: Kind, size: u32, packed: bool) -> u64 {
    let one = |k: u32| {
        let n = (size >> k) as u64;
        match packed && kind.packs() {
            true => (n / 4) * (n / 4) * kind.block() as u64,
            false => n * n * plain(kind) as u64,
        }
    };
    6 * (0..levels(size)).map(one).sum::<u64>()
}

/// Bytes for each texel where the card knows no compressed pictures.
pub fn plain(kind: Kind) -> usize {
    match kind {
        Kind::Colour => 4,
        k => k.values(),
    }
}

/// One face in all its sizes, the largest first, as the card takes it.
pub fn face(layer: &Layer, face: usize, packed: bool) -> Result<Vec<Vec<u8>>, String> {
    let data = pixels(layer, face)?;
    Ok(sizes(layer.kind, layer.face, data, packed))
}

/// The same for texels that are there already, `size` along each side.
pub fn sizes(kind: Kind, size: u32, mut data: Vec<u8>, packed: bool) -> Vec<Vec<u8>> {
    if kind == Kind::Heights {
        return heights(&data, size as usize);
    }
    let values = kind.values();
    let count = levels(size);
    let mut size = size as usize;
    let mut out = vec![];
    for k in 0..count {
        if k > 0 {
            data = half(&data, size, values);
            size /= 2;
        }
        out.push(match packed {
            true => pack(&data, size, kind),
            false if kind == Kind::Colour => {
                let texels = data.as_chunks::<3>().0.iter();
                texels.flat_map(|c| [c[0], c[1], c[2], 255]).collect()
            }
            false => data.clone(),
        });
    }
    out
}

/// Light from 0 to 1 as a screen takes it.
#[allow(dead_code)]
pub fn screen(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// A height from -1 to 1 out of its two bytes.
pub fn height(coarse: u8, fine: u8) -> f32 {
    ((coarse as f32 - 128.0) + (fine as f32 - 128.0) / FINER) / 127.0
}

/// Slopes in all sizes, against their range, as numbers of 16 bits: for ground that is too
/// steep for eight. What the shader reads is as from two bytes.
#[allow(dead_code)]
pub fn fine_slopes(mut now: Vec<[f32; 2]>, mut size: usize) -> Vec<Vec<u8>> {
    let mut out = vec![];
    for k in 0..levels(size as u32) {
        if k > 0 {
            let one = |k: usize| {
                let (x, y) = (2 * (k % (size / 2)), 2 * (k / (size / 2)));
                let at = |x: usize, y: usize| now[y * size + x];
                let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
                [0, 1].map(|i| 0.25 * four.iter().map(|s| s[i]).sum::<f32>())
            };
            now = (0..size * size / 4).map(one).collect();
            size /= 2;
        }
        let of = |s: f32| (s.clamp(-1.0, 1.0) * 127.0 + 128.0) / 255.0;
        let all = now.iter().flatten();
        out.push(all.flat_map(|s| short(of(*s)).to_le_bytes()).collect());
    }
    out
}

/// Heights in all sizes as numbers of 16 bits.
fn heights(data: &[u8], mut size: usize) -> Vec<Vec<u8>> {
    let mut now: Vec<f32> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[a, b]| height(*a, *b))
        .collect();
    let mut out = vec![];
    for k in 0..levels(size as u32) {
        if k > 0 {
            let at = |x: usize, y: usize| now[y * size + x];
            let one = |k: usize| {
                let (x, y) = (2 * (k % (size / 2)), 2 * (k / (size / 2)));
                0.25 * (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1))
            };
            now = (0..size * size / 4).map(one).collect();
            size /= 2;
        }
        out.push(now.iter().flat_map(|h| short(*h).to_le_bytes()).collect());
    }
    out
}

/// `x`, which is below 2 in size, as a number of 16 bits (IEEE half), rounded.
pub fn short(x: f32) -> u16 {
    let sign = if x < 0.0 { 0x8000 } else { 0 };
    let a = x.abs().min(1.999);
    if a < 2f32.powi(-14) {
        return sign | (a * 2f32.powi(24)).round() as u16;
    }
    let bits = a.to_bits();
    // Rounding may carry into the exponent, which is as it should be.
    let short = ((bits + 0x1000) >> 13) - ((127 - 15) << 10);
    sign | short as u16
}

// ------------------------------------------------------------------ compression

/// The picture in squares of four by four: BC7 for colours, BC5 for two values,
/// BC4 for one.
fn pack(data: &[u8], size: usize, kind: Kind) -> Vec<u8> {
    let values = kind.values();
    let mut out = Vec::with_capacity(size * size / 16 * kind.block());
    for y in (0..size).step_by(4) {
        for x in (0..size).step_by(4) {
            let mut block = [[0u8; 16]; 3];
            for (k, j) in (0..16).map(|k| (k, k / 4)) {
                let at = ((y + j) * size + x + k % 4) * values;
                for v in 0..values {
                    block[v][k] = data[at + v];
                }
            }
            match kind {
                Kind::Colour => out.extend(colours(&block)),
                Kind::Clouds => out.extend(greys(&block[0])),
                _ => {
                    out.extend(greys(&block[0]));
                    out.extend(greys(&block[1]));
                }
            }
        }
    }
    out
}

/// A square of one value: BC4. Two ends and for each texel one of eight steps
/// between them.
fn greys(v: &[u8; 16]) -> [u8; 8] {
    let (hi, lo) = (*v.iter().max().unwrap(), *v.iter().min().unwrap());
    let mut out = [0; 8];
    (out[0], out[1]) = (hi, lo);
    if hi == lo {
        return out;
    }
    let (wide, mut bits) = ((hi - lo) as u32, 0u64);
    for (k, x) in v.iter().enumerate() {
        // Steps down from the upper end: 0 and 7 are the ends, coded 0 and 1.
        let step = ((hi - x) as u32 * 14 + wide) / (2 * wide);
        let code = match step {
            0 => 0,
            7 => 1,
            s => s + 1,
        };
        bits |= (code as u64) << (3 * k);
    }
    out[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    out
}

/// How far along sixteen steps between two ends are, in 64ths.
const STEPS: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

/// A square of colours: BC7 in its mode 6, one line through the space of colours
/// with sixteen steps on it. The other modes would do sharp edges between three
/// colours better, and there are few of those on a planet.
fn colours(c: &[[u8; 16]; 3]) -> [u8; 16] {
    let v: [[f32; 16]; 3] = c.map(|c| c.map(f32::from));
    let mean = v.map(|v| v.iter().sum::<f32>() / 16.0);
    // The way in which they differ most, by going round the covariance.
    let mut cov = [[0.0f32; 3]; 3];
    let apart = |k: usize| -> [f32; 3] { std::array::from_fn(|i| v[i][k] - mean[i]) };
    for d in (0..16).map(apart) {
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] += d[i] * d[j];
            }
        }
    }
    let mut axis = [0.6f32, 0.6, 0.5];
    for _ in 0..4 {
        let next: [f32; 3] = std::array::from_fn(|i| (0..3).map(|j| cov[i][j] * axis[j]).sum());
        let long = next.iter().map(|x| x * x).sum::<f32>().sqrt();
        if long < 1e-6 {
            break;
        }
        axis = next.map(|x| x / long);
    }
    let along: [f32; 16] =
        std::array::from_fn(|k| (0..3).map(|i| (v[i][k] - mean[i]) * axis[i]).sum());
    let lo = along.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = along.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut ends = [lo, hi].map(|a| std::array::from_fn(|i| mean[i] + axis[i] * a));
    // Once better: the ends that fit the steps taken best.
    let mut taken = choose(&v, &quantized(&ends));
    if hi - lo > 2.0 {
        let (mut aa, mut ab, mut bb) = (0.0f32, 0.0f32, 0.0f32);
        let (mut x, mut y) = ([0.0f32; 3], [0.0f32; 3]);
        for k in 0..16 {
            let b = STEPS[taken[k]] as f32 / 64.0;
            let a = 1.0 - b;
            (aa, ab, bb) = (aa + a * a, ab + a * b, bb + b * b);
            for i in 0..3 {
                x[i] += a * v[i][k];
                y[i] += b * v[i][k];
            }
        }
        let det = aa * bb - ab * ab;
        if det > 1e-3 {
            ends = [
                std::array::from_fn(|i| (bb * x[i] - ab * y[i]) / det),
                std::array::from_fn(|i| (aa * y[i] - ab * x[i]) / det),
            ];
            taken = choose(&v, &quantized(&ends));
        }
    }
    let mut q = quantized(&ends);
    // The first texel's step has one bit less, so it has to be below 8.
    if taken[0] >= 8 {
        q.swap(0, 1);
        taken = taken.map(|s| 15 - s);
    }
    let (mut bits, mut at) = (0u128, 0);
    let mut put = |x: u32, n: u32| {
        bits |= (x as u128) << at;
        at += n;
    };
    put(1 << 6, 7);
    for i in 0..3 {
        put(q[0].0[i], 7);
        put(q[1].0[i], 7);
    }
    put(127, 7);
    put(127, 7);
    put(q[0].1, 1);
    put(q[1].1, 1);
    for (k, s) in taken.iter().enumerate() {
        put(*s as u32, if k == 0 { 3 } else { 4 });
    }
    bits.to_le_bytes()
}

/// An end with 7 bits for each colour and one that they share.
type End = ([u32; 3], u32);

fn quantized(ends: &[[f32; 3]; 2]) -> [End; 2] {
    ends.map(|e| {
        let with = |p: u32| {
            let q = e.map(|x| (((x - p as f32) * 0.5).round() as i32).clamp(0, 127) as u32);
            let off: f32 = (0..3).map(|i| ((q[i] * 2 + p) as f32 - e[i]).powi(2)).sum();
            ((q, p), off)
        };
        let (a, b) = (with(0), with(1));
        if a.1 <= b.1 { a.0 } else { b.0 }
    })
}

/// The nearest step for each texel.
fn choose(v: &[[f32; 16]; 3], ends: &[End; 2]) -> [usize; 16] {
    let [a, b] = ends.map(|(q, p)| q.map(|q| (q * 2 + p) as f32));
    let way: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
    let long: f32 = way.iter().map(|x| x * x).sum();
    if long < 0.5 {
        return [0; 16];
    }
    std::array::from_fn(|k| {
        let t: f32 = (0..3).map(|i| (v[i][k] - a[i]) * way[i]).sum::<f32>() / long;
        (t * 15.0).round().clamp(0.0, 15.0) as usize
    })
}

#[cfg(test)]
#[path = "planet_map/tests.rs"]
mod tests;
