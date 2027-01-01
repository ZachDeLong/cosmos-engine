//! What the card makes of a planet, against f64 and against what is known of it.

use super::*;
use crate::render::flight::{Flight, Who};
use crate::render::flight_draw::ball;
use crate::render::planet_map::{WORLDS, pixels, spot, way};
use crate::test_gpu;
use cosmos_gpu::GpuContext;
use cosmos_reference::planets::{UNIT_KM, place};
use std::time::Instant;

#[path = "tests/moons.rs"]
mod moons;
#[path = "tests/saturn.rs"]
mod saturn;

/// 22 December 2026.
const DAY: f64 = 2_461_396.5;
pub const SIZE: (u32, u32) = (960, 540);

/// Planets drawn into a picture of floating-point numbers that can be read.
pub struct Easel {
    ctx: &'static GpuContext,
    pub planets: Planets,
    hdr: wgpu::Texture,
    depth: wgpu::TextureView,
    size: (u32, u32),
    /// Draw Saturn's ring too.
    pub ring: bool,
    /// What it is.
    pub now: RingNow,
}

impl Easel {
    pub fn new(ctx: &'static GpuContext) -> Self {
        Self::sized(ctx, SIZE)
    }

    pub fn sized(ctx: &'static GpuContext, size: (u32, u32)) -> Self {
        let picture = |format, usage| {
            ctx.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        };
        let hdr = picture(HDR_FORMAT, wgpu::TextureUsages::COPY_SRC);
        let depth = picture(DEPTH_FORMAT, wgpu::TextureUsages::empty());
        let mut planets = Planets::new(&ctx.device, &ctx.queue);
        planets.look_in(None);
        Self {
            ctx,
            planets,
            hdr,
            depth: depth.create_view(&Default::default()),
            size,
            ring: false,
            now: RingNow::default(),
        }
    }

    /// `things` from `view`, encoded.
    fn paint(&mut self, view: &View, things: &[Thing]) -> wgpu::CommandEncoder {
        let balls = things
            .iter()
            .map(|t| ball(view, t, -t.r).and_then(|b| b.globe()));
        let globes: Vec<_> = balls.collect();
        let ringed = things.iter().filter(|_| self.ring);
        let band = ringed
            .filter_map(|t| ring_draw::band(&self.now, view, t, -t.r, 0.0, &[], false))
            .next();
        self.encode(view, &globes, band.as_ref(), None)
    }

    /// Nothing but Saturn's ring.
    pub fn only_ring(&mut self, view: &View, band: Option<&Band>) -> Vec<[f32; 4]> {
        self.ring_from(view, band, None)
    }

    /// The same from its particles, if there are any.
    pub fn ring_from(
        &mut self,
        view: &View,
        band: Option<&Band>,
        grains: Option<(Grains, wgpu::BufferBinding<'_>)>,
    ) -> Vec<[f32; 4]> {
        let enc = self.encode(view, &[], band, grains);
        self.read(enc)
    }

    pub fn ctx(&self) -> &'static GpuContext {
        self.ctx
    }

