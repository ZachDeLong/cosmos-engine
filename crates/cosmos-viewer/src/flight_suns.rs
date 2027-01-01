//! The Sun and the stars of a flight, from a dot to more than the screen: each is
//! a star of `sun.rs`, put where the flight sees it (docs/FLIGHT.md, ADR-054).
//! Decoration, like everything there: it goes by the clock on the wall and not by
//! the run's, so the Sun does not boil at a year a second.

use crate::gpu_time::GpuTime;
use crate::render::flight::{Thing, View, Who};
use crate::render::{DEPTH_FORMAT, HDR_FORMAT};
use crate::sun::{self, Depth, Grade, Pipes, SUN_RADIUS, Seen, Star, Sun};
use cosmos_reference::planets::UNIT_KM;
use glam::DQuat;
use std::collections::VecDeque;
use std::sync::Arc;

#[path = "sun_near.rs"]
pub mod near;
use near::Near;

/// Units of length of the flight in a Mm, the unit of a [`Star`].
const UNIT: f64 = sun::KM / UNIT_KM;

/// Radius of a star of `gm` Suns, in Suns. A rough rule for stars in the middle
/// of their lives, for looks alone.
pub fn radius(gm: f64) -> f64 {
    gm.powf(if gm < 1.0 { 1.0 } else { 0.57 })
}

/// Temperature of such a star, in kelvin.
fn kelvin(gm: f64) -> f64 {
    let steps = [
        (0.08, 2_600.0),
        (0.5, 3_660.0),
        (1.0, 5_772.0),
        (2.0, 8_800.0),
        (10.0, 25_000.0),
        (100.0, 45_000.0),
    ];
    let k = steps[1..5].iter().take_while(|s| s.0 < gm).count();
    let ((a, ta), (b, tb)): ((f64, f64), (f64, f64)) = (steps[k], steps[k + 1]);
    let x = ((gm / a).ln() / (b / a).ln()).clamp(0.0, 1.0);
    ta * (tb / ta).powf(x)
}

/// Mass and size of a star in steps that can be told apart. Zeros: the Sun as it is.
type Kind = (i32, i32);

/// How many times as large `t` is as its mass alone would have it.
fn larger(t: &Thing) -> f64 {
    t.radius / (radius(t.gm.max(1e-9)) * crate::render::flight::sun_radius())
}

fn kind(gm: f64, larger: f64) -> Kind {
    let steps = |x: f64| (x.max(1e-9).ln() * 10.0).round() as i32;
    (steps(gm), steps(larger))
}

/// Whether `t` is the Sun as it is today, or so near that nobody could tell.
pub fn is_ours(t: &Thing) -> bool {
    kind(t.gm, larger(t)) == (0, 0)
}

/// What a thrown star of `gm` Suns is drawn from: the Sun or half a Sun, made as
/// large and as hot as its mass asks for.
/// `larger`: than its mass alone would have it.
fn star_of(gm: f64, larger: f64) -> Star {
    let mut s = if gm < 0.75 { Star::half() } else { Star::sun() };
    let by = larger * radius(gm) * SUN_RADIUS / s.radius;
    let hot = kelvin(gm);
    // By its 5772 K the shaders know our own Sun, which alone has the colours of another
    // filter (`as_the_sun` in `shaders/cosmos-sun/src/lib.rs`).
    let hot = if (hot - 5772.0).abs() < 0.9 {
        5772.9
    } else {
        hot
    };
    s.spot_kelvin *= hot / s.kelvin;
    (s.kelvin, s.radius, s.scale) = (hot, s.radius * by, s.scale * by);
    for spot in &mut s.spots {
        spot.at *= by;
        spot.umbra *= by;
        spot.whole *= by;
    }
    s
}

/// How the picture that stars are drawn into keeps depth.
const DEPTH: Depth = Depth {
    format: DEPTH_FORMAT,
    compare: wgpu::CompareFunction::GreaterEqual,
};

