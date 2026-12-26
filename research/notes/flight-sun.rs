// Trial pictures of a star's surface for docs/FLIGHT.md, on the processor. Not engine code. One file, no
// dependencies, written the way a fragment shader would be: every pixel on its own, no tables but a small
// one of colours, and a short list of spots.
//   rustc -O -C target-cpu=native --edition 2024 research/notes/flight-sun.rs -o DIR/flight-sun
//   DIR/flight-sun SCENE OUT.ppm WIDTH HEIGHT [key=value ...]
//   scenes: full eye edge grain half wind dot   keys: t (minutes) cool strong f (hydrogen) au ss threads
//   DIR/flight-sun check                        what the pictures are measured against
//
// Lengths in Mm (1,000 km), measured from the middle of the star. Everything drawn is made up; what is real
// are sizes, times, temperatures and contrasts, with sources in docs/FLIGHT.md.
use std::cell::Cell;
use std::f64::consts::{PI, TAU};
use std::io::Write;

pub type V = [f64; 3];
pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}
pub fn unit(a: V) -> V {
    mul(a, 1.0 / len(a).max(1e-30))
}
pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
pub fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

thread_local! {
    /// Noise values and Voronoi cells looked at, to estimate what a shader would cost.
    static COUNT: Cell<[u64; 2]> = const { Cell::new([0; 2]) };
}
fn count(k: usize, n: u64) {
    COUNT.with(|c| {
        let mut v = c.get();
        v[k] += n;
        c.set(v);
    });
}

// ------------------------------------------------------------------ noise

/// As in shaders/cosmos-draw.
pub fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Smooth noise, about -1 to 1, one feature per unit: slopes at the corners of a grid.
pub fn noise(p: V) -> f64 {
    count(0, 1);
    let f = [p[0].floor(), p[1].floor(), p[2].floor()];
    let t = [0, 1, 2].map(|i| (p[i] - f[i]) as f32);
    let s = t.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
    let (x, y, z) = (f[0] as i32, f[1] as i32, f[2] as i32);
    let corner = |dx: i32, dy: i32, dz: i32| {
        let h = (hash(x + dx, y + dy, z + dz) * 65_536.0) as u32;
        let slope = |k: u32| ((h >> k & 31) as f32 - 15.5) / 15.5;
        slope(0) * (t[0] - dx as f32) + slope(5) * (t[1] - dy as f32) + slope(10) * (t[2] - dz as f32)
    };
    let edge = |dy: i32, dz: i32| {
        let a = corner(0, dy, dz);
        a + (corner(1, dy, dz) - a) * s[0]
    };
    let near = edge(0, 0) + (edge(1, 0) - edge(0, 0)) * s[1];
    let far = edge(0, 1) + (edge(1, 1) - edge(0, 1)) * s[1];
    (2.1 * f64::from(near + (far - near) * s[2])).clamp(-1.3, 1.3)
}

pub fn fbm(p: V, octaves: u32) -> f64 {
    let (mut sum, mut a, mut q) = (0.0, 0.5, p);
    for i in 0..octaves {
        sum += a * noise(q);
        a *= 0.5;
        q = add(mul(q, 2.03), [17.1 + i as f64, 3.7, 9.2]);
    }
    sum
}

/// Two fixed sizes to draw detail in that should be `want` wide but no finer than `least`, and the share of
/// each. A size that followed the pixel smoothly would make the pattern swim whenever the camera moves.
fn sizes(want: f64, least: f64) -> [(f64, f64); 2] {
    let k = (1.4 * want / least).max(1.0).log2();
    let t = smooth(0.0, 1.0, k.fract());
    let even = (t * t + (1.0 - t) * (1.0 - t)).sqrt();
    let w = least * k.floor().exp2();
    [(w, (1.0 - t) / even), (2.0 * w, t / even)]
}
/// The sum of `f` at both sizes.
fn at_sizes(want: f64, least: f64, f: impl Fn(f64) -> f64) -> f64 {
    sizes(want, least).iter().filter(|s| s.1 > 0.0).map(|(w, share)| share * f(*w)).sum()
}

/// Granules: cells that are born, grow and make room. `p` in granules, `t` in lifetimes. About -1 to 1.
fn granules(p: V, t: f64) -> f64 {
    // Bent, so that no edge is straight.
    let bend = [noise(mul(p, 1.3)), noise(add(mul(p, 1.3), [31.0, 7.0, 3.0])), 0.0];
    let fine = noise(add(mul(p, 3.1), [0.0, t * 0.7, 5.0]));
    let q = add(p, [0.20 * bend[0] + 0.05 * fine, 0.20 * bend[1] - 0.05 * fine, 0.12 * fine]);
    let base = q.map(f64::floor);
    let (mut first, mut second, mut own) = (9.0, 9.0, 0.0);
    count(1, 27);
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let c = [base[0] as i32 + dx, base[1] as i32 + dy, base[2] as i32 + dz];
                let life = 0.7 + 0.6 * f64::from(hash(c[0], c[1], c[2] ^ 0x55));
                let age = t / life + 10.0 * f64::from(hash(c[0] ^ 0x33, c[1], c[2]));
                let round = age.floor() as i32;
                let age = age - age.floor();
                let at = [0, 1, 2].map(|i| {
                    let h = hash(c[0] + 7919 * i, c[1] + 104_729 * round, c[2]);
                    f64::from(c[i as usize]) + 0.1 + 0.8 * f64::from(h)
                });
                let d = sub(at, q);
                // A young or dying one gives way to its neighbours.
                let d2 = dot(d, d) + 0.75 * (2.0 * age - 1.0).powi(4);
                if d2 < first {
                    (second, first) = (first, d2);
                    own = f64::from(hash(c[0] ^ 0x77, c[1] + round, c[2]));
                } else if d2 < second {
                    second = d2;
                }
            }
        }
    }
    let gap = second.sqrt() - first.sqrt();
    // Lanes of uneven width and depth.
    let slow = noise(add(mul(p, 0.55), [2.0, 9.0, 0.3 * t]));
    let lane = smooth(-0.16, 0.50 + 0.16 * slow, gap);
    // Bright near the rim, and a texture inside.
    let inside = 1.05 * own + 0.45 * fine + 0.30 * slow + 0.22 * (1.0 - smooth(0.2, 0.7, gap));
    mix(-1.55 - 0.35 * slow, inside, lane)
}

