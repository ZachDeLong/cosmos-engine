//! A star that comes too near a black hole (docs/BLACK-HOLE.md). Until the
//! hole's tide is stronger than the star, it falls in one piece. Then every piece
//! of it falls its own way, exactly (`matter.rs`): that is the usual shortcut for
//! such a star, and it leaves out what the gas does to itself.

use super::double::{kerr, matter};
use super::eye::{Eye, Spin};
use super::{Fallen, Hole, Seen, bind, bytes};
use glam::{DQuat, DVec3, Vec4};

/// A star on its way.
#[derive(Clone, Copy, Debug)]
pub struct Thrown {
    pub spin: Spin,
    /// Where it is at first, in the hole's mass, and its speed as someone sees it
    /// who hovers there, over that of light.
    pub from: DVec3,
    pub speed: DVec3,
    /// Its radius, and how near the hole it is torn.
    pub radius: f64,
    pub torn: f64,
    /// The gas is this hot, in kelvin.
    pub kelvin: f64,
    pub light: f64,
    /// For how long it falls before it is shown: it comes from far away.
    pub before: f64,
}

/// The hole's mass in Suns for which a star like the Sun has the radius `RADIUS`.
pub const SUNS: f64 = 5e5;
/// The Sun's radius over GM/c² of a hole of that mass.
pub const RADIUS: f64 = 695_700.0 / (1.476_625 * SUNS);

/// Closer than this to the horizon, over its radius, light is gone and a piece
/// counts as eaten.
const EATEN: f64 = 1.005;

/// The spin as the shared equations take it.
pub fn shared(spin: Spin) -> kerr::Spin {
    kerr::Spin {
        a: spin.a,
        rim: spin.horizon(),
        under: spin.under(),
    }
}

impl Thrown {
    /// A star like the Sun that falls from `far` away with so much angular
    /// momentum (over its mass) and energy, turned from the x axis by `turn`.
    pub fn sun(spin: Spin, far: f64, momentum: f64, energy: f64, turn: DQuat) -> Self {
        let f = 1.0 - 2.0 / far;
        // By its own clock.
        let across = momentum / far;
        let inward = (energy * energy - f * (1.0 + across * across))
            .max(0.0)
            .sqrt();
        // For someone who hovers there: over the local energy.
        let own = energy / f.sqrt();
        let speed = DVec3::new(-inward / f.sqrt(), across, 0.0) / own;
        Self {
            spin,
            from: turn * (DVec3::X * far),
            speed: turn * speed,
            radius: RADIUS,
            torn: RADIUS * SUNS.cbrt(),
            kelvin: 5800.0,
            light: 25.0,
            before: 0.0,
        }
    }

    /// The same with `over` times the least angular momentum that gets away on such
    /// a way: 4 without spin, less for a way that goes round with the hole, more
    /// for one against it.
    pub fn past(spin: Spin, far: f64, over: f64, turn: DQuat) -> Self {
        let (mut low, mut high) = (1.0, 6.0);
        for _ in 0..30 {
            let l = 0.5 * (low + high);
            if Self::sun(spin, far, l, 1.0, turn).comes_back() {
                high = l;
            } else {
                low = l;
            }
        }
        Self::sun(spin, far, over * high, 1.0, turn)
    }

    /// Whether its middle passes the hole.
    fn comes_back(&self) -> bool {
        let hole = shared(self.spin);
        let mut own = self.start_after(0.0);
        for _ in 0..20_000 {
            (own, _) = own.step(&hole, 1e9, 0.05);
            if own.u * hole.rim > 1.0 / EATEN {
                return false;
            }
            if own.w < 0.0 {
                return true;
            }
        }
        false
    }

    /// How its middle falls after so much time. At the latest just before it is torn.
    pub fn start_after(&self, time: f64) -> matter::Fall {
        let r = self.from.length();
        let eye = Eye::new(self.spin, r, self.from / r, DVec3::X, DVec3::Y, DVec3::ZERO);
        // `Eye` takes a speed in its picture's directions: x, y and -z here.
        let mut eye = eye;
        eye.push([self.speed.x, self.speed.y, -self.speed.z]);
        let (u, w, n, m, e) = eye.falling();
        let mut own = matter::Fall { u, w, n, m, e };
        let (hole, mut left) = (shared(self.spin), time);
        while left.abs() > 1e-9 && own.u * self.torn < 0.97 {
            (own, left) = own.step(&hole, left, 0.02);
        }
        own
    }
}

/// About how fast an eye that fell from rest goes inwards for someone who hovers
/// there. Close to the horizon and inside nobody hovers.
fn inward(eye: &Eye) -> f64 {
    const MOST: f64 = 0.95;
    let (r, n) = eye.at();
    if r < 1.02 * eye.spin.horizon() {
        return MOST;
    }
    let still = Eye::new(eye.spin, r, n, DVec3::X, DVec3::Y, DVec3::ZERO);
    let part = still.energy().0 / eye.energy().0;
    (1.0 - part * part).max(0.0).sqrt().min(MOST)
}

/// Bytes of a `Piece` in `fall.rs`.
const PIECE: usize = 160;

/// The pieces of a star on the graphics card.
pub struct Fall {
    pub thrown: Thrown,
    pub count: u32,
    pieces: wgpu::Buffer,
    by: wgpu::Buffer,
    pipe: wgpu::ComputePipeline,
    /// Where the eye was last, where it looked, and how fast it was.
    last: std::cell::Cell<[DVec3; 4]>,
}