    fn encode(
        &mut self,
        view: &View,
        globes: &[Option<(Body, Globe)>],
        band: Option<&Band>,
        grains: Option<(Grains, wgpu::BufferBinding<'_>)>,
    ) -> wgpu::CommandEncoder {
        let (device, queue) = (&self.ctx.device, &self.ctx.queue);
        let four = |v: DVec3, w: f64| [v.x as f32, v.y as f32, v.z as f32, w as f32];
        let camera = (
            four(view.right, view.tan[0]),
            four(view.up, view.tan[1]),
            self.size,
        );
        // Another map goes to the card in parts, a part a picture.
        let mut parts = 0;
        loop {
            let ring = (&self.now, band, grains.clone());
            self.planets.prepare(device, queue, camera, globes, ring);
            if band.is_none() || self.planets.has_ring(&self.now) {
                break;
            }
            parts += 1;
            assert!(parts < 1000, "the map never comes");
        }
        let mut enc = device.create_command_encoder(&Default::default());
        let target = self.hdr.create_view(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            for k in 0..globes.len() as u32 {
                self.planets.draw(&mut pass, k);
            }
            self.planets.draw_ring(&mut pass);
        }
        enc
    }

    /// Milliseconds until the card has drawn it, from idle to idle.
    pub fn time(&mut self, view: &View, things: &[Thing]) -> f64 {
        let begun = Instant::now();
        let enc = self.paint(view, things);
        self.ctx.queue.submit([enc.finish()]);
        let done = self.ctx.device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("poll");
        begun.elapsed().as_secs_f64() * 1e3
    }

    /// The same, read back: each pixel's red, green, blue and cover.
    pub fn draw(&mut self, view: &View, things: &[Thing]) -> Vec<[f32; 4]> {
        let enc = self.paint(view, things);
        self.read(enc)
    }

    fn read(&self, mut enc: wgpu::CommandEncoder) -> Vec<[f32; 4]> {
        let (device, queue) = (&self.ctx.device, &self.ctx.queue);
        let row = SIZE.0 * 8;
        assert_eq!(row % 256, 0);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * SIZE.1) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            self.hdr.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            self.hdr.size(),
        );
        queue.submit([enc.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        let done = device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("poll");
        let data = buffer.slice(..).get_mapped_range().expect("mapped");
        let half = |b: &[u8]| from_half(u16::from_le_bytes([b[0], b[1]]));
        let texel = |t: &[u8; 8]| std::array::from_fn(|k| half(&t[2 * k..]));
        data.as_chunks::<8>().0.iter().map(texel).collect()
    }

    /// Draw until the maps of `things` are there: the small or the sharp ones.
    pub fn ready(&mut self, view: &View, things: &[Thing], sharp: bool) {
        let begun = Instant::now();
        let there = |p: &Planets, t: &Thing| {
            let b = &p.bodies[t.face.unwrap().body().number()];
            if sharp {
                b.sharp.is_some() && b.shows >= 1.0
            } else {
                b.small.is_some()
            }
        };
        while !things.iter().all(|t| there(&self.planets, t)) {
            self.draw(view, things);
            for t in things.iter().filter(|_| sharp) {
                let body = t.face.unwrap().body();
                let failed = self.planets.bodies[body.number()].failed;
                assert!(!failed, "{:?}", trouble(body));
            }
            assert!(begun.elapsed().as_secs() < 60, "the maps never came");
        }
    }
}

fn from_half(h: u16) -> f32 {
    let (sign, e, m) = (h >> 15, (h >> 10) & 31, (h & 1023) as f32);
    let x = match e {
        0 => m * 2f32.powi(-24),
        31 if m > 0.0 => f32::NAN,
        31 => f32::INFINITY,
        e => (1024.0 + m) * 2f32.powi(e as i32 - 25),
    };
    if sign == 1 { -x } else { x }
}

pub fn thing(world: World, date: f64) -> Thing {
    let r = place(world, date);
    Thing {
        who: Who::Drawn(world),
        r: DVec3::new(r.x, r.y, r.z),
        radius: world.facts().radius_km / UNIT_KM,
        gm: world.gm(),
        star: false,
        color: [0.4; 3],
        face: Some(Face::new(world, date, 0.0, false)),
        name: world.facts().name,
    }
}

/// A camera `far` mean radii from the middle of `t`, on the way `from`.
pub fn camera(t: &Thing, from: DVec3, far: f64) -> View {
    let mut f = Flight::new();
    f.look_from(t.r + from.normalize() * (far * t.radius), t.r, [0.0; 2]);
    f.view(SIZE)
}

/// The place on the ground at a latitude (of the way up) and an east longitude in
/// degrees, from the Sun, and the way up there.
fn ground(t: &Thing, lat: f64, lon: f64) -> (DVec3, DVec3) {
    let face = t.face.unwrap();
    let ((sa, ca), (so, co)) = (lat.to_radians().sin_cos(), lon.to_radians().sin_cos());
    let [x, y, z] = face.axes;
    let up = (x * co + y * so) * ca + z * sa;
    // The ellipsoid's point with that way up.
    let (a, b) = radii_km(face.world);
    let long = ((a * ca).powi(2) + (b * sa).powi(2)).sqrt();
    let r = ((x * co + y * so) * (a * a * ca) + z * (b * b * sa)) / long;
    (t.r + r / UNIT_KM, up)
}

/// A folder of maps that are black with white marks of some degrees at the places
/// `marks`, one file for each of `worlds`.
fn marked(worlds: &[World], marks: &[(f64, f64)], degrees: f64) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("cosmos-marks-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let size = 512u32;
    let white = |face, x, y| {
        let [dx, dy, dz] = way(face, x as f64 + 0.5, y as f64 + 0.5, size);
        let d = DVec3::new(dx, dy, dz).normalize();
        let near = |&(lat, lon): &(f64, f64)| {
            let (lat, lon) = (lat.to_radians(), lon.to_radians());
            let m = DVec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
            d.angle_between(m).to_degrees() < degrees
        };
        marks.iter().any(near)
    };
    let faces = std::array::from_fn(|face| {
        let at = |k: u32| {
            if white(face, k % size, k / size) {
                [250u8; 3]
            } else {
                [3; 3]
            }
        };
        let data: Vec<u8> = (0..size * size).flat_map(at).collect();
        let mut out = vec![];
        let e = jpeg_encoder::Encoder::new(&mut out, 95);
        let (w, kind) = (size as u16, jpeg_encoder::ColorType::Rgb);
        e.encode(&data, w, w, kind).unwrap();
        out
    });
    let layer = Layer {
        kind: Kind::Colour,
        face: size,
        range: 1.0,
        faces,
    };
    for w in worlds {
        let map = Map {
            body: (*w).into(),
            layers: vec![layer.clone()],
        };
        let name = format!("{}.map", w.facts().name.to_lowercase());
        std::fs::write(folder.join(name), map.encode()).unwrap();
    }
    folder
}

/// Marks on maps are drawn where f64 puts those places: on every face of the cube,
/// at the poles, on round bodies and on flattened ones, turned for the day.
#[test]
fn a_place_on_a_map_is_where_it_should_be() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let marks = [
        (0.0, 0.0),
        (51.48, 0.0),
        (-43.3, -11.2),
        (18.65, -133.8),
        (-22.4, 100.0),
        (0.0, 90.0),
        // Not north of the equator: there the shadow of Saturn's ring cuts it in two.
        (-5.0, 179.6),
        (-3.0, -91.0),
        (89.99, 0.0),
        (-89.99, 0.0),
        (44.0, 46.0),
        (-37.0, -137.0),
    ];
    let worlds = [World::Moon, World::Saturn, World::Jupiter, World::Mars];
    let folder = marked(&worlds, &marks, 1.6);
    easel.planets.look_in(Some(folder.clone()));
    let mut worst = 0.0f64;
    for world in worlds {
        for (k, (lat, lon)) in marks.into_iter().enumerate() {
            // At an hour when that place is in the light.
            let day = |h: usize| thing(world, DAY + h as f64 * 0.37 + k as f64);
            let bright = |t: &Thing| ground(t, lat, lon).1.dot(-t.r.normalize());
            let t = (0..80)
                .map(day)
                .max_by(|a, b| bright(a).total_cmp(&bright(b)));
            let t = t.unwrap();
            let (p, up) = ground(&t, lat, lon);
            if bright(&t) < 0.12 {
                continue;
            }
            // Seen from a little beside straight above.
            let side = up.any_orthonormal_vector();
            for lean in [0.0, 0.7] {
                let view = camera(&t, up + side * lean, 4.0);
                easel.ready(&view, &[t], true);
                let picture = easel.draw(&view, &[t]);
                let [x, y, _] = view.place(p).unwrap();
                let (mut sum, mut at) = (0.0, [0.0; 2]);
                for j in -14..=14 {
                    for i in -14..=14 {
                        let (px, py) = ((x as i32 + i) as usize, (y as i32 + j) as usize);
                        let c = picture[py * SIZE.0 as usize + px];
                        let light = ((c[0] + c[1] + c[2]) as f64 - 0.02).max(0.0);
                        sum += light;
                        at[0] += light * (px as f64 + 0.5);
                        at[1] += light * (py as f64 + 0.5);
                    }
                }
                assert!(sum > 3.0, "{world:?}: nothing at {lat}, {lon}");
                let off = (at[0] / sum - x).hypot(at[1] / sum - y);
                worst = worst.max(off);
                assert!(
                    off < 0.45,
                    "{world:?} {lat}, {lon}, lean {lean}: {off} pixels"
                );
            }
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
    println!("{worst:.2} pixels at most, where the radius is some 200");
}

/// The bright side is the one that faces the Sun, whatever body it is, whenever,
/// and from wherever one looks; the night is dark; nothing is no number; and the
/// disc has the size it should have.
#[test]
fn the_lit_side_faces_the_sun() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    for world in WORLDS {
        for k in 0..14 {
            let t = thing(world, DAY + k as f64 * 131.3);
            let sun = -t.r.normalize();
            let (sy, cy) = (k as f64 * 0.9).sin_cos();
            let side = sun.any_orthonormal_vector();
            let from = sun * cy + (side + sun.cross(side) * 0.4).normalize() * sy;
            let view = camera(&t, from, 5.0);
            easel.ready(&view, &[t], false);
            let picture = easel.draw(&view, &[t]);
            assert!(picture.iter().flatten().all(|x| x.is_finite() && *x >= 0.0));
            let (mut sum, mut at, mut cover) = (0.0, [0.0; 2], 0.0);
            let half = [SIZE.0 as f64 * 0.5, SIZE.1 as f64 * 0.5];
            for (i, c) in picture.iter().enumerate() {
                let (x, y) = (i % SIZE.0 as usize, i / SIZE.0 as usize);
                let light = (c[0] + c[1] + c[2]) as f64;
                sum += light;
                at[0] += light * (x as f64 + 0.5 - half[0]);
                at[1] += light * (y as f64 + 0.5 - half[1]);
                cover += c[3] as f64;
            }
            let radius = view.pixels(&t);
            let should = std::f64::consts::PI * radius * radius;
            assert!(
                (cover / should - 1.0).abs() < 0.09,
                "{world:?}: {}",
                cover / should
            );
            // From the Sun's side the light has its middle in the disc's.
            let across = [sun.dot(view.right), -sun.dot(view.up)];
            let aside = across[0].hypot(across[1]);
            let to = (at[0] * across[0] + at[1] * across[1]) / (sum * radius * aside);
            if aside > 0.35 && cy > -0.9 {
                assert!(to > 0.08, "{world:?} from {from}: {to}");
                let off = (at[0] * across[1] - at[1] * across[0]) / (sum * radius * aside);
                // Across Saturn lies the shadow of its ring.
                let most = if world == World::Saturn { 0.3 } else { 0.16 };
                assert!(off.abs() < most, "{world:?} from {from}: {off} aside");
            }
            // The place farthest from the Sun, if it is in sight, is dark.
            if let Some([x, y, _]) = view
                .place(t.r - sun * t.radius)
                .filter(|_| from.dot(sun) < -0.2)
            {
                let c = picture[y as usize * SIZE.0 as usize + x as usize];
                let light = c[0] + c[1] + c[2];
                let most = if world == World::Earth { 1.6 } else { 0.02 };
                assert!(light < most, "{world:?}: {light} at midnight");
            }
        }
    }
}

/// The ring's light on Saturn's night side fades out as the day begins, and no line
/// shows where it ends. Seen by itself: a picture with it less one without.
#[test]
fn the_rings_light_ends_without_a_line() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let t = thing(World::Saturn, DAY);
    let sun = -t.r.normalize();
    // On the half that looks at the ring's lit side the ring throws no shadow.
    let north = sun.dot(t.face.unwrap().axes[2]).signum();
    let high = |lat: f64, lon: usize| ground(&t, lat * north, lon as f64).1.dot(sun);
    for lat in [20.0, 45.0] {
        for (day, light) in [(-0.1, true), (0.2, true), (0.5, false)] {
            let off = |lon: &usize| (high(lat, *lon) - day).abs();
            let lon = (0..360).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap();
            let view = camera(&t, ground(&t, lat * north, lon as f64).1, 1.5);
            easel.ready(&view, &[t], false);
            let with = ball(&view, &t, sun).and_then(|b| b.globe());
            let without = with.map(|(w, mut g)| {
                // `Globe::ring.z`: there is one.
                g[50] = 0.0;
                (w, g)
            });
            let mut look = |g| {
                let enc = easel.encode(&view, &[g], None, None);
                easel.read(enc)
            };
            let (with, without) = (look(with), look(without));
            // Below zero is the ring's shadow, on the other half.
            let own = with.iter().zip(&without);
            let own = own.map(|(a, b)| (a[1] - b[1]).max(0.0));
            let own: Vec<f32> = own.collect();
            let most = own.iter().copied().fold(0.0, f32::max);
            let wide = SIZE.0 as usize;
            let beside = own.chunks(wide).flat_map(|row| row.iter().zip(&row[1..]));
            let steps = beside.chain(own.iter().zip(&own[wide..]));
            let jump = steps.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            let at = with[(SIZE.1 / 2 * SIZE.0 + SIZE.0 / 2) as usize][1];
            println!("{lat}, {day}: {at:.4}, the ring at most {most:.5}, jumps {jump:.5}");
            assert!(!light || most > 0.004, "no light of the ring: {most}");
            // The picture's own numbers are a 2,000th to a 4,000th apart there.
            assert!(jump < 1e-3, "{lat}, {day}: a line of {jump}");
        }
    }
}