// ------------------------------------------------------------------ colour from temperature

/// Light of a black body in linear sRGB, with its brightness (crates/cosmos-viewer/src/stars.rs has the same
/// curves: Wyman, Sloan and Shirley 2013).
fn black_body(kelvin: f64) -> V {
    let lobe = |nm: f64, centre: f64, below: f64, above: f64| {
        let t = (nm - centre) * if nm < centre { below } else { above };
        (-0.5 * t * t).exp()
    };
    let mut xyz = [0.0; 3];
    for step in 0..=80 {
        let nm = 380.0 + 5.0 * step as f64;
        let power = (nm / 560.0f64).powi(-5) / ((1.438_777e7 / (nm * kelvin)).exp() - 1.0);
        let c = [
            1.056 * lobe(nm, 599.8, 0.0264, 0.0323) + 0.362 * lobe(nm, 442.0, 0.0624, 0.0374)
                - 0.065 * lobe(nm, 501.1, 0.0490, 0.0382),
            0.821 * lobe(nm, 568.8, 0.0213, 0.0247) + 0.286 * lobe(nm, 530.9, 0.0613, 0.0322),
            1.217 * lobe(nm, 437.0, 0.0845, 0.0278) + 0.681 * lobe(nm, 459.0, 0.0385, 0.0725),
        ];
        xyz = add(xyz, mul(c, power));
    }
    [
        dot(xyz, [3.2406, -1.5372, -0.4986]),
        dot(xyz, [-0.9689, 1.8758, 0.0415]),
        dot(xyz, [0.0557, -0.2040, 1.0570]),
    ]
    .map(|x| x.max(0.0))
}
pub const Y: V = [0.2126, 0.7152, 0.0722];

pub struct Colours {
    rows: Vec<V>,
}
impl Colours {
    const LOW: f64 = 1500.0;
    const STEPS: usize = 512;
    pub fn new() -> Self {
        let rows = (0..=Self::STEPS)
            .map(|i| black_body(Self::LOW * 60f64.powf(i as f64 / Self::STEPS as f64)))
            .collect();
        Self { rows }
    }
    fn at(&self, kelvin: f64) -> V {
        let x = (kelvin / Self::LOW).max(1.0).ln() / 60f64.ln() * Self::STEPS as f64;
        let i = (x as usize).min(Self::STEPS - 1);
        let t = (x - i as f64).min(1.0);
        add(mul(self.rows[i], 1.0 - t), mul(self.rows[i + 1], t))
    }
}

/// How colours are shown: those of a star `cool` times as hot, and `strong` times stronger.
#[derive(Clone, Copy)]
pub struct Shown {
    pub cool: f64,
    pub strong: f64,
}

impl Colours {
    /// The light of `kelvin` with the colour that is shown for it.
    pub fn shown(&self, kelvin: f64, how: Shown) -> V {
        let c = self.at(kelvin * how.cool);
        let l = dot(c, Y).max(1e-30);
        let s = c.map(|x| (x / l).max(0.02).powf(how.strong));
        mul(s, dot(self.at(kelvin), Y) / dot(s, Y))
    }
}

// ------------------------------------------------------------------ the star

#[derive(Clone, Copy)]
struct Spot {
    at: V,
    /// Radius of the dark middle and of the whole.
    umbra: f64,
    whole: f64,
    /// Which way its field points.
    sign: f64,
    group: usize,
}

struct Star {
    kelvin: f64,
    radius: f64,
    /// Width of a granule, and how much its light varies (rms, at 550 nm).
    grain: f64,
    contrast: f64,
    spot_kelvin: f64,
    spots: Vec<Spot>,
    /// Share of the picture that a hydrogen filter would show.
    filter: f64,
    /// Scale of everything the filter shows, 1 for the Sun.
    scale: f64,
}

/// A place on the star by longitude (0: towards the camera of `full`) and latitude, in degrees.
fn place(lon: f64, lat: f64) -> V {
    let (sa, ca) = lon.to_radians().sin_cos();
    let (sb, cb) = lat.to_radians().sin_cos();
    [ca * cb, sa * cb, sb]
}

/// A group: a large spot that leads, a smaller one of the other sign behind, and pores.
fn group(spots: &mut Vec<Spot>, r: f64, lon: f64, lat: f64, umbra: f64, apart: f64) {
    let s = if lat > 0.0 { 1.0 } else { -1.0 };
    let deg = apart / r * 57.3;
    let group = spots.last().map_or(0, |s| s.group + 1);
    let mut one = |dx: f64, dy: f64, u: f64, sign: f64, whole: f64| {
        let at = mul(place(lon + dx * deg, lat + dy * deg), r);
        spots.push(Spot { at, umbra: u, whole: u * whole, sign, group });
    };
    one(0.0, 0.0, umbra, s, 2.3);
    one(-1.0, 0.16 * s, umbra * 0.62, -s, 2.2);
    one(-0.72, -0.10, umbra * 0.36, -s, 2.0);
    one(-0.36, 0.16, umbra * 0.20, -s, 1.5);
    one(-0.22, -0.13, umbra * 0.17, s, 1.4);
    one(-1.22, -0.06, umbra * 0.20, -s, 1.5);
}

const SUN: f64 = 695.7;

impl Star {
    fn sun(spots: bool) -> Self {
        let mut s = Self {
            kelvin: 5772.0,
            radius: SUN,
            grain: 1.3,
            contrast: 0.16,
            spot_kelvin: 4100.0,
            spots: vec![],
            filter: 1.0,
            scale: 1.0,
        };
        if spots {
            group(&mut s.spots, SUN, 14.0, 17.0, 10.0, 62.0);
            group(&mut s.spots, SUN, -31.0, -14.0, 7.5, 50.0);
            group(&mut s.spots, SUN, -52.0, 22.0, 5.5, 40.0);
            group(&mut s.spots, SUN, 47.0, -21.0, 6.0, 42.0);
            group(&mut s.spots, SUN, 79.0, 15.0, 7.0, 46.0);
            group(&mut s.spots, SUN, -77.0, -13.0, 7.0, 46.0);
        }
        s
    }

