//! Draws the bodies of a flight in their true sizes, and the light of the
//! asteroids behind them (docs/FLIGHT.md, ADR-054). Shaders:
//! `shaders/cosmos-draw/src/worlds.rs`.
//!
//! Where everything is on the image is worked out here in f64, so a body is
//! where it should be to a small part of a pixel however far from the Sun it is.
//! It draws into the scene's own pass, with the depth buffer all places share.

use super::flight::{NEAR, Thing, View, Who};
use super::planet_draw::{self, Globe, Planets};
use super::planet_map::Body;
use super::ring_draw::{self, Band, Grains, RingNow};
use super::{HDR_FORMAT, pipeline, uniform_entry};
use cosmos_reference::planets::World;
use glam::DVec3;
use std::ops::Range;

/// Words of a body, see the shader.
const WORDS: usize = 20;
/// Five that are only drawn, eight in a run, forty asteroids with a name, and
/// some to spare.
pub const MOST: usize = 64;
/// Pixels of a 1080-line image that a dot needs.
const DOT: f64 = 4.0;

/// A body as the shaders read it: plain, and with its maps.
pub struct Ball {
    plain: [f32; WORDS],
    globe: Option<(Body, Globe)>,
}

impl Ball {
    pub fn globe(&self) -> Option<(Body, Globe)> {
        self.globe
    }

    #[cfg(test)]
    pub fn dot(&self) -> f32 {
        self.plain[15]
    }

    /// The light of its dot is taken away by `share`: before the Sun a small world is dark.
    fn darken(&mut self, share: f32) {
        self.plain[15] *= 1.0 - share;
        if let Some((_, globe)) = &mut self.globe {
            planet_draw::darken_dot(globe, share);
        }
    }
}

/// Dots and glows keep their size on larger screens.
fn scale(view: &View) -> f64 {
    (view.size[1] / 1080.0).max(0.75)
}

/// From where to where a sphere reaches across the image, -1 to 1 being the
/// image. `c`: its middle to the side, `z`: ahead. `None`: it is behind.
fn span(c: f64, z: f64, radius: f64, tan: f64) -> Option<(f64, f64)> {
    let far = c.hypot(z);
    if far <= radius {
        return Some((-1.0, 1.0));
    }
    let (at, half) = (c.atan2(z), (radius / far).asin());
    let (lo, hi) = (at - half, at + half);
    let right = std::f64::consts::FRAC_PI_2;
    if lo >= right || hi <= -right {
        return None;
    }
    let edge = |a: f64| match a.abs() < right - 1e-6 {
        true => (a.tan() / tan).clamp(-1e3, 1e3),
        false => 1e3f64.copysign(a),
    };
    Some((edge(lo), edge(hi)))
}

/// What the shader reads for `t`, lit from the way `sun`. `None`: it is out of
/// view.
pub fn ball(view: &View, t: &Thing, sun: DVec3) -> Option<Ball> {
    ball_from(view, t, sun, NEAR)
}