/// The camera of a flight, for `sun.rs`.
fn seen_from(view: &View) -> sun::View {
    sun::View {
        right: view.right,
        up: view.up,
        tan: view.tan,
        size: (view.size[0] as u32, view.size[1] as u32),
        clip: view.card(view.eye),
        unit: UNIT,
    }
}

struct Lit {
    who: Who,
    /// It is made again when that changes.
    mass: Kind,
    /// The mass and size that were last asked for, and since when.
    asked: (Kind, f64),
    sun: Sun,
    reach: Option<[u32; 4]>,
}

pub struct Suns {
    pipes: Arc<Pipes>,
    all: Vec<Lit>,
    /// For the Sun itself, and for the others: they are only seen for a while.
    grades: [Grade; 2],
    /// The time of the last frames on the card, while a star is large.
    clock: GpuTime,
    took: VecDeque<f64>,
    large: bool,
    /// How far down [`SHARES`] this card has to go.
    slow: usize,
    /// How often a card that seemed slow may still be measured again, and
    /// whether the Sun was more than a dot in the last picture.
    again: u32,
    comes: bool,
    /// The Sun from close by, with its loops and eruptions.
    pub near: Near,
}

/// Shares of the pixels, along each side, that a large star's surface is worked
/// out for. The next one is taken when a picture takes longer than [`ENOUGH`]
/// milliseconds without the asteroids' steps, and the one before when it takes
/// less than a third. As in `sun_mode`.
const SHARES: [f32; 4] = [1.0, 0.75, 0.55, 0.4];
const ENOUGH: f64 = 9.0;
/// Seconds for which a new mass has to stay the same before a star is made for
/// it. Each takes 40 MB and four threads, and under a slider there would be one
/// for every tenth.
const RESTS: f64 = 0.4;
/// Radius from which a disc is large, in pixels.
const LARGE: f64 = 40.0;

/// Where on the image a star is worth working out, in pixels: x, y, width and
/// height. The glow of a dot is lost in the dark long before the edge; a disc also
/// takes light from everything around it, and then it is the whole image.
/// `None`: out of sight.
fn reach(view: &View, t: &Thing) -> Option<[u32; 4]> {
    let whole = [0, 0, view.size[0] as u32, view.size[1] as u32];
    let disc = view.pixels(t);
    let Some([x, y, _]) = view.place(t.r) else {
        return (disc > DOT).then_some(whole);
    };
    if disc > DOT {
        return Some(whole);
    }
    // The glow is as bright as the dot is large (`glow_at_edge` in the shader),
    // and falls with the power 2.1 of the distance. Measured: from a disc of 1.7
    // pixels it was 0.0021 at 200, where the screen's darkest step is 0.0003.
    let bright = 0.0021 * 1.35 * disc * disc / (disc * disc + 1.0);
    let faded = 200.0 * (bright / 0.000_12).powf(1.0 / 2.1);
    let span = |at: f64, size: f64| {
        let (a, b) = ((at - faded).floor().max(0.0), (at + faded).ceil().min(size));
        (b > a).then_some((a as u32, (b - a) as u32))
    };
    let (x, y) = (span(x, view.size[0])?, span(y, view.size[1])?);
    Some([x.0, y.0, x.1, y.1])
}

/// Radius from which a disc is no dot, in pixels: around that the glow is worked
/// out for the whole image.
const DOT: f64 = 1.2;

/// The share of the image that is taken up by `t`: by angle, so it is the same
/// for any number of pixels, and nothing if that is behind the camera.
pub fn share_of_image(view: &View, t: &Thing) -> f64 {
    const RAYS: (usize, usize) = (16, 9);
    let to = t.r - view.eye;
    let far = to.length();
    let disc = (t.radius / far).min(1.0).asin();
    // The edge is as soft as the rays are apart, so that nothing goes in steps.
    let soft = 2.0 * view.tan[1] / RAYS.1 as f64;
    let at = |k: usize, n: usize| (k as f64 + 0.5) / n as f64;
    let rays = (0..RAYS.0 * RAYS.1).map(|k| {
        let (x, y) = (at(k % RAYS.0, RAYS.0), at(k / RAYS.0, RAYS.1));
        let ray = view.ray((x * view.size[0], y * view.size[1]));
        let off = (ray.dot(to) / (ray.length() * far)).clamp(-1.0, 1.0);
        ((disc - off.acos()) / soft + 0.5).clamp(0.0, 1.0)
    });
    rays.sum::<f64>() / (RAYS.0 * RAYS.1) as f64
}

