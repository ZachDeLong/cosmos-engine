//! A star as a body in the scene, from a dot to more than the screen
//! (docs/FLIGHT.md, section 1). The shaders are Rust too, in
//! `shaders/cosmos-sun`; that file says what each pass does.
//!
//! All of it is decoration: a [`Star`] is a temperature, a radius and a list of
//! spots, and what is drawn follows from these and the time. The same star at
//! the same time gives the same picture. No simulation is read or touched.
//!
//! [`Pipes`] are made once, a [`Sun`] for every star. In a frame:
//!
//! ```ignore
//! let pipes = Pipes::new(&device, &queue, HDR_FORMAT, Depth { format, compare });
//! let mut sun = Sun::new(&device, &queue, &pipes, Star::sun(), pipes.grade());
//!
//! // Every frame, before the scene's pass: paints what is needed soon.
//! let seen = Seen { view: &view, middle, turn, minutes, eye: 0.0, light: None, outshine: 1.0 };
//! sun.prepare(&device, &queue, &mut encoder, &pipes, &seen);
//! // Into the scene's pass, after what lies behind the star. It writes depth,
//! // and leaves its own bind groups and pipeline set.
//! sun.draw(&pipes, &mut pass);
//! // After that pass, once for all stars: light that spreads.
//! spread.encode(&device, &mut encoder, &pipes, &hdr, size);
//! ```
//!
//! `middle` is the star's middle from the eye in Mm, taken in f64: nothing here
//! needs to know where the origin is. `minutes` is the time on the star's
//! surface, a clock of its own that runs a minute a second whatever the scene's
//! date does. A frame may be as slow as [`Grade`] lets it; if the card falls
//! behind, call [`Sun::set_share`] with less.

use glam::{DMat3, DQuat, DVec3, Mat3, Mat4, Vec3, Vec4};

/// `shape.rs` names the one that the shaders use.
#[allow(dead_code)]
trait Float {}
#[path = "sun_above.rs"]
mod above;
#[path = "sun_extreme.rs"]
pub mod extreme;
#[path = "sun_rhythm.rs"]
pub mod rhythm;
#[allow(dead_code, clippy::manual_clamp)]
#[path = "../../../shaders/cosmos-sun/src/shape.rs"]
pub mod shape;
use above::Above;

/// SPIR-V built from `shaders/cosmos-sun` (see docs/DEVELOPING.md, GPU).
pub const SUN_SPV: &[u8] = include_bytes!("../shaders/cosmos_sun.spv");

/// Radius of the Sun in Mm (1,000 km), the unit of length here.
pub const SUN_RADIUS: f64 = 695.7;
/// Kilometres of it.
pub const KM: f64 = 1000.0;

/// What a click on the star's name says.
pub const HONEST: &str = "Drawn, not simulated. Through a hydrogen filter, in warmer colours. \
                          Loops far too bright. Surface slowed to a minute a second.";
/// The same for our Sun, which has the colours of another filter.
pub const HONEST_SUN: &str = "Drawn, not simulated. In the ember colours that NASA gives to \
                              ultraviolet light. Loops far too bright. Flares come as often as \
                              satellites count them. Surface slowed to a minute a second.";
/// The same with the eye's view, for a Sun without a filter.
pub const HONEST_EYE: &str = "Drawn, not simulated. As the eye would see it behind a dark glass. \
                              Which spots there are is made up. Surface slowed to a minute a second.";
/// For a star that hides in its own wind.
pub const HONEST_WIND: &str = "Drawn, not simulated. Its light comes from inside its own wind, so it \
                               has no surface to see. The clumps are made up, and far too slow.";

// ------------------------------------------------------------------ the star

/// A dark spot. Lengths in Mm.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: DVec3,
    /// Radius of the dark middle and of the whole.
    pub umbra: f64,
    pub whole: f64,
    /// Which way its field points.
    pub sign: f64,
    pub group: usize,
}

/// What a star is drawn from.
#[derive(Clone, Debug)]
pub struct Star {
    /// Temperature in kelvin, and radius in Mm.
    pub kelvin: f64,
    pub radius: f64,
    /// Width of a grain, and how much its light varies (rms, at 550 nm).
    pub grain: f64,
    pub contrast: f64,
    pub spot_kelvin: f64,
    pub spots: Vec<Spot>,
    /// Scale of everything the filter shows, 1 for the Sun.
    pub scale: f64,
    /// Brightness of the middle of its disc on screen when it fills it.
    pub shine: f64,
    /// Now and then there is a flare over one of its groups of spots.
    pub flares: bool,
    /// So many of class C or more in a day, on the side that one sees.
    pub a_day: f64,
    /// Which of all the ways that its flares could follow each other it is.
    pub seed: i32,
    /// Hides in its own wind (Wolf-Rayet): no edge, grains or spots.
    pub wind: bool,
    /// Where in the noise its dark threads are.
    pub shift: Vec3,
    /// How high its clouds reach, 1 for the usual Sun.
    pub tall: f64,
}

/// How active the Sun is: that goes up and down in some eleven years.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Activity {
    /// As in 2009, when on most days there was no spot at all.
    Quiet,
    /// As on an average day of 2023.
    Usual,
    /// As from 5 to 11 August 2024, at the peak. Who comes here for the first time finds this.
    #[default]
    Very,
}

impl Activity {
    pub const ALL: [Self; 3] = [Self::Quiet, Self::Usual, Self::Very];
}

/// From where the Sun is seen when a flight from the start of the planets ends, as a
/// longitude on it: there the side is that faced the Earth.
const FACE: f64 = -90.0;

/// A place on a star by longitude and latitude in degrees. The axis is z.
pub fn place(lon: f64, lat: f64) -> DVec3 {
    let (sa, ca) = lon.to_radians().sin_cos();
    let (sb, cb) = lat.to_radians().sin_cos();
    DVec3::new(ca * cb, sa * cb, sb)
}

impl Star {
    /// The Sun. Which spots it has is made up.
    pub fn sun() -> Self {
        let mut s = Self {
            kelvin: 5772.0,
            radius: SUN_RADIUS,
            grain: 1.3,
            contrast: 0.16,
            spot_kelvin: 4100.0,
            spots: vec![],
            scale: 1.0,
            shine: 2.1,
            flares: true,
            a_day: rhythm::A_DAY[1],
            seed: 1,
            wind: false,
            shift: Vec3::new(3.3, 8.1, 1.7),
            tall: 1.0,
        };
        for (lon, lat, umbra, apart) in [
            (14.0, 17.0, 10.0, 62.0),
            (-31.0, -14.0, 7.5, 50.0),
            (-52.0, 22.0, 5.5, 40.0),
            (47.0, -21.0, 6.0, 42.0),
            (79.0, 15.0, 7.0, 46.0),
            (-77.0, -13.0, 7.0, 46.0),
            // The far side.
            (128.0, -18.0, 8.5, 56.0),
            (164.0, 12.0, 5.5, 38.0),
            (-151.0, 19.0, 9.0, 60.0),
            (-118.0, -11.0, 6.0, 44.0),
        ] {
            s.group(lon, lat, umbra, apart);
        }
        s
    }

    /// The Sun as active as that.
    pub fn sun_in(activity: Activity) -> Self {
        let mut s = match activity {
            Activity::Usual => return Self::sun(),
            Activity::Quiet => Self {
                tall: 0.8,
                a_day: rhythm::A_DAY[0],
                spots: vec![],
                ..Self::sun()
            },
            Activity::Very => Self {
                tall: 1.45,
                a_day: rhythm::A_DAY[2],
                spots: vec![],
                ..Self::sun()
            },
        };
        let groups: &[(f64, f64, f64, f64)] = match activity {
            Activity::Quiet => &[(24.0, 9.0, 3.6, 34.0), (-160.0, -7.0, 3.0, 30.0)],
            // The side that faced the Earth late on 8 August 2024, the day with the most
            // spots since 2002: places, areas and lengths of the groups 3772 to 3783 from
            // NOAA's summary of 9 August. Longitudes from the middle, west is right.
            _ => &[
                (58.0, -25.0, 6.1, 110.0),
                (38.0, -7.0, 7.0, 92.0),
                (48.0, 17.0, 3.2, 34.0),
                (19.0, -9.0, 7.0, 104.0),
                (-17.0, -12.0, 12.3, 150.0),
                (-26.0, 14.0, 4.4, 50.0),
                (-57.0, 3.0, 5.6, 104.0),
                (-17.0, 9.0, 3.2, 40.0),
                // Made up from here on. At the edges, and the far side, which nobody saw.
                (86.0, -14.0, 7.0, 70.0),
                (88.0, 20.0, 6.0, 62.0),
                (-84.0, 18.0, 7.5, 74.0),
                (-88.0, -16.0, 6.5, 64.0),
                (116.0, -20.0, 7.0, 70.0),
                (137.0, 13.0, 9.0, 84.0),
                (165.0, -12.0, 5.0, 50.0),
                (-168.0, 19.0, 8.0, 80.0),
                (-140.0, -17.0, 6.0, 60.0),
                (-118.0, 12.0, 8.0, 76.0),
            ],
        };
        for (lon, lat, umbra, apart) in groups {
            s.group(lon + FACE, *lat, *umbra, *apart);
        }
        s
    }