/// Numbers, all of them, and none below zero: as near as one can go, inside of what
/// is drawn, along the ground, over the poles, and as a dot.
#[test]
fn no_place_is_without_a_number() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    for world in WORLDS {
        let mut t = thing(world, DAY);
        for bare in [false, world == World::Venus] {
            t.face = t.face.map(|f| Face {
                bare,
                turns: 0.3,
                ..f
            });
            let [x, y, z] = t.face.unwrap().axes;
            let sun = -t.r.normalize();
            let first = camera(&t, sun, 5.0);
            easel.ready(&first, &[t], false);
            for from in [x, y, z, -z, sun, -sun, sun + z * 1e-4, z + x * 1e-5] {
                for far in [1.001, 4.0 / 3.0, 2.0, 40.0, 900.0, 1e6] {
                    for past in [0.0, 0.6, 1.3] {
                        let eye = t.r + from.normalize() * (far * t.radius);
                        let mut f = Flight::new();
                        f.look_from(eye, t.r, [past, 0.2]);
                        let picture = easel.draw(&f.view(SIZE), &[t]);
                        let good = |c: &[f32; 4]| c.iter().all(|x| x.is_finite() && *x >= 0.0);
                        let bad = picture.iter().position(|c| !good(c));
                        assert!(
                            bad.is_none(),
                            "{world:?} from {from} at {far}, {past}: {:?}",
                            picture[bad.unwrap()]
                        );
                        let much = picture.iter().flatten().copied().fold(0.0, f32::max);
                        assert!(much < 40.0, "{world:?}: {much}");
                    }
                }
            }
        }
    }
}

