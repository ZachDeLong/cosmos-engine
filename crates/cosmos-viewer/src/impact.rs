//! Decoration for moons that hit something: a flash, a shock ring in the
//! tracers' plane, and glowing debris (ADR-040).
//!
//! Everything here is a function of the [`Impact`] and the simulated time since
//! it, so pausing, slow motion, a replay and a seek all show the same picture.
//! It reads the simulation and never changes it: the tracers do not feel it. The
//! debris follows orbits about the planet, which is only to make it look right.

use super::{HDR_FORMAT, pipeline};
use cosmos_core::Vec3;
use cosmos_core::scenario::{RING_MOON_A, RING_PLANET_MASS};
use cosmos_reference::kepler::kepler_drift;
use cosmos_reference::moons::{Impact, MOON_DISC, Moons, PLANET_DISC, disc_radius};

/// Most sprites at one time: seven full impacts.
const MOST: usize = 4200;
/// Words of one sprite. See `shaders/cosmos-draw/src/impact.rs`.
const WORDS: usize = 12;
/// ½ μ v² of a usual hit: two moons as heavy as the ring's own at 0.28.
const USUAL_ENERGY: f64 = 2e-7;

pub type Sprite = [f32; WORDS];

/// Kinds of glow.
const GLOW: f64 = 0.0;
const SPARK: f64 = 0.2;
const FIRE: f64 = 0.4;
/// Not a glow: the shock ring.
const RING: f64 = 1.0;

fn glow(kind: f64, from: Vec3, to: Vec3, half: f64, color: [f64; 3], lift: f64) -> Sprite {
    let [r, g, b] = color;
    [
        from.x, from.y, from.z, half, to.x, to.y, to.z, kind, r, g, b, lift,
    ]
    .map(|x| x as f32)
}

fn ring(at: Vec3, radius: f64, lean: Vec3, color: [f64; 3], front: f64) -> Sprite {
    let [r, g, b] = color;
    [
        at.x, at.y, at.z, radius, lean.x, lean.y, 0.0, RING, r, g, b, front,
    ]
    .map(|x| x as f32)
}

/// Number `k` of piece `j` of an impact, in [0, 1).
fn chance(seed: u32, j: u32, k: u32) -> f64 {
    let mut h = seed.wrapping_mul(0x8da6_b343) ^ j.wrapping_mul(0xd816_3841);
    h ^= k.wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f64 / (1u64 << 32) as f64
}

fn unit(v: Vec3) -> Vec3 {
    let n = v.norm();
    if n > 0.0 { v / n } else { Vec3::ZERO }
}

/// Along an orbit about the planet, or straight on if it is not bound.
fn fly(r: Vec3, v: Vec3, time: f64) -> (Vec3, Vec3) {
    match kepler_drift(RING_PLANET_MASS, r, v, time) {
        Ok((r, v, _)) => (r, v),
        Err(_) => (r + v * time, v),
    }
}

/// Colour of something glowing that has cooled for the share `x` of its life.
fn cooling(x: f64) -> [f64; 3] {
    [
        (1.0 - 0.55 * x),
        (0.80 - 0.95 * x).max(0.08),
        (0.50 - 1.3 * x).max(0.02),
    ]
}

fn times(c: [f64; 3], by: f64) -> [f64; 3] {
    c.map(|x| x * by)
}

/// How large a hit looks: 1 for a usual one, by the cube root of its energy,
/// within limits.
pub fn size(i: &Impact) -> f64 {
    (i.energy / USUAL_ENERGY).cbrt().clamp(0.35, 2.6)
}