    /// Whether it is shown as the Sun is: `as_the_sun` in the shaders says the same.
    fn is_the_sun(&self) -> bool {
        (self.kelvin - 5772.0).abs() < 0.5
    }

    /// How much of its ground is still bright where a group of spots was, 0 to 1: the more
    /// active it is, the more. Fitted by eye to days of 2010, 2011 and 2024.
    fn worn(&self) -> f32 {
        (self.a_day / rhythm::A_DAY[2]).min(1.0).powf(0.35) as f32
    }

    /// Half a Sun: 3,660 K and half the radius (Mamajek's table), grains a
    /// quarter as wide with a fifth of the contrast (Beeck et al. 2013), and
    /// spots only some 500 K cooler (Berdyugina 2005).
    pub fn half() -> Self {
        let mut s = Self {
            kelvin: 3660.0,
            radius: 0.501 * SUN_RADIUS,
            grain: 0.33,
            contrast: 0.03,
            spot_kelvin: 3150.0,
            scale: 0.62,
            shine: 1.0,
            spots: vec![],
            ..Self::sun()
        };
        for (lon, lat, umbra, apart) in [
            (22.0, 34.0, 15.0, 78.0),
            (-24.0, -6.0, 11.0, 64.0),
            (-48.0, 41.0, 10.0, 52.0),
            (38.0, -29.0, 13.0, 66.0),
            (-20.0, -52.0, 9.0, 48.0),
            (78.0, 8.0, 10.0, 55.0),
            (131.0, 21.0, 12.0, 66.0),
            (-162.0, -24.0, 14.0, 72.0),
            (-112.0, 12.0, 9.0, 50.0),
        ] {
            s.group(lon, lat, umbra, apart);
        }
        s
    }

    /// A Wolf-Rayet star: HD 50896 has 52,000 K where its light comes from, at
    /// 7.7 Suns (Crowther 2007).
    pub fn wolf_rayet() -> Self {
        Self {
            kelvin: 52_000.0,
            radius: 7.7 * SUN_RADIUS,
            spots: vec![],
            shine: 1.5,
            wind: true,
            ..Self::sun()
        }
    }

    /// A group: a large spot that leads, a smaller one of the other sign
    /// behind, and pores.
    pub fn group(&mut self, lon: f64, lat: f64, umbra: f64, apart: f64) {
        let sign = if lat > 0.0 { 1.0 } else { -1.0 };
        let deg = (apart / self.radius).to_degrees();
        let group = self.spots.last().map_or(0, |s| s.group + 1);
        for (dx, dy, size, sign, whole) in [
            (0.0, 0.0, 1.0, sign, 2.3),
            (-1.0, 0.16 * sign, 0.62, -sign, 2.2),
            (-0.72, -0.10, 0.36, -sign, 2.0),
            (-0.36, 0.16, 0.20, -sign, 1.5),
            (-0.22, -0.13, 0.17, sign, 1.4),
            (-1.22, -0.06, 0.20, -sign, 1.5),
        ] {
            self.spots.push(Spot {
                at: place(lon + dx * deg, lat + dy * deg) * self.radius,
                umbra: umbra * size,
                whole: umbra * size * whole,
                sign,
                group,
            });
        }
    }
}

/// A flare: over which group of spots, how strong it is, and minutes since it
/// began.
#[derive(Clone, Copy, Debug)]
pub struct Flare {
    pub group: usize,
    pub strong: f64,
    pub since: f64,
}

/// The flare of this moment for the grades that show one at a time: the strongest of those
/// that [`rhythm`] has. It is as much less strong as the next one is, so that nothing jumps
/// when they change places.
pub fn flare(all: &[rhythm::Event], minutes: f64) -> Option<Flare> {
    // The ribbons of these grades are as far apart after so many minutes as they get.
    const LASTS: f64 = 13.0;
    let mut all: Vec<Flare> = (all.iter().filter(|e| e.flares && e.start < minutes))
        .map(|e| Flare {
            group: e.group,
            strong: 0.8 * e.power() * e.curve.at(minutes - e.start),
            since: LASTS * (minutes - e.start) / e.curve.lasts(),
        })
        .collect();
    all.sort_by(|a, b| b.strong.total_cmp(&a.strong));
    let less = all.get(1).map_or(0.0, |f| f.strong);
    let first = all.first()?;
    let strong = first.strong - less;
    (strong > 1e-4).then_some(Flare { strong, ..*first })
}

// ------------------------------------------------------------------ colour from temperature

const Y: DVec3 = DVec3::new(0.2126, 0.7152, 0.0722);

/// Light of a black body in linear sRGB, with its brightness (`stars.rs` has
/// the same curves: Wyman, Sloan and Shirley 2013).
pub fn black_body(kelvin: f64) -> DVec3 {
    let lobe = |nm: f64, centre: f64, below: f64, above: f64| {
        let t = (nm - centre) * if nm < centre { below } else { above };
        (-0.5 * t * t).exp()
    };
    let mut xyz = DVec3::ZERO;
    for step in 0..=80 {
        let nm = 380.0 + 5.0 * step as f64;
        let power = (nm / 560.0f64).powi(-5) / ((1.438_777e7 / (nm * kelvin)).exp() - 1.0);
        let x = 1.056 * lobe(nm, 599.8, 0.0264, 0.0323) + 0.362 * lobe(nm, 442.0, 0.0624, 0.0374)
            - 0.065 * lobe(nm, 501.1, 0.0490, 0.0382);
        let y = 0.821 * lobe(nm, 568.8, 0.0213, 0.0247) + 0.286 * lobe(nm, 530.9, 0.0613, 0.0322);
        let z = 1.217 * lobe(nm, 437.0, 0.0845, 0.0278) + 0.681 * lobe(nm, 459.0, 0.0385, 0.0725);
        xyz += DVec3::new(x, y, z) * power;
    }
    DVec3::new(
        xyz.dot(DVec3::new(3.2406, -1.5372, -0.4986)),
        xyz.dot(DVec3::new(-0.9689, 1.8758, 0.0415)),
        xyz.dot(DVec3::new(0.0557, -0.2040, 1.0570)),
    )
    .max(DVec3::ZERO)
}

/// Every star is shown in the colour of one 0.55 times as hot, a bit stronger,
/// because the true Sun is white. A place on it that is hotter or cooler than
/// the star differs more in colour than it does in truth, and more in light:
/// both are what a filter does, and what makes it shine. The temperatures are
/// left as they are.
const COOL: f64 = 0.55;
const STRONG: f64 = 1.6;
const HUE: f64 = 1.9;
const PUNCH: f64 = 1.4;

/// The light of a place of `kelvin` on a star of `whole`, over that of the
/// middle of its disc, in the colour that is shown for it. `eye`: both as they
/// are.
pub fn shown(kelvin: f64, whole: f64, eye: bool) -> DVec3 {
    let light = black_body(kelvin) / black_body(whole * MIDDLE).dot(Y);
    if eye {
        return light;
    }
    // Not redder than this, or bluer: nothing on the star is crimson, and a
    // flare is white.
    let hue = (kelvin / whole).powf(HUE).clamp(0.62, 1.5);
    let c = black_body(whole * hue * COOL);
    let c = (c / c.dot(Y).max(1e-30)).max(DVec3::splat(0.02));
    let c = DVec3::new(c.x.powf(STRONG), c.y.powf(STRONG), c.z.powf(STRONG));
    c * (light.dot(Y).powf(PUNCH) / c.dot(Y))
}

/// The colours of a star over its temperature: columns are temperatures from
/// [`COLDEST`] to [`HOTTEST`] times its own, rows are the filter and the eye.
const COLUMNS: u32 = 512;
const COLDEST: f64 = 0.30;
const HOTTEST: f64 = 2.40;
/// The middle of the disc is this much hotter than the star as a whole.
const MIDDLE: f64 = 1.057_371; // 1.25^(1/4)