/// From afar a planet does not shimmer: with the camera moved by parts of a pixel,
/// its light stays the same to about a hundredth, also with the sharp maps.
#[test]
fn from_afar_nothing_shimmers() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let sharp = folder();
    easel.planets.look_in(sharp.clone());
    for world in [
        World::Earth,
        World::Moon,
        World::Mars,
        World::Jupiter,
        World::Mercury,
        World::Saturn,
    ] {
        let t = thing(world, DAY);
        let from = -t.r.normalize() + DVec3::new(0.3, 0.5, 0.2);
        for radius in [9.0, 25.0, 70.0] {
            let far = 1.0 / (radius * camera(&t, from, 4.0).pixel());
            let pixel = camera(&t, from, far).pixel();
            let mut all = vec![];
            let mut light = |k: f64, easel: &mut Easel| {
                let mut f = Flight::new();
                let past = [pixel * k * 0.137, pixel * k * 0.071];
                f.look_from(t.r + from.normalize() * (far * t.radius), t.r, past);
                let picture = easel.draw(&f.view(SIZE), &[t]);
                let c = picture.iter().map(|c| (c[0] + c[1] + c[2]) as f64);
                all.push(c.sum::<f64>());
            };
            let view = camera(&t, from, far);
            easel.ready(&view, &[t], sharp.is_some());
            (0..24).for_each(|k| light(k as f64, &mut easel));
            let mean = all.iter().sum::<f64>() / all.len() as f64;
            let off = all
                .iter()
                .map(|x| (x / mean - 1.0).abs())
                .fold(0.0, f64::max);
            println!("{world:?}, {radius} pixels: {:.2}%", off * 100.0);
            // A disc of a few pixels has few of them at its edge.
            let most = if radius < 12.0 { 0.025 } else { 0.012 };
            assert!(off < most, "{world:?} at {radius} pixels: {off}");
        }
    }
}

/// No frame hands more to the card than it may, however large a face is, with and
/// without compressed textures, and what arrives in parts is the same map.
#[test]
fn a_frame_hands_over_no_more_than_it_may() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let marks = [(10.0, 20.0), (-35.0, 100.0), (0.0, -91.0), (89.0, 0.0)];
    let folder = marked(&[World::Mars], &marks, 9.0);
    let t = thing(World::Mars, DAY);
    let from = -t.r.normalize() + DVec3::new(0.3, 0.2, 0.4);
    let view = camera(&t, from, 3.0);
    for packed in [true, false] {
        let mut pictures = vec![];
        // A face of 512 pixels has 256 kB packed and 1 MB plain. The last limit is
        // not a whole number of rows.
        for most in [usize::MAX >> 1, 100_000, 33_333] {
            let mut easel = Easel::new(ctx);
            easel.planets.hand_over(most, packed);
            easel.ready(&view, &[t], false);
            // The small maps of the others too.
            while !easel.planets.coming.is_empty() {
                easel.draw(&view, &[t]);
            }
            easel.planets.look_in(Some(folder.clone()));
            let (mut frames, mut all) = (0, 0);
            while !easel.planets.is_sharp(World::Mars) {
                easel.draw(&view, &[t]);
                let handed = easel.planets.handed;
                assert!(handed <= most, "{handed} bytes in a frame, for {most}");
                frames += (handed > 0) as usize;
                all += handed;
                assert!(trouble(World::Mars).is_none());
            }
            let should = planet_map::room(Kind::Colour, 512, easel.planets.packed);
            assert_eq!(all as u64, should, "all of it, and once");
            println!("packed {packed}, at most {most}: {all} bytes in {frames} frames");
            assert!(frames >= all.div_ceil(most));
            easel.ready(&view, &[t], true);
            pictures.push(easel.draw(&view, &[t]));
        }
        assert!(pictures.iter().all(|p| *p == pictures[0]), "another map");
        assert!(pictures[0].iter().any(|c| c[0] > 0.5));
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// On a card without room a body keeps its small map and says why, a sharp one that nobody
/// looks at makes room, and once there is enough the sharp one comes and the words go.
#[test]
fn a_full_card_keeps_the_small_map() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = marked(&[World::Mars, World::Moon], &[(10.0, 20.0)], 9.0);
    let look = |t: &Thing| camera(t, -t.r.normalize(), 3.0);
    let (mars, moon) = (thing(World::Mars, DAY), thing(World::Moon, DAY));
    let mut easel = Easel::new(ctx);
    easel.planets.look_in(Some(folder.clone()));
    easel.ready(&look(&moon), &[moon], true);
    easel.planets.leaves = 1 << 50;
    let begun = std::time::Instant::now();
    let mut picture = vec![];
    while trouble(World::Mars).is_none() || easel.planets.is_sharp(World::Moon) {
        picture = easel.draw(&look(&mars), &[mars]);
        assert!(begun.elapsed().as_secs() < 60, "{:?}", trouble(World::Mars));
    }
    assert_eq!(trouble(World::Mars).as_deref(), Some(SHORT));
    assert!(!easel.planets.is_sharp(World::Mars));
    assert!(
        picture.iter().any(|c| c[0] > 0.05),
        "it is there all the same"
    );
    // It is asked again, but not in every frame.
    easel.draw(&look(&mars), &[mars]);
    assert!(easel.planets.coming.iter().all(|c| !c.sharp));
    easel.planets.leaves = 0;
    easel.planets.frame += AGAIN;
    easel.ready(&look(&mars), &[mars], true);
    assert!(easel.planets.is_sharp(World::Mars) && trouble(World::Mars).is_none());
    std::fs::remove_dir_all(folder).unwrap();
}