/// The sprites of one impact `age` after it. None before it.
pub fn sprites(i: &Impact, age: f64, out: &mut Vec<Sprite>) {
    // In periods of the ring's own moon.
    let t = age / (std::f64::consts::TAU * RING_MOON_A.powf(1.5));
    if t < 0.0 {
        return;
    }
    let big = size(i);
    let graze = i.graze();
    let head_on = 1.0 - graze * graze;
    let speed = i.speed.norm();
    let way = unit(i.speed);
    let planet = i.into.is_none();
    let (centre, flow) = if planet {
        (i.pos, Vec3::ZERO)
    } else {
        fly(i.r, i.v, age)
    };
    let hit = centre + (i.pos - i.r);

    // The flash, drawn out along the motion in a graze. It stands in front of
    // the merged moon, which would otherwise cut it in half.
    let lift = 0.07;
    let half = way * (0.045 * big * graze * graze * (1.0 - (-t / 0.02).exp()));
    let mut light = |kind, wide, color, bright| {
        if bright > 0.01 {
            let c = times(color, bright);
            out.push(glow(kind, hit - half, hit + half, wide, c, lift));
        }
    };
    let hard = 0.4 + 0.6 * head_on;
    // At first it is smaller than the moons, so that the touch can be seen.
    let grown = |within: f64| 1.0 - (-t / within).exp();
    let disc = MOON_DISC * big.sqrt();
    let white = 14.0 * hard * (-t / 0.02).exp();
    let wide = disc * (0.7 + 1.6 * grown(0.015));
    light(GLOW, wide, [1.0, 0.93, 0.82], white);
    let halo = 0.45 * hard * grown(0.008) * (-t / 0.05).exp();
    light(GLOW, disc * 7.0, [1.0, 0.56, 0.26], halo);
    // The fireball grows, thins and reddens.
    let x = (t / 0.30).min(1.0);
    let wide = disc * (0.7 + 3.6 * grown(0.06));
    let fire = 5.0 * hard * (-t / 0.07).exp() * (1.0 - x);
    light(FIRE, wide, [1.0, 0.62 - 0.35 * x, 0.26 - 0.2 * x], fire);
    // What was hit stays hot for a while.
    let hot = 2.6 * big.min(1.5) * hard * grown(0.02) * (-t / 0.35).exp();
    if hot > 0.01 {
        let wide = if planet { 0.07 * big } else { 0.032 };
        let c = times(cooling((0.35 + t / 0.9).min(1.0)), hot);
        out.push(glow(FIRE, hit, hit, wide, c, lift));
    }

    // The shock ring. A graze sends it mostly forwards and back.
    let left = 1.0 - t / 0.5;
    if left > 0.0 {
        let radius = 0.02 + 0.30 * big.powf(0.7) * (1.0 - (-t / 0.16).exp());
        let light = 1.6 * left * left * (0.2 + 0.8 * head_on);
        let color = times([0.60, 0.80, 1.0], light);
        let flat = Vec3::new(centre.x, centre.y, 0.0);
        let lean = way * (0.9 * graze * graze);
        out.push(ring(flat, radius, lean, color, 0.05 + 0.10 * t));
    }

    // Debris. Head-on it splashes out sideways; in a graze it flies on both
    // ways, as what each moon lost.
    let pieces = (300.0 * big.powf(0.7)) as u32;
    let x = ((graze - 0.35) / 0.55).clamp(0.0, 1.0);
    let forwards = x * x * (3.0 - 2.0 * x);
    let tilt = |j: u32, k: u32| 2.0 * chance(i.id, j, k) - 1.0;
    for j in 0..pieces {
        let life = 2.5 * (0.3 + 0.7 * chance(i.id, j, 0));
        let x = t / life;
        if x >= 1.0 {
            continue;
        }
        let any = unit(Vec3::new(tilt(j, 1), tilt(j, 2), tilt(j, 3)));
        let much = chance(i.id, j, 4);
        let push = if planet {
            // Thrown up from the surface, on along the path.
            let along = way - i.normal * way.dot(i.normal);
            let up = i.normal * (0.35 + 0.65 * much) + any * 0.35 + along * 0.4;
            up * (0.45 * speed)
        } else if chance(i.id, j, 5) < forwards {
            let side = if j % 2 == 0 { 0.5 } else { -0.5 };
            (way * side + any * 0.16) * (speed * (0.35 + 1.0 * much))
        } else {
            let out = any - i.normal * (0.75 * any.dot(i.normal));
            out * (speed * (0.12 + 0.95 * much * much))
        };
        let start = i.pos + unit(push) * (0.3 * disc_radius(0.0));
        let (r, v) = fly(start, i.v + push, age);
        if r.norm() < PLANET_DISC {
            continue;
        }
        // A tail against the motion past the merged moon.
        let past = v - flow;
        let tail = (past.norm() * 0.22).min(0.06) * (0.4 + 0.6 * chance(i.id, j, 8));
        // Few bright and large ones, many faint.
        let rank = chance(i.id, j, 6).powi(3);
        let light = 7.0 * (-2.6 * x).exp() * (1.0 - x) * (0.18 + rank);
        let half = 0.0028 + 0.0040 * rank;
        let c = times(cooling((1.7 * x).min(1.0)), light);
        out.push(glow(SPARK, r, r - unit(past) * tail, half, c, 0.0));
    }
}