fn half_float(x: f64) -> u16 {
    let x = (x as f32).clamp(0.0, 65_000.0);
    let bits = x.to_bits();
    let power = (bits >> 23) as i32 - 112;
    if power <= 0 {
        // Below 2^-14 in steps of 2^-24.
        return (x * 16_777_216.0).round() as u16;
    }
    ((((power as u32) << 10) | ((bits >> 13) & 1023)) + ((bits >> 12) & 1)) as u16
}

fn colour_table(kelvin: f64) -> Vec<u8> {
    let mut out = Vec::new();
    for eye in [false, true] {
        for i in 0..COLUMNS {
            let x = (i as f64) / (COLUMNS - 1) as f64;
            let c = shown(kelvin * COLDEST * (HOTTEST / COLDEST).powf(x), kelvin, eye);
            for v in [c.x, c.y, c.z, 1.0] {
                out.extend_from_slice(&half_float(v).to_le_bytes());
            }
        }
    }
    out
}

/// The colour of a place of `kelvin` on a star of `whole`, brightness 1.
fn tint(kelvin: f64, whole: f64, eye: f64) -> Vec3 {
    let c = shown(kelvin, whole, false);
    let e = shown(kelvin, whole, true);
    (c / c.dot(Y)).lerp(e / e.dot(Y), eye).as_vec3()
}

// ------------------------------------------------------------------ how it is seen

/// The camera.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Right and up of the picture along the world's axes, unit vectors.
    pub right: DVec3,
    pub up: DVec3,
    /// Tangent of half the field of view, across and up.
    pub tan: [f64; 2],
    /// Pixels across and down.
    pub size: (u32, u32),
    /// From a place seen from the eye, along the world's axes in the world's
    /// units, to clip space. No translation: the eye is at 0.
    pub clip: Mat4,
    /// The world's units in a Mm.
    pub unit: f64,
}

/// A star in the scene.
#[derive(Clone, Copy, Debug)]
pub struct Seen<'a> {
    pub view: &'a View,
    /// From the eye to the star's middle, along the world's axes, in Mm.
    pub middle: DVec3,
    /// From the star's axes to the world's.
    pub turn: DQuat,
    /// Time on its surface in minutes.
    pub minutes: f64,
    /// 0: through the hydrogen filter, 1: as the eye sees it.
    pub eye: f64,
    /// Brightness of the middle of the disc on screen; `None`: as an eye would
    /// adapt, brighter the smaller the disc is.
    pub light: Option<f64>,
    /// How much of what is drawn already is lost beside a large bright disc, as
    /// the stars are to an eye: 1 all of it, 0 nothing.
    pub outshine: f64,
}

impl Seen<'_> {
    /// Radius of the disc in pixels.
    pub fn disc(&self, star: &Star) -> f64 {
        let s = star.radius / self.middle.length();
        let pixel = 2.0 * self.view.tan[1] / self.view.size.1 as f64;
        if s >= 0.9999 {
            return 1e5;
        }
        s / (1.0 - s * s).sqrt() / pixel
    }
}

/// How finely the star is painted and drawn. Slower cards take a coarser one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    /// Texels along each of the six pictures around the star, and along the
    /// square of grains.
    pub map: u32,
    pub grains: u32,
    /// Minutes between two moments that are painted: four, two or one for the
    /// map, or patterns would vanish at once (`paint.rs`).
    pub map_every: f64,
    pub grains_every: f64,
    /// Share of the pixels that the surface is worked out for, along each side.
    pub share: f32,
    /// Most samples along the longer side of what a pixel covers.
    pub slant: u16,
    /// Share of the threads of the loops.
    pub loops: f32,
    /// Sheets that a cloud is made of, at most six.
    pub sheets: u32,
    /// Most tiles of 128 texels squared to paint in a frame, of the map and of
    /// the grains each.
    pub tiles: u32,
}

impl Grade {
    pub const FINE: Grade = Grade {
        map: 2048,
        grains: 2048,
        map_every: 1.0,
        grains_every: 0.5,
        share: 1.0,
        slant: 8,
        loops: 1.0,
        sheets: 6,
        tiles: 60,
    };
    pub const PLAIN: Grade = Grade {
        map: 1024,
        grains: 1024,
        map_every: 4.0,
        grains_every: 2.0,
        share: 1.0,
        slant: 4,
        loops: 0.4,
        sheets: 3,
        tiles: 4,
    };
}

// ------------------------------------------------------------------ pipelines

/// How the scene keeps depth.
#[derive(Clone, Copy, Debug)]
pub struct Depth {
    pub format: wgpu::TextureFormat,
    /// `LessEqual`, or `GreaterEqual` if depth is 1 close to the eye.
    pub compare: wgpu::CompareFunction,
}

const PAINT_SLOT: u64 = 256;
/// Slots of what is painted: slices of noise, two maps, two squares of grains.
const SLOTS: u64 = shape::VOLUME as u64 + 12 + 2;
const TILE: u32 = 128;

/// Everything that all stars share.
pub struct Pipes {
    look_layout: wgpu::BindGroupLayout,
    paint_layout: wgpu::BindGroupLayout,
    flat_layout: wgpu::BindGroupLayout,
    map_pipe: wgpu::RenderPipeline,
    /// The same map for the Sun, whose light through the filter is known from pictures.
    ground_pipe: wgpu::RenderPipeline,
    grain_pipe: wgpu::RenderPipeline,
    half_pipe: wgpu::RenderPipeline,
    skin_pipe: wgpu::RenderPipeline,
    body_pipe: wgpu::RenderPipeline,
    join_pipe: wgpu::RenderPipeline,
    sky_pipe: wgpu::RenderPipeline,
    loop_layout: wgpu::BindGroupLayout,
    cloud_layout: wgpu::BindGroupLayout,
    loop_pipe: wgpu::RenderPipeline,
    cloud_pipe: wgpu::RenderPipeline,
    wind_pipe: wgpu::RenderPipeline,
    blown_pipe: wgpu::RenderPipeline,
    core_pipe: wgpu::RenderPipeline,
    spread_layout: wgpu::BindGroupLayout,
    less_pipe: wgpu::RenderPipeline,
    more_pipe: wgpu::RenderPipeline,
    last_pipe: wgpu::RenderPipeline,
    module: wgpu::ShaderModule,
    smooth: wgpu::Sampler,
    noise: [wgpu::TextureView; 2],
    /// To paint it again: [`Self::measure`].
    noise_again: (wgpu::BindGroupLayout, wgpu::RenderPipeline),
    wrap: wgpu::Sampler,
    /// Milliseconds that painting the noise took.
    pub took: f64,
    /// It is a card of its own, and none that is built into a processor.
    own_card: bool,
}

const MAP_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;
const SKIN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
const NOISE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const SPREAD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const COLOUR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

fn layout(
    device: &wgpu::Device,
    label: &str,
    entries: &[(u32, wgpu::BindingType)],
) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = entries
        .iter()
        .map(|&(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}

fn buffer_type(uniform: bool, moves: bool) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: match uniform {
            true => wgpu::BufferBindingType::Uniform,
            false => wgpu::BufferBindingType::Storage { read_only: true },
        },
        has_dynamic_offset: moves,
        min_binding_size: None,
    }
}

fn picture_type(view_dimension: wgpu::TextureViewDimension) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    }
}

const SAMPLER: wgpu::BindingType = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    entries: &[(u32, wgpu::BindingResource<'_>)],
) -> wgpu::BindGroup {
    let entries: Vec<_> = entries
        .iter()
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("star"),
        layout,
        entries: &entries,
    })
}

struct Pipe<'a> {
    vs: &'a str,
    fs: &'a str,
    groups: &'a [Option<&'a wgpu::BindGroupLayout>],
    formats: &'a [wgpu::TextureFormat],
    blend: Option<wgpu::BlendState>,
    topology: wgpu::PrimitiveTopology,
    /// Whether it writes depth.
    depth: Option<(Depth, bool)>,
}