/// A driver that refuses a map its memory does not end the program, nor the pictures.
#[test]
fn a_refused_map_ends_nothing() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let limits = ctx.device.limits();
    let wide = limits.max_texture_dimension_2d.min(16_384);
    let huge = || {
        ctx.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("more than any card has"),
            size: wgpu::Extent3d {
                width: wide,
                height: wide,
                depth_or_array_layers: limits.max_texture_array_layers.min(256),
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    };
    assert!(if_it_fits(&ctx.device, huge).is_none(), "256 GB");
    let small = || texture(&ctx.device, format(Kind::Colour, false), 512);
    assert!(if_it_fits(&ctx.device, small).is_some());
    let t = thing(World::Mars, DAY);
    let view = camera(&t, -t.r.normalize(), 3.0);
    let mut easel = Easel::new(ctx);
    easel.ready(&view, &[t], false);
    assert!(easel.draw(&view, &[t]).iter().any(|c| c[0] > 0.05));
}

/// What a close flight past each body costs at 1920 x 1080, with its sharp map, and
/// how long the frames are in which maps come in.
#[test]
#[ignore = "a measurement"]
fn frame_times_past_each_planet() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::sized(ctx, (1920, 1080));
    easel.planets.look_in(folder());
    println!("{}", ctx.adapter_summary());
    let say = |what: &str, mut all: Vec<f64>| {
        all.sort_by(f64::total_cmp);
        let at = |x: f64| all[((all.len() - 1) as f64 * x) as usize];
        println!(
            "  {what:<26} {:>4} frames, median {:>6.2} ms, 95% {:>6.2}, longest {:>6.2}",
            all.len(),
            at(0.5),
            at(0.95),
            at(1.0)
        );
    };
    for world in WORLDS {
        let t = thing(world, DAY);
        let sun = -t.r.normalize();
        let side = sun.any_orthonormal_vector();
        // Past it: from 30 radii down to a third of a radius over the ground, a
        // quarter of the way round, and away.
        let view = |k: usize| {
            let x = k as f64 / 299.0 * 2.0 - 1.0;
            let far = 4.0 / 3.0 * (22.0f64).powf(x * x);
            let from = sun * (x * 1.2 + 0.4).cos() + side * (x * 1.2 + 0.4).sin();
            let mut f = Flight::new();
            f.look_from(t.r + from * (far * t.radius), t.r, [0.0; 2]);
            f.view((1920, 1080))
        };
        println!("{}", t.name);
        let (mut coming, begun) = (vec![], Instant::now());
        while easel.planets.bodies[Body::from(world).number()]
            .sharp
            .is_none()
        {
            coming.push(easel.time(&view(100), &[t]));
            assert!(begun.elapsed().as_secs() < 60);
        }
        let took = begun.elapsed().as_secs_f64();
        say("while its map comes", coming);
        say(
            "past it",
            (0..300).map(|k| easel.time(&view(k), &[t])).collect(),
        );
        println!(
            "  its map came in {took:.2} s; {} MB of sharp maps on the card",
            easel.planets.bytes() >> 20
        );
    }
}

/// A fine map that comes while a body is small on the screen is as sharp at once as the small
/// map was. It began from a blur, and a moon lost its craters for half a second.
#[test]
fn a_fine_map_begins_as_sharp_as_the_one_before_it() {
    // A moon in the first ring's opening, 64 pixels in radius.
    assert_eq!(begins(64.0, 128), 1.0);
    // Close up the small one is coarse, and the fine one comes out of it.
    let near = begins(400.0, 128);
    let texel = std::f32::consts::FRAC_PI_2 * 400.0 / 128.0;
    assert!(
        (8f32.powf(1.0 - near) - texel).abs() < 0.01 * texel,
        "{near}"
    );
    assert_eq!((begins(2000.0, 128), begins(64.0, 0)), (0.0, 0.0));
}