/// How much of the light of everything behind `t` is lost, as in a camera that
/// is set for what is in the picture: one stop, which is half of it, once the
/// star takes up a third of the image. A thrown star, planets and the belt are
/// there to be seen from beside the Sun as well.
fn lost(view: &View, t: &Thing) -> f64 {
    let x = (share_of_image(view, t) * 3.0).min(1.0);
    1.0 - 0.5f64.powf(x * x * (3.0 - 2.0 * x))
}

impl Suns {
    /// Makes the Sun too, so that what it takes of the card's memory is gone
    /// before anybody asks how many asteroids fit: 160 MB on a quick card, 40 on
    /// a slow one, and 34 for all stars. A thrown one takes 40.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let pipes = Arc::new(Pipes::new(device, queue, HDR_FORMAT, DEPTH));
        let grades = [pipes.grade(), Grade::PLAIN];
        let mut suns = Self {
            all: vec![],
            grades,
            clock: GpuTime::new(device, queue),
            took: VecDeque::new(),
            large: false,
            slow: if grades[0] == Grade::PLAIN { 2 } else { 0 },
            again: 2,
            comes: false,
            near: Near::default(),
            pipes,
        };
        suns.light(device, queue, Who::Sun, (1.0, 1.0), 0.0);
        suns
    }

    /// The star `who`, made if there is none of that mass yet and the mass is not
    /// just being changed. `now`: seconds.
    fn light(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        who: Who,
        (gm, larger): (f64, f64),
        now: f64,
    ) -> &mut Lit {
        let mass = kind(gm, larger);
        self.all.retain_mut(|s| {
            if s.who == who && s.asked.0 != mass {
                s.asked = (mass, now);
            }
            s.who != who || s.mass == mass || now - s.asked.1 < RESTS
        });
        let found = self.all.iter().position(|s| s.who == who);
        let k = found.unwrap_or_else(|| {
            let (what, grade) = match who {
                Who::Sun if mass == (0, 0) => (Star::sun_in(self.near.activity), self.grades[0]),
                Who::Sun => (star_of(gm, larger), self.grades[0]),
                _ => (star_of(gm, larger), self.grades[1]),
            };
            let mut sun = Sun::new(device, queue, &self.pipes, what, grade);
            // As from close by, or its spots would jump there.
            sun.alive = who == Who::Sun;
            self.all.push(Lit {
                who,
                mass,
                asked: (mass, now),
                sun,
                reach: None,
            });
            self.all.len() - 1
        });
        &mut self.all[k]
    }

    /// The Sun begins to be more than a dot, and is painted from now on. A card
    /// that seemed slow is measured again: with something else running, or just
    /// awake, a quick one takes as long, and it would keep the coarse Sun. While
    /// the disc is so small there is nothing to see of the change.
    fn measure_again(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.grades[0] != Grade::PLAIN || self.again == 0 {
            return;
        }
        self.again -= 1;
        // Nobody else has it while the card may still turn out to be a slow one.
        let Some(pipes) = Arc::get_mut(&mut self.pipes) else {
            return;
        };
        pipes.measure(device, queue);
        self.grades[0] = self.pipes.grade();
        if self.grades[0] != Grade::PLAIN {
            self.slow = 0;
            self.took.clear();
            self.all.retain(|s| s.who != Who::Sun);
        }
    }

    /// Fewer pixels for a large star's surface if the card is slow, by the time
    /// that the last frames took.
    fn keep_pace(&mut self) {
        let parts = self.clock.take();
        if parts.is_empty() || !self.large {
            self.took.clear();
            return;
        }
        self.took.push_back(parts.iter().map(|p| p.1).sum());
        if self.took.len() < 40 {
            return;
        }
        let mut all: Vec<f64> = self.took.iter().copied().collect();
        all.sort_by(f64::total_cmp);
        let usual = all[all.len() / 2];
        let next = slower(self.slow, usual);
        if next == self.slow && usual > ENOUGH && self.grades[0] != Grade::PLAIN {
            // A card of its own that is a slow one all the same. The Sun is painted
            // again, coarser.
            (self.grades[0], self.again) = (Grade::PLAIN, 0);
            self.all.retain(|s| s.who != Who::Sun);
            self.took.clear();
        } else if next == self.slow {
            self.took.pop_front();
        } else {
            self.slow = next;
            self.took.clear();
        }
    }

    /// The picture is encoded, and later submitted: for the time it took.
    pub fn end(&mut self, enc: &mut wgpu::CommandEncoder) {
        self.clock.end(enc);
    }

    /// What to wait for, if it is not the frame: see [`GpuTime::after_submit`].
    pub fn after_submit(&mut self) -> Option<wgpu::SubmissionIndex> {
        self.clock.after_submit()
    }

    /// Paint what the stars among `things` need for a picture from `view`.
    /// `lived`: seconds that they have lived. One is a minute on their surfaces, but for
    /// the Sun's, which has its own time close by: [`Self::minutes`].
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        view: &View,
        things: &[Thing],
        lived: f64,
    ) {
        self.keep_pace();
        self.clock.mark(enc, "stars and picture");
        let stars = || things.iter().filter(|t| t.star);
        self.forget(things);
        self.large = stars().any(|t| view.pixels(t) > LARGE);
        let near = stars().any(|t| t.who == Who::Sun && view.pixels(t) > sun::SEEN_FROM[0]);
        if near && !self.comes {
            self.measure_again(device, queue);
        }
        self.comes = near;
        self.prepare_some(device, queue, enc, view, things, lived);
    }

    /// Stars that are not among `things` any more give their memory back.
    fn forget(&mut self, things: &[Thing]) {
        self.all
            .retain(|s| s.who == Who::Sun || things.iter().any(|t| t.star && t.who == s.who));
    }

    fn prepare_some(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        view: &View,
        things: &[Thing],
        lived: f64,
    ) {
        let seen_from = seen_from(view);
        let calm = self.near.share() <= 0.0;
        for t in things.iter().filter(|t| t.star) {
            // Each stands its own way, or two would show the same face.
            let turn = match t.who {
                Who::Run(id) => DQuat::from_rotation_z(id as f64 * 2.4),
                _ => DQuat::IDENTITY,
            };
            let seen = Seen {
                view: &seen_from,
                middle: (t.r - view.eye) / UNIT,
                turn,
                minutes: match t.who {
                    Who::Sun => self.minutes(lived),
                    _ => lived,
                },
                eye: 0.0,
                light: None,
                outshine: lost(view, t),
            };
            // A small disc has fewer pixels than the picture for a share of all
            // of them would.
            let small = view.pixels(t) < LARGE;
            let share = if small { 1.0 } else { SHARES[self.slow] };
            // A second there is a minute on a star.
            let lit = self.light(device, queue, t.who, (t.gm, larger(t)), lived);
            lit.reach = reach(view, t);
            let lit = self.all.iter_mut().find(|s| s.who == t.who);
            if let Some(lit) = lit.filter(|s| s.reach.is_some()) {
                lit.sun.set_share(share);
                if calm {
                    // An eruption is only seen from close by.
                    lit.sun.flare = None;
                }
                lit.sun.prepare(device, queue, enc, &self.pipes, &seen);
            }
        }
    }

    /// Into the picture's pass, after what lies behind it.
    pub fn draw(&self, who: Who, size: (u32, u32), pass: &mut wgpu::RenderPass<'_>) {
        let lit = self.all.iter().find(|s| s.who == who);
        if let Some((s, [x, y, wide, high])) = lit.and_then(|s| Some((s, s.reach?))) {
            pass.set_scissor_rect(x, y, wide, high);
            s.sun.draw(&self.pipes, pass);
            pass.set_scissor_rect(0, 0, size.0, size.1);
        }
    }
}