impl Pipe<'_> {
    fn build(self, device: &wgpu::Device, module: &wgpu::ShaderModule) -> wgpu::RenderPipeline {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(self.fs),
            bind_group_layouts: self.groups,
            immediate_size: 0,
        });
        let targets: Vec<_> = (self.formats.iter())
            .map(|&format| {
                Some(wgpu::ColorTargetState {
                    format,
                    blend: self.blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })
            })
            .collect();
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.fs),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(self.vs),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(self.fs),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            primitive: wgpu::PrimitiveState {
                topology: self.topology,
                ..Default::default()
            },
            depth_stencil: self.depth.map(|(d, write)| wgpu::DepthStencilState {
                format: d.format,
                depth_write_enabled: Some(write),
                depth_compare: Some(d.compare),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    }
}

const ADD: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent::OVER,
};

const TRIANGLES: wgpu::PrimitiveTopology = wgpu::PrimitiveTopology::TriangleList;

fn paint_pass<'e>(
    enc: &'e mut wgpu::CommandEncoder,
    label: &str,
    views: &[&wgpu::TextureView],
    slice: Option<u32>,
    clear: bool,
) -> wgpu::RenderPass<'e> {
    let targets: Vec<_> = (views.iter())
        .map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: slice,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: match clear {
                        true => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        false => wgpu::LoadOp::Load,
                    },
                    store: wgpu::StoreOp::Store,
                },
            })
        })
        .collect();
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &targets,
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

fn put(words: &[f32]) -> Vec<u8> {
    words.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// The spots that `wanted` picks, as the shaders have them.
fn spot_rows(star: &Star, wanted: impl Fn(&Spot) -> bool) -> Vec<f32> {
    let rows = star.spots.iter().enumerate().filter(|(_, s)| wanted(s));
    rows.flat_map(|(i, s)| {
        let at = s.at.as_vec3();
        [
            at.x,
            at.y,
            at.z,
            s.umbra as f32,
            s.whole as f32,
            s.sign as f32,
            s.group as f32,
            i as f32,
        ]
    })
    .collect()
}

fn paint_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("what is painted"),
        size: SLOTS * PAINT_SLOT,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Pipes {
    /// `hdr`: format of the picture that stars are drawn into, `depth`: how the
    /// scene there keeps depth. The noise is painted here, once.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        hdr: wgpu::TextureFormat,
        depth: Depth,
    ) -> Self {
        Self::with(device, queue, hdr, depth, SUN_SPV)
    }

    /// The same from other shaders, to try them without building the program.
    pub fn with(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        hdr: wgpu::TextureFormat,
        depth: Depth,
        shaders: &[u8],
    ) -> Self {
        use wgpu::TextureViewDimension::{Cube, D2, D3};
        let module = cosmos_gpu::render::rust_shader(device, "cosmos-sun (rust-gpu)", shaders);
        let look_layout = layout(
            device,
            "star",
            &[
                (0, buffer_type(true, false)),
                (1, buffer_type(false, false)),
                (2, picture_type(D3)),
                (3, picture_type(Cube)),
                (4, picture_type(D2)),
                (5, picture_type(D2)),
                (6, SAMPLER),
                (7, SAMPLER),
            ],
        );
        let paint_layout = layout(
            device,
            "star's paint",
            &[
                (0, buffer_type(true, true)),
                (1, buffer_type(false, false)),
                (2, picture_type(D3)),
                (3, picture_type(D3)),
                (4, SAMPLER),
            ],
        );
        let noise_layout = layout(device, "noise", &[(0, buffer_type(true, true))]);
        let flat_layout = layout(device, "one picture", &[(0, picture_type(D2))]);
        let rows = |n| (n, buffer_type(false, false));
        let loop_layout = layout(device, "loops", &[rows(0), rows(1)]);
        let cloud_layout = layout(device, "clouds", &[rows(0)]);
        let spread_layout = layout(device, "spread", &[(0, picture_type(D2)), (1, SAMPLER)]);
        let pipe = |fs, groups: &[_], formats: &[_], blend, depth| {
            Pipe {
                vs: match fs {
                    "sky_fs" | "wind::join_fs" => "around_vs",
                    _ => "full_vs",
                },
                fs,
                groups,
                formats,
                blend,
                topology: TRIANGLES,
                depth,
            }
            .build(device, &module)
        };
        let strip = |vs, fs, groups: &[_], blend| {
            Pipe {
                vs,
                fs,
                groups,
                formats: &[hdr],
                blend: Some(blend),
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                depth: Some((depth, false)),
            }
            .build(device, &module)
        };
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let looks = [Some(&look_layout)];
        let paints = [Some(&paint_layout)];
        let with_flat = [Some(&look_layout), Some(&flat_layout)];
        let noise_pipe = pipe(
            "paint::noise_fs",
            &[Some(&noise_layout)],
            &[NOISE_FORMAT; 2],
            None,
            None,
        );
        let wrap = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("noise"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let (noise, took) = noise_volumes(device, queue, &noise_layout, &noise_pipe);
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("spread"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let spread = [Some(&spread_layout)];
        Self {
            loop_pipe: strip(
                "above::loop_vs",
                "above::loop_fs",
                &[Some(&look_layout), Some(&loop_layout)],
                ADD,
            ),
            cloud_pipe: strip(
                "above::cloud_vs",
                "above::cloud_fs",
                &[Some(&look_layout), Some(&cloud_layout)],
                wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            ),
            wind_pipe: pipe("wind::wind_fs", &looks, &[SPREAD_FORMAT], None, None),
            blown_pipe: pipe(
                "wind::join_fs",
                &with_flat,
                &[hdr],
                over,
                Some((depth, false)),
            ),
            core_pipe: pipe("wind::core_fs", &looks, &[hdr], over, Some((depth, true))),
            less_pipe: pipe("spread::less_fs", &spread, &[SPREAD_FORMAT], None, None),
            more_pipe: pipe("spread::more_fs", &spread, &[SPREAD_FORMAT], over, None),
            last_pipe: pipe("spread::last_fs", &spread, &[hdr], over, None),
            loop_layout: loop_layout.clone(),
            cloud_layout: cloud_layout.clone(),
            spread_layout: spread_layout.clone(),
            module: module.clone(),
            smooth,
            map_pipe: pipe("paint::map_fs", &paints, &[MAP_FORMAT], None, None),
            ground_pipe: pipe("paint::ground_fs", &paints, &[MAP_FORMAT], None, None),
            grain_pipe: pipe("paint::grain_fs", &paints, &[MAP_FORMAT], None, None),
            half_pipe: pipe(
                "paint::half_fs",
                &[None, Some(&flat_layout)],
                &[MAP_FORMAT],
                None,
                None,
            ),
            skin_pipe: pipe("skin_fs", &looks, &[SKIN_FORMAT], None, None),
            body_pipe: pipe("body_fs", &looks, &[hdr], over, Some((depth, true))),
            join_pipe: pipe("join_fs", &with_flat, &[hdr], over, Some((depth, true))),
            sky_pipe: pipe("sky_fs", &looks, &[hdr], over, Some((depth, false))),
            look_layout: look_layout.clone(),
            paint_layout: paint_layout.clone(),
            flat_layout: flat_layout.clone(),
            noise,
            noise_again: (noise_layout, noise_pipe),
            wrap,
            took,
            own_card: device.adapter_info().device_type == wgpu::DeviceType::DiscreteGpu,
        }
    }

    /// Measure the card once more: it may have been busy with something else, or
    /// half asleep. The better time counts.
    pub fn measure(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let (layout, pipe) = &self.noise_again;
        let took = best(|| noise_volumes(device, queue, layout, pipe).1);
        self.took = took.min(self.took);
    }

    /// How finely this card should paint. One of its own begins with the finest: how
    /// long it takes for the noise says more about what else it is busy with, 4 to 78 ms
    /// on the same RTX. If that is too much for it, the time of the pictures tells.
    /// Others are taken at how long the noise took.
    pub fn grade(&self) -> Grade {
        if self.own_card || self.took < QUICK {
            Grade::FINE
        } else {
            Grade::PLAIN
        }
    }
}

/// Milliseconds for the noise below which a card is a quick one: an RTX 5060 Ti
/// and the graphics built into a Ryzen 7 9700X lie far to either side.
const QUICK: f64 = 8.0;

/// The best of at most three times. The first after a rest was 16 ms on the RTX
/// and the next 7. Who takes far longer is slow, or busy for now, and is not
/// kept from the next picture.
fn best(mut time: impl FnMut() -> f64) -> f64 {
    let mut least = f64::INFINITY;
    for _ in 0..3 {
        let took = time();
        least = least.min(took);
        if least < QUICK || took > 4.0 * QUICK {
            break;
        }
    }
    least
}

/// Two volumes of noise: four kinds, and the first kind's slope.
fn noise_volumes(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    pipe: &wgpu::RenderPipeline,
) -> ([wgpu::TextureView; 2], f64) {
    let side = shape::VOLUME;
    let volumes = [(); 2].map(|_| {
        let volume = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("noise"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: side,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: NOISE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        volume.create_view(&Default::default())
    });
    let slots = paint_buffer(device);
    for z in 0..side {
        let mut words = [0.0; 16];
        words[1] = z as f32;
        queue.write_buffer(&slots, z as u64 * PAINT_SLOT, &put(&words));
    }
    let paint = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer: &slots,
        offset: 0,
        size: wgpu::BufferSize::new(64),
    });
    let group = bind(device, layout, &[(0, paint)]);
    let mut enc = device.create_command_encoder(&Default::default());
    for z in 0..side {
        let mut pass = paint_pass(
            &mut enc,
            "noise",
            &[&volumes[0], &volumes[1]],
            Some(z),
            true,
        );
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &group, &[z * PAINT_SLOT as u32]);
        pass.draw(0..3, 0..1);
    }
    // What was asked before must not count.
    let wait = || drop(device.poll(wgpu::PollType::wait_indefinitely()));
    queue.submit([]);
    wait();
    let begun = std::time::Instant::now();
    queue.submit([enc.finish()]);
    wait();
    (volumes, begun.elapsed().as_secs_f64() * 1e3)
}