/// The same where depth is 1 at `near`.
pub fn ball_from(view: &View, t: &Thing, sun: DVec3, near: f64) -> Option<Ball> {
    let c = view.seen(t.r);
    // One that is flattened or has air is wider than its mean radius.
    let wide = t.radius * t.face.map_or(1.0, |f| planet_draw::reach(&f));
    let (x0, x1) = span(c.x, c.z, wide, view.tan[0])?;
    let (y0, y1) = span(c.y, c.z, wide, view.tan[1])?;
    let pad = scale(view) * DOT * 2.0;
    let pad = [pad / view.size[0], pad / view.size[1]];
    let quad = [x0 - pad[0], y0 - pad[1], x1 + pad[0], y1 + pad[1]];
    if quad[0] > 1.0 || quad[1] > 1.0 || quad[2] < -1.0 || quad[3] < -1.0 {
        return None;
    }
    let quad = quad.map(|x| x.clamp(-1.0, 1.0) as f32);
    let pixels = view.pixels(t);
    // Behind the camera only its edge can be seen, and no dot.
    let spot = view.place(t.r).unwrap_or([-1e6, -1e6, 0.0]);
    let depth = if c.z > near { near / c.z } else { 1.0 };
    // A player's moon has no dot: in the shade of its planet that would be light from nowhere.
    let small = if matches!(t.who, Who::Own(_)) {
        0.0
    } else {
        let x = ((pixels / scale(view) - 1.6) / 2.0).clamp(0.0, 1.0);
        1.0 - x * x * (3.0 - 2.0 * x)
    };
    let globe = t.face.map(|f| {
        let spot = [spot[0], spot[1], pixels].map(|x| x as f32);
        let rest = (depth as f32, spot, small as f32);
        (f.body(), planet_draw::globe(view, t, &f, sun, quad, rest))
    });
    let from = (t.r - view.eye).as_vec3();
    let sun = sun.normalize_or_zero().as_vec3();
    let [r, g, b] = t.color;
    let plain = [
        quad[0],
        quad[1],
        quad[2],
        quad[3],
        from.x,
        from.y,
        from.z,
        t.radius as f32,
        spot[0] as f32,
        spot[1] as f32,
        pixels as f32,
        depth as f32,
        r,
        g,
        b,
        small as f32,
        sun.x,
        sun.y,
        sun.z,
        0.0,
    ];
    Some(Ball { plain, globe })
}

/// A piece of the picture.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// These of the balls.
    Balls(Range<u32>),
    Star(Who),
    /// Saturn's.
    Ring,
    /// Worlds that break, as pieces: a layer of its own (`belt_mode/broken.rs`).
    Broken,
}

/// Everything in view and in which order it is drawn.
#[derive(Default)]
pub struct Pieces {
    pub balls: Vec<Ball>,
    pub order: Vec<Piece>,
    pub ring: Option<Band>,
    /// What the ring is, also where only its shadow is in view.
    pub now: RingNow,
}

/// The way from `r` to the star that is brightest there: day is on that side. Zero if
/// nothing shines. A star gives about the 3.5th power of its mass in light.
pub fn light(all: &[Thing], r: DVec3) -> DVec3 {
    let there = |t: &Thing| t.gm.max(1e-9).powf(3.5) / (t.r - r).length_squared().max(1e-30);
    let stars = all.iter().filter(|t| t.star);
    let most = stars.max_by(|a, b| there(a).total_cmp(&there(b)));
    most.map_or(DVec3::ZERO, |t| t.r - r)
}

/// Everything in view, what is far away first. Stars are drawn by who asks. The
/// ring comes after Saturn and after all that is seen through it, whether that is
/// nearer than Saturn or not. `mist` and `thrown`: see `ring_draw::band`.
pub fn pieces(view: &View, all: &[Thing], now: &RingNow, mist: f64, thrown: bool) -> Pieces {
    let mut far: Vec<&Thing> = all.iter().collect();
    let away = |t: &Thing| (t.r - view.eye).length_squared();
    far.sort_by(|a, b| away(b).total_cmp(&away(a)));
    let saturn = |t: &&Thing| t.face.is_some_and(|f| f.world == World::Saturn);
    // The player's own moons lie in the ring. It knows by itself where one of them
    // stands before it, so they go first.
    let own = |t: &&Thing| matches!(t.who, Who::Own(_));
    let moons: Vec<Thing> = all.iter().filter(own).copied().collect();
    let mut ring = None;
    let mut last = usize::MAX;
    if let Some(at) = far.iter().position(saturn) {
        let saturn = *far[at];
        ring = ring_draw::band(
            now,
            view,
            &saturn,
            light(all, saturn.r),
            mist,
            &moons,
            thrown,
        );
        // Those nearer than Saturn and behind the ring go first of them.
        let nearer = &mut far[at + 1..];
        let under = |t: &Thing| own(&t) || ring_draw::before(now, &saturn, view.eye, t.r);
        nearer.sort_by_key(|t| !under(t));
        let behind = nearer.partition_point(|t| under(t));
        last = at + behind;
    }
    let (mut balls, mut order) = (vec![], vec![]);
    for (n, t) in far.into_iter().enumerate() {
        if t.star {
            order.push(Piece::Star(t.who));
        } else if let Some(ball) = ball(view, t, light(all, t.r)) {
            let k = balls.len() as u32;
            balls.push(ball);
            match order.last_mut() {
                Some(Piece::Balls(some)) => some.end = k + 1,
                _ => order.push(Piece::Balls(k..k + 1)),
            }
        }
        if n == last {
            order.push(Piece::Ring);
        }
    }
    Pieces {
        balls,
        order,
        ring,
        now: now.clone(),
    }
}

