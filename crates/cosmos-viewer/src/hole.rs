//! A black hole that spins, and light around it (docs/BLACK-HOLE.md). The shaders
//! are Rust too, in `shaders/cosmos-hole`; that file says what each pass does.
//!
//! Lengths and times are in units of the hole's mass, GM/c² and GM/c³: for a
//! hole of a million Suns 1.5 million kilometres and 5 seconds.
//!
//! [`Hole::look`] draws what an eye sees. A picture is made of one look or of
//! several, and [`Hole::develop`] turns their sum into what a camera would have on
//! its film.

use crate::stars;
use glam::{DMat3, DVec3, Vec3, Vec4};

#[path = "hole_double.rs"]
pub mod double;
#[path = "hole_eye.rs"]
pub mod eye;
#[path = "hole_fall.rs"]
pub mod fall;
#[path = "hole_light.rs"]
pub mod light;
#[path = "hole_ray.rs"]
pub mod ray;
/// `shape.rs` names the one that the shaders use.
#[allow(dead_code)]
trait Float {}
#[allow(dead_code, clippy::duplicate_mod, clippy::manual_clamp)]
#[path = "../../../shaders/cosmos-sun/src/shape.rs"]
pub mod shape;
#[path = "hole_single.rs"]
pub mod single;
#[path = "hole_sky.rs"]
pub mod sky;

use eye::{Eye, Spin};
use light::Matter;

/// SPIR-V built from `shaders/cosmos-hole` (see docs/DEVELOPING.md, GPU).
pub const HOLE_SPV: &[u8] = include_bytes!("../shaders/cosmos_hole.spv");

// -------------------------------------------- where a hole without spin shows it

/// Angle at an eye that hovers at `r0` between straight to the hole and the edge
/// of its shadow.
pub fn shadow(r0: f64) -> f64 {
    let sin = ray::CRITICAL * (1.0 - 2.0 / r0).sqrt() / r0;
    if r0 >= 3.0 {
        sin.min(1.0).asin()
    } else {
        std::f64::consts::PI - sin.min(1.0).asin()
    }
}

/// Columns and rows of the table that says where the hole shows a place, as in
/// the shader.
pub const ANGLES: usize = 385;
pub const RADII: usize = 97;
const WHOLE: f64 = 3.0 * std::f64::consts::PI;

/// Where the place at angle `phi` and u = 1/r would be seen if light went
/// straight. 0 past half a turn.
pub fn straight(r0: f64, phi: f64, u: f64) -> f64 {
    if phi > std::f64::consts::PI + 1e-9 {
        return 0.0;
    }
    ((1.0 - 2.0 / r0).sqrt() * phi.sin().max(0.0)).atan2(r0 * u - phi.cos())
}

/// Rays that leave the eye in every direction of a plane, close together near
/// the edge of the shadow.
fn fan(r0: f64) -> Vec<f64> {
    let edge = shadow(r0);
    let mut all = vec![];
    let below = 90;
    for k in 0..below {
        let x = 11.0 * ((k as f64 + 0.3) / below as f64).powf(1.3);
        all.push(edge * (1.0 - (-x).exp()));
    }
    let above = 230;
    for k in (0..above).rev() {
        let x = 11.0 * ((k as f64 + 0.02) / above as f64).powf(1.6);
        all.push(edge + (std::f64::consts::PI - edge) * (-x).exp());
    }
    all
}

#[derive(Clone, Copy)]
struct Going {
    ray: ray::Ray,
    one_over_b: f64,
    passed: bool,
    least: f64,
    /// It is in the hole or far away.
    done: bool,
}

impl Going {
    fn turn(&mut self, by: f64) {
        let mut left = by;
        while left > 1e-12 && !self.done {
            let h = left.min(ray::stride(self.ray.w));
            left -= h;
            let n = self.ray.step(h, self.one_over_b);
            if n.w < 0.0 && !self.passed {
                let a = (3.0 * n.u - 1.0) * n.u;
                self.least = ray::tortoise(1.0 / (n.u - 0.5 * n.w * n.w / a).min(0.499));
                self.passed = true;
            }
            self.ray = n;
            self.done = !(-0.2..1.5).contains(&n.u);
        }
    }
}

/// Where the hole shows each place to an eye that hovers at `r0`, four numbers a
/// place: the angle to the way straight in less [`straight`], b du/dphi of its
/// ray there, how u changes with the angle at the eye, and how late the light
/// is. Rows go with the square root of 2/r, columns with the angle at the hole.
pub fn table(r0: f64) -> Vec<Vec4> {
    let psis = fan(r0);
    let mut rays: Vec<Going> = (psis.iter())
        .map(|psi| {
            let (sin, cos) = psi.sin_cos();
            let ray = ray::start(r0, cos, sin);
            let passed = ray.w < 0.0;
            Going {
                ray,
                one_over_b: ray::one_over_b(r0, sin),
                passed,
                least: if passed { ray::tortoise(r0) } else { 0.0 },
                done: false,
            }
        })
        .collect();
    let mut out = vec![Vec4::ZERO; ANGLES * RADII];
    for i in 1..ANGLES {
        let phi = WHOLE * i as f64 / (ANGLES - 1) as f64;
        for r in &mut rays {
            r.turn(WHOLE / (ANGLES - 1) as f64);
        }
        // u falls from ray to ray, so one way through the rays finds all rows.
        let mut k = 0;
        for j in (0..RADII).rev() {
            let y = j as f64 / (RADII - 1) as f64;
            let u = (0.5 * y * y).min(0.499_9);
            while k + 2 < rays.len() && rays[k + 1].ray.u > u {
                k += 1;
            }
            let (a, b) = (&rays[k], &rays[k + 1]);
            let wide = psis[k + 1] - psis[k];
            let (ua, ub) = (a.ray.u, b.ray.u);
            let mut t = ((ua - u) / (ua - ub)).clamp(0.0, 1.0);
            if !a.done && !b.done {
                // A cubic with the right slopes, and Newton on it.
                let (sa, sb) = (a.ray.du * wide, b.ray.du * wide);
                for _ in 0..3 {
                    let (t2, t3) = (t * t, t * t * t);
                    let rise = 3.0 * t2 - 2.0 * t3;
                    let at = ua + (ub - ua) * rise + (t3 - 2.0 * t2 + t) * sa + (t3 - t2) * sb;
                    let slope = (ub - ua) * 6.0 * (t - t2)
                        + (3.0 * t2 - 4.0 * t + 1.0) * sa
                        + (3.0 * t2 - 2.0 * t) * sb;
                    t = (t - (at - u) / slope).clamp(0.0, 1.0);
                }
            }
            let mix = |a: f64, b: f64| a + (b - a) * t;
            let slope = |g: &Going| g.ray.w / g.one_over_b;
            let late = |g: &Going| {
                let here = ray::Ray {
                    u: u.clamp(1e-4, 0.499),
                    ..g.ray
                };
                ray::delay(&here, g.passed, g.least)
            };
            out[j * ANGLES + i] = Vec4::new(
                (mix(psis[k], psis[k + 1]) - straight(r0, phi, u)) as f32,
                mix(slope(a), slope(b)).clamp(-1.0, 1.0) as f32,
                mix(a.ray.du, b.ray.du) as f32,
                mix(late(a), late(b)) as f32,
            );
        }
    }
    // Straight above and below the eye.
    for j in 0..RADII {
        let next = out[j * ANGLES + 1];
        out[j * ANGLES] = Vec4::new(0.0, next.y.signum(), 0.0, next.w);
    }
    out
}