/// All there is to draw `tau` past the step `moons` are at, newest first.
/// `then` is `moons.at(tau)`.
pub fn scene(then: &Moons, tau: f64) -> Vec<Sprite> {
    // `at` has gone through the whole steps of `tau` already.
    let rest = (tau / then.dt).fract() * then.dt;
    let mut out = Vec::new();
    for i in then.impacts.iter().rev() {
        sprites(i, i.age(then.dt, rest), &mut out);
    }
    out.truncate(MOST);
    out
}

/// What of `scene` the player wants to see: the shock ring, and the rest.
pub fn wanted(mut scene: Vec<Sprite>, ring: bool, flash: bool) -> Vec<Sprite> {
    scene.retain(|s| if s[7] == RING as f32 { ring } else { flash });
    scene
}

/// The pass that draws them, over everything else in the scene.
pub struct ImpactPass {
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pipe: wgpu::RenderPipeline,
    count: u32,
}

impl ImpactPass {
    /// `layout`: a storage buffer and the frame's uniforms.
    pub fn new(
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        layout: &wgpu::BindGroupLayout,
        uniform: &wgpu::Buffer,
        additive: wgpu::BlendState,
    ) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("impacts"),
            size: (MOST * WORDS * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("impacts"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform.as_entire_binding(),
                },
            ],
        });
        let pipe = pipeline(
            device,
            module,
            layout,
            "impact_vs",
            "impact_fs",
            HDR_FORMAT,
            Some(additive),
            wgpu::PrimitiveTopology::TriangleList,
            Some((false, wgpu::CompareFunction::LessEqual)),
        );
        Self {
            buffer,
            bind,
            pipe,
            count: 0,
        }
    }

    pub fn set(&mut self, queue: &wgpu::Queue, sprites: &[Sprite]) {
        self.count = sprites.len().min(MOST) as u32;
        let words = sprites.iter().take(MOST).flatten();
        let bytes: Vec<u8> = words.flat_map(|x| x.to_le_bytes()).collect();
        if !bytes.is_empty() {
            queue.write_buffer(&self.buffer, 0, &bytes);
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        if self.count > 0 {
            pass.set_pipeline(&self.pipe);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.draw(0..6, 0..self.count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_reference::moons::Moon;

    const DT: f64 = 0.16;

    /// Two moons that touch within the first few steps, `aside` radii off
    /// centre.
    fn crash(aside: f64) -> Moons {
        let a = Moon::circular(0, 1e-5, Vec3::new(0.7, 0.0, 0.0), 1.0);
        let r = a.r + Vec3::new(0.08, aside * MOON_DISC, 0.0);
        let v = a.v - Vec3::new(0.3, 0.0, 0.0);
        let b = Moon { id: 1, r, v, ..a };
        Moons::new(1.0, DT, vec![a, b])
    }

    fn finite(s: &[Sprite]) -> bool {
        s.iter().flatten().all(|x| x.is_finite())
    }

    /// Nothing is drawn before the discs touch, and the flash is there at once.
    #[test]
    fn the_flash_comes_with_the_merger() {
        let m = crash(0.5);
        let after = |tau: f64| {
            let then = m.at(tau);
            (then.list.len(), scene(&then, tau))
        };
        let touch = m.at(DT * 0.999).impacts[0].at * DT;
        let (moons, before) = after(touch - 1e-6);
        assert_eq!((moons, before.len()), (2, 0));
        let (moons, flash) = after(touch + 1e-6);
        assert!(moons == 1 && flash.len() > 50 && finite(&flash));
        assert!(flash[0][8] > 5.0, "bright at once: {:?}", flash[0]);
        // It does not cover the two moons it starts between.
        let widest = flash.iter().map(|s| s[3]).fold(0.0, f32::max);
        assert!(widest < 1.5 * MOON_DISC as f32, "{widest}");
    }

    /// The blue ring and the rest can be switched off, each on its own.
    #[test]
    fn the_shock_ring_goes_alone() {
        let m = crash(0.5);
        let tau = m.at(DT * 0.999).impacts[0].at * DT + 0.02;
        let all = scene(&m.at(tau), tau);
        let rings = |s: &[Sprite]| s.iter().filter(|s| s[7] == RING as f32).count();
        assert_eq!(rings(&all), 1);
        assert_eq!(wanted(all.clone(), true, true), all);
        let without = wanted(all.clone(), false, true);
        assert_eq!((rings(&without), without.len()), (0, all.len() - 1));
        let alone = wanted(all.clone(), true, false);
        assert_eq!((rings(&alone), alone.len()), (1, 1));
        assert!(wanted(all, false, false).is_empty());
    }

    /// The same simulated time gives the same picture, whichever step it is
    /// seen from, and in the end nothing is left.
    #[test]
    fn a_picture_depends_on_the_simulated_time_alone() {
        let m = crash(1.2);
        let mut stepped = m.clone();
        for k in 0..100 {
            // Quarters of a step from the state then, and from up to 9 before.
            for q in 0..4 {
                let tau = q as f64 * 0.25 * DT;
                let now = scene(&stepped.at(tau), tau);
                assert!(finite(&now));
                if k < 9 {
                    let far = k as f64 * DT + tau;
                    let same = scene(&m.at(far), far);
                    assert_eq!(same.len(), now.len(), "{k} {q}");
                    for (a, b) in same.iter().flatten().zip(now.iter().flatten()) {
                        assert!((a - b).abs() < 1e-4 * (1.0 + b.abs()), "{a} {b}");
                    }
                }
            }
            stepped.step();
        }
        assert!(scene(&stepped, 0.0).is_empty());
    }

    /// Harder hits are larger. In a graze the debris flies on along the motion;
    /// head-on it goes sideways.
    #[test]
    fn a_graze_looks_different_from_a_head_on_hit() {
        let of = |aside| {
            let mut m = crash(aside);
            while m.impacts.is_empty() {
                assert!(m.step().len() < 2);
            }
            m.impacts[0]
        };
        let (head_on, graze) = (of(0.0), of(1.8));
        let along = |i: &Impact| {
            let mut s = Vec::new();
            sprites(i, 0.3, &mut s);
            let (centre, _) = fly(i.r, i.v, 0.3);
            let way = unit(i.speed);
            // Debris is thin.
            let thin = s.iter().filter(|s| s[7] == SPARK as f32);
            let shares: Vec<f64> = thin
                .map(|s| Vec3::new(s[0] as f64, s[1] as f64, s[2] as f64) - centre)
                .map(|d| d.dot(way).abs() / d.norm())
                .collect();
            shares.iter().sum::<f64>() / shares.len() as f64
        };
        let (a, b) = (along(&head_on), along(&graze));
        assert!(b > a + 0.25, "head-on {a}, graze {b}");
        let soft = Impact {
            energy: head_on.energy / 30.0,
            ..head_on
        };
        assert!(size(&soft) < 0.6 * size(&head_on));
    }

    /// Everything at once fits the buffer, also at the planet and for moons
    /// without mass or motion.
    #[test]
    fn odd_impacts_can_be_drawn() {
        let mut fall = crash(0.0);
        fall.list[1].r = Vec3::new(0.0, 0.33, 0.0);
        fall.list[1].v = Vec3::new(0.4, -1.5, 0.0);
        let on_planet = fall.at(0.9 * DT);
        assert_eq!(on_planet.impacts[0].into, None);
        let mut still = crash(0.0);
        still.list.iter_mut().for_each(|m| m.gm = 0.0);
        still.list[1] = Moon {
            id: 1,
            ..still.list[0]
        };
        for m in [on_planet, still.at(0.5 * DT)] {
            let i = m.impacts[0];
            for age in [0.0, 0.1, 2.0, 15.0] {
                let mut s = Vec::new();
                sprites(&i, age, &mut s);
                assert!(finite(&s) && s.len() <= MOST / 7, "{}", s.len());
            }
        }
    }
}