impl Pieces {
    /// `things`, seen by `view`, have no dots of light, or `1 - share` of them.
    pub fn without_dots<'a>(
        &mut self,
        view: &View,
        things: impl Iterator<Item = &'a Thing>,
        share: f32,
    ) {
        for t in things {
            if let Some(k) = self.ball_at(view, t.r) {
                self.balls[k as usize].darken(share);
            }
        }
    }

    /// These balls are not drawn in their turn. Instead there are pieces where the nearest of
    /// them was, or `over` them if they stay.
    pub fn broken(&mut self, some: &[u32], over: bool) {
        let mut order = vec![];
        let last = some.iter().max().copied();
        for piece in std::mem::take(&mut self.order) {
            let Piece::Balls(balls) = piece else {
                order.push(piece);
                continue;
            };
            for k in balls {
                if over || !some.contains(&k) {
                    match order.last_mut() {
                        Some(Piece::Balls(b)) if b.end == k => b.end = k + 1,
                        _ => order.push(Piece::Balls(k..k + 1)),
                    }
                }
                if Some(k) == last {
                    order.push(Piece::Broken);
                }
            }
        }
        self.order = order;
    }

    /// Which of the balls is the one at `r`, if that is in view.
    pub fn ball_at(&self, view: &View, r: DVec3) -> Option<u32> {
        let from = (r - view.eye).as_vec3().to_array();
        let same = |b: &Ball| b.plain[4..7] == from;
        self.balls.iter().position(same).map(|k| k as u32)
    }

    /// What is farther than the Sun and what is nearer, each in the order it is drawn.
    pub fn around_the_sun(&self) -> (&[Piece], &[Piece]) {
        let sun = |p: &Piece| *p == Piece::Star(Who::Sun);
        let at = self.order.iter().position(sun);
        self.order.split_at(at.unwrap_or(self.order.len()))
    }

    /// `some` of the pieces in stages: a new one begins after each of `stops`, which are balls
    /// in the order they are drawn. There is one more than there are stops.
    pub fn stages(some: &[Piece], stops: &[u32]) -> Vec<Vec<Piece>> {
        let mut all = vec![vec![]];
        for piece in some {
            let Piece::Balls(balls) = piece else {
                all.last_mut().expect("one").push(piece.clone());
                continue;
            };
            let mut from = balls.start;
            while let Some(&stop) = stops.get(all.len() - 1).filter(|s| **s < balls.end) {
                all.last_mut()
                    .expect("one")
                    .push(Piece::Balls(from..stop + 1));
                all.push(vec![]);
                from = stop + 1;
            }
            if from < balls.end {
                let rest = Piece::Balls(from..balls.end);
                all.last_mut().expect("one").push(rest);
            }
        }
        all.resize(stops.len() + 1, vec![]);
        all
    }

    /// The same for a card that has been given its camera in another frame, as inside
    /// Saturn's ring: `axes` are its directions, `long` its unit of length, and there the
    /// camera is at `eye`. What has a map does not go by that camera.
    pub fn within(mut self, axes: &[DVec3; 3], long: f64, eye: DVec3) -> Self {
        for ball in &mut self.balls {
            let along = |v: &[f32]| {
                let v = DVec3::from([0, 1, 2].map(|k| v[k] as f64));
                DVec3::from(axes.map(|a| v.dot(a)))
            };
            let middle = (along(&ball.plain[4..7]) / long + eye).as_vec3();
            let sun = along(&ball.plain[16..19]).as_vec3();
            ball.plain[4..7].copy_from_slice(&middle.to_array());
            ball.plain[7] = (ball.plain[7] as f64 / long) as f32;
            ball.plain[16..19].copy_from_slice(&sun.to_array());
        }
        self
    }
}

