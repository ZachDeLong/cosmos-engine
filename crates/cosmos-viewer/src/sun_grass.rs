//! Where the spicules of the grade "Extreme" stand: in the places of ten Mm around the eye
//! that it can see, fewer in one the further away it is. `grass_vs` in
//! `shaders/cosmos-sun/src/rope.rs` draws them. From far away they are a soft fringe instead.

use super::*;

/// As in `rope.rs`.
pub(super) const BLADES: u32 = 48;
/// Places along a side of the six faces around the star, and of a block of them.
const ACROSS: usize = 108;
const BLOCK: usize = 6;
/// Places that are drawn at most.
const MOST: usize = 9000;
/// Height of the eye in Mm from which there are none, and below which there are all.
const FROM: [f64; 2] = [900.0, 350.0];
/// From further away there are some along the edge of the disc only, where they stand out against
/// the dark: as far from the edge as this, as an angle at the star's middle.
const BESIDE: [f64; 2] = [0.030, 0.050];
/// Mm in a pixel from which these fade, and from which there are none.
const COARSE: [f64; 2] = [2.6, 5.0];
/// How many there are in a place then, and how bright they are.
const TUFTS: f32 = 9.0;
const AFAR: f32 = 0.45;
/// How high one can be, in Mm.
const TALL: f64 = 16.0;

/// Jets of the calm Sun: some shoot up everywhere all the time. As measured at 304 ångström:
/// 16 minutes and 26 Mm high on average, and at least 40 an hour on the whole Sun (Loboda and
/// Bogachev 2019, arXiv 1902.01380). Here there are 60. Where and when is made up.
const JETS_AN_HOUR: f64 = 60.0;
/// Minutes in which as many begin as in any other such time.
const SPELL: f64 = 10.0;
/// Minutes that one lasts at least and at most.
const JET_LASTS: [f64; 2] = [9.0, 23.0];

/// One of them at a moment: where, a number of its own, how high it gets in Mm, and how much of
/// its time is over.
#[derive(Clone, Copy, Debug)]
pub(super) struct Jet {
    pub at: DVec3,
    pub own: i32,
    pub tall: f64,
    pub over: f64,
}

/// Those that there are at a minute. The same minute has the same ones.
pub(super) fn jets(star: &Star, minutes: f64) -> Vec<Jet> {
    let many = (JETS_AN_HOUR * SPELL / 60.0) as i32;
    let spells = [minutes - JET_LASTS[1], minutes].map(|m| (m / SPELL).floor() as i64);
    let mut out = Vec::new();
    for spell in spells[0]..=spells[1] {
        let k = rhythm::stretch(spell as f64);
        for i in 0..many {
            let own = |j: i32| f64::from(shape::hash(k, i * 16 + j, star.seed + 521));
            let began = (spell as f64 + own(0)) * SPELL;
            let lasts = JET_LASTS[0] + (JET_LASTS[1] - JET_LASTS[0]) * own(1);
            let over = (minutes - began) / lasts;
            if !(0.0..1.0).contains(&over) {
                continue;
            }
            let (z, a) = (2.0 * own(2) - 1.0, std::f64::consts::TAU * own(3));
            let flat = (1.0 - z * z).sqrt();
            out.push(Jet {
                at: DVec3::new(flat * a.cos(), flat * a.sin(), z),
                own: (own(4) * 1e6) as i32,
                tall: 14.0 + 36.0 * own(5).powf(1.4),
                over,
            });
        }
    }
    out
}

pub(super) struct Grass {
    /// The middle of each block and of each place in it.
    blocks: Vec<(DVec3, Vec<DVec3>)>,
    buffer: wgpu::Buffer,
    pub group: wgpu::BindGroup,
    /// Places that are drawn now, and how much of all this is seen.
    pub now: u32,
    pub share: f32,
}

impl Grass {
    pub fn new(device: &wgpu::Device, pipes: &Pipes) -> Self {
        let mut blocks = Vec::new();
        for face in 0..6 {
            let dir = |x: f64, y: f64| {
                let to =
                    |k: f64| (std::f64::consts::FRAC_PI_4 * (2.0 * k / ACROSS as f64 - 1.0)).tan();
                texel_dir(face, to(x) as f32, to(y) as f32)
                    .as_dvec3()
                    .normalize()
            };
            for k in 0..(ACROSS / BLOCK).pow(2) {
                let (x, y) = (k % (ACROSS / BLOCK) * BLOCK, k / (ACROSS / BLOCK) * BLOCK);
                let at = |i: usize| dir((x + i % BLOCK) as f64 + 0.5, (y + i / BLOCK) as f64 + 0.5);
                let half = BLOCK as f64 / 2.0;
                let middle = dir(x as f64 + half, y as f64 + half);
                blocks.push((middle, (0..BLOCK * BLOCK).map(at).collect()));
            }
        }
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spicules"),
            size: (32 * MOST) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = bind(
            device,
            &pipes.loop_layout,
            &[
                (0, buffer.as_entire_binding()),
                (1, buffer.as_entire_binding()),
            ],
        );
        Self {
            blocks,
            buffer,
            group,
            now: 0,
            share: 0.0,
        }
    }