    /// Half a Sun: 3,660 K and half the radius (Mamajek's table), granules a quarter as wide with a
    /// fifth of the contrast (Beeck et al. 2013), and spots only some 500 K cooler (Berdyugina 2005).
    fn half() -> Self {
        let r = 0.501 * SUN;
        let mut s = Self {
            kelvin: 3660.0,
            radius: r,
            grain: 0.33,
            contrast: 0.03,
            spot_kelvin: 3150.0,
            spots: vec![],
            filter: 1.0,
            scale: 0.62,
        };
        group(&mut s.spots, r, 22.0, 34.0, 15.0, 78.0);
        group(&mut s.spots, r, -24.0, -6.0, 11.0, 64.0);
        group(&mut s.spots, r, -48.0, 41.0, 10.0, 52.0);
        group(&mut s.spots, r, 38.0, -29.0, 13.0, 66.0);
        group(&mut s.spots, r, -20.0, -52.0, 9.0, 48.0);
        group(&mut s.spots, r, 78.0, 8.0, 10.0, 55.0);
        s
    }

    /// The field's potential at the surface and its slope along it: spots are charges a little below, and
    /// between them the net of the quiet star.
    fn field(&self, p: V, n: V) -> (f64, V, f64) {
        let mut strong = 0.0;
        let (mut phi, mut slope) = (0.0, [0.0; 3]);
        for s in &self.spots {
            let d = sub(p, s.at);
            let deep = 1.3 * s.umbra;
            let r2 = dot(d, d) + deep * deep;
            let q = s.sign * s.umbra * s.umbra * 9.0;
            let r = r2.sqrt();
            phi += q / r;
            slope = add(slope, mul(d, -q / (r2 * r)));
            strong += s.umbra * s.umbra * 11.0 / r2;
        }
        // The net, 30 Mm wide: bent noise and its slope.
        let w = 21.0 * self.scale;
        let e = 0.12;
        let f = |q: V| noise(q) + 0.5 * noise(add(mul(q, 1.9), [5.0, 1.0, 8.0]));
        let q = mul(p, 1.0 / w);
        let f0 = f(q);
        let g = [0, 1, 2].map(|i| {
            let mut a = q;
            a[i] += e;
            (f(a) - f0) / e
        });
        slope = add(slope, mul(g, 26.0 / w));
        slope = sub(slope, mul(n, dot(slope, n)));
        (phi, slope, strong + 0.0 * f0)
    }

    /// What a hydrogen filter shows: threads along the field, the bright net, bright ground around spots and
    /// dark filaments. As a power of e. `px`: size of a pixel here.
    fn hydrogen(&self, p: V, n: V, px: f64, t: f64) -> f64 {
        let s = self.scale;
        let (_, slope, strong) = self.field(p, n);
        let along = unit(slope);
        // Threads: noise smeared along the field.
        let smeared = |thin: f64| {
            let step = 1.35 * thin;
            let (mut sum, mut weight) = (0.0, 0.0);
            let mut one = |q: V, w: f64| {
                sum += w * noise(add(mul(q, 1.0 / thin), [0.0, 0.0, 0.03 * t]));
                weight += w * w;
            };
            one(p, 1.0);
            for side in [-1.0, 1.0] {
                let (mut q, mut dir) = (p, along);
                for k in 1..=5 {
                    q = add(q, mul(dir, side * step));
                    q = mul(q, self.radius / len(q));
                    // Threads bend: the second half asks for the field again.
                    if k == 3 {
                        let (_, turn, _) = self.field(q, unit(q));
                        let turn = unit(turn);
                        dir = if dot(turn, dir) < 0.0 { mul(turn, -1.0) } else { turn };
                    }
                    one(q, 1.0 - 0.13 * k as f64);
                }
            }
            sum / weight.sqrt()
        };
        let threads = at_sizes(1.7 * px, 1.5 * s, smeared);
        // The net, as ridges of noise.
        let q = mul(p, 1.0 / (26.0 * s));
        let bent = add(q, [0.35 * noise(mul(q, 2.3)), 0.35 * noise(add(mul(q, 2.3), [9.0; 3])), 0.0]);
        let ridge = 1.0 - noise(bent).abs() * 3.4;
        let net = smooth(0.15, 1.0, ridge) * (0.65 + 0.7 * noise(mul(p, 1.0 / (6.5 * s))));
        // Bright ground near spots, in flakes.
        let flakes = 0.55 + 0.75 * fbm(mul(p, 1.0 / (11.0 * s)), 3);
        let plage = smooth(0.10, 0.75, strong) * flakes.max(0.0);
        // Large patches a little darker and brighter.
        let slow = fbm(mul(p, 1.0 / (170.0 * s)), 2);
        // Filaments: long dark clouds along where the field turns over.
        let w = add(mul(p, 1.0 / (230.0 * s)), [3.3, 8.1, 1.7]);
        let line = noise(w) + 0.10 * noise(mul(w, 3.7)) + 0.035 * noise(mul(w, 17.0));
        let where_ = smooth(0.30, 0.48, noise(add(mul(w, 1.15), [4.0, 4.5, 0.5])));
        let filament = where_ * (-(line / 0.030).powi(2)).exp() * (0.8 + 0.25 * threads);
        0.62 * threads * (0.8 + 0.5 * smooth(0.02, 0.3, strong)) + 0.95 * net + 2.0 * plage + 0.55 * slow
            - 1.9 * filament
            - 0.35
    }