// ------------------------------------------------------------------ what is seen

/// The hole and its disc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disc {
    pub spin: Spin,
    /// How heavy the hole is and what it is fed: only the accurate look asks.
    pub matter: Matter,
    /// Where it begins: the last stable circle, unless it is said.
    pub inner: Option<f64>,
    pub outer: f64,
    /// How much of it light meets on its way straight through: above about 3
    /// nothing behind it shines through. 0: no disc. For the accurate look it is
    /// all or nothing.
    pub dense: f64,
    /// Temperature of its hottest place in kelvin, for the movie look.
    pub kelvin: f64,
    /// How strong its texture is, and how far that changes the temperature: in the
    /// movie look, and in the accurate one.
    pub rough: f64,
    pub stains: (f64, f64),
    /// How much gas hangs high above it, as `dense`. For the movie look.
    pub mist: f64,
    /// How fast it cools outwards from its hottest circle in the movie look: 1 as
    /// Page and Thorne say. More is chosen: the logarithm of the temperature falls
    /// so many times as far.
    pub cools: f64,
    /// Whether it is darker where it is seen at a slant, and whether its light is
    /// harder than its heat (`light::hardening`). For the accurate look.
    pub limb: bool,
    pub harder: bool,
}

impl Default for Disc {
    fn default() -> Self {
        Self {
            spin: Spin { a: 0.0 },
            matter: Matter {
                suns: light::KNOWN[0].suns,
                fed: light::KNOWN[0].fed,
            },
            inner: None,
            outer: light::EDGE,
            dense: 50.0,
            kelvin: 6500.0,
            rough: 1.8,
            stains: (0.85, 0.12),
            mist: 0.015,
            cools: 3.0,
            limb: true,
            harder: true,
        }
    }
}

impl Disc {
    pub fn inner(&self) -> f64 {
        self.inner.unwrap_or_else(|| self.spin.last_circle())
    }

    /// What the disc's light looks as hot as at some radius, and which share of
    /// the light of a black body that hot it has.
    pub fn heat(&self, r: f64, accurate: bool) -> (f64, f64) {
        if accurate {
            let own = self.matter.kelvin(self.spin, r);
            let harder = if self.harder {
                light::hardening(own)
            } else {
                1.0
            };
            return (own * harder, harder.powi(-4));
        }
        // The film's colours are those of a disc about a hole without spin. For
        // another inner edge they are drawn out or pushed together to fit.
        let still = Spin { a: 0.0 };
        let (from, to) = (still.last_circle(), self.outer.max(7.0));
        let part = (r / self.inner()).ln() / (self.outer / self.inner()).ln();
        let r = from * (to / from).powf(part);
        let (at, most) = light::hottest(still);
        let own = (light::flux(still, r) / most).max(1e-12).sqrt().sqrt();
        let own = if r > at { own.powf(self.cools) } else { own };
        (self.kelvin * own, 1.0)
    }

    fn heats(&self, accurate: bool) -> Vec<Vec4> {
        (0..light::HEATS)
            .map(|k| {
                let r = light::heat_radius(self.inner(), self.outer, k);
                let (kelvin, share) = self.heat(r, accurate);
                Vec4::new(kelvin as f32, share as f32, 0.0, 0.0)
            })
            .collect()
    }
}

/// The eye and its picture.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// From the hole. The hole and the disc turn about z.
    pub eye: DVec3,
    /// Right and up of the picture, unit vectors.
    pub right: DVec3,
    pub up: DVec3,
    /// How fast it moves for someone who hovers there, over the speed of light.
    pub speed: DVec3,
    /// An eye of its own instead of all that, such as one that falls. With it the
    /// time at that eye with and without `Spin::tortoise`.
    pub body: Option<(Eye, [f64; 2])>,
    /// Tangent of half the field of view, up.
    pub tan: f64,
    pub time: f64,
    /// The accurate look: nothing but the exposure is free.
    pub accurate: bool,
    /// Brightness that is shown as white in the accurate look, in candela per
    /// square metre. For the movie look, the exposure.
    pub white: f64,
    /// The accurate look through a camera ([`camera`]), or bare. The proof measures
    /// the light before it and the bare picture.
    pub camera: bool,
    pub exposure: f64,
    /// How much of the shift in frequency is shown in the movie look. 0: as in the
    /// film.
    pub shift: f64,
    /// How strongly differences in brightness show in the movie look: 1 as they
    /// are.
    pub soft: f64,
    /// Light of the sky over what it is by itself, in the movie look.
    pub sky: f64,
    /// More rays for a pixel that sees too much at once.
    pub more: u32,
    /// How long the steps of a ray are over the usual: longer ones are quicker.
    pub fine: f64,
}

/// Steps of a ray over the usual (`Ray::stride`) in a picture. With 1.5 the bending
/// close to the hole was no longer good enough (EXP-060, run 2).
pub const FINE: f64 = 1.3;

/// The same for an eye at the radius r. Near the horizon and inside, no longer than
/// usual: rays that leave from there pass where everything changes fastest.
pub fn stride_from(spin: Spin, r: f64, fine: f64) -> f64 {
    if r < 2.0 * spin.horizon() {
        fine.min(1.0)
    } else {
        fine
    }
}

impl Seen {
    /// Looking at the hole from a distance, so many degrees above the disc.
    pub fn at(r0: f64, above: f64, round: f64) -> Self {
        let (sa, ca) = above.to_radians().sin_cos();
        let (sb, cb) = round.to_radians().sin_cos();
        let back = DVec3::new(ca * cb, ca * sb, sa);
        let right = DVec3::new(-sb, cb, 0.0);
        Self {
            eye: back * r0,
            right,
            up: back.cross(right),
            speed: DVec3::ZERO,
            body: None,
            tan: 0.344_327_6,
            time: 0.0,
            accurate: false,
            white: 1e7,
            camera: false,
            exposure: 1.0,
            shift: 1.0,
            soft: 0.5,
            sky: 1.0,
            more: 4,
            fine: FINE,
        }
    }

    /// The eye itself, near this hole.
    pub fn body(&self, spin: Spin) -> Eye {
        if let Some((eye, _)) = self.body {
            return eye;
        }
        let r = self.eye.length();
        Eye::new(spin, r, self.eye / r, self.right, self.up, self.speed)
    }
}