impl Fall {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        hole: &Hole,
        thrown: Thrown,
        count: u32,
    ) -> Self {
        let pieces = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pieces"),
            size: PIECE as u64 * u64::from(count),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let by = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("by"),
            size: 13 * 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("fall"),
            layout: None,
            module: &hole.module,
            entry_point: Some("fall::move_cs"),
            compilation_options: Default::default(),
            cache: None,
        });
        let own = Self {
            thrown,
            count,
            pieces,
            by,
            pipe,
            last: std::cell::Cell::new([DVec3::ZERO; 4]),
        };
        own.fill(queue);
        own
    }

    /// Every piece is at the star's middle until the star is torn.
    fn fill(&self, queue: &wgpu::Queue) {
        let start = self.thrown.start_after(self.thrown.before);
        let one = bytes(&[
            start.n.as_vec3().extend(start.u as f32),
            start.m.as_vec3().extend(start.w as f32),
            Vec4::new(-start.e as f32, 0.0, 0.0, 0.0),
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
        ]);
        let part = 1 << 15;
        let some = one.repeat(part);
        for k in 0..(self.count as usize).div_ceil(part) {
            let left = (self.count as usize - k * part).min(part);
            let at = (PIECE * k * part) as u64;
            queue.write_buffer(&self.pieces, at, &some[..PIECE * left]);
        }
    }

    pub fn again(&mut self, queue: &wgpu::Queue, thrown: Thrown) {
        self.thrown = thrown;
        self.fill(queue);
    }

    /// Let time go on by `dt`, for this eye: it sees each piece where it was when
    /// its light left. Needs a submission of its own.
    pub fn go(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        hole: &mut Hole,
        seen: &Seen,
        dt: f64,
    ) {
        let t = &self.thrown;
        let spin = t.spin;
        let rows = seen.body(spin).rows();
        let own = spin.tortoise(1.0 / rows.u);
        // An eye that falls is not where its fall began, and it goes fast. Its picture
        // keeps the directions that it had there.
        let (eye, speed, clocks) = match &seen.body {
            Some((eye, clocks)) => {
                let (r, n) = eye.at();
                let way = DQuat::from_rotation_z(-own.1) * n;
                let speed = way * -inward(eye);
                (way * r, speed, clocks.map(|c| c - seen.time))
            }
            None => (seen.eye, seen.speed, [0.0, 2.0 * own.0]),
        };
        let r0 = eye.length();
        // What the table costs is not worth it for each picture of a fall: it is for a
        // first guess only.
        let near = match seen.body {
            Some(_) => (50.0 * r0.ln()).round() / 50.0,
            None => r0.ln(),
        };
        let guess = near.exp().max(3.05);
        let four =
            |a: f64, b: f64, c: f64, d: f64| Vec4::new(a as f32, b as f32, c as f32, d as f32);
        let all = |v: [f64; 4]| four(v[0], v[1], v[2], v[3]);
        let row = |v: DVec3, w: f64| v.as_vec3().extend(w as f32);
        let place = [eye, seen.right, seen.up, speed];
        let last = self.last.replace(place);
        let moved = (0..4).any(|k| last[k].distance(place[k]) > 1e-9 * place[k].length());
        // Ahead of an eye that moves everything draws together (aberration).
        let v = speed.length();
        let gamma = 1.0 / (1.0 - v * v).sqrt();
        let axes = [seen.right, seen.up, seen.up.cross(seen.right)].map(|axis| {
            if v == 0.0 {
                return row(axis, 0.0);
            }
            let part = axis.dot(speed) / v;
            row(axis + speed * ((gamma - 1.0) * part / v), gamma * v * part)
        });
        let by = [
            four(dt, t.torn, t.radius, self.count as f64),
            four(spin.a, spin.horizon(), spin.under(), own.1),
            row(rows.n, rows.u),
            all(rows.energy),
            all(rows.inward),
            all(rows.across[0]),
            all(rows.across[1]),
            all(rows.across[2]),
            axes[0],
            axes[1],
            axes[2],
            row(eye / r0, guess),
            four(clocks[0], clocks[1], f64::from(u8::from(moved)), 0.0),
        ];
        queue.write_buffer(&self.by, 0, &bytes(&by));
        let table = hole.keep_table(queue, guess);
        let entries = [
            (0, self.by.as_entire_binding()),
            (1, self.pieces.as_entire_binding()),
            (2, table.as_entire_binding()),
        ];
        let group = bind(device, &self.pipe.get_bind_group_layout(0), &entries);
        let mut pass = enc.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(0, &group, &[]);
        let groups = self.count.div_ceil(64);
        pass.dispatch_workgroups(groups.min(65_535), groups.div_ceil(65_535), 1);
    }

    pub fn fallen(&self) -> Fallen<'_> {
        let t = &self.thrown;
        // What each piece fills: a share of the star, a bit more so that they meet.
        let size = 1.4 * t.radius / f64::from(self.count).cbrt();
        Fallen {
            pieces: &self.pieces,
            count: self.count,
            light: t.light * t.radius * t.radius * std::f64::consts::PI,
            size,
            kelvin: t.kelvin,
        }
    }

    /// The pieces, 40 numbers each: `Piece` in `fall.rs`.
    #[cfg(test)]
    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.pieces
    }
}