// ------------------------------------------------------------------ pictures that are painted ahead

/// A picture that holds a moment and the next one, with smaller sizes: the map
/// around the star (six faces) or the square of grains (one).
struct Painted {
    faces: Vec<wgpu::TextureView>,
    /// For each smaller size of each face: it, and the larger one to read.
    smaller: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    side: u32,
    /// Which moment it holds or is being painted for, and how many tiles are.
    moment: Option<i64>,
    done: u32,
}

impl Painted {
    fn new(
        device: &wgpu::Device,
        flat: &wgpu::BindGroupLayout,
        side: u32,
        faces: u32,
    ) -> (Self, wgpu::TextureView) {
        let levels = side.ilog2() + 1;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("painted ahead"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: faces,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: MAP_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = |face: u32, level: u32| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_mip_level: level,
                mip_level_count: Some(1),
                base_array_layer: face,
                array_layer_count: Some(1),
                ..Default::default()
            })
        };
        let smaller = (0..faces)
            .flat_map(|f| (1..levels).map(move |l| (f, l)))
            .map(|(f, l)| {
                let from = view(f, l - 1);
                let from = wgpu::BindingResource::TextureView(&from);
                (view(f, l), bind(device, flat, &[(0, from)]))
            })
            .collect();
        let whole = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(match faces {
                6 => wgpu::TextureViewDimension::Cube,
                _ => wgpu::TextureViewDimension::D2,
            }),
            ..Default::default()
        });
        let painted = Self {
            faces: (0..faces).map(|f| view(f, 0)).collect(),
            smaller,
            side,
            moment: None,
            done: 0,
        };
        (painted, whole)
    }

    fn tiles(&self) -> u32 {
        let across = self.side.div_ceil(TILE);
        across * across * self.faces.len() as u32
    }

    fn ready(&self, moment: i64) -> bool {
        self.moment == Some(moment) && self.done == self.tiles()
    }

    /// Start on a moment, unless that is done. Says how many tiles there are.
    fn begin(
        &mut self,
        queue: &wgpu::Queue,
        slots: &wgpu::Buffer,
        star: &Star,
        moment: i64,
        every: f64,
        slot: u32,
    ) -> u32 {
        if self.moment == Some(moment) {
            return self.done;
        }
        (self.moment, self.done) = (Some(moment), 0);
        for face in 0..self.faces.len() {
            let from = moment as f64 * every;
            let words = [
                [face as f32, 0.0, self.side as f32, star.spots.len() as f32],
                [from as f32, (from + every) as f32, 0.0, 0.0],
                [star.radius as f32, star.scale as f32, star.worn(), 0.0],
                star.shift.extend(0.0).to_array(),
            ];
            let at = (slot as u64 + face as u64) * PAINT_SLOT;
            queue.write_buffer(slots, at, &put(words.as_flattened()));
        }
        0
    }

    /// Go on until `upto` tiles are there. The smaller sizes follow the last.
    #[allow(clippy::too_many_arguments)]
    fn go_on(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        pipes: &Pipes,
        pipe: &wgpu::RenderPipeline,
        group: &wgpu::BindGroup,
        first_slot: u32,
        upto: u32,
    ) {
        let across = self.side.div_ceil(TILE);
        let each = across * across;
        let upto = upto.min(self.tiles());
        while self.done < upto {
            let face = self.done / each;
            let end = upto.min((face + 1) * each);
            let view = &self.faces[face as usize];
            let mut pass = paint_pass(enc, "paint", &[view], None, false);
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, group, &[(first_slot + face) * PAINT_SLOT as u32]);
            for k in self.done % each..end - face * each {
                let (x, y) = (k % across * TILE, k / across * TILE);
                let wide = TILE.min(self.side);
                pass.set_scissor_rect(x, y, wide, wide);
                pass.draw(0..3, 0..1);
            }
            drop(pass);
            self.done = end;
            if self.done == self.tiles() {
                for (view, from) in &self.smaller {
                    let mut pass = paint_pass(enc, "smaller", &[view], None, true);
                    pass.set_pipeline(&pipes.half_pipe);
                    pass.set_bind_group(1, from, &[]);
                    pass.draw(0..3, 0..1);
                }
            }
        }
    }
}

/// Two of them: one is shown while the other is painted for the moment after.
struct Ahead {
    pair: [Painted; 2],
    views: [wgpu::TextureView; 2],
    /// Which one is shown.
    front: usize,
    every: f64,
    slots: u32,
    /// Minutes that it is behind the star's own time.
    late: f64,
    /// A picture that is not live waits until all is there, so it is never behind.
    exact: bool,
}

impl Ahead {
    fn new(
        device: &wgpu::Device,
        flat: &wgpu::BindGroupLayout,
        side: u32,
        faces: u32,
        every: f64,
        slots: u32,
    ) -> Self {
        let [(a, va), (b, vb)] = [(); 2].map(|_| Painted::new(device, flat, side, faces));
        Self {
            pair: [a, b],
            views: [va, vb],
            front: 0,
            every,
            slots,
            late: 0.0,
            exact: false,
        }
    }

    /// Have what `minutes` needs, and go on with what comes after it, but paint
    /// no more than `most` tiles. Says how far between two moments that is and
    /// how many tiles were painted. While a slow card is behind, the last
    /// finished moment stays and time waits here: what is begun is always
    /// finished. `None`: nothing is finished yet.
    #[allow(clippy::too_many_arguments)]
    fn prepare(
        &mut self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        pipes: &Pipes,
        pipe: &wgpu::RenderPipeline,
        group: &wgpu::BindGroup,
        slots: &wgpu::Buffer,
        star: &Star,
        minutes: f64,
        most: u32,
    ) -> (Option<f32>, u32) {
        if self.exact {
            self.late = 0.0;
        }
        let mut at = (minutes - self.late) / self.every;
        if at < 0.0 {
            // The surface has started over.
            (self.late, at) = (0.0, minutes / self.every);
        }
        let back = &self.pair[1 - self.front];
        let begun = back.moment.filter(|_| back.done < back.tiles());
        let live = !self.exact && most < back.tiles();
        let waits = begun.filter(|m| at > *m as f64 && live);
        if let Some(m) = waits {
            self.late += (at - m as f64) * self.every;
            at = m as f64;
        }
        let now = at.floor() as i64;
        let part = at - at.floor();
        let which = (0..2).find(|&k| self.pair[k].moment == Some(now));
        // Not over the one that is seen.
        let which = which.unwrap_or(1 - self.front);
        let tiles = self.pair[which].tiles();
        let before = self.pair[which].begin(queue, slots, star, now, self.every, self.slot(which));
        let upto = tiles.min(before.saturating_add(most));
        let slot = self.slot(which);
        self.pair[which].go_on(enc, pipes, pipe, group, slot, upto);
        let mut painted = upto - before;
        if !self.pair[which].ready(now) {
            let old = &self.pair[self.front];
            let whole = old.moment.is_some() && old.done == tiles && which != self.front;
            return (whole.then_some(1.0), painted);
        }
        self.front = which;
        // The next one, finished a little before it is needed.
        let next = 1 - which;
        let share = (1.15 * part + 0.02).min(1.0);
        let slot = self.slot(next);
        let before = self.pair[next].begin(queue, slots, star, now + 1, self.every, slot);
        let left = most.saturating_sub(painted);
        let upto = ((share * tiles as f64).ceil() as u32).min(before.saturating_add(left));
        painted += upto.saturating_sub(before);
        self.pair[next].go_on(enc, pipes, pipe, group, slot, upto);
        (Some(part as f32), painted)
    }