/// Where a ray of the eye came from, worked out on the processor with the
/// shader's own equations.
#[allow(dead_code)] // The window needs the brightness only, the tests all of it.
#[derive(Clone, Copy, Debug)]
pub enum Came {
    /// From the disc: radius, azimuth, when, shift, and the cosine of the angle to
    /// the disc's axis for the gas.
    Disc {
        order: u32,
        r: f64,
        azimuth: f64,
        when: f64,
        shift: f64,
        slant: f64,
    },
    /// From this direction of the sky, with this shift.
    Sky(DVec3, f64),
    Hole,
}

/// The ray in the direction `d` of the picture (right, up, ahead). `clocks` as in
/// [`Seen::body`].
macro_rules! walk {
    ($name:ident, $kind:ident, $doc:literal) => {
        #[doc = $doc]
        #[allow(dead_code)]
        pub fn $name(
            eye: &Eye,
            disc: Option<(f64, f64)>,
            clocks: [f64; 2],
            d: DVec3,
            fine: f64,
        ) -> Came {
            use $kind::{R, V, kerr};
            let spin = eye.spin;
            let hole = kerr::Spin {
                a: spin.a as R,
                rim: spin.horizon() as R,
                under: spin.under() as R,
            };
            let rows = eye.rows();
            let d = d.normalize();
            let row = |f: &eye::Four| {
                f[0] as R * d.x as R + f[1] as R * d.y as R + f[2] as R * d.z as R + f[3] as R
            };
            let n = V::new(rows.n.x as R, rows.n.y as R, rows.n.z as R);
            let [x, y, z] = [0, 1, 2].map(|k| row(&rows.across[k]));
            let e = row(&rows.energy);
            let (u, w) = (rows.u as R, row(&rows.inward));
            let mut walk = kerr::Walk::new(&hole, e, u, w, n, V::new(x, y, z));
            walk.fine = fine as R;
            let home = spin.tortoise(1.0 / rows.u).1 as R;
            let clocks = (clocks[0] as R, clocks[1] as R);
            let mut order = 0;
            loop {
                match walk.next(hole.a, (400.0 / fine) as u32) {
                    kerr::CROSSES => {
                        let hit = walk.hit;
                        let r = f64::from(1.0 / hit.u);
                        if disc.is_some_and(|d| r > d.0 && r < d.1) {
                            let way = walk.swing(&hole, &hit, walk.hit_way, home);
                            let way = kerr::turned(hit.n, way);
                            let shift = hole.shift(hit.u, e, walk.ray.l);
                            return Came::Disc {
                                order,
                                r,
                                azimuth: f64::from(way.y).atan2(f64::from(way.x)),
                                when: walk.when(&hole, &hit, walk.hit_way, clocks).into(),
                                shift: shift.into(),
                                slant: (shift * hit.m.z.abs() * hit.u).into(),
                            };
                        }
                        order += 1;
                        if order > 14 {
                            return Came::Hole;
                        }
                    }
                    kerr::FAR if e > 0.0 => {
                        let way = walk.swing(&hole, &walk.at, walk.way, home);
                        let to = kerr::turned(walk.at.n, way);
                        let to = DVec3::new(to.x.into(), to.y.into(), to.z.into());
                        return Came::Sky(to.normalize(), f64::from(1.0 / e));
                    }
                    _ => return Came::Hole,
                }
            }
        }
    };
}
walk!(walk_single, single, "In f32, as the card does it.");
walk!(walk_double, double, "In f64.");

impl Disc {
    /// Brightness of the disc in a direction, in candela per square metre, of the
    /// strongest of a screen's three colours. As bright as its texture makes it at
    /// the most. 0 where there is none.
    #[allow(dead_code)] // The examples ask.
    pub fn brightness(&self, eye: &Eye, d: DVec3) -> f64 {
        self.shines(eye, d).0
    }

    /// The same, and how hot it looks there.
    fn shines(&self, eye: &Eye, d: DVec3) -> (f64, f64) {
        let range = Some((self.inner(), self.outer));
        match walk_single(eye, range, [0.0; 2], d, 1.0) {
            Came::Disc {
                r, shift, slant, ..
            } if self.dense > 0.0 => {
                let (kelvin, share) = self.heat(r, true);
                let edge = if self.limb { 0.5 + 0.75 * slant } else { 1.0 };
                let kelvin = kelvin * shift * (1.0 + 0.5 * self.stains.1);
                (light::strongest(kelvin) * share * edge, kelvin)
            }
            _ => (0.0, 0.0),
        }
    }

    /// The brightness that is shown as white: so that nothing of the disc is too
    /// bright for the screen in any colour. That is how one takes a picture of the
    /// Sun. A camera that aims at the average would burn out the brightest part.
    /// Without a disc in sight, what suits stars.
    ///
    /// For the camera of the accurate look the brightest [`HAIR`] of the disc does not
    /// count: a line as thin as a hair at its inner edge would make all of it dull. But
    /// of a cool disc only a small patch glows, and that is the hair of all the rest: so
    /// nothing is more than [`BURNS`] times as bright as white.
    #[allow(dead_code)] // The window asks for more, the examples for this.
    pub fn meter(&self, seen: &Seen, wide: f64) -> f64 {
        self.metered(seen, wide).0
    }