    /// The temperature that the surface at `p` shines with.
    fn surface(&self, p: V, n: V, mu: f64, px: f64, t: f64) -> f64 {
        // Deeper and hotter layers show in the middle (Eddington's grey atmosphere).
        let mut kelvin = self.kelvin * (0.75 * (mu + 2.0 / 3.0)).powf(0.25);
        // Foreshortened, so that a pixel covers more towards the edge.
        let wide = px / mu.max(0.12).sqrt();
        let (mut dark, mut fringe, mut threads) = (0.0f64, 0.0f64, 0.0);
        for s in &self.spots {
            let d = sub(p, s.at);
            let r = len(d);
            if r > 1.7 * s.whole {
                continue;
            }
            let dir = mul(d, 1.0 / r.max(1e-6));
            // An uneven outline, and threads that point outward and bend a little.
            let rag = 1.0 + 0.20 * noise(add(mul(dir, 1.3), s.at)) + 0.16 * noise(mul(p, 1.1 / s.umbra))
                + 0.07 * noise(mul(p, 3.1 / s.umbra));
            let r = r * rag;
            let bent = add(dir, mul(cross(dir, n), 0.30 * r / s.whole + 0.10 * noise(mul(p, 1.0 / s.umbra))));
            let out = r / s.whole;
            let hair = at_sizes(1.0 * wide, 0.42 * self.scale, |w| {
                let many = s.whole / w;
                0.65 * noise(add(mul(bent, many), [0.0, 0.0, 2.6 * out - 0.10 * t]))
                    + 0.55 * noise(add(mul(bent, 0.43 * many), [4.0, 1.0, 1.7 * out - 0.05 * t]))
            });
            // Not all of them are equally long.
            let edge = out + 0.075 * hair + 0.06 * noise(add(mul(bent, 0.7 * s.whole / self.scale), [7.0; 3]));
            let inside = 1.0 - smooth(0.88, 1.03, edge);
            if s.whole > 1.8 * s.umbra && inside > fringe {
                fringe = inside;
                // Brighter heads towards the middle.
                threads = hair + 0.25 * (1.0 - out);
            }
            let soft = 0.05 * s.umbra + 0.4 * wide;
            let rim = r + 0.10 * s.umbra * hair;
            let mut u = 1.0 - smooth(s.umbra - soft, s.umbra + soft, rim);
            // Small bright points in the dark middle, and a faint unevenness.
            let q = mul(p, 1.0 / (0.55 * self.scale));
            let points = smooth(0.35, 0.75, noise(q) * 0.7 + 0.5 * noise(mul(q, 1.7)));
            u *= 1.0 - (0.30 * points + 0.08 * noise(mul(p, 2.0 / s.umbra))) * smooth(0.0, 0.6, r / s.umbra);
            dark = dark.max(u);
        }
        let quiet = 1.0 - fringe.max(dark);
        // How much a grain changes the temperature, for its light to vary by `contrast`.
        let gain = (kelvin / 26_160.0).min(0.6);
        let seen = 1.0 - smooth(0.30, 0.95, wide / self.grain);
        if seen > 0.0 && quiet > 0.0 {
            let g = granules(mul(p, 1.0 / (1.35 * self.grain)), t / 25.0);
            kelvin *= 1.0 + gain * self.contrast * 1.35 * g * seen * quiet;
        }
        // The fringe is as much cooler as the middle, in part: 5,300 K on the Sun.
        let mid = mix(self.kelvin, self.spot_kelvin, 0.27);
        kelvin = mix(kelvin, mid * (1.0 + 0.10 * threads) * (0.85 + 0.15 * mu), fringe);
        kelvin = mix(kelvin, self.spot_kelvin * (0.93 + 0.07 * mu), dark);
        // Close by the filter gives way to the plain picture.
        let f = self.filter * mix(0.16, 1.0, smooth(0.14, 0.75, wide / self.scale));
        if f > 0.0 {
            let lift = self.hydrogen(p, n, wide, t) * (1.0 - 0.8 * dark) * (1.0 - 0.55 * fringe);
            // Ground near spots stands out more towards the edge.
            let lift = (f * lift * (0.85 + 0.35 * (1.0 - mu))).clamp(-1.9, 2.8);
            kelvin *= 1.0 + 0.72 * gain * lift;
        }
        kelvin
    }

    /// The hair at the edge: jets up to some 9 Mm high. `high`: how far above it a ray passes, at `n`.
    fn jets(&self, n: V, high: f64, px: f64, t: f64) -> f64 {
        let s = self.scale;
        if high > 14.0 * s {
            return 0.0;
        }
        let q = mul(n, self.radius);
        let lean = add(q, mul([0.4, 0.7, -0.5], high * 0.35 * noise(mul(q, 1.0 / (14.0 * s)))));
        let up = [0.0, 0.0, 0.16 * t];
        let hair = at_sizes(2.0 * px, 0.9 * s, |w| {
            noise(add(mul(lean, 1.0 / w), up)) + 0.7 * noise(add(mul(lean, 0.41 / w), up))
        });
        let tall = s * (4.2 + 2.6 * noise(mul(q, 1.0 / (11.0 * s))) + 3.4 * hair).max(0.6);
        let x = high / (tall + px);
        0.55 * (1.0 - x.min(1.0)).powf(1.3) * (0.75 + 0.5 * hair) + 0.10 * (-high / (4.0 * s)).exp()
    }
}

// ------------------------------------------------------------------ the camera and the picture

pub struct Camera {
    pub eye: V,
    pub right: V,
    pub up: V,
    pub ahead: V,
    /// Tangent of half the height.
    pub tan: f64,
}
impl Camera {
    pub fn new(eye: V, target: V, up: V, fov: f64) -> Self {
        let ahead = unit(sub(target, eye));
        let right = unit(cross(ahead, up));
        Self { eye, right, up: cross(right, ahead), ahead, tan: (fov.to_radians() / 2.0).tan() }
    }
    pub fn ray(&self, x: f64, y: f64, w: usize, h: usize) -> V {
        let s = 2.0 * self.tan / h as f64;
        let (dx, dy) = ((x - w as f64 / 2.0) * s, (h as f64 / 2.0 - y) * s);
        unit(add(self.ahead, add(mul(self.right, dx), mul(self.up, dy))))
    }
    /// Pixel and distance ahead.
    pub fn see(&self, p: V, w: usize, h: usize) -> Option<(f64, f64, f64)> {
        let d = sub(p, self.eye);
        let z = dot(d, self.ahead);
        let s = h as f64 / 2.0 / self.tan / z;
        (z > 0.0).then(|| (w as f64 / 2.0 + s * dot(d, self.right), h as f64 / 2.0 - s * dot(d, self.up), z))
    }
}

pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<V>,
}
impl Picture {
    /// Add a soft dot.
    pub fn dab(&mut self, x: f64, y: f64, size: f64, c: V) {
        let r = (2.2 * size).ceil() as i64;
        for j in y as i64 - r..=y as i64 + r {
            for i in x as i64 - r..=x as i64 + r {
                if i < 0 || j < 0 || i >= self.w as i64 || j >= self.h as i64 {
                    continue;
                }
                let d2 = (i as f64 + 0.5 - x).powi(2) + (j as f64 + 0.5 - y).powi(2);
                let p = &mut self.px[j as usize * self.w + i as usize];
                *p = add(*p, mul(c, (-d2 / (size * size)).exp() / (size * size)));
            }
        }
    }

    pub fn blurred(&self, r: f64) -> Vec<V> {
        let n = (2.5 * r).ceil() as i64;
        let k: Vec<f64> = (-n..=n).map(|i| (-(i * i) as f64 / (r * r)).exp()).collect();
        let sum: f64 = k.iter().sum();
        let pass = |from: &[V], across: bool| -> Vec<V> {
            let mut to = vec![[0.0; 3]; from.len()];
            for y in 0..self.h as i64 {
                for x in 0..self.w as i64 {
                    let mut c = [0.0; 3];
                    for (i, k) in (-n..=n).zip(&k) {
                        let (a, b) = if across { (x + i, y) } else { (x, y + i) };
                        let a = a.clamp(0, self.w as i64 - 1) as usize;
                        let b = b.clamp(0, self.h as i64 - 1) as usize;
                        c = add(c, mul(from[b * self.w + a], *k));
                    }
                    to[y as usize * self.w + x as usize] = mul(c, 1.0 / sum);
                }
            }
            to
        };
        pass(&pass(&self.px, true), false)
    }

    /// As `tone_fs` does it.
    pub fn write(&self, path: &str) {
        let curve = |x: f64| 1.0 - 1.0 / (1.0 + 0.5 * x).powi(2);
        let mut out = format!("P6\n{} {}\n255\n", self.w, self.h).into_bytes();
        for (i, c) in self.px.iter().enumerate() {
            let l = dot(*c, Y).max(1e-9);
            let kept = mul(*c, curve(l) / l);
            for k in 0..3 {
                let m = mix(curve(c[k]), kept[k], 0.6).clamp(0.0, 1.0);
                let s = if m <= 0.0031308 { 12.92 * m } else { 1.055 * m.powf(1.0 / 2.4) - 0.055 };
                let n = f64::from(hash(i as i32, k as i32, 1)) - 0.5;
                out.push((255.0 * s + n + 0.5).clamp(0.0, 255.0) as u8);
            }
        }
        std::fs::File::create(path).unwrap().write_all(&out).unwrap();
    }
}

struct Asked {
    t: f64,
    how: Shown,
    ss: usize,
    threads: usize,
    /// Brightness of the middle of the disc on screen.
    light: f64,
    loops: f64,
    glow: f64,
    wind: bool,
    /// Clouds that hang above the surface: longitude, latitude, length and height.
    clouds: Vec<[f64; 4]>,
}

fn draw(star: &Star, cam: &Camera, w: usize, h: usize, a: &Asked) -> Picture {
    let col = Colours::new();
    let r = star.radius;
    let full = dot(col.at(star.kelvin * 1.25f64.powf(0.25)), Y);
    let tint = col.shown(star.kelvin, a.how);
    let tint = mul(tint, 1.0 / dot(tint, Y));
    let away = len(cam.eye);
    let pixel = 2.0 * cam.tan / h as f64;
    // Radius of the disc in pixels.
    let disc = (r / away).asin().tan() / pixel;
    let (x0, y0, _) = cam.see([0.0; 3], w, h).unwrap_or((0.0, 0.0, 1.0));
    let one = |x: f64, y: f64| -> V {
        let dir = cam.ray(x, y, w, h);
        let along = -dot(cam.eye, dir);
        let near = add(cam.eye, mul(dir, along));
        let miss = len(near);
        if a.wind {
            // A star that hides in its own wind has no edge: light from thin gas goes with the density
            // squared, the fourth power of the distance, so a ray's share goes with the third.
            let b = miss / r;
            let turn = 0.7 * (b.max(0.2)).ln() * 5.0;
            let q = add(mul(unit(near), 3.2 + 1.5 * b.min(4.0)), [0.0, 0.0, turn - 0.4 * a.t]);
            let clump = (1.5 * fbm(q, 5) + 0.3 * noise(mul(q, 2.7))).exp();
            let front = noise(mul(add(cam.eye, mul(dir, along - r)), 3.3 / r)) * 0.10;
            let thick = 0.67 * b.max(0.05).powi(-3) * mix(1.0, clump, smooth(0.6, 1.6, b));
            let i = 1.0 - (-thick).exp();
            let kelvin = star.kelvin * (0.78 + 0.22 * (1.0 - b * b).max(0.0).sqrt());
            return mul(col.shown(kelvin, a.how), a.light * (1.0 + front) * i / full);
        }
        let mut c = [0.0; 3];
        if miss < r && along > 0.0 {
            let deep = (r * r - miss * miss).sqrt();
            let p = add(cam.eye, mul(dir, along - deep));
            let n = mul(p, 1.0 / r);
            let mu = -dot(n, dir);
            let px = pixel * (along - deep);
            c = mul(col.shown(star.surface(p, n, mu, px, a.t), a.how), a.light / full);
        } else if along > 0.0 && star.filter > 0.0 {
            // By where the edge is below this pixel, so that a jet stands upright.
            let e = unit(cam.eye);
            let aside = unit(sub(dir, mul(e, dot(dir, e))));
            let edge = add(mul(e, r / away), mul(aside, (1.0 - (r / away).powi(2)).sqrt()));
            c = mul(tint, a.light * star.filter * star.jets(edge, miss - r, pixel * along, a.t));
        }
        if a.glow > 0.0 {
            // A glow as in an eye or a lens, that does not shrink with the disc. Around a large disc it is
            // also meant for the corona: rays, a million times brighter than the real ones.
            let off = ((x - x0).powi(2) + (y - y0).powi(2)).sqrt();
            let out = (off - disc).max(0.0);
            let area = disc * disc / (disc * disc + 1.0);
            let size = 1.6 + 0.045 * disc.min(3.0 * h as f64);
            let tail = (1.0 + out / size).powf(-2.1);
            let ray = if disc > 40.0 && out > 0.0 && along > 0.0 {
                let u = unit(near);
                1.0 + 0.55 * smooth(0.0, 40.0, out) * fbm(add(mul(u, 5.0), [miss / r * 0.6; 3]), 4)
            } else {
                1.0
            };
            let more = mix(3.0, 0.16, smooth(1.0, 60.0, disc));
            let veil = if miss < r && along > 0.0 { 0.5 } else { 1.0 };
            c = add(c, mul(tint, a.glow * a.light * area * more * tail * ray * veil));
        }
        c
    };
    let mut px = vec![[0.0; 3]; w * h];
    let total = std::sync::Mutex::new([0u64; 2]);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let rows: Vec<std::sync::Mutex<&mut [V]>> = px.chunks_mut(w).map(std::sync::Mutex::new).collect();
    std::thread::scope(|s| {
        for _ in 0..a.threads {
            s.spawn(|| {
                loop {
                    let y = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(row) = rows.get(y) else { break };
                    let mut row = row.lock().unwrap();
                    for x in 0..w {
                        let mut c = [0.0; 3];
                        for j in 0..a.ss * a.ss {
                            let at = |k: usize| (k as f64 + 0.5) / a.ss as f64;
                            c = add(c, one(x as f64 + at(j % a.ss), y as f64 + at(j / a.ss)));
                        }
                        row[x] = mul(c, 1.0 / (a.ss * a.ss) as f64);
                    }
                }
                let mine = COUNT.with(Cell::get);
                let mut t = total.lock().unwrap();
                *t = [t[0] + mine[0], t[1] + mine[1]];
            });
        }
    });
    drop(rows);
    let t = total.into_inner().unwrap();
    let n = (w * h * a.ss * a.ss) as f64;
    eprintln!(
        "disc {disc:.1} px in radius, a pixel in the middle {:.2} Mm; per sample {:.1} noise, {:.1} cells",
        pixel * (away - r),
        t[0] as f64 / n,
        t[1] as f64 / n
    );
    let mut pic = Picture { w, h, px };
    if a.loops > 0.0 {
        let hot = col.shown(star.kelvin * 1.35, a.how);
        arches(star, cam, &mut pic, &tint, mul(hot, 1.0 / dot(hot, Y)), a);
        // What is very bright spreads a little.
        let [near, far] = [3.0, 14.0].map(|r| pic.blurred(r * h as f64 / 900.0));
        for ((p, n), f) in pic.px.iter_mut().zip(near).zip(far) {
            *p = add(mul(*p, 0.84), add(mul(n, 0.10), mul(f, 0.06)));
        }
    }
    pic
}