    /// Those that `now` sees.
    pub fn grow(&mut self, queue: &wgpu::Queue, star: &Star, now: &Moment, much: f32) {
        let (r, scale) = (star.radius, star.scale);
        let eye = -now.middle;
        let away = eye.length();
        let high = (away - r) / scale;
        let there = 1.0 - ease(FROM[1], FROM[0], high);
        self.share = (there * (1.0 - now.eye)) as f32;
        self.now = 0;
        let mut rows: Vec<[f32; 4]> = Vec::with_capacity(4096);
        let pixel = 2.0 * now.view.tan[1] / now.view.size.1 as f64;
        if star.flares && much > 0.0 {
            for jet in jets(star, now.minutes) {
                let p = jet.at * r;
                let clear = |s: &Spot| ease(0.9, 1.6, p.distance(s.at) / s.whole);
                let clear = star.spots.iter().map(clear).product::<f64>();
                // One that is only a few pixels long would flicker.
                let px = p.distance(eye) * pixel / scale;
                let clear = clear * (1.0 - ease(COARSE[0], COARSE[1], px));
                if clear <= 0.0 {
                    continue;
                }
                let strong = much * (clear * (1.0 - now.eye)) as f32;
                rows.push(jet.at.as_vec3().extend(BLADES as f32).to_array());
                rows.push([strong, jet.own as f32, jet.tall as f32, jet.over as f32]);
            }
        }
        if now.eye < 1.0 && much > 0.0 {
            self.spicules(&mut rows, star, now, much);
        }
        self.now = (rows.len() / 2) as u32;
        if self.now > 0 {
            queue.write_buffer(&self.buffer, 0, &put(rows.as_flattened()));
        }
    }

    fn spicules(&self, rows: &mut Vec<[f32; 4]>, star: &Star, now: &Moment, much: f32) {
        let (r, scale) = (star.radius, star.scale);
        let eye = -now.middle;
        let away = eye.length();
        let up = eye / away;
        let there = 1.0 - ease(FROM[1], FROM[0], (away - r) / scale);
        let naked = 1.0 - now.eye;
        let limb = (r / away).min(1.0).acos();
        // To where the tip of the furthest one looks over the edge.
        let reach = (r / away).min(1.0).acos() + (r / (r + TALL * scale)).acos();
        let block = 0.72 * BLOCK as f64 * std::f64::consts::FRAC_PI_2 / ACROSS as f64;
        let v = &now.view;
        let ahead = v.up.cross(v.right);
        // Whether a ball around a place is in the picture.
        let wide = v.tan.map(|t| (1.0 + t * t).sqrt());
        let inside = |p: DVec3, size: f64| {
            let q = p - eye;
            let z = q.dot(ahead);
            z > -size
                && q.dot(v.right).abs() < z * v.tan[0] + size * wide[0]
                && q.dot(v.up).abs() < z * v.tan[1] + size * wide[1]
        };
        let pixel = 2.0 * v.tan[1] / v.size.1 as f64;
        'all: for (b, (middle, places)) in self.blocks.iter().enumerate() {
            let inner = (limb - BESIDE[1] - block).max(0.0).cos();
            if there == 0.0 && middle.dot(up) > inner {
                continue;
            }
            if middle.dot(up) < (reach + block).cos() || !inside(*middle * r, 1.5 * block * r) {
                continue;
            }
            for (i, n) in places.iter().enumerate() {
                let p = *n * r;
                if n.dot(up) < reach.cos() || !inside(p, 14.0 * scale) {
                    continue;
                }
                // Mm in a pixel there.
                let px = p.distance(eye) * pixel / scale;
                // How much of it there is when only the edge has any.
                let from_edge = (n.dot(up).clamp(-1.0, 1.0).acos() - limb).abs();
                let beside = (1.0 - ease(BESIDE[0], BESIDE[1], from_edge))
                    * (1.0 - ease(COARSE[0], COARSE[1], px));
                let afar = (1.0 - there) * beside;
                if there + afar <= 0.0 {
                    continue;
                }
                let many = BLADES as f64 * (0.16 / px).powf(0.8).clamp(0.16, 1.0);
                // None stand in a spot.
                let mut strong = naked as f32 * much;
                for s in &star.spots {
                    let far = p.distance_squared(s.at) / (s.whole * s.whole);
                    if far < 2.2 {
                        strong *= ease(0.7, 2.1, far) as f32;
                    }
                }
                let id = (b * BLOCK * BLOCK + i) as f32;
                if there > 0.0 {
                    rows.push(n.as_vec3().extend(many as f32).to_array());
                    rows.push([there as f32 * strong, id, 0.0, 0.0]);
                }
                if afar > 0.0 {
                    // As wide as half a pixel, and a few for all.
                    let wider = (0.5 * px / 0.18 - 1.0).max(0.0) as f32;
                    rows.push(n.as_vec3().extend(TUFTS).to_array());
                    rows.push([AFAR * afar as f32 * strong, 1e5 + id, -1.0, wider]);
                }
                if rows.len() + 4 > 2 * MOST {
                    break 'all;
                }
            }
        }
    }
}