    /// The same, and how much of the disc in sight stays black at that exposure and is so
    /// cool that it glows mostly in infrared.
    pub fn metered(&self, seen: &Seen, wide: f64) -> (f64, f64) {
        let eye = seen.body(self.spin);
        let (across, down) = (40, 22);
        let mut all = vec![];
        for k in 0..across * down {
            let x = (2.0 * ((k % across) as f64 + 0.5) / across as f64 - 1.0) * seen.tan * wide;
            let y = (1.0 - 2.0 * ((k / across) as f64 + 0.5) / down as f64) * seen.tan;
            let (bright, kelvin) = self.shines(&eye, DVec3::new(x, y, 1.0));
            if bright > 0.0 {
                all.push((bright, kelvin));
            }
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let most = all.last().map_or(0.0, |b| b.0);
        let hair = if seen.camera { HAIR } else { 0.0 };
        let last = all.len().saturating_sub(1) as f64 * (1.0 - hair);
        let white = all.get(last.round() as usize);
        let white = white.map_or(NIGHT, |b| b.0.max(most / BURNS).max(NIGHT));
        let infrared = |b: &&(f64, f64)| b.0 < DARK * white && b.1 < INFRARED;
        let cool = all.iter().filter(infrared).count();
        (white, cool as f64 / all.len().max(1) as f64)
    }
}

/// The camera of the accurate look. How much more light it takes than would just make
/// white what its meter finds ([`Disc::meter`]): so much that the side that comes towards us is
/// nearly white and still as many times as bright as the other as it really is. Around
/// the quasar that is 3.1 times, at the same distance from the hole, and 2.9 here.
pub const OPEN: f64 = 4.5;

/// Its contrast, that of slide film, which is meant for a dark room (Poynton 1996,
/// "Gamma"; the PNG specification says the same of film for the cinema). Without it
/// the shoulder would hide how much brighter the side is that comes towards us.
pub const HARD: f64 = 1.5;

/// The share of the light that glares: at an angle of t degrees a light of E lux lays
/// a veil of 10 E / t^2 candela per square metre over the picture, as in the eye of a
/// young person (Stiles and Holladay; measured from about 4 to 30 degrees, see Vos and
/// van den Berg 1997). So each doubling of the angle gets the same share,
/// 20 pi (pi / 180)^2 ln 2 = 1.33%, whatever the size of the picture, and here there is
/// one copy of the picture for each doubling. Closer by, a real eye spreads more.
pub const GLARE: f64 =
    20.0 * PER_DEGREE * PER_DEGREE * std::f64::consts::PI * std::f64::consts::LN_2;
const PER_DEGREE: f64 = std::f64::consts::PI / 180.0;

/// The camera's curve, without the glare: from the light of three colours as a share
/// of `Seen::white` to the light of the screen (`develop_fs` in `film.rs`).
#[allow(dead_code)]
pub fn camera(light: DVec3) -> DVec3 {
    let x = light * OPEN;
    let bright = x.dot(DVec3::new(0.2126, 0.7152, 0.0722)).max(1e-9);
    (x * bright.powf(HARD - 1.0)).map(|c| 1.0 - (-c).exp())
}

/// The share of the disc in sight that is too little to set its exposure.
pub const HAIR: f64 = 0.02;

/// The brightest place of the disc may be so many times as bright as white. The known holes
/// come to 5 at most.
pub const BURNS: f64 = 30.0;

/// So much of white is still black on a screen with 256 steps: less than half of the first
/// step above black, through the camera.
pub const DARK: f64 = 6.3e-4;

/// Something cooler than this, in kelvin, is brightest at more than 780 nm, where no eye
/// sees (Wien).
pub const INFRARED: f64 = 3_715.0;

/// What is shown as white if nothing but stars is in sight.
pub const NIGHT: f64 = 0.02;

/// Pieces of a star, in a buffer that `hole_fall.rs` keeps.
pub struct Fallen<'a> {
    pub pieces: &'a wgpu::Buffer,
    pub count: u32,
    /// Light of all of them together, their size, and their temperature.
    pub light: f64,
    pub size: f64,
    pub kelvin: f64,
}

/// From the engine's axes to the disc's. Nobody knows how a disc near us would
/// lie, so it lies where the picture is best: the middle of the galaxy is seen
/// just above the disc from [`HOME`], and the Milky Way crosses it steeply.
pub fn turned() -> DMat3 {
    let sky = sky::axes(stars::to_world);
    let (sa, ca) = (HOME + 180.0 + 9.0f64).to_radians().sin_cos();
    let (sb, cb) = 7f64.to_radians().sin_cos();
    let middle = DVec3::new(cb * ca, cb * sa, sb);
    let right = DVec3::new(sa, -ca, 0.0);
    let up = right.cross(middle);
    let (st, ct) = 58f64.to_radians().sin_cos();
    let north = up * ct + right * st;
    let along = north.cross(middle);
    DMat3::from_cols(middle, along, north) * DMat3::from_cols(sky[0], sky[1], sky[2]).transpose()
}

/// Where the eye is at first, in degrees around the disc's axis.
pub const HOME: f64 = 200.0;

// ------------------------------------------------------------------ the card

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Of the disc's map. With 8 bits thin gas has steps that show up close, as hard edges.
const MAP: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Bytes of `Look` in the shader.
const LOOK: u64 = 19 * 16;
/// Brightness of the painted Milky Way where its picture says 1, in candela per
/// square metre: about 21 magnitudes from each square second of arc.
const MILKY: f64 = 4e-4;
/// `Hole::step`, unless it is told otherwise.
const STEP: u32 = 4;
/// Copies of the picture for the glare, from half its size down.
const COPIES: usize = 8;

fn buffer(device: &wgpu::Device, label: &str, size: u64, uniform: bool) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::COPY_DST
            | match uniform {
                true => wgpu::BufferUsages::UNIFORM,
                false => wgpu::BufferUsages::STORAGE,
            },
        mapped_at_creation: false,
    })
}

pub fn bytes(all: &[Vec4]) -> Vec<u8> {
    all.iter()
        .flat_map(|v| v.to_array())
        .flat_map(f32::to_le_bytes)
        .collect()
}

fn half_float(x: f32) -> u16 {
    let x = x.clamp(0.0, 65_000.0);
    let bits = x.to_bits();
    let power = (bits >> 23) as i32 - 112;
    if power <= 0 {
        return (x * 16_777_216.0).round() as u16;
    }
    ((((power as u32) << 10) | ((bits >> 13) & 1023)) + ((bits >> 12) & 1)) as u16
}

pub fn bind(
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
        label: Some("hole"),
        layout,
        entries: &entries,
    })
}

fn pass<'a>(
    enc: &'a mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    clear: bool,
) -> wgpu::RenderPass<'a> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: match clear {
                    true => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    false => wgpu::LoadOp::Load,
                },
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

struct Targets {
    size: (u32, u32),
    one: wgpu::TextureView,
    sum: wgpu::TextureView,
    copies: Vec<wgpu::TextureView>,
    coarse: Coarse,
}

/// The disc's texture as it was at one time, with its smaller copies.
struct Map {
    levels: Vec<wgpu::TextureView>,
    whole: wgpu::TextureView,
}

/// Where the painting of the disc's texture is.
///
/// All of it at once takes longer than the rest of a picture, and it is due every few
/// pictures: the game would stutter. So while time goes on evenly the next one is
/// painted ahead, in as many strips as there are pictures until it is needed, for the
/// middle of the time in which it will be shown.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Painter {
    /// The time of the texture that is shown. None yet: NaN.
    shown: f64,
    /// Of the next one: its time, and how much of it is there.
    next: Option<(f64, f64)>,
    /// The time of the last picture, and about how far apart pictures are.
    last: f64,
    pace: f64,
}

/// What is to be painted for a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paint {
    /// The next texture is shown from now on. It comes before the painting.
    swap: bool,
    /// Paint the one that is shown, or a strip of the next one.
    what: Option<Strip>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Strip {
    Whole,
    /// For this time, from one share of the way down to another. At 1 it is done.
    Next(f64, f64, f64),
}

impl Painter {
    /// A texture may be so old, as a share of the time in which the clumps at the inner
    /// edge come and go.
    const AGE: f64 = 0.015;
    /// Pictures that one is painted in, at least and at most.
    const LEAST: f64 = 3.0;
    const MOST: f64 = 12.0;
    /// If one would get older than this before the next is there, all is painted at once.
    const OLDEST: f64 = 0.2;

    fn new() -> Self {
        Self {
            shown: f64::NAN,
            next: None,
            last: f64::NAN,
            pace: 0.0,
        }
    }