/// Loops of hot gas along the lines of the spots' field, and a cloud that hangs at the edge.
fn arches(star: &Star, cam: &Camera, pic: &mut Picture, tint: &V, hot: V, a: &Asked) {
    let (w, h, r) = (pic.w, pic.h, star.radius);
    let s = star.scale;
    let hidden = |p: V| {
        let d = sub(p, cam.eye);
        let dir = unit(d);
        let along = -dot(cam.eye, dir);
        let miss = len(add(cam.eye, mul(dir, along)));
        miss < r && len(d) > along
    };
    let field = |p: V, group: usize| {
        let mut b = [0.0; 3];
        for s in star.spots.iter().filter(|s| s.group == group) {
            let d = sub(p, mul(s.at, 1.0 - 1.1 * s.umbra / r));
            b = add(b, mul(d, s.sign * s.umbra * s.umbra / len(d).powi(3)));
        }
        b
    };
    let per = h as f64 / 2.0 / cam.tan;
    // A little hotter in colour than the ground.
    let white = mul(hot, a.light * a.loops);
    for (i, spot) in star.spots.iter().enumerate() {
        if spot.whole < 1.8 * spot.umbra {
            continue;
        }
        let up = unit(spot.at);
        let east = unit(cross([0.0, 0.0, 1.0], up));
        let north = cross(up, east);
        // Bundles of threads: a few bright ones, many faint.
        const BUNDLE: i32 = 16;
        for k in 0..26 * BUNDLE {
            let g = |j: i32| f64::from(hash(i as i32, k, 40 + j));
            let all = |j: i32| f64::from(hash(i as i32, k / BUNDLE, 90 + j));
            let (sn, cs) = (TAU * all(0)).sin_cos();
            let out = spot.whole * (0.30 + 0.95 * all(1).sqrt());
            let own = 0.16 * spot.whole;
            let (e, f) = (out * cs + own * (g(0) - 0.5), out * sn + own * (g(1) - 0.5));
            let mut p = add(spot.at, add(mul(east, e), mul(north, f)));
            p = mul(p, (r + 0.3) / len(p));
            // Along or against the field, whichever leads out.
            let sense = if dot(field(p, spot.group), up) > 0.0 { 1.0 } else { -1.0 };
            let step = 0.6 * s;
            let mut path = vec![p];
            for _ in 0..900 {
                let b = unit(field(p, spot.group));
                let half = add(p, mul(b, sense * step * 0.5));
                p = add(p, mul(unit(field(half, spot.group)), sense * step));
                if len(p) < r || len(p) > 1.4 * r {
                    break;
                }
                path.push(p);
            }
            if len(p) > r {
                continue;
            }
            let n = path.len() as f64;
            let bright = (0.05 + 1.1 * all(2).powi(4)) * (0.3 + 1.4 * g(2)) * smooth(10.0 * s, 30.0 * s, n * step);
            for (j, p) in path.iter().enumerate() {
                if hidden(*p) {
                    continue;
                }
                let Some((x, y, z)) = cam.see(*p, w, h) else { continue };
                if x < -20.0 || y < -20.0 || x > w as f64 + 20.0 || y > h as f64 + 20.0 {
                    continue;
                }
                let high = len(*p) - r;
                let size = (0.22 * s * per / z).max(0.62);
                // Knots that run along it.
                let knots = 0.7 + 0.5 * noise([j as f64 * step / (9.0 * s) - 0.5 * a.t, k as f64 * 3.7, i as f64]);
                // Dots overlap, so each one gets its share of the line, and lines thinner than a pixel fade.
                let spread = step * per / z;
                let thin = (0.34 * s * per / z).min(1.0);
                let ends = 0.25 + 0.75 * smooth(0.0, 0.10 * n, (j as f64).min(n - j as f64));
                let c = 0.40 * bright * knots * ends * thin * (-high / (55.0 * s)).exp() * spread * size;
                let many = (1.6 * spread / size).ceil().max(1.0);
                let next = path.get(j + 1).and_then(|q| cam.see(*q, w, h)).unwrap_or((x, y, z));
                for m in 0..many as usize {
                    let u = m as f64 / many;
                    pic.dab(mix(x, next.0, u), mix(y, next.1, u), size, mul(white, c / many));
                }
            }
        }
    }
    // Clouds of cool gas that hang at the edge: threads in a thin upright sheet.
    for (which, [lon, lat, long, tall]) in a.clouds.iter().enumerate() {
        let mid = place(*lon, *lat);
        // Across the line of sight, so that it is seen from its side.
        let along = unit(cross(mid, unit(sub(mul(mid, r), cam.eye))));
        let across = cross(mid, along);
        for k in 0..200_000 {
            let g = |j: i32| f64::from(hash(k, which as i32, 60 + j));
            let (u, v) = (g(0) - 0.5, g(1));
            // Threads in a cloud with holes, thin at its feet and with a ragged roof.
            let (x, y) = (u * long / s, v * tall / s);
            let id = which as f64 * 7.3;
            let bend = 5.0 * noise([x / 30.0, y / 18.0, id]);
            let thread = noise([(x + bend) / 1.7, y / 15.0, id + 3.0 + 0.02 * a.t]) + 0.6 * noise([(x + bend) / 0.8, y / 9.0, id]);
            let body = fbm([(x + bend) / 17.0, y / 21.0, id + 0.01 * a.t], 3);
            let shape = (1.0 - (2.0 * u).powi(4)) * smooth(0.0, 0.45, v) * smooth(0.0, 0.35, 1.0 - v - 0.35 * (u * 9.0 + id).sin().abs());
            let feet = 0.35 * smooth(0.55, 0.95, (x / 14.0 + 0.3 * bend).sin()) * (1.0 - v);
            let dense = smooth(-0.15, 0.55, body + 0.25) * shape + feet;
            let dense = dense * (0.55 + 0.75 * thread).max(0.0);
            if dense <= 0.0 {
                continue;
            }
            let side = add(mul(along, u * long * s), mul(across, (g(2) - 0.5) * 6.0 * s));
            let p = mul(unit(add(mul(mid, r), side)), r + v * tall * s);
            if hidden(p) {
                continue;
            }
            let Some((x, y, z)) = cam.see(p, w, h) else { continue };
            let size = (0.7 * s * per / z).max(0.8);
            let many = 200_000.0 / (long * tall * s * s * (per / z).powi(2));
            pic.dab(x, y, size, mul(*tint, a.light * a.loops * 0.42 * dense / many.max(1e-3) / PI));
        }
    }
}