    fn slot(&self, which: usize) -> u32 {
        self.slots + (which * self.pair[0].faces.len()) as u32
    }
}

// ------------------------------------------------------------------ a star that is drawn

/// Everything of one star.
pub struct Sun {
    pub star: Star,
    grade: Grade,
    /// Those of its spots that this frame may see, and how many.
    near_spots: wgpu::Buffer,
    spot_count: usize,
    look: wgpu::Buffer,
    paint: wgpu::Buffer,
    paint_group: wgpu::BindGroup,
    map: Ahead,
    grains: Ahead,
    groups: Vec<wgpu::BindGroup>,
    skin: Option<(wgpu::TextureView, wgpu::BindGroup, (u32, u32))>,
    /// Loops and clouds are worked out beside the window.
    coming: Option<std::sync::mpsc::Receiver<Above>>,
    /// Paint all that a frame needs, however long it takes.
    whole: bool,
    /// How much of the filter's picture and of the grains is seen: they come up
    /// softly too.
    painted_in: [f32; 2],
    /// How far between the two moments of the map and of the grains it is.
    parts: [f32; 2],
    hung: Option<Hung>,
    /// How much of them is seen: they come up softly.
    risen: f32,
    /// Groups of loops that this frame sees.
    seen: Vec<std::ops::Range<u32>>,
    /// Tiles painted in the last frame, of maps and of grains.
    pub painted: [u32; 2],
    /// Radius of the disc in pixels in the last frame.
    pub disc: f64,
    /// A flare that is asked for, instead of those that come by themselves.
    pub flare: Option<Flare>,
    known: std::cell::RefCell<rhythm::Known>,
    /// Spots grow, shrink and change their outlines (the grade "Extreme").
    pub alive: bool,
}

/// What hangs above the surface, on the card.
struct Hung {
    loops: wgpu::BindGroup,
    clouds: Option<wgpu::BindGroup>,
    cloud_count: u32,
    groups: Vec<above::Group>,
}

/// Radius of the disc in pixels from which a star that hides in its wind loses
/// the glow of a dot, and where that is gone.
const WIND_GLOW: (f64, f64) = (10.0, 70.0);

/// Radius of the disc in pixels from which the filter's picture and the grains
/// are painted. Smaller than that, the shaders do not look at the grains.
pub const SEEN_FROM: [f64; 2] = [1.5, 100.0];

/// Minutes after which the surface starts over: 32 bits would lose the seconds
/// of a much later time. A multiple of everything that is painted.
pub const AGE: f64 = 36_000.0;