    /// For a picture of the disc at `then`. `lives`: how long its quickest clumps live.
    /// `same`: the texture that is shown is of this disc.
    fn go(&mut self, then: f64, lives: f64, same: bool) -> Paint {
        let step = then - self.last;
        self.last = then;
        // Pictures do not come quite evenly. A jump, a stop or a turn counts at once.
        let even = step * self.pace > 0.0 && step.abs() < 3.0 * self.pace.abs();
        self.pace = if even {
            self.pace + 0.2 * (step - self.pace)
        } else {
            step
        };
        let step = self.pace;
        let mut swap = false;
        if let Some((time, done)) = self.next
            && done >= 1.0
            && same
            && (then - time).abs() <= (then - self.shown).abs()
        {
            (self.shown, self.next, swap) = (time, None, true);
        }
        let age = (then - self.shown).abs();
        let need = Self::AGE * lives;
        let slow = Self::LEAST * step.abs() <= Self::OLDEST * lives;
        let limit = if slow {
            2.5 * need.max(Self::LEAST * step.abs())
        } else {
            need
        };
        // Also if one of these is not a number.
        if !same || age > limit || age.is_nan() || limit.is_nan() {
            (self.shown, self.next) = (then, None);
            let what = Some(Strip::Whole);
            return Paint { swap, what };
        }
        let mut what = None;
        if slow {
            let many = (need / step.abs()).ceil().clamp(Self::LEAST, Self::MOST);
            if self.next.is_none() && step != 0.0 {
                self.next = Some((then + 1.5 * many * step, 0.0));
            }
            if let Some((time, done)) = &mut self.next
                && *done < 1.0
            {
                let from = *done;
                *done = from + 1.0 / many;
                if *done > 1.0 - 1e-6 {
                    *done = 1.0;
                }
                what = Some(Strip::Next(*time, from, *done));
            }
        }
        Paint { swap, what }
    }
}

/// Rays that are followed for several pixels each (`coarse.rs` in the shaders): what
/// they met, and which squares between them may do with that.
struct Coarse {
    /// Pixels from one to the next, and how many there are across and down.
    step: u32,
    size: (u32, u32),
    nodes: wgpu::Buffer,
    keys: wgpu::Buffer,
    marks: wgpu::Buffer,
}

impl Coarse {
    /// `step`: 0 if every pixel follows its own.
    fn new(device: &wgpu::Device, size: (u32, u32), step: u32) -> Self {
        let cells = |n: u32| n.max(1).div_ceil(step.max(1));
        let (across, down) = match step {
            0 => (1, 1),
            _ => (cells(size.0), cells(size.1)),
        };
        let all = u64::from(across + 3) * u64::from(down + 3);
        Self {
            step,
            size: (across + 3, down + 3),
            nodes: buffer(device, "rays", 64 * all, false),
            keys: buffer(device, "what rays met", 4 * all, false),
            marks: buffer(device, "squares", 4 * u64::from(across * down), false),
        }
    }
}

pub struct Hole {
    pub disc: Disc,
    look_buffer: wgpu::Buffer,
    heat_buffer: wgpu::Buffer,
    cell_buffer: wgpu::Buffer,
    film_buffer: wgpu::Buffer,
    share_buffer: wgpu::Buffer,
    map_size: wgpu::Buffer,
    colour_buffer: wgpu::Buffer,
    table_buffer: wgpu::Buffer,
    star_buffer: wgpu::Buffer,
    /// For what are the heat and the table there?
    heat_for: Option<(Disc, bool)>,
    table_for: f64,
    /// When the disc is painted, and the disc that it is.
    painter: Painter,
    shape_for: Option<(f64, f64, f64, f64)>,
    sky: wgpu::TextureView,
    faint: wgpu::TextureView,
    volume: wgpu::TextureView,
    /// The disc's texture that is shown, and the one that is painted next.
    maps: [Map; 2],
    wrap: wgpu::Sampler,
    repeat: wgpu::Sampler,
    smooth: wgpu::Sampler,
    hole_pipe: wgpu::RenderPipeline,
    map_pipe: wgpu::RenderPipeline,
    half_pipe: wgpu::RenderPipeline,
    fall_pipe: wgpu::RenderPipeline,
    gather_pipe: wgpu::RenderPipeline,
    less_pipe: wgpu::RenderPipeline,
    more_pipe: wgpu::RenderPipeline,
    /// The same, but the larger copy keeps as much as the pass says.
    even_pipe: wgpu::RenderPipeline,
    develop_pipe: wgpu::RenderPipeline,
    trace_pipe: wgpu::ComputePipeline,
    judge_pipe: wgpu::ComputePipeline,
    /// Pixels from one ray to the next that is followed for several of them. 0: each
    /// pixel follows its own.
    pub step: u32,
    pub module: wgpu::ShaderModule,
    targets: Option<Targets>,
    looks: u32,
    accurate: bool,
    camera: bool,
    /// Share of the light that glares, in the movie look and in the accurate look
    /// with its camera ([`GLARE`]).
    pub glare: (f64, f64),
}

struct Kind<'a> {
    vs: &'a str,
    fs: &'a str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
}

/// Adds light and leaves the alpha as it is.
const fn blend(src: wgpu::BlendFactor, dst: wgpu::BlendFactor) -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: src,
            dst_factor: dst,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