/// The place in [`SHARES`] after `now`, if frames usually take `ms`.
fn slower(now: usize, ms: f64) -> usize {
    if ms > ENOUGH && now + 1 < SHARES.len() {
        now + 1
    } else if ms < 0.3 * ENOUGH {
        now.saturating_sub(1)
    } else {
        now
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::flight::Flight;
    use glam::DVec3;

    fn the_sun() -> Thing {
        Thing {
            who: Who::Sun,
            r: DVec3::ZERO,
            radius: crate::render::flight::sun_radius(),
            gm: 1.0,
            star: true,
            color: [1.0; 3],
            face: None,
            name: "",
        }
    }

    /// What is left beside the disc of the light behind it: the usual share over
    /// all pixels, from a picture on black and one on white.
    fn left(ctx: &cosmos_gpu::GpuContext, suns: &mut Suns, view: &View) -> f64 {
        let (device, queue) = (&ctx.device, &ctx.queue);
        let size = (view.size[0] as u32, view.size[1] as u32);
        let make = |format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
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
        let hdr = make(HDR_FORMAT, wgpu::TextureUsages::COPY_SRC);
        let depth = make(DEPTH_FORMAT, wgpu::TextureUsages::empty());
        let [hdr_view, depth] = [&hdr, &depth].map(|t| t.create_view(&Default::default()));
        let mut picture = |behind: wgpu::Color| {
            let mut enc = device.create_command_encoder(&Default::default());
            suns.prepare(device, queue, &mut enc, view, &[the_sun()], 100.0);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(behind),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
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
            suns.draw(Who::Sun, size, &mut pass);
            drop(pass);
            let c = crate::bench::encode_capture(device, &mut enc, &hdr);
            queue.submit([enc.finish()]);
            let bytes = c.buffer.slice(..);
            bytes.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
            let done = device.poll(wgpu::PollType::wait_indefinitely());
            done.expect("poll");
            let data = bytes.get_mapped_range().expect("mapped");
            let rows = data.chunks(c.row as usize);
            // Green, a 16-bit float that is never below zero.
            let green = |p: &[u8]| {
                let x = u16::from_le_bytes([p[2], p[3]]) as i32;
                let part = (x & 1023) as f64 / 1024.0 + (x > 1023) as i32 as f64;
                part * 2f64.powi((x >> 10).max(1) - 15)
            };
            let rows = rows.flat_map(|r| r[..8 * size.0 as usize].chunks(8).map(green));
            rows.collect::<Vec<f64>>()
        };
        let (white, black) = (picture(wgpu::Color::WHITE), picture(wgpu::Color::BLACK));
        let mut all: Vec<f64> = white.iter().zip(&black).map(|(w, b)| w - b).collect();
        all.sort_by(f64::total_cmp);
        all[all.len() / 2]
    }

    /// Beside the Sun the belt, planets and other stars are still there to be
    /// seen, on a large screen as on a small one, and with one's back to it
    /// nothing is lost.
    #[test]
    fn a_large_star_leaves_the_rest_to_be_seen() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut suns = Suns::new(&ctx.device, &ctx.queue);
        let mut f = Flight::new();
        // Where a flight to it ends, and as low as one can go.
        for far in [4.47, 1.06] {
            let eye = DVec3::new(0.6, -0.8, 0.0) * (far * the_sun().radius);
            let mut look = |past: f64, size| {
                f.look_from(eye, DVec3::ZERO, [past, 0.0]);
                left(ctx, &mut suns, &f.view(size))
            };
            let edge = (1.0f64 / far).asin();
            let (small, large) = ((800, 480), (3200, 1920));
            for (past, least) in [
                (0.0, 0.5),
                (0.8 * edge, 0.5),
                (edge + 0.9, 0.999),
                (std::f64::consts::PI, 0.999),
            ] {
                if past < edge && far < 2.0 {
                    // There is nothing but the star.
                    continue;
                }
                let (a, b) = (look(past, small), look(past, large));
                println!("{far} radii, {past:.2} beside its middle: {a:.4}, {b:.4}");
                assert!(a >= least - 0.005, "{far}, {past}: {a} is left");
                assert!((a / b - 1.0).abs() < 0.01, "{far}, {past}: {a} and {b}");
            }
        }
    }

    /// While the mass of the star that waits is dragged, it is not made anew for
    /// every tenth, but once, when the mass has come to rest.
    #[test]
    fn a_star_is_made_once_for_a_mass() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let (device, queue) = (&ctx.device, &ctx.queue);
        let mut suns = Suns::new(device, queue);
        let mut f = Flight::new();
        f.update(0.0, 1.0, &[the_sun()]);
        let view = f.view((160, 90));
        let (mut made, mut last, mut now) = (0, None, 100.0);
        // Two seconds of dragging from one end to the other, and one of rest.
        for k in 0..180 {
            let x = (k as f64 / 120.0).min(1.0);
            let gm = 0.05 * 40f64.powf(x);
            let waits = Thing {
                who: Who::Run(99),
                r: DVec3::new(-1.6, -0.96, 0.0),
                radius: radius(gm) * the_sun().radius,
                gm,
                ..the_sun()
            };
            let mut enc = device.create_command_encoder(&Default::default());
            now += 1.0 / 60.0;
            suns.prepare(device, queue, &mut enc, &view, &[the_sun(), waits], now);
            queue.submit([enc.finish()]);
            let lit = suns.all.iter().find(|s| s.who == waits.who).expect("lit");
            let what = Some(lit.sun.star.radius);
            made += (what != last) as usize;
            last = what;
        }
        assert!(made <= 2, "made {made} times");
        let want = radius(2.0) * SUN_RADIUS;
        assert!(
            (last.unwrap() / want - 1.0).abs() < 1e-9,
            "{last:?}, not {want}"
        );
    }

    /// A card that was busy when it was measured is measured again when the Sun
    /// comes near enough for it to matter.
    #[test]
    fn a_busy_card_is_measured_again() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let (device, queue) = (&ctx.device, &ctx.queue);
        let own_card = device.adapter_info().device_type == wgpu::DeviceType::DiscreteGpu;
        let mut suns = Suns::new(device, queue);
        // As it would be with another program on the card, if that is no card of its own:
        // such a one is not judged by how busy it is.
        assert!(!own_card || suns.grades[0] == Grade::FINE);
        Arc::get_mut(&mut suns.pipes).expect("only here").took = 1e3;
        (suns.grades[0], suns.slow) = (Grade::PLAIN, 2);
        suns.all.clear();
        let mut f = Flight::new();
        let mut look = |suns: &mut Suns, far: f64| {
            let eye = DVec3::new(0.6, -0.8, 0.0) * (far * the_sun().radius);
            f.look_from(eye, DVec3::ZERO, [0.0; 2]);
            let view = f.view((1600, 960));
            let mut enc = device.create_command_encoder(&Default::default());
            suns.prepare(device, queue, &mut enc, &view, &[the_sun()], 100.0);
            queue.submit([enc.finish()]);
            suns.all[0].sun.grade().map
        };
        assert_eq!(look(&mut suns, 4000.0), Grade::PLAIN.map, "it is a dot");
        assert_eq!(suns.pipes.took, 1e3, "and nobody needs to know");
        let map = look(&mut suns, 200.0);
        println!("noise in {:.1} ms", suns.pipes.took);
        assert!(suns.pipes.took < 1e3, "measured again");
        assert_eq!(map, suns.pipes.grade().map);
    }

    /// A card settles on a share and stays there, whatever it is: working the
    /// surface out takes as long as it has pixels, and the rest a time of its own.
    #[test]
    fn every_card_settles_on_a_share() {
        for surface in [0.5, 2.0, 6.0, 12.0, 25.0, 80.0] {
            for rest in [0.3, 1.5, 6.0] {
                let ms = |k: usize| rest + surface * (SHARES[k] * SHARES[k]) as f64;
                let mut now = 0;
                (0..10).for_each(|_| now = slower(now, ms(now)));
                assert_eq!(slower(now, ms(now)), now, "{surface}, {rest}");
                let best = now + 1 == SHARES.len() || ms(now) <= ENOUGH;
                assert!(best, "{surface}, {rest}: {} ms", ms(now));
            }
        }
    }

    /// The image is only cut around a dot: a disc dims all of it, and a cut would
    /// show as a dark square.
    #[test]
    fn only_a_dot_is_worked_out_in_a_part_of_the_image() {
        let mut f = Flight::new();
        let size = (1600, 960);
        let mut last = 0;
        for k in 0..400 {
            let far = 4.0 * 0.97f64.powi(k);
            let eye = glam::DVec3::new(far, 0.0, 0.0);
            f.look_from(eye, glam::DVec3::ZERO, [0.1, 0.1]);
            let view = f.view(size);
            let sun = the_sun();
            let [x, y, w, h] = reach(&view, &sun).expect("in view");
            assert!(x + w <= size.0 && y + h <= size.1);
            let disc = view.pixels(&sun);
            assert!(w * h == size.0 * size.1 || disc < DOT, "{disc}");
            assert!(disc > 0.4 || w * h < size.0 * size.1 / 2, "{disc}");
            assert!(w * h >= last, "it only grows");
            last = w * h;
            // Turned away from a dot there is nothing to draw.
            f.look_from(eye, eye * 2.0, [0.0; 2]);
            let behind = reach(&f.view(size), &sun);
            assert_eq!(behind.is_some(), disc > DOT);
        }
    }

    /// What falls into the Sun in a usual run changes nothing about how it is drawn; what a
    /// player does to it does.
    #[test]
    fn another_sun_is_not_drawn_as_ours() {
        let sun = the_sun();
        assert!(is_ours(&sun));
        assert!(is_ours(&Thing { gm: 1.002, ..sun }));
        for (gm, size) in [(8.0, 1.0), (0.2, 1.0), (1.0, 2.0), (1.0, 0.5)] {
            let radius = size * radius(gm) * sun.radius;
            let other = Thing { gm, radius, ..sun };
            assert!(!is_ours(&other), "{gm} {size}");
            let s = star_of(gm, larger(&other));
            assert!((s.radius * UNIT / radius - 1.0).abs() < 1e-3, "{gm} {size}");
        }
    }

    #[test]
    fn a_heavier_star_is_larger_and_hotter() {
        let mut last = (0.0, 0.0);
        for gm in [0.05, 0.1, 0.3, 0.5, 0.74, 0.76, 1.0, 1.5, 3.0, 20.0, 100.0] {
            let s = star_of(gm, 1.0);
            assert!(s.radius > last.0 && s.kelvin >= last.1, "{gm}");
            assert!((s.radius / SUN_RADIUS - radius(gm)).abs() < 1e-9);
            for spot in &s.spots {
                assert!((spot.at.length() / s.radius - 1.0).abs() < 1e-9);
            }
            last = (s.radius, s.kelvin);
        }
        let one = star_of(1.0, 1.0);
        assert!((one.kelvin - 5772.0).abs() < 1.0);
        // But no thrown star is taken for our own Sun.
        for k in 0..2000 {
            let hot = star_of(0.99 + 1e-5 * f64::from(k), 1.0).kelvin;
            assert!((hot - Star::sun().kelvin).abs() > 0.8, "{hot}");
        }
        // The Earth's distance is 215 of its radii.
        let au = 1.0 / cosmos_reference::belt::AU / UNIT;
        assert!((au / one.radius - 215.0).abs() < 0.1);
    }
}