impl Sun {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipes: &Pipes,
        star: Star,
        grade: Grade,
    ) -> Self {
        let mut words = spot_rows(&star, |_| true);
        words.resize(words.len().max(8), 0.0);
        let make = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let spots = |label| {
            let size = words.len() as u64 * 4;
            let buffer = make(label, size, wgpu::BufferUsages::STORAGE);
            queue.write_buffer(&buffer, 0, &put(&words));
            buffer
        };
        let (spots, near_spots) = (spots("spots"), spots("spots in view"));
        let look = make("star", LOOK as u64, wgpu::BufferUsages::UNIFORM);
        let paint = paint_buffer(device);
        let table = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("colours of the star"),
            size: wgpu::Extent3d {
                width: COLUMNS,
                height: 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOUR_FORMAT,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        queue.write_texture(
            table.as_image_copy(),
            &colour_table(star.kelvin),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(8 * COLUMNS),
                rows_per_image: None,
            },
            table.size(),
        );
        let table = table.create_view(&Default::default());
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("star"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: grade.slant,
            ..Default::default()
        });
        let paint_group = {
            let slot = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &paint,
                offset: 0,
                size: wgpu::BufferSize::new(64),
            });
            bind(
                device,
                &pipes.paint_layout,
                &[
                    (0, slot),
                    (1, spots.as_entire_binding()),
                    (2, wgpu::BindingResource::TextureView(&pipes.noise[0])),
                    (3, wgpu::BindingResource::TextureView(&pipes.noise[1])),
                    (4, wgpu::BindingResource::Sampler(&pipes.wrap)),
                ],
            )
        };
        let flat = &pipes.flat_layout;
        let first = shape::VOLUME;
        // A star that hides in its wind needs neither.
        let side = |n: u32| if star.wind { 8 } else { n };
        let map = Ahead::new(device, flat, side(grade.map), 6, grade.map_every, first);
        let grains = Ahead::new(
            device,
            flat,
            side(grade.grains),
            1,
            grade.grains_every,
            first + 12,
        );
        // One for each pair of a map and a square of grains.
        let groups = (0..4)
            .map(|k| {
                use wgpu::BindingResource::{Sampler, TextureView};
                bind(
                    device,
                    &pipes.look_layout,
                    &[
                        (0, look.as_entire_binding()),
                        (1, near_spots.as_entire_binding()),
                        (2, TextureView(&pipes.noise[0])),
                        (3, TextureView(&map.views[k & 1])),
                        (4, TextureView(&grains.views[k >> 1])),
                        (5, TextureView(&table)),
                        (6, Sampler(&pipes.wrap)),
                        (7, Sampler(&smooth)),
                    ],
                )
            })
            .collect();
        let (to, coming) = std::sync::mpsc::channel();
        let of = star.clone();
        std::thread::spawn(move || {
            // Nobody may be waiting any more.
            let _ = to.send(Above::of(&of));
        });
        Self {
            coming: Some(coming),
            whole: false,
            painted_in: [0.0; 2],
            parts: [0.0; 2],
            hung: None,
            risen: 0.0,
            seen: Vec::new(),
            star,
            grade,
            near_spots,
            spot_count: 0,
            look,
            paint,
            paint_group,
            map,
            grains,
            groups,
            skin: None,
            painted: [0; 2],
            disc: 0.0,
            flare: None,
            known: Default::default(),
            alive: false,
        }
    }

    pub fn grade(&self) -> Grade {
        self.grade
    }

    /// From now on every frame is complete, however long that takes: the same
    /// star at the same time gives the same picture. Otherwise loops, clouds and
    /// the filter's picture come up softly when they are ready. For stills and
    /// tests.
    #[allow(dead_code)]
    pub fn wait(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pipes: &Pipes) {
        self.whole = true;
        self.painted_in = [1.0; 2];
        if let Some(coming) = self.coming.take() {
            let above = coming.recv().expect("made");
            self.hang(device, queue, pipes, &above);
            self.risen = 1.0;
        }
    }

    fn hang(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pipes: &Pipes, a: &Above) {
        let rows = |label, rows: &[[f32; 4]]| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16 * rows.len().max(2) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, &put(rows.as_flattened()));
            buffer
        };
        let (points, threads) = (rows("loops", &a.points), rows("threads", &a.threads));
        let paths = rows("clouds", &a.paths);
        self.hung = Some(Hung {
            loops: bind(
                device,
                &pipes.loop_layout,
                &[
                    (0, points.as_entire_binding()),
                    (1, threads.as_entire_binding()),
                ],
            ),
            clouds: (a.cloud_count() > 0).then(|| {
                bind(
                    device,
                    &pipes.cloud_layout,
                    &[(0, paths.as_entire_binding())],
                )
            }),
            cloud_count: a.cloud_count(),
            groups: a.groups.clone(),
        });
    }

    /// Work the surface out for this share of the pixels along each side.
    pub fn set_share(&mut self, share: f32) {
        self.grade.share = share;
    }

    fn group(&self) -> &wgpu::BindGroup {
        &self.groups[self.map.front + 2 * self.grains.front]
    }

    /// Paint what this frame needs, and a piece of what the next ones will.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        pipes: &Pipes,
        seen: &Seen<'_>,
    ) {
        let minutes = seen.minutes.rem_euclid(AGE);
        self.disc = seen.disc(&self.star);
        let most = if self.whole {
            u32::MAX
        } else {
            self.grade.tiles
        };
        self.painted = [0; 2];
        if !self.star.wind {
            let map = if self.star.is_the_sun() {
                &pipes.ground_pipe
            } else {
                &pipes.map_pipe
            };
            let all = [(&mut self.map, map), (&mut self.grains, &pipes.grain_pipe)];
            for (k, (ahead, pipe)) in all.into_iter().enumerate() {
                // On a dot there is nothing to see of it: what is there stays.
                if !self.whole && self.disc < SEEN_FROM[k] {
                    continue;
                }
                let (group, slots) = (&self.paint_group, &self.paint);
                let star = &self.star;
                let (part, n) =
                    ahead.prepare(queue, enc, pipes, pipe, group, slots, star, minutes, most);
                self.painted[k] = n;
                if let Some(part) = part {
                    self.parts[k] = part;
                    self.painted_in[k] = (self.painted_in[k] + 0.03).min(1.0);
                }
            }
        }
        if let Some(Ok(above)) = self.coming.as_ref().map(|c| c.try_recv()) {
            self.hang(device, queue, pipes, &above);
            self.coming = None;
        }
        if self.hung.is_some() {
            self.risen = (self.risen + 0.02).min(1.0);
        }
        let eye = seen.turn.inverse() * -seen.middle;
        let share = self.grade.loops;
        self.seen.clear();
        if let Some(h) = self.hung.as_ref().filter(|_| self.disc > 40.0) {
            let seen = h.groups.iter().filter(|g| g.seen(eye, self.star.radius));
            self.seen.extend(seen.map(|g| {
                let n = (g.threads.len() as f32 * share).ceil() as u32;
                g.threads.start..g.threads.start + n
            }));
        }
        // Only spots on this side of the star's edge.
        let (away, r) = (eye.length(), self.star.radius);
        let edge = (r / away).min(1.0).acos();
        let changed = self.alive.then(|| extreme::changed(&self.star, minutes));
        let star = changed.as_ref().unwrap_or(&self.star);
        let rows = spot_rows(star, |s| {
            let turn = s.at.normalize().dot(eye / away).clamp(-1.0, 1.0).acos();
            turn < edge + 1.6 * s.whole / r
        });
        self.spot_count = rows.len() / 8;
        queue.write_buffer(&self.near_spots, 0, &put(&rows));
        self.fit_skin(device, pipes, seen.view.size);
        let words = self.words(seen, minutes, self.parts);
        queue.write_buffer(&self.look, 0, &put(&words));

        let Some((view, ..)) = &self.skin else { return };
        let mut pass = paint_pass(enc, "skin", &[view], None, true);
        pass.set_pipeline(match self.star.wind {
            true => &pipes.wind_pipe,
            false => &pipes.skin_pipe,
        });
        pass.set_bind_group(0, self.group(), &[]);
        pass.draw(0..3, 0..1);
    }

    /// The picture that a slow card works the surface out in.
    fn fit_skin(&mut self, device: &wgpu::Device, pipes: &Pipes, size: (u32, u32)) {
        // The wind is soft and costs much: half the pixels along each side will
        // always do.
        let part = self.grade.share * if self.star.wind { 0.5 } else { 1.0 };
        if part >= 1.0 {
            self.skin = None;
            return;
        }
        let share = |n: u32| ((n as f32 * part).ceil() as u32).max(1);
        let size = (share(size.0), share(size.1));
        if self.skin.as_ref().is_some_and(|s| s.2 == size) {
            return;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("skin"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: match self.star.wind {
                true => SPREAD_FORMAT,
                false => SKIN_FORMAT,
            },
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let from = wgpu::BindingResource::TextureView(&view);
        let group = bind(device, &pipes.flat_layout, &[(0, from)]);
        self.skin = Some((view, group, size));
    }

    /// Into a pass with the picture and its depth, after what is behind the
    /// star. What is drawn later is hidden by it, or lies before it.
    pub fn draw(&self, pipes: &Pipes, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, self.group(), &[]);
        if self.star.wind {
            if self.disc < WIND_GLOW.1 {
                pass.set_pipeline(&pipes.sky_pipe);
                pass.draw(0..3, 0..1);
            }
            let (_, small, _) = self.skin.as_ref().expect("prepared");
            pass.set_bind_group(1, small, &[]);
            pass.set_pipeline(&pipes.blown_pipe);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&pipes.core_pipe);
            pass.draw(0..3, 0..1);
            return;
        }
        // What is around the star comes first: the star's own edge is smooth, and
        // hides a part of it.
        pass.set_pipeline(&pipes.sky_pipe);
        pass.draw(0..3, 0..1);
        if let Some((_, skin, _)) = &self.skin {
            pass.set_bind_group(1, skin, &[]);
            pass.set_pipeline(&pipes.join_pipe);
        } else {
            pass.set_pipeline(&pipes.body_pipe);
        }
        pass.draw(0..3, 0..1);
        let Some(h) = self.hung.as_ref().filter(|_| self.disc > 30.0) else {
            return;
        };
        if let Some(clouds) = &h.clouds {
            pass.set_pipeline(&pipes.cloud_pipe);
            pass.set_bind_group(1, clouds, &[]);
            let points = 2 * above::CLOUD_POINTS as u32;
            if self.grade.sheets == above::SHEETS {
                pass.draw(0..points, 0..h.cloud_count * above::SHEETS);
            } else {
                for k in 0..h.cloud_count {
                    let first = k * above::SHEETS;
                    pass.draw(0..points, first..first + self.grade.sheets);
                }
            }
        }
        pass.set_pipeline(&pipes.loop_pipe);
        pass.set_bind_group(1, &h.loops, &[]);
        for threads in &self.seen {
            pass.draw(0..2 * above::LOOP_POINTS as u32, threads.clone());
        }
    }

    /// The uniform `Look` of the shaders.
    fn words(&self, seen: &Seen<'_>, minutes: f64, parts: [f32; 2]) -> Vec<f32> {
        let (star, view) = (&self.star, seen.view);
        let to_star = DMat3::from_quat(seen.turn.inverse());
        let (right, up) = (to_star * view.right, to_star * view.up);
        let eye = to_star * -seen.middle;
        let away = eye.length();
        let turned = Mat3::from_quat(seen.turn.as_quat()) * view.unit as f32;
        let clip = view.clip * Mat4::from_mat3(turned);
        let ahead = view.up.cross(view.right);
        let (w, h) = (view.size.0 as f64, view.size.1 as f64);
        let z = seen.middle.dot(ahead);
        let at = |side: DVec3, tan: f64| seen.middle.dot(side) / (z.abs().max(1e-9) * tan);
        let x = 0.5 * w * (1.0 + at(view.right, view.tan[0]));
        let y = 0.5 * h * (1.0 - at(view.up, view.tan[1]));
        let eye_share = seen.eye;
        // As an eye gets used to it: dazzling as a dot, bright as a disc, and
        // darker close by, where the grains are to be seen.
        let base = star.shine + (1.1 - star.shine) * eye_share;
        let close = ((self.disc / h - 0.5) / 1.1).clamp(0.0, 1.0);
        let close = 1.0 - 0.48 * close * close * (3.0 - 2.0 * close);
        let light = seen
            .light
            .unwrap_or(base * close + 14.0 / (1.0 + (self.disc / 5.0).powi(2)));
        // The wind glows by itself once it is more than a dot.
        let (from, to) = WIND_GLOW;
        let glow = match star.wind {
            true => ((to - self.disc) / (to - from)).clamp(0.0, 1.0),
            false => 1.0,
        };
        // An eye that looks at a large bright disc sees no stars. By the image's
        // height: more pixels do not make it brighter.
        let hush = 1.0 - 1.0 / (1.0 + (90.0 * self.disc / h).powi(2));
        let half = |v: DVec3, w: f64| v.as_vec3().extend(w as f32).to_array();
        let unit = 1.35 * star.grain;
        let square = unit * 32.0;
        // An even number of patches of grains along a face.
        let patches = 2.0 * (std::f64::consts::FRAC_PI_4 * star.radius / (0.72 * square)).round();
        let texel = std::f64::consts::FRAC_PI_2 * star.radius / self.grade.map as f64;
        let larger = self.skin.as_ref().map_or((1.0, 1.0), |s| {
            (w as f32 / s.2.0 as f32, h as f32 / s.2.1 as f32)
        });
        let mut known = self.known.borrow_mut();
        let now = self.flare;
        let now = now.or_else(|| flare(known.around(star, minutes), minutes));
        // A star without spots has no place for it here.
        let two = |g: usize| star.spots.iter().filter(|s| s.group == g).count() > 1;
        let now = now.filter(|f| two(f.group));
        let flare = now.map_or([[0.0; 4]; 2], |f| {
            let own = || star.spots.iter().filter(|s| s.group == f.group);
            // Between the leading spot and the one that follows it.
            let first: Vec<DVec3> = own().take(2).map(|s| s.at).collect();
            let far = first[0].distance(first[1]);
            let middle = (0.5 * (first[0] + first[1])).normalize() * star.radius;
            [
                half(middle, f.strong),
                [f.group as f32, f.since as f32, far as f32, 0.0],
            ]
        });
        let mut flare = flare;
        if self.alive {
            flare[1][3] = (minutes * extreme::OUTLINES) as f32;
        }
        let mut out = clip.to_cols_array().to_vec();
        for v in [
            half(right, view.tan[0]),
            half(up, view.tan[1]),
            half(eye, away),
            [
                w as f32,
                h as f32,
                (away - star.radius) as f32,
                (2.0 * view.tan[1] / h) as f32,
            ],
            [
                star.radius as f32,
                star.scale as f32,
                unit as f32,
                star.contrast as f32 * self.painted_in[1],
            ],
            [
                star.kelvin as f32,
                (star.spot_kelvin / star.kelvin) as f32,
                (star.kelvin / 26_160.0).min(0.6) as f32,
                (1.0 - eye_share) as f32 * self.painted_in[0],
            ],
            [
                light as f32,
                (glow * (1.0 + (0.12 - 1.0) * eye_share)) as f32,
                (1.0 - eye_share) as f32 * self.risen,
                eye_share as f32,
            ],
            [
                minutes as f32,
                parts[0],
                parts[1],
                seen.outshine as f32 * hush as f32,
            ],
            [x as f32, y as f32, self.disc as f32, self.spot_count as f32],
            [
                if star.wind { 28.0 } else { patches as f32 },
                square as f32,
                texel as f32,
                0.55 * (1.0 - eye_share) as f32,
            ],
            tint(star.kelvin, star.kelvin, eye_share)
                .extend(larger.0)
                .to_array(),
            tint(star.kelvin * 1.14, star.kelvin, eye_share)
                .extend(larger.1)
                .to_array(),
            flare[0],
            flare[1],
        ] {
            out.extend_from_slice(&v);
        }
        debug_assert_eq!(out.len() * 4, LOOK);
        out
    }
}