/// The pipelines, and what they read.
pub struct FlightPass {
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
    layout: wgpu::BindGroupLayout,
    world: wgpu::RenderPipeline,
    dust: wgpu::RenderPipeline,
    pub planets: Planets,
}

impl FlightPass {
    pub fn new(
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        module: &wgpu::ShaderModule,
        uniform: &wgpu::Buffer,
        additive: wgpu::BlendState,
    ) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("worlds"),
            size: (MOST * WORDS * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("worlds"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                uniform_entry(),
            ],
        });
        let bind = bind(device, &layout, buffer.as_entire_buffer_binding(), uniform);
        let pipe = |vs, fs, blend, depth| {
            let tri = wgpu::PrimitiveTopology::TriangleList;
            pipeline(
                device,
                module,
                &layout,
                vs,
                fs,
                HDR_FORMAT,
                Some(blend),
                tri,
                Some(depth),
            )
        };
        let near = wgpu::CompareFunction::GreaterEqual;
        let over = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        Self {
            planets: Planets::new(device, queue),
            world: pipe("world_vs", "world_fs", over, (true, near)),
            dust: pipe(
                "tone_vs",
                "dust_fs",
                additive,
                (false, wgpu::CompareFunction::Always),
            ),
            buffer,
            bind,
            layout,
        }
    }

    /// `camera`: as in [`Planets::prepare`].
    pub fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: ([f32; 4], [f32; 4], (u32, u32)),
        pieces: &Pieces,
        grains: Option<(Grains, wgpu::BufferBinding<'_>)>,
    ) {
        let balls = &pieces.balls;
        let globes: Vec<_> = balls.iter().map(|b| b.globe).collect();
        let ring = (&pieces.now, pieces.ring.as_ref(), grains);
        self.planets.prepare(device, queue, camera, &globes, ring);
        let words = balls.iter().take(MOST).flat_map(|b| b.plain);
        let bytes: Vec<u8> = words.flat_map(|x| x.to_le_bytes()).collect();
        if !bytes.is_empty() {
            queue.write_buffer(&self.buffer, 0, &bytes);
        }
    }

    /// What the asteroids' counters in `image` are drawn with.
    pub fn dust(
        &self,
        device: &wgpu::Device,
        uniform: &wgpu::Buffer,
        image: wgpu::BufferBinding<'_>,
    ) -> wgpu::BindGroup {
        bind(device, &self.layout, image, uniform)
    }

    /// The asteroids. What is solid is drawn over them: the camera is never so
    /// close to a body that asteroids between the two could be told from others.
    pub fn draw_dust(&self, pass: &mut wgpu::RenderPass, dust: &wgpu::BindGroup) {
        pass.set_pipeline(&self.dust);
        pass.set_bind_group(0, dust, &[]);
        pass.draw(0..3, 0..1);
    }

    pub fn draw_balls(&self, pass: &mut wgpu::RenderPass, some: &Range<u32>) {
        for k in some.start..some.end.min(MOST as u32) {
            if !self.planets.draw(pass, k) {
                pass.set_pipeline(&self.world);
                pass.set_bind_group(0, &self.bind, &[]);
                pass.draw(0..6, k..k + 1);
            }
        }
    }
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: wgpu::BufferBinding<'_>,
    uniform: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("worlds"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(buffer),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: uniform.as_entire_binding(),
            },
        ],
    })
}