/// A globe that turns fast looks as the mean of many pictures of it, each turned a little
/// further, and no edge of the cube that its map is laid out on shows. `COSMOS_MAPS` for the
/// sharp maps, `COSMOS_PICTURES` for a folder to look at them.
#[test]
fn what_turns_fast_is_smeared_without_an_edge() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let maps = std::env::var_os("COSMOS_MAPS").map(PathBuf::from);
    easel.planets.look_in(maps.clone());
    let to = std::env::var_os("COSMOS_PICTURES").map(PathBuf::from);
    let mut bad = vec![];
    // How much of an edge there may be, up to 0.87 radians a picture and at 3. In one long
    // smear it was 1.0 to 1.5 and 0.84 for Earth, whose clouds are full of small bright spots,
    // 0.23 to 0.63 for Jupiter and 0.07 to 0.32 for Saturn.
    let worlds = [
        (World::Earth, 0.75, 0.5),
        (World::Jupiter, 0.12, 0.35),
        (World::Saturn, 0.05, 0.13),
    ];
    for (world, most, fastest) in worlds {
        let mut t = thing(world, DAY);
        let sun = -t.r.normalize();
        let side = sun.cross(DVec3::Z).normalize();
        // Half of it by day, half by night, and a corner of the cube in the day.
        let view = camera(&t, sun * 0.35 + side + DVec3::Z * 0.45, 2.9);
        easel.ready(&view, &[t], maps.is_some());
        let face = t.face.unwrap();
        for turn in [0.02, 0.07, 0.2, 0.42, 0.87, 3.0] {
            const MANY: usize = 96;
            let mut truth = vec![0.0; (SIZE.0 * SIZE.1) as usize];
            for k in 0..MANY {
                let by = turn * ((k as f64 + 0.5) / MANY as f64 - 0.5);
                let (s, c) = by.sin_cos();
                let [x, y, z] = face.axes;
                let axes = [x * c + y * s, y * c - x * s, z];
                t.face = Some(Face { axes, ..face });
                for (sum, p) in truth.iter_mut().zip(easel.draw(&view, &[t])) {
                    *sum += (p[0] + p[1] + p[2]) as f64 / (3 * MANY) as f64;
                }
            }
            t.face = Some(Face {
                turns: turn,
                ..face
            });
            let drawn = easel.draw(&view, &[t]);
            let is: Vec<f64> = drawn
                .iter()
                .map(|p| (p[0] + p[1] + p[2]) as f64 / 3.0)
                .collect();
            if let Some(to) = &to {
                std::fs::create_dir_all(to).unwrap();
                let light = |v: f64| (255.0 * (v * 1.2).clamp(0.0, 1.0).powf(1.0 / 2.2)) as u8;
                for (what, v) in [("drawn", &is), ("truth", &truth)] {
                    let grey: Vec<u8> = v.iter().map(|v| light(*v)).collect();
                    let name = format!("{}-{turn}-{what}.pgm", face.world.facts().name);
                    let head = format!("P5 {} {} 255\n", SIZE.0, SIZE.1).into_bytes();
                    std::fs::write(to.join(name), [head, grey].concat()).unwrap();
                }
            }
            // An edge: what is off changes at once from one pixel to the third beside it.
            let wide = SIZE.0 as usize;
            let off: Vec<f64> = is.iter().zip(&truth).map(|(a, b)| a - b).collect();
            let lit = |k: usize| drawn[k][3] > 0.99;
            let mean = truth.iter().sum::<f64>() / drawn.iter().map(|p| p[3] as f64).sum::<f64>();
            let mut steps = vec![];
            for k in 3 * wide..off.len() - 3 * wide {
                if lit(k - 3) && lit(k + 3) && lit(k - 3 * wide) && lit(k + 3 * wide) {
                    let (a, b) = (off[k + 3] - off[k], off[k + 3 * wide] - off[k]);
                    steps.push(a.abs().max(b.abs()) / mean);
                }
            }
            steps.sort_by(f64::total_cmp);
            let edge = steps[steps.len() * 995 / 1000];
            let name = face.world.facts().name;
            let mut took: Vec<f64> = (0..15).map(|_| easel.time(&view, &[t])).collect();
            took.sort_by(f64::total_cmp);
            println!(
                "{name}, turns by {turn}: an edge of {edge:.3} of its mean light, {:.2} ms",
                took[7]
            );
            // Below that there is one look, as ever. Slow cards take fewer.
            let most = if turn > 1.0 { fastest } else { most };
            if turn > 0.03 && edge > most && !easel.planets.slow {
                bad.push((name, turn, edge));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// Two versions of the program in one folder find each its own maps first.
#[test]
fn a_version_finds_its_own_maps() {
    let at = |exe: &str| beside(&Path::new("opt").join(exe));
    let opt = |name: &str| Path::new("opt").join(name);
    assert_eq!(at("cosmos-saturn.exe"), [opt("maps-saturn"), opt("maps")]);
    assert_eq!(at("another.exe"), [opt("maps")]);
}

/// A map that is damaged, missing or another body's is told of, and the planet
/// keeps its small one.
#[test]
fn a_bad_file_leaves_the_small_map() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut easel = Easel::new(ctx);
    let folder = marked(&[World::Mars, World::Moon], &[(0.0, 0.0)], 5.0);
    let mars = std::fs::read(folder.join("mars.map")).unwrap();
    std::fs::write(folder.join("moon.map"), &mars).unwrap();
    let mut bad = mars.clone();
    bad[mars.len() / 2] ^= 1;
    std::fs::write(folder.join("mars.map"), bad).unwrap();
    for (world, why) in [
        (World::Mars, "checksum"),
        (World::Moon, "another body"),
        (World::Venus, "venus.map"),
    ] {
        easel.planets.look_in(Some(folder.clone()));
        let t = thing(world, DAY);
        let view = camera(&t, -t.r, 4.0);
        easel.ready(&view, &[t], false);
        let begun = Instant::now();
        while trouble(world).is_none() {
            easel.draw(&view, &[t]);
            assert!(begun.elapsed().as_secs() < 20);
        }
        let said = trouble(world).unwrap();
        assert!(said.contains(why), "{said}");
        let picture = easel.draw(&view, &[t]);
        let middle = picture[(SIZE.1 / 2 * SIZE.0 + SIZE.0 / 2) as usize];
        assert!(middle[3] > 0.99 && middle[0] > 0.05, "{middle:?}");
        assert!(!easel.planets.is_sharp(world));
    }
    easel.planets.look_in(None);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Saturn's map of an earlier version is used, and it is said that it shows less.
#[test]
fn an_old_map_of_saturn_is_told_of() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = marked(&[World::Saturn, World::Mars], &[(0.0, 0.0)], 5.0);
    let mut saturn = read(&folder, World::Saturn).unwrap();
    assert!(outdated(&saturn).unwrap().contains("old"));
    assert_eq!(outdated(&read(&folder, World::Mars).unwrap()), None);
    let mut fine = saturn.layers[0].clone();
    fine.kind = Kind::Slopes;
    saturn.layers.push(fine);
    assert_eq!(outdated(&saturn), None);
    let mut easel = Easel::new(ctx);
    easel.planets.look_in(Some(folder.clone()));
    let t = thing(World::Saturn, DAY);
    let view = camera(&t, -t.r, 4.0);
    easel.ready(&view, &[t], true);
    assert!(easel.planets.is_sharp(World::Saturn));
    assert!(trouble(World::Saturn).unwrap().contains("old"));
    easel.planets.look_in(None);
    std::fs::remove_dir_all(folder).unwrap();
}

// ------------------------------------------------------------------ the maps themselves

/// A body's small map, unpacked: each layer's kind, pixels a face, and faces, and the
/// range of its slopes.
struct Chart(Vec<(Kind, usize, Vec<Vec<u8>>)>, f64);

impl Chart {
    fn of(world: World) -> Self {
        let maps = planet_map::split(SMALL).unwrap();
        Self::from(maps.iter().find(|m| m.body == world.into()).unwrap())
    }

    fn from(map: &Map) -> Self {
        let faces = |l: &Layer| (0..6).map(|k| pixels(l, k).unwrap()).collect();
        let one = |l: &Layer| (l.kind, l.face as usize, faces(l));
        let range = map.layer(Kind::Slopes).map_or(0.0, |l| l.range as f64);
        Self(map.layers.iter().map(one).collect(), range)
    }

    /// Values of a layer from 0 to 1 at places given in degrees.
    fn at(&self, kind: Kind, places: &[(f64, f64)]) -> Vec<Vec<f64>> {
        let layer = self.0.iter().find(|l| l.0 == kind).expect("a layer");
        let (size, faces) = (layer.1, &layer.2);
        let one = |&(lat, lon): &(f64, f64)| {
            let (lat, lon) = (lat.to_radians(), lon.to_radians());
            let d = [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()];
            let (f, s, t) = spot(d);
            let of = |s: f64| ((s * size as f64) as usize).min(size - 1);
            let k = (of(t) * size + of(s)) * kind.values();
            let all = &faces[f][k..k + kind.values()];
            all.iter().map(|v| *v as f64 / 255.0).collect()
        };
        places.iter().map(one).collect()
    }

    /// The mean of a layer's values within some degrees of a place.
    fn mean(&self, kind: Kind, (lat, lon): (f64, f64), wide: f64) -> Vec<f64> {
        let some: Vec<_> = (0..200)
            .map(|k| {
                let (r, a) = (wide * (k as f64 / 200.0).sqrt(), k as f64 * 2.399_963);
                (
                    lat + r * a.sin(),
                    lon + r * a.cos() / lat.to_radians().cos(),
                )
            })
            .collect();
        let all = self.at(kind, &some);
        let n = all.len() as f64;
        (0..kind.values())
            .map(|v| all.iter().map(|x| x[v]).sum::<f64>() / n)
            .collect()
    }

    /// How steeply the ground rises towards a place from sixteen sides, `off`
    /// degrees away, as a share of the steepest: the mean, and from how many it
    /// does.
    fn inwards(&self, (lat, lon): (f64, f64), off: f64) -> (f64, usize) {
        let sides = (0..16).map(|k| (k as f64 * 22.5f64.to_radians()).sin_cos());
        let one = |(s, c): (f64, f64)| {
            let p = (lat + off * s, lon + off * c / lat.to_radians().cos());
            let v = self.mean(Kind::Slopes, p, 0.5);
            let of = |v: f64| (v * 255.0 - 128.0) / 127.0;
            -(of(v[0]) * c + of(v[1]) * s)
        };
        let all: Vec<f64> = sides.map(one).collect();
        let up = all.iter().filter(|x| **x > 0.0).count();
        (all.iter().sum::<f64>() / 16.0, up)
    }

    /// Metres from a place up to those `wide` degrees away, by the slopes between.
    fn rises(&self, world: World, p: (f64, f64), wide: f64) -> f64 {
        let step = wide / 32.0;
        let metres = step.to_radians() * radii_km(world).0 * 1e3;
        let one = |k: usize| -self.inwards(p, (k as f64 + 0.5) * step).0 * self.1 * metres;
        (0..32).map(one).sum()
    }
}

/// Greenwich: London's lights are on the meridian at 51.5° north, the Channel south
/// of it is water and the land north of it is not. And some more coasts and cities,
/// so that no map is mirrored or turned.
#[test]
fn greenwich_is_where_it_should_be() {
    let earth = Chart::of(World::Earth);
    let night = |p, wide| earth.mean(Kind::Night, p, wide);
    let (lights, water) = (|p| night(p, 0.5)[0], |p| night(p, 0.4)[1]);
    let london = lights((51.5, -0.1));
    assert!(london > 0.28, "London {london}");
    for (dark, p) in [("the North Sea", (56.0, 3.0)), ("the Sahara", (22.0, 9.0))] {
        assert!(lights(p) < 0.12, "{dark}: {}", lights(p));
    }
    for (p, wet) in [
        ((50.2, -1.0), true),
        ((52.3, -1.0), false),
        ((36.0, -8.0), true),
        ((36.0, -5.0), true),
        ((30.0, 31.0), false),
        ((20.0, 38.5), true),
        ((-25.0, 133.0), false),
        ((-25.0, 45.5), false),
        ((-20.0, 42.0), true),
        ((0.0, -75.0), false),
        ((0.0, -83.0), true),
        ((43.0, -87.0), true),
        ((-80.0, 100.0), false),
    ] {
        assert_eq!(water(p) > 0.5, wet, "water at {p:?}: {}", water(p));
    }
    for city in [
        (40.7, -74.0),
        (30.05, 31.2),
        (35.7, 139.7),
        (-23.5, -46.6),
        (28.6, 77.2),
    ] {
        assert!(lights(city) > 0.28, "{city:?}: {}", lights(city));
    }
    // The Andes fall to the west, into the Pacific, faster than to the east.
    let falls = |p| (earth.mean(Kind::Slopes, p, 0.5)[0] * 255.0 - 128.0) / 127.0;
    assert!(falls((-20.0, -69.6)) > 0.05, "{}", falls((-20.0, -69.6)));
}

/// Tycho is a bright young crater at 43.3° south and 11.2° west; Mare Crisium is a
/// dark oval at 17° north, 59° east, and Tsiolkovskiy a dark one on the far side.
#[test]
fn tycho_is_where_it_should_be() {
    let moon = Chart::of(World::Moon);
    let light = |p, wide| moon.mean(Kind::Colour, p, wide)[1];
    let tycho = light((-43.3, -11.2), 1.0);
    let around: f64 = (0..12)
        .map(|k| k as f64 * 30f64.to_radians())
        .map(|a| light((-43.3 + 9.0 * a.sin(), -11.2 + 12.0 * a.cos()), 1.0) / 12.0)
        .sum();
    assert!(tycho > 1.06 * around, "{tycho} in {around}");
    for (sea, p) in [("Crisium", (17.0, 59.1)), ("Tsiolkovskiy", (-20.4, 129.1))] {
        let ((lat, lon), inside) = (p, light(p, 1.2));
        let wide = if sea == "Crisium" { 13.0 } else { 6.0 };
        let beside = [(wide, 0.0), (-wide, 0.0), (0.0, wide), (0.0, -wide)]
            .map(|(a, b): (f64, f64)| light((lat + a, lon + b * 1.2), 1.2));
        let beside = beside.iter().sum::<f64>() / 4.0;
        assert!(inside < 0.9 * beside, "{sea}: {inside} in {beside}");
    }
    // Tycho's wall falls inwards: to the east on its western side.
    let east = |lon| moon.mean(Kind::Slopes, (-43.3, lon), 0.4)[0] * 255.0 - 128.0;
    assert!(
        east(-12.4) < -8.0 && east(-10.0) > 8.0,
        "{} {}",
        east(-12.4),
        east(-10.0)
    );
}

/// Mercury's basins lie where they were mapped, and its craters with bright rays do
/// in the colours: the ground and its relief are two files, and they begin at other
/// longitudes. Rachmaninoff's floor holds the deepest place of the planet, 5.4 km
/// below its mean radius.
#[test]
fn rachmaninoff_is_where_it_should_be() {
    let mercury = Chart::of(World::Mercury);
    for (basin, p, wide, deep) in [
        ("Rachmaninoff", (27.6, 57.0), 4.5, 3_500.0..6_000.0),
        ("Beethoven", (-20.8, -123.9), 8.5, 800.0..2_000.0),
        ("Tolstoj", (-16.2, -164.6), 5.5, 1_000.0..2_300.0),
    ] {
        let up = mercury.rises(World::Mercury, p, wide);
        println!("{basin}: its rim is {up:.0} m over its middle");
        assert!(deep.contains(&up), "{basin}: {up} m");
    }
    let light = |p, wide| mercury.mean(Kind::Colour, p, wide)[1];
    for (crater, p) in [
        ("Kuiper", (-11.3, -31.3)),
        ("Debussy", (-33.9, 12.5)),
        ("Hokusai", (57.8, 16.8)),
    ] {
        let (it, about) = (light(p, 1.0), light(p, 12.0));
        assert!(it > 1.1 * about, "{crater}: {it} in {about}");
    }
}

/// Olympus Mons rises from all sides to 18.65° north, 133.8° west, and Hellas falls
/// from all sides to 42.4° south, 70.5° east. The northern ice is white.
#[test]
fn olympus_mons_is_where_it_should_be() {
    let mars = Chart::of(World::Mars);
    let (olympus, up) = mars.inwards((18.65, -133.8), 3.0);
    assert!(olympus > 0.1 && up >= 14, "{olympus}, {up} of 16");
    let (hellas, up) = mars.inwards((-42.4, 70.5), 16.0);
    assert!(hellas < -0.005 && up <= 5, "{hellas}, {up} of 16");
    let ice = mars.mean(Kind::Colour, (88.0, 0.0), 1.5);
    let ground = mars.mean(Kind::Colour, (20.0, -120.0), 3.0);
    assert!(ice[2] > 1.5 * ground[2], "{ice:?} {ground:?}");
    // Syrtis Major is dark, Arabia beside it bright.
    let light = |p| mars.mean(Kind::Colour, p, 2.0)[0];
    assert!(light((9.0, 68.0)) < 0.85 * light((20.0, 30.0)));
}

/// The Great Red Spot was at 22.4° south, give or take a degree, by the latitude of
/// the clouds. Cassini's map counts from the middle of Jupiter, where that is 19.8°:
/// left as it was, the spot would be at 20.6° here. What is measured is its red
/// middle, which lies a little south of the middle of the whole oval.
#[test]
fn the_great_red_spot_has_its_latitude() {
    let jupiter = Chart::of(World::Jupiter);
    let places: Vec<(f64, f64)> = (0..41)
        .flat_map(|i| (0..360).map(move |j| (-36.0 + 0.5 * i as f64, j as f64)))
        .collect();
    let red = |p: &(f64, f64)| {
        let c = jupiter.mean(Kind::Colour, *p, 1.0);
        c[0] - c[2]
    };
    let red: Vec<f64> = places.iter().map(red).collect();
    let most = red.iter().copied().fold(0.0, f64::max);
    let core = || {
        places
            .iter()
            .zip(&red)
            .filter(|p| *p.1 > 0.85 * most)
            .map(|p| p.0)
    };
    let n = core().count() as f64;
    let lat = core().map(|p| p.0).sum::<f64>() / n;
    let lon = core().map(|p| p.1).sum::<f64>() / n;
    println!("the spot is at {lat:.1}, {lon:.0} from {n} places");
    // All of it in one place, and there.
    assert!(core().all(|p| (p.0 - lat).abs() < 5.0 && (p.1 - lon).abs() < 9.0));
    assert!((-24.2..-21.6).contains(&lat), "{lat} at {lon}");
}