/// Bytes of the uniform `Look`.
const LOOK: usize = 288;

/// The view of a camera that looks along `ahead`, for [`View::clip`]: depth is
/// 1 close to the eye and 0 at infinity.
pub fn endless(right: DVec3, up: DVec3, tan: [f64; 2], near: f64) -> Mat4 {
    let ahead = up.cross(right);
    let row = |v: DVec3| v.as_vec3().extend(0.0);
    Mat4::from_cols(
        row(right / tan[0]),
        row(up / tan[1]),
        Vec4::new(0.0, 0.0, 0.0, near as f32),
        row(ahead),
    )
    .transpose()
}

// ------------------------------------------------------------------ light that spreads

/// Smaller copies of the picture, for the light that spreads around what is
/// very bright.
#[derive(Default)]
pub struct Spread {
    size: (u32, u32),
    /// Each copy, what it is made from, and itself to read.
    copies: Vec<(wgpu::TextureView, wgpu::BindGroup, wgpu::BindGroup)>,
}

/// Copies, from half the size down.
const COPIES: u32 = 5;

impl Spread {
    /// After the scene is drawn: let the light of `hdr` spread in it.
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        pipes: &Pipes,
        hdr: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let group = |view: &wgpu::TextureView| {
            use wgpu::BindingResource::{Sampler, TextureView};
            let entries = [(0, TextureView(view)), (1, Sampler(&pipes.smooth))];
            bind(device, &pipes.spread_layout, &entries)
        };
        if self.size != size {
            self.size = size;
            self.copies.clear();
            for k in 0..COPIES {
                let less = |n: u32| (n >> (k + 1)).max(1);
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("spread"),
                    size: wgpu::Extent3d {
                        width: less(size.0),
                        height: less(size.1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: SPREAD_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let view = texture.create_view(&Default::default());
                let from = group(self.copies.last().map_or(hdr, |c| &c.0));
                let own = group(&view);
                self.copies.push((view, from, own));
            }
        }
        // The picture may be another one of the same size.
        let first = group(hdr);
        for (k, (view, from, _)) in self.copies.iter().enumerate() {
            let mut pass = paint_pass(enc, "less", &[view], None, true);
            pass.set_pipeline(&pipes.less_pipe);
            pass.set_bind_group(0, if k == 0 { &first } else { from }, &[]);
            pass.draw(0..3, 0..1);
        }
        for pair in self.copies.windows(2).rev() {
            let mut pass = paint_pass(enc, "more", &[&pair[0].0], None, false);
            pass.set_pipeline(&pipes.more_pipe);
            pass.set_bind_group(0, &pair[1].2, &[]);
            pass.draw(0..3, 0..1);
        }
        let mut pass = paint_pass(enc, "spread", &[hdr], None, false);
        pass.set_pipeline(&pipes.last_pipe);
        pass.set_bind_group(0, &self.copies[0].2, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Lays a finished picture over another one, as much of it as is asked for: so one
/// way to draw a star becomes the other without a jump.
pub struct Mix {
    pipe: wgpu::RenderPipeline,
    format: wgpu::TextureFormat,
    picture: Option<((u32, u32), wgpu::TextureView, wgpu::BindGroup)>,
}

impl Mix {
    pub fn new(device: &wgpu::Device, pipes: &Pipes, format: wgpu::TextureFormat) -> Self {
        let share = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::OneMinusConstant,
            operation: wgpu::BlendOperation::Add,
        };
        let pipe = Pipe {
            vs: "full_vs",
            fs: "camera::add_fs",
            groups: &[Some(&pipes.spread_layout)],
            formats: &[format],
            blend: Some(wgpu::BlendState {
                color: share,
                alpha: share,
            }),
            topology: TRIANGLES,
            depth: None,
        };
        Self {
            pipe: pipe.build(device, &pipes.module),
            format,
            picture: None,
        }
    }

    /// Where the picture that is laid over goes first.
    pub fn picture(
        &mut self,
        device: &wgpu::Device,
        pipes: &Pipes,
        size: (u32, u32),
    ) -> &wgpu::TextureView {
        self.picture.take_if(|p| p.0 != size);
        let made = self.picture.get_or_insert_with(|| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("to lay over"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            use wgpu::BindingResource::{Sampler, TextureView};
            let entries = [(0, TextureView(&view)), (1, Sampler(&pipes.smooth))];
            let group = bind(device, &pipes.spread_layout, &entries);
            (size, view, group)
        });
        &made.1
    }

    /// Give its memory back until it is needed again.
    pub fn rest(&mut self) {
        self.picture = None;
    }

    pub fn encode(&self, enc: &mut wgpu::CommandEncoder, to: &wgpu::TextureView, share: f64) {
        let Some((_, _, group)) = &self.picture else {
            return;
        };
        let mut pass = paint_pass(enc, "lay over", &[to], None, false);
        pass.set_pipeline(&self.pipe);
        pass.set_blend_constant(wgpu::Color {
            r: share,
            g: share,
            b: share,
            a: share,
        });
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// From light to a window, with the curve of `tone_fs`, for a scene that has no
/// other way there.
pub struct Screen {
    pipe: wgpu::RenderPipeline,
}

impl Screen {
    pub fn new(device: &wgpu::Device, pipes: &Pipes, format: wgpu::TextureFormat) -> Self {
        let pipe = Pipe {
            vs: "full_vs",
            fs: "spread::screen_fs",
            groups: &[Some(&pipes.spread_layout)],
            formats: &[format],
            blend: None,
            topology: TRIANGLES,
            depth: None,
        };
        Self {
            pipe: pipe.build(device, &pipes.module),
        }
    }

    pub fn encode(
        &self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        pipes: &Pipes,
        hdr: &wgpu::TextureView,
        window: &wgpu::TextureView,
    ) {
        use wgpu::BindingResource::{Sampler, TextureView};
        let entries = [(0, TextureView(hdr)), (1, Sampler(&pipes.smooth))];
        let group = bind(device, &pipes.spread_layout, &entries);
        let mut pass = paint_pass(enc, "screen", &[window], None, true);
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
#[path = "sun/tests.rs"]
mod tests;