impl Hole {
    /// `map`: how finely the disc is painted, in texels across all of it.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        out: wgpu::TextureFormat,
        map: u32,
    ) -> Self {
        let module = cosmos_gpu::render::rust_shader(device, "hole", HOLE_SPV);
        let pipe = |kind: Kind| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(kind.fs),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(kind.vs),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(kind.fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: kind.format,
                        blend: kind.blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let full = |fs, format, blend| {
            pipe(Kind {
                vs: "full_vs",
                fs,
                format,
                blend,
            })
        };
        let compute = |name| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module: &module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        use wgpu::BlendFactor::{One, OneMinusSrcAlpha};
        let galaxy = sky::axes(|v| (turned() * stars::to_world(v).as_dvec3()).as_vec3());
        let stars = sky::stars(turned().as_mat3(), galaxy);
        let star_buffer = buffer(device, "stars", 16 * stars.all.len() as u64, false);
        queue.write_buffer(&star_buffer, 0, &bytes(&stars.all));
        let cells: Vec<u8> = stars.cells.iter().flat_map(|k| k.to_le_bytes()).collect();
        let cell_buffer = buffer(device, "cells", cells.len() as u64, false);
        queue.write_buffer(&cell_buffer, 0, &cells);
        let colours = light::colours();
        let colour_buffer = buffer(device, "colours", 16 * colours.len() as u64, false);
        queue.write_buffer(&colour_buffer, 0, &bytes(&colours));

        let levels = map.ilog2() - 1;
        let paper = || {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("disc"),
                size: wgpu::Extent3d {
                    width: map,
                    height: map / 2,
                    depth_or_array_layers: 1,
                },
                mip_level_count: levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: MAP,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            Map {
                levels: (0..levels)
                    .map(|k| {
                        texture.create_view(&wgpu::TextureViewDescriptor {
                            base_mip_level: k,
                            mip_level_count: Some(1),
                            ..Default::default()
                        })
                    })
                    .collect(),
                whole: texture.create_view(&Default::default()),
            }
        };
        let map_size = buffer(device, "map's size", 16, true);
        let size = Vec4::new(map as f32, (map / 2) as f32, 0.0, 0.0);
        queue.write_buffer(&map_size, 0, &bytes(&[size]));
        let sampler = |u, v, slant| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: u,
                address_mode_v: v,
                address_mode_w: u,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: slant,
                ..Default::default()
            })
        };
        use wgpu::AddressMode::{ClampToEdge, Repeat};
        Self {
            disc: Disc::default(),
            look_buffer: buffer(device, "look", LOOK, true),
            heat_buffer: buffer(device, "heat", 16 * light::HEATS as u64, false),
            cell_buffer,
            film_buffer: buffer(device, "film", 32, true),
            share_buffer: buffer(device, "share", 16, true),
            map_size,
            colour_buffer,
            table_buffer: buffer(device, "images", 16 * (ANGLES * RADII) as u64, false),
            star_buffer,
            heat_for: None,
            table_for: 0.0,
            painter: Painter::new(),
            shape_for: None,
            sky: Self::sky(device, queue, "milky way", &sky::paint()),
            faint: Self::sky(device, queue, "faint stars", &stars.faint),
            volume: Self::volume(device, queue),
            maps: [paper(), paper()],
            wrap: sampler(Repeat, ClampToEdge, 16),
            repeat: sampler(Repeat, Repeat, 1),
            smooth: sampler(ClampToEdge, ClampToEdge, 1),
            hole_pipe: full("hole_fs", HDR, None),
            map_pipe: full("disc::map_fs", MAP, None),
            half_pipe: full("disc::half_fs", MAP, None),
            fall_pipe: pipe(Kind {
                vs: "fall::fall_vs",
                fs: "fall::fall_fs",
                format: HDR,
                blend: Some(blend(One, One)),
            }),
            gather_pipe: full("film::gather_fs", HDR, Some(blend(One, One))),
            less_pipe: full("film::spread::less_fs", HDR, None),
            more_pipe: full(
                "film::spread::more_fs",
                HDR,
                Some(blend(One, OneMinusSrcAlpha)),
            ),
            even_pipe: full(
                "film::spread::more_fs",
                HDR,
                Some(blend(One, wgpu::BlendFactor::Constant)),
            ),
            develop_pipe: full("film::develop_fs", out, None),
            trace_pipe: compute("coarse::trace_cs"),
            judge_pipe: compute("coarse::judge_cs"),
            step: STEP,
            module,
            targets: None,
            looks: 0,
            accurate: false,
            camera: false,
            glare: (0.10, GLARE * COPIES as f64),
        }
    }

    /// A picture of the whole sky with smaller copies.
    fn sky(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        all: &[(u32, Vec<Vec3>)],
    ) -> wgpu::TextureView {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: all[0].0,
                height: all[0].0 / 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: all.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        for (k, (wide, picture)) in all.iter().enumerate() {
            let data: Vec<u8> = picture
                .iter()
                .flat_map(|c| [c.x, c.y, c.z, 1.0].map(half_float))
                .flat_map(u16::to_le_bytes)
                .collect();
            Self::fill(queue, &texture, k as u32, (*wide, wide / 2, 1), 8, &data);
        }
        texture.create_view(&Default::default())
    }

    fn fill(
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        level: u32,
        size: (u32, u32, u32),
        texel: u32,
        data: &[u8],
    ) {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.0 * texel),
                rows_per_image: Some(size.1),
            },
            wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: size.2,
            },
        );
    }

    /// Four kinds of noise that repeat, in a cube.
    fn volume(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
        let n = shape::VOLUME;
        let mut data = vec![0u8; (n * n * n * 4) as usize];
        let slice = (n * n * 4) as usize;
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let part = (n as usize).div_ceil(threads);
        let step = shape::PERIOD as f32 / n as f32;
        std::thread::scope(|s| {
            for (k, some) in data.chunks_mut(part * slice).enumerate() {
                s.spawn(move || {
                    for (i, texel) in some.chunks_mut(4).enumerate() {
                        let i = i as u32;
                        let z = (k * part) as u32 + i / (n * n);
                        let p = Vec3::new((i % n) as f32, (i / n % n) as f32, z as f32);
                        let p = (p + Vec3::splat(0.5)) * step;
                        for (kind, out) in texel.iter_mut().enumerate() {
                            let x = shape::noise(p, kind as i32) / 1.3;
                            *out = (x * 127.0).round() as i8 as u8;
                        }
                    }
                });
            }
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("noise"),
            size: wgpu::Extent3d {
                width: n,
                height: n,
                depth_or_array_layers: n,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Snorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Self::fill(queue, &texture, 0, (n, n, n), 4, &data);
        texture.create_view(&Default::default())
    }

    fn fit(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        let step = self.step;
        if let Some(t) = self.targets.as_mut().filter(|t| t.size == size) {
            if t.coarse.step != step {
                t.coarse = Coarse::new(device, size, step);
            }
            return;
        }
        let make = |width: u32, height: u32| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("hole"),
                size: wgpu::Extent3d {
                    width: width.max(1),
                    height: height.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HDR,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            texture.create_view(&Default::default())
        };
        self.targets = Some(Targets {
            size,
            one: make(size.0, size.1),
            sum: make(size.0, size.1),
            copies: (1..=COPIES)
                .map(|k| make(size.0 >> k, size.1 >> k))
                .collect(),
            coarse: Coarse::new(device, size, step),
        });
    }

    /// The table for an eye at `r0`, for whoever moves things.
    pub fn keep_table(&mut self, queue: &wgpu::Queue, r0: f64) -> &wgpu::Buffer {
        if (self.table_for / r0 - 1.0).abs() > 1e-6 {
            self.table_for = r0;
            queue.write_buffer(&self.table_buffer, 0, &bytes(&table(r0)));
        }
        &self.table_buffer
    }

    /// One look, the `k`th of `looks` that make a picture together. Each needs a
    /// submission of its own: what it reads is written to the queue here.
    #[allow(clippy::too_many_arguments)]
    pub fn look(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        seen: &Seen,
        fallen: Option<&Fallen<'_>>,
        size: (u32, u32),
        (k, looks): (u32, u32),
    ) {
        self.fit(device, size);
        self.looks = looks;
        (self.accurate, self.camera) = (seen.accurate, seen.camera);
        let d = self.disc;
        if self.heat_for != Some((d, seen.accurate)) {
            self.heat_for = Some((d, seen.accurate));
            queue.write_buffer(&self.heat_buffer, 0, &bytes(&d.heats(seen.accurate)));
        }
        let spin = d.spin;
        let body = seen.body(spin);
        let rows = body.rows();
        let (own, drag) = spin.tortoise(1.0 / rows.u);
        // Time at the eye less the tortoise radius is what the disc goes by.
        let clocks = seen
            .body
            .map_or([seen.time, seen.time + 2.0 * own], |b| b.1);
        // The disc as it was when most of the light left that comes up to a far eye, or
        // down to one near the hole.
        let least = 6.0 + (1.0 + ((own - 6.0) / 3.0).min(200.0).exp()).ln() * 3.0;
        let then = clocks[1] - 2.0 * least;
        // It is painted anew when its clumps have lived on a little ([`Painter`]). In
        // between it is only turned, at every radius by its own speed.
        let lives = 0.42 * std::f64::consts::TAU * (d.inner().powf(1.5) + spin.a);
        let shape = (spin.a, d.inner(), d.outer, d.rough);
        let same = self.shape_for == Some(shape);
        let mut strip = None;
        if d.dense > 0.0 && (k == 0 || !same) {
            let paint = self.painter.go(then, lives, same);
            if paint.swap {
                self.maps.swap(0, 1);
            }
            (strip, self.shape_for) = (paint.what, Some(shape));
        }
        let shown = self.painter.shown;
        let painted = match strip {
            Some(Strip::Next(time, ..)) => time,
            _ => shown,
        };
        let tan = seen.tan * size.0 as f64 / size.1 as f64;
        let pixel = 2.0 * seen.tan / size.1 as f64;
        // Points spread evenly over a pixel (Halton).
        let part = |k: u32, base: u32| {
            let (mut k, mut f, mut x) = (k + 1, 1.0, 0.0);
            while k > 0 {
                f /= base as f64;
                x += f * (k % base) as f64;
                k /= base;
            }
            x - 0.5
        };
        let (px, py) = match looks {
            1 => (0.0, 0.0),
            _ => (part(k, 2), part(k, 3)),
        };
        let row = |v: DVec3, w: f64| v.as_vec3().extend(w as f32);
        let four =
            |a: f64, b: f64, c: f64, d: f64| Vec4::new(a as f32, b as f32, c as f32, d as f32);
        let all = |v: eye::Four| four(v[0], v[1], v[2], v[3]);
        let f = fallen;
        let galaxy = sky::axes(|v| (turned() * stars::to_world(v).as_dvec3()).as_vec3());
        let coarse = &self.targets.as_ref().expect("made").coarse;
        let dot = (size.1 as f64 / 1080.0).max(0.7) * 0.95;
        let switch = |on: bool| f64::from(u8::from(on));
        let (stains, tone, light) = if seen.accurate {
            let up = 1.0 / seen.white;
            (
                d.stains.1,
                four(seen.white.ln(), 1.0, up, dot),
                four(1.0, 1.0, MILKY * up, 1.0),
            )
        } else {
            let top = light::brightness(d.kelvin).ln();
            (
                d.stains.0,
                four(top, seen.soft, 2.2 * seen.sky, dot),
                four(0.0, seen.exposure, 0.055 * seen.sky, seen.shift),
            )
        };
        // The film's stars have another scale: this makes their sum about right.
        let faint = if seen.accurate {
            1.0 / seen.white
        } else {
            0.12 * seen.sky / light::MAGNITUDE_0 * pixel * pixel
        };
        let look = [
            four(tan, seen.tan, pixel, seen.more as f64),
            four(size.0 as f64, size.1 as f64, px, py),
            four(spin.a, spin.horizon(), spin.under(), drag),
            row(rows.n, rows.u),
            all(rows.energy),
            all(rows.inward),
            all(rows.across[0]),
            all(rows.across[1]),
            all(rows.across[2]),
            four(
                clocks[0] - shown,
                clocks[1] - shown,
                painted,
                (k + 1) as f64,
            ),
            four(d.inner(), d.outer, 0.0, d.dense),
            light,
            four(switch(d.limb), stains, d.rough, d.mist),
            tone,
            f.map_or(Vec4::ZERO, |f| {
                four(f.light / f.count as f64, f.size, f.kelvin, f.count as f64)
            }),
            four(
                faint,
                stride_from(spin, 1.0 / rows.u, seen.fine),
                f64::from(coarse.step),
                f64::from(coarse.size.0),
            ),
            row(galaxy[0], 0.0),
            row(galaxy[1], 0.0),
            row(galaxy[2], 0.0),
        ];
        queue.write_buffer(&self.look_buffer, 0, &bytes(&look));
        let t = self.targets.as_ref().expect("made");
        use wgpu::BindingResource::{Sampler, TextureView};
        let own = self.look_buffer.as_entire_binding();
        if let Some(strip) = strip {
            let group = bind(
                device,
                &self.map_pipe.get_bind_group_layout(0),
                &[
                    (0, own.clone()),
                    (1, TextureView(&self.volume)),
                    (2, Sampler(&self.repeat)),
                    (3, self.map_size.as_entire_binding()),
                ],
            );
            let (map, from, to) = match strip {
                Strip::Whole => (&self.maps[0], 0.0, 1.0),
                Strip::Next(_, from, to) => (&self.maps[1], from, to),
            };
            let wide = self.finely();
            let line = |share: f64| (share * f64::from(wide / 2)).round() as u32;
            {
                let mut pass = pass(enc, "disc", &map.levels[0], from == 0.0);
                pass.set_scissor_rect(0, line(from), wide, line(to) - line(from));
                pass.set_pipeline(&self.map_pipe);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
            }
            let done = map.levels.windows(2).filter(|_| to == 1.0);
            for pair in done {
                let layout = self.half_pipe.get_bind_group_layout(0);
                let group = bind(device, &layout, &[(0, TextureView(&pair[0]))]);
                let mut pass = pass(enc, "half", &pair[1], true);
                pass.set_pipeline(&self.half_pipe);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        let c = &t.coarse;
        if c.step > 0 {
            let entries = [
                (0, own.clone()),
                (1, c.nodes.as_entire_binding()),
                (2, c.keys.as_entire_binding()),
                (3, c.marks.as_entire_binding()),
            ];
            let cells = (c.size.0 - 3, c.size.1 - 3);
            for (pipe, entries, size) in [
                (&self.trace_pipe, &entries[..3], c.size),
                (&self.judge_pipe, &entries[..], cells),
            ] {
                let group = bind(device, &pipe.get_bind_group_layout(0), entries);
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("rays"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(pipe);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(size.0.div_ceil(8), size.1.div_ceil(8), 1);
            }
        }
        let hole = bind(
            device,
            &self.hole_pipe.get_bind_group_layout(0),
            &[
                (0, own.clone()),
                (1, self.colour_buffer.as_entire_binding()),
                (2, TextureView(&self.maps[0].whole)),
                (3, TextureView(&self.sky)),
                (4, Sampler(&self.wrap)),
                (5, self.heat_buffer.as_entire_binding()),
                (6, self.star_buffer.as_entire_binding()),
                (7, self.cell_buffer.as_entire_binding()),
                (8, TextureView(&self.faint)),
                (9, c.nodes.as_entire_binding()),
                (10, c.marks.as_entire_binding()),
            ],
        );
        let group = |pipe: &wgpu::RenderPipeline, last: &wgpu::Buffer| {
            let entries = [
                (0, own.clone()),
                (1, self.colour_buffer.as_entire_binding()),
                (2, last.as_entire_binding()),
            ];
            bind(device, &pipe.get_bind_group_layout(0), &entries)
        };
        let pieces = f.map(|f| (group(&self.fall_pipe, f.pieces), f.count));
        {
            let mut pass = pass(enc, "hole", &t.one, true);
            pass.set_pipeline(&self.hole_pipe);
            pass.set_bind_group(0, &hole, &[]);
            pass.draw(0..3, 0..1);
            if let Some((group, count)) = &pieces {
                pass.set_pipeline(&self.fall_pipe);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..6, 0..count * 2);
            }
        }
        if looks > 1 {
            let share = Vec4::splat(1.0 / looks as f32);
            queue.write_buffer(&self.share_buffer, 0, &bytes(&[share]));
            let entries = [
                (0, TextureView(&t.one)),
                (1, self.share_buffer.as_entire_binding()),
            ];
            let group = bind(device, &self.gather_pipe.get_bind_group_layout(0), &entries);
            let mut pass = pass(enc, "gather", &t.sum, k == 0);
            pass.set_pipeline(&self.gather_pipe);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// How finely the disc is painted, in texels across all of it.
    #[allow(dead_code)]
    pub fn finely(&self) -> u32 {
        2 << self.maps[0].levels.len()
    }

    /// The time for which the disc that is shown was painted.
    #[allow(dead_code)]
    pub fn painted(&self) -> f64 {
        self.painter.shown
    }

    /// What the ray in the middle of each pixel met, straight from the card: eight
    /// numbers a pixel, see `probe_fs`. After a look with this size.
    #[allow(dead_code)]
    pub fn probe(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: (u32, u32),
    ) -> Vec<[f32; 8]> {
        const WIDE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
        let to = Some(wgpu::ColorTargetState {
            format: WIDE,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("probe"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &self.module,
                entry_point: Some("full_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &self.module,
                entry_point: Some("probe_fs"),
                compilation_options: Default::default(),
                targets: &[to.clone(), to],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let texture = || {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("probe"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: WIDE,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        };
        let both = [texture(), texture()];
        let views = both.each_ref().map(|t| t.create_view(&Default::default()));
        let row = (size.0 * 16).next_multiple_of(256);
        let buffers = both.each_ref().map(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("probe"),
                size: u64::from(row * size.1),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        let c = &self.targets.as_ref().expect("a look came first").coarse;
        let entries = [
            (0, self.look_buffer.as_entire_binding()),
            (9, c.nodes.as_entire_binding()),
            (10, c.marks.as_entire_binding()),
        ];
        let group = bind(device, &pipe.get_bind_group_layout(0), &entries);
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let part = |view| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })
            };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("probe"),
                color_attachments: &[part(&views[0]), part(&views[1])],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipe);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        for (texture, buffer) in both.iter().zip(&buffers) {
            enc.copy_texture_to_buffer(
                texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row),
                        rows_per_image: None,
                    },
                },
                texture.size(),
            );
        }
        queue.submit([enc.finish()]);
        for b in &buffers {
            b.slice(..)
                .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        }
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let numbers = buffers.each_ref().map(|b| {
            let data = b.slice(..).get_mapped_range().expect("mapped");
            data.chunks(row as usize)
                .flat_map(|r| r[..size.0 as usize * 16].as_chunks::<4>().0)
                .map(|b| f32::from_le_bytes(*b))
                .collect::<Vec<f32>>()
        });
        let [a, b] = &numbers;
        let both = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
        both.map(|(a, b)| [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]])
            .collect()
    }

    /// The painted Milky Way.
    pub fn night(&self) -> wgpu::TextureView {
        self.sky.clone()
    }

    /// Light from somewhere else, of this size, to a picture as in the movie look: a star torn
    /// as gas goes through the same camera.
    #[allow(clippy::too_many_arguments)]
    pub fn develop_light(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        light: &wgpu::TextureView,
        out: &wgpu::TextureView,
        size: (u32, u32),
        gain: f64,
    ) {
        self.fit(device, size);
        self.accurate = false;
        let targets = self.targets.as_mut().expect("made");
        self.looks = 1;
        let own = std::mem::replace(&mut targets.one, light.clone());
        self.develop(device, queue, enc, out, size, gain);
        self.targets.as_mut().expect("made").one = own;
    }

    /// From light to a picture, of any size.
    pub fn develop(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        out: &wgpu::TextureView,
        size: (u32, u32),
        gain: f64,
    ) {
        use wgpu::BindingResource::{Sampler, TextureView};
        let t = self.targets.as_ref().expect("a look came first");
        let sharp = if self.looks > 1 { &t.sum } else { &t.one };
        let film = Vec4::new(
            1.0 / size.0 as f32,
            1.0 / size.1 as f32,
            match (self.accurate, self.camera) {
                (true, true) => self.glare.1 as f32,
                (true, false) => 0.0,
                (false, _) => self.glare.0 as f32,
            },
            gain as f32,
        );
        let through = self.accurate && self.camera;
        // `more_fs` hands on 0.62 of a copy. If the copy above it keeps the same power
        // of that as it has copies below, all have the same share in the end.
        let keep = |below: usize| 0.62f64.powi(below as i32);
        let mode = Vec4::new(
            f32::from(u8::from(self.accurate)),
            if through { OPEN as f32 } else { 0.0 },
            HARD as f32,
            if through {
                (1.0 / (COPIES as f64 * keep(COPIES - 1))) as f32
            } else {
                1.0
            },
        );
        queue.write_buffer(&self.film_buffer, 0, &bytes(&[film, mode]));
        let mut one = |pipe: &wgpu::RenderPipeline,
                       from: &wgpu::TextureView,
                       to: &wgpu::TextureView,
                       clear: bool,
                       keep: f64| {
            let entries = [(0, TextureView(from)), (1, Sampler(&self.smooth))];
            let group = bind(device, &pipe.get_bind_group_layout(0), &entries);
            let mut pass = pass(enc, "glare", to, clear);
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &group, &[]);
            pass.set_blend_constant(wgpu::Color {
                r: keep,
                g: keep,
                b: keep,
                a: keep,
            });
            pass.draw(0..3, 0..1);
        };
        let mut from = sharp;
        for c in &t.copies {
            one(&self.less_pipe, from, c, true, 0.0);
            from = c;
        }
        let pipe = if through {
            &self.even_pipe
        } else {
            &self.more_pipe
        };
        for (below, pair) in (1..).zip(t.copies.windows(2).rev()) {
            one(pipe, &pair[1], &pair[0], false, keep(below));
        }
        let entries = [
            (0, TextureView(sharp)),
            (1, TextureView(&t.copies[0])),
            (2, Sampler(&self.smooth)),
            (3, self.film_buffer.as_entire_binding()),
        ];
        let layout = self.develop_pipe.get_bind_group_layout(0);
        let group = bind(device, &layout, &entries);
        let mut pass = pass(enc, "film", out, true);
        pass.set_pipeline(&self.develop_pipe);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
#[path = "hole_tests.rs"]
mod tests;