// ------------------------------------------------------------------ what it is measured against

fn check() {
    let col = Colours::new();
    let sun = Star::sun(false);
    let light = |k: f64| dot(col.at(k), Y);
    println!("Darkening towards the edge, the Sun, light over that of the middle (Allen at 550 nm: 0.3 + 0.93 m - 0.23 m2)");
    let mid = light(sun.kelvin * 1.25f64.powf(0.25));
    for m in [1.0f64, 0.8, 0.6, 0.4, 0.2, 0.1, 0.0] {
        let k = sun.kelvin * (0.75 * (m + 2.0 / 3.0)).powf(0.25);
        println!("  m {m:.1}: {:.3}, Allen {:.3}, {k:.0} K", light(k) / mid, 0.3 + 0.93 * m - 0.23 * m * m);
    }
    println!("The same at the very edge for other stars");
    for k in [3660.0f64, 5772.0, 10_000.0, 50_000.0] {
        println!("  {k:.0} K: {:.2}", light(k * 0.5f64.powf(0.25)) / light(k * 1.25f64.powf(0.25)));
    }
    println!("Colour, linear sRGB of brightness 1, true and as shown");
    let how = Shown { cool: 0.55, strong: 1.6 };
    for k in [3150.0f64, 3660.0, 4100.0, 5772.0, 10_000.0, 50_000.0] {
        let c = mul(col.at(k), 1.0 / light(k));
        println!("  {k:.0} K: {:.2?} {:.2?}", c, mul(col.shown(k, how), 1.0 / light(k)));
    }
    println!("Spots, light over that of the quiet middle");
    for (who, spot, k) in [("Sun", 4100.0, 5772.0f64), ("half a Sun", 3150.0, 3660.0)] {
        println!("  {who}: {:.2}", light(spot) / light(k * 1.25f64.powf(0.25)));
    }
    // Granules: how much their light varies, and how wide they are.
    let (n, side) = (700usize, 45.0);
    let k0 = sun.kelvin * 1.25f64.powf(0.25);
    let map: Vec<f64> = (0..n * n)
        .map(|i| {
            let (x, y) = ((i % n) as f64 / n as f64 * side, (i / n) as f64 / n as f64 * side);
            let g = granules(mul([x, y, 5.3], 1.0 / (1.35 * sun.grain)), 0.4);
            light(k0 * (1.0 + (k0 / 26_160.0) * sun.contrast * 1.35 * g)) / mid
        })
        .collect();
    let mean = map.iter().sum::<f64>() / map.len() as f64;
    let rms = (map.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / map.len() as f64).sqrt() / mean;
    // Bright patches with their area.
    let mut seen = vec![false; n * n];
    let mut areas = vec![];
    for i in 0..n * n {
        if seen[i] || map[i] < 0.93 * mean {
            continue;
        }
        let (mut todo, mut area) = (vec![i], 0usize);
        seen[i] = true;
        while let Some(j) = todo.pop() {
            area += 1;
            let (x, y) = (j % n, j / n);
            for (a, b) in [(x + 1, y), (x.wrapping_sub(1), y), (x, y + 1), (x, y.wrapping_sub(1))] {
                if a < n && b < n && !seen[b * n + a] && map[b * n + a] >= 0.93 * mean {
                    seen[b * n + a] = true;
                    todo.push(b * n + a);
                }
            }
        }
        areas.push(area as f64 * (side / n as f64).powi(2));
    }
    areas.sort_by(f64::total_cmp);
    areas.retain(|a| *a > 0.05);
    let wide = |a: f64| (4.0 * a / PI).sqrt();
    // The middle one of those that make up half of the area.
    let sum: f64 = areas.iter().sum();
    let mut so_far = 0.0;
    let half = areas.iter().find(|a| {
        so_far += **a;
        so_far > sum / 2.0
    });
    println!(
        "Granules: light varies by {:.1}% (rms); {} in {side} Mm squared, middle one {:.2} Mm wide, by area {:.2}",
        100.0 * rms,
        areas.len(),
        wide(areas[areas.len() / 2]),
        wide(*half.unwrap())
    );
    // How long they last: when the picture is no longer like it was.
    let at = |t: f64| -> Vec<f64> {
        (0..40_000)
            .map(|i| granules([(i % 200) as f64 * 0.13, (i / 200) as f64 * 0.13, 5.3], t))
            .collect()
    };
    let like = |a: &[f64], b: &[f64]| {
        let m = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let (x, y) = (m(a), m(b));
        let s = |f: &dyn Fn(usize) -> f64| (0..a.len()).map(f).sum::<f64>();
        s(&|i| (a[i] - x) * (b[i] - y)) / (s(&|i| (a[i] - x).powi(2)) * s(&|i| (b[i] - y).powi(2))).sqrt()
    };
    let start = at(0.0);
    print!("  likeness after minutes:");
    for min in [1.0, 2.0, 3.0, 5.0, 8.0, 12.0, 20.0] {
        print!(" {min}: {:.2}", like(&start, &at(min / 25.0)));
    }
    println!();
}

fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    if v.first().is_none_or(|s| s == "check") {
        return check();
    }
    let (scene, out) = (v[0].as_str(), v[1].as_str());
    let (w, h): (usize, usize) = (v[2].parse().unwrap(), v[3].parse().unwrap());
    let get = |key: &str, or: f64| {
        let text = v.iter().find_map(|s| s.strip_prefix(key)?.strip_prefix('='));
        text.map_or(or, |t| t.parse().unwrap())
    };
    let mut a = Asked {
        t: get("t", 0.0),
        how: Shown { cool: get("cool", 0.55), strong: get("strong", 1.6) },
        ss: get("ss", 2.0) as usize,
        threads: (get("threads", 3.0) as usize).min(3),
        light: get("light", 0.78),
        loops: get("loops", 1.0),
        glow: get("glow", 1.0),
        wind: false,
        clouds: vec![[75.0, 50.0, 200.0, 66.0], [-76.0, 36.0, 130.0, 46.0], [76.0, -50.0, 110.0, 34.0]],
    };
    let north = [0.0, 0.0, 1.0];
    let tilt = |deg: f64| [0.0, deg.to_radians().sin(), deg.to_radians().cos()];
    let mut star = Star::sun(true);
    let cam = match scene {
        "full" => Camera::new([SUN * get("away", 3.35), 0.0, 60.0], [0.0; 3], tilt(-8.0), 38.0),
        "eye" => {
            // As an eye behind a grey glass would see it: no filter, true colours, nothing raised.
            (star.filter, a.loops, a.glow, a.light) = (0.0, 0.0, 0.12, 1.1);
            a.how = Shown { cool: 1.0, strong: 1.0 };
            Camera::new([SUN * get("away", 3.35), 0.0, 60.0], [0.0; 3], tilt(-8.0), 38.0)
        }
        "edge" => {
            (a.light, a.loops) = (0.62, 1.25);
            star.spots.clear();
            group(&mut star.spots, SUN, 3.6, -6.5, 7.0, 50.0);
            group(&mut star.spots, SUN, -5.2, -16.2, 4.6, 25.0);
            a.clouds = vec![[12.5, -3.0, 70.0, 34.0], [-13.0, -2.0, 60.0, 22.0]];
            let from = place(get("lon", -1.5), get("lat", -25.0));
            let eye = mul(from, SUN * get("high", 1.085));
            let to = mul(place(get("tlon", 0.0), get("tlat", -5.0)), SUN * get("aim", 1.012));
            Camera::new(eye, to, from, get("fov", 38.0))
        }
        "grain" => {
            star.spots.clear();
            group(&mut star.spots, SUN, 0.35, 0.1, 6.2, 34.0);
            a.loops = 0.0;
            let high = get("high", 74.0);
            Camera::new([SUN + high, -2.0, -14.0], [SUN, 0.0, 0.0], north, 38.0)
        }
        "half" => {
            star = Star::half();
            Camera::new([star.radius * get("away", 3.35), 0.0, 30.0], [0.0; 3], tilt(12.0), 38.0)
        }
        "wind" => {
            // A Wolf-Rayet star: HD 50896 has 52,000 K where its light comes from, at 7.7 Suns (Crowther 2007).
            star.kelvin = 52_000.0;
            star.radius = 7.7 * SUN;
            star.spots.clear();
            (a.wind, a.loops, a.glow, a.light) = (true, 0.0, 0.0, 1.5);
            Camera::new([star.radius * get("away", 5.2), 0.0, 0.0], [0.0; 3], north, 38.0)
        }
        "dot" => {
            let au = get("au", 1.0) * 149_597.9;
            // The picture gets darker as the disc grows, as an eye would.
            let disc = (SUN / au) / (2.0 * 19f64.to_radians().tan() / get("of", 1080.0));
            a.light = 0.78 + 14.0 / (1.0 + (disc / 5.0).powi(2));
            a.loops = if disc > 60.0 { 1.0 } else { 0.0 };
            let fov = 2.0 * (19f64.to_radians().tan() * h as f64 / get("of", 1080.0)).atan().to_degrees();
            Camera::new([au, 0.0, 0.0], [0.0; 3], tilt(-8.0), fov)
        }
        _ => panic!("no scene {scene}"),
    };
    star.filter = get("f", star.filter);
    draw(&star, &cam, w, h, &a).write(out);
}
