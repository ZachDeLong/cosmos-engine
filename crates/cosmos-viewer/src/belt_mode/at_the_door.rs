//! The door at Saturn in whole frames, without a window (`door.rs`, ADR-063).

use super::*;
use crate::camera::Camera;
use crate::door::{Door, Knock, Sign, Window};
use crate::hud::Display;
use crate::presets::SATURN;
use crate::render::planet_draw::tests as easel;
use crate::render::ring_draw::{self, Grains, RingNow};
use crate::render::ring_map;
use crate::saturn::Frame;
use crate::sim::Clock;

/// Everything that `redraw` and `redraw_belt` need at Saturn but the window.
struct Hall {
    stage: Stage,
    belt: BeltMode,
    door: Door,
    clock: Clock,
    display: Display,
    camera: Camera,
}

impl Hall {
    fn new(ctx: &'static GpuContext, asteroids: usize, particles: usize) -> Self {
        let mut door = Door::default();
        door.ask_for(particles);
        let mut belt = open(ctx, few(asteroids));
        // Before the way to Saturn a year goes by in a second.
        belt.speed = 1.0;
        Self {
            stage: Stage::new(ctx),
            belt,
            door,
            clock: Clock::new(ctx, 4096, 7, None, None, 0).unwrap(),
            display: Display::default(),
            camera: Camera::new(),
        }
    }

    fn with<R>(&mut self, does: impl FnOnce(&mut Door, &mut Window) -> R) -> R {
        let mut window = Window {
            ctx: self.stage.ctx,
            belt: &mut self.belt,
            clock: &mut self.clock,
            display: &mut self.display,
            camera: &mut self.camera,
            opening: &mut None,
            renderer: &mut self.stage.renderer,
            size: SCREEN,
        };
        does(&mut self.door, &mut window)
    }

    /// A frame of `dt` seconds of whichever window is open, as a picture if `save` is a
    /// file.
    fn frame(&mut self, dt: f64, save: Option<&Path>) {
        if !self.door.is_inside() {
            if !self.with(|door, w| door.tend(w)) {
                return self.stage.frame(&mut self.belt, dt, vec![], save);
            }
        } else {
            self.camera.update(dt as f32);
            if !self.with(|door, w| door.turn(w, dt)) {
                return self.frame(0.0, save);
            }
        }
        let ctx = self.stage.ctx;
        let budget = self.clock.plan(dt);
        self.clock.step(budget);
        let tau = self.clock.tau();
        self.with(|door, w| door.lead(w, dt, tau));
        let view = self.stage.target.create_view(&Default::default());
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        let mut window = Window {
            ctx,
            belt: &mut self.belt,
            clock: &mut self.clock,
            display: &mut self.display,
            camera: &mut self.camera,
            opening: &mut None,
            renderer: &mut self.stage.renderer,
            size: SCREEN,
        };
        let shared = self.door.draw(&mut window, &mut enc, &view, tau, None);
        let picture =
            save.map(|_| bench::encode_capture(&ctx.device, &mut enc, &self.stage.target));
        ctx.queue.submit([enc.finish()]);
        self.stage.renderer.after_submit();
        self.belt.painted_saturn(None);
        drop(shared);
        if let Some((path, picture)) = save.zip(picture) {
            bench::save_capture(&ctx.device, picture, path, FORMAT);
        }
    }

    fn frames(&mut self, n: usize, dt: f64) {
        (0..n).for_each(|_| self.frame(dt, None));
    }

    /// To Saturn, until the door is open.
    fn arrive(&mut self) {
        self.frame(0.016, None);
        let saturn = self.belt.things.iter().find(|t| t.name == "Saturn");
        let who = saturn.expect("there").who;
        self.belt.flight.fly(who, &self.belt.things);
        let begun = Instant::now();
        while self.belt.flies() || !matches!(self.belt.door, Sign::Open { .. }) {
            self.frame(1.0 / 60.0, None);
            if let Sign::Shut { why, .. } = &self.belt.door {
                panic!("{why}");
            }
            assert!(begun.elapsed().as_secs() < 120, "{:?}", self.belt.door);
        }
    }

    fn enter(&mut self) {
        self.belt.knocks = Some(Knock::Enter);
    }
}

/// Before the door opens, while the ring turns and after, into the folder that
/// `COSMOS_PICTURES` names.
#[test]
#[ignore = "to look at"]
fn pictures_of_the_door() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let many = std::env::var("COSMOS_PARTICLES").map_or(10_000_000, |n| n.parse().unwrap());
    let mut hall = Hall::new(ctx, 200_000, many);
    hall.belt.show_hud = false;
    hall.arrive();
    hall.frames(60, 1.0 / 60.0);
    let save = |hall: &mut Hall, dt: f64, name: &str| {
        hall.frame(dt, Some(&folder.join(format!("door-{name}.png"))));
    };
    save(&mut hall, 0.0, "0-before");
    hall.enter();
    save(&mut hall, 0.0, "1-first");
    hall.frames(15, 1.0 / 60.0);
    save(&mut hall, 0.0, "2-half");
    hall.frames(16, 1.0 / 60.0);
    save(&mut hall, 0.0, "3-there");
    hall.frames(240, 1.0 / 60.0);
    save(&mut hall, 0.0, "4-later");
    hall.with(|door, w| door.leave(w));
    hall.frames(29, 1.0 / 60.0);
    save(&mut hall, 0.0, "5-leaving");
    hall.frames(5, 1.0 / 60.0);
    assert!(!hall.door.is_inside());
    save(&mut hall, 0.0, "6-out");
    hall.frames(180, 1.0 / 60.0);
    save(&mut hall, 0.0, "7-upright");
}

/// The ring at Saturn with `n` particles, and a moon thrown into it: the `k`-th of many
/// throws, `turns` turns of the starting moon ago. 0: nobody has touched it.
fn torn(ctx: &GpuContext, n: usize, k: usize, turns: f64) -> Clock {
    let (s, co) = (2.4 * k as f64).sin_cos();
    let (inward, forward) = (0.12 + 0.02 * (k % 7) as f64, 0.03 * (k % 5) as f64 - 0.06);
    let moon = crate::sim::MoonChange::Add {
        mass: 1e-5 * (1.0 + (k % 3) as f64),
        pos: [co, s],
        push: [-inward * co - forward * s, -inward * s + forward * co],
    };
    torn_by(ctx, n, moon, turns)
}

/// The same with this moon.
fn torn_by(ctx: &GpuContext, n: usize, moon: crate::sim::MoonChange, turns: f64) -> Clock {
    let mut c = Clock::new(ctx, n, crate::SEED, None, None, SATURN).unwrap();
    assert!(c.want_solid(ctx, true), "{:?}", c.error);
    if turns > 0.0 {
        c.pending_moons.push(moon);
        c.plan(0.0);
        assert!(c.error.is_none(), "{:?}", c.error);
        let steps = (turns * std::f64::consts::TAU / c.dt()) as u64;
        for _ in 0..steps / 4 {
            c.run.frame(4).unwrap();
        }
    }
    c
}

/// Light and cover of the ring alone, from its map and from its particles, as a camera
/// `km` from Saturn sees them on a screen of 1080 lines: the middle quarter of it.
struct Seam {
    easel: easel::Easel,
    saturn: Thing,
}

/// A picture's light, and how much each pixel hides.
type Picture = Vec<[f32; 2]>;

impl Seam {
    const SIZE: (u32, u32) = easel::SIZE;

    fn new(ctx: &'static GpuContext) -> Self {
        let mut b = open(ctx, few(1000));
        b.paused = true;
        b.things = b.everything();
        let saturn = *b.saturn().expect("there");
        Self {
            easel: easel::Easel::new(ctx),
            saturn,
        }
    }

    /// `round` degrees from the Sun, `up` degrees over its side of the ring; below zero
    /// is the dark side. `at`: what it looks at, in the ring's units.
    fn eye(&self, round: f64, up: f64, km: f64, at: [f64; 2]) -> (Camera, View, Frame) {
        let frame = Frame::of(&self.saturn).unwrap();
        let sun = DVec3::from(frame.axes.map(|a| a.dot(-self.saturn.r)));
        let mut camera = Camera::new();
        let (yaw, pitch) = (sun.y.atan2(sun.x) + round.to_radians(), up.to_radians());
        let pose = crate::camera::Pose {
            target: glam::Vec3::new(at[0] as f32, at[1] as f32, 0.0),
            yaw: yaw as f32,
            pitch: pitch.copysign(sun.z * up) as f32,
            distance: (km / cosmos_core::saturn::KM) as f32,
        };
        (camera.now, camera.goal) = (pose, pose);
        // Half as wide a view on half as many pixels.
        let mut view = frame.view(&camera, Self::SIZE);
        view.tan = view.tan.map(|t| 0.5 * t);
        camera.fov_y = 2.0 * view.tan[1].atan() as f32;
        (camera, view, frame)
    }

    /// The moons of `c`, as the belt's window has them: particles behind one are not counted,
    /// so who draws them has to know of it (ADR-063).
    fn moons(&self, c: &Clock) -> Vec<Thing> {
        let frame = Frame::of(&self.saturn).unwrap();
        let one = |(id, at, radius): (u32, DVec3, f64)| Thing {
            who: Who::Own(id),
            r: frame.place(at),
            radius: radius * crate::saturn::LONG,
            face: None,
            ..self.saturn
        };
        crate::door::moons_of(c, c.tau())
            .into_iter()
            .map(one)
            .collect()
    }

    /// From the map `now`, and from the particles of `c`: how the door draws them, with
    /// or without their grain.
    fn both(
        &mut self,
        c: &Clock,
        now: &RingNow,
        (camera, view, _): &(Camera, View, Frame),
        grain: f32,
    ) -> [Picture; 2] {
        let ctx = self.easel.ctx();
        self.easel.now = now.clone();
        let moons = self.moons(c);
        let bands = [false, true].map(|thrown| {
            let sun = -self.saturn.r;
            let band = ring_draw::band(now, view, &self.saturn, sun, 0.0, &moons, thrown);
            band.expect("in view")
        });
        let look = Display::default();
        let light = crate::light_view(camera, &look, Self::SIZE, c.tau(), true);
        let image = c.sim().image(&ctx.client, light).unwrap();
        let image = SharedAllocation::of_handle(ctx, &image);
        let grains = Grains {
            real: 1.0,
            hides_km2: cosmos_core::saturn::hides_km2(c.n),
            units: cosmos_gpu::compact::UNITS,
            grain,
            radial: false,
            size: Self::SIZE,
            mark: None,
            brightness: 1.0,
            as_measured: if c.sim().edits.is_empty() && now.is_today() {
                1.0
            } else {
                0.0
            },
        };
        let bytes = Self::SIZE.0 as u64 * Self::SIZE.1 as u64 * 8;
        // A large map comes in parts.
        for _ in 0..8 {
            self.easel.only_ring(view, Some(&bands[0]));
        }
        let grains = [None, Some((grains, image.binding(bytes)))];
        let mut k = 0;
        grains.map(|g| {
            let all = self.easel.ring_from(view, Some(&bands[k]), g);
            k += 1;
            let light = |p: &[f32; 4]| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
            all.iter().map(|p| [light(p), p[3]]).collect()
        })
    }
}

/// How much more light the second picture has, and hides, and how alike the two are in
/// squares of 3 pixels, 1 being the same: where there is ring in either.
fn compare([a, b]: &[Picture; 2]) -> (f64, f64, f64) {
    let (w, h) = (Seam::SIZE.0 as usize, Seam::SIZE.1 as usize);
    let sum = |p: &Picture, k: usize| p.iter().map(|x| x[k] as f64).sum::<f64>();
    let mut pairs = vec![];
    for y in (0..h - 2).step_by(3) {
        for x in (0..w - 2).step_by(3) {
            let of = |p: &Picture, k: usize| -> f64 {
                let one = |i: usize| p[(y + i / 3) * w + x + i % 3][k] as f64;
                (0..9).map(one).sum()
            };
            if of(a, 1) + of(b, 1) > 0.09 {
                pairs.push((of(a, 0), of(b, 0)));
            }
        }
    }
    let n = pairs.len() as f64;
    let mean = |f: &dyn Fn(&(f64, f64)) -> f64| pairs.iter().map(f).sum::<f64>() / n;
    let (ma, mb) = (mean(&|p| p.0), mean(&|p| p.1));
    let cov = mean(&|p| (p.0 - ma) * (p.1 - mb));
    let var = [mean(&|p| (p.0 - ma).powi(2)), mean(&|p| (p.1 - mb).powi(2))];
    let light = sum(b, 0) / sum(a, 0);
    let hides = sum(b, 1) / sum(a, 1);
    (light, hides, cov / (var[0] * var[1]).sqrt())
}

const PARTS: [(&str, f64, f64); 8] = [
    ("inside", 60_000.0, 74_500.0),
    ("C", 74_500.0, 91_900.0),
    ("B thin", 91_900.0, 99_000.0),
    ("B thick", 99_000.0, 117_500.0),
    ("Division", 117_500.0, 122_300.0),
    ("A", 122_300.0, 136_780.0),
    ("beyond", 136_780.0, 139_500.0),
    ("F", 139_500.0, 141_500.0),
];

/// The same by the parts of the ring: light and cover of each picture, a mean pixel.
fn by_part([a, b]: &[Picture; 2], (_, view, frame): &(Camera, View, Frame)) -> String {
    let mut sums = [[0.0f64; 5]; PARTS.len()];
    for (k, (a, b)) in a.iter().zip(b).enumerate() {
        let px = (k % Seam::SIZE.0 as usize, k / Seam::SIZE.0 as usize);
        let ray = view.ray((px.0 as f64 + 0.5, px.1 as f64 + 0.5));
        let (up, from) = (frame.axes[2], view.eye - frame.r);
        let far = -up.dot(from) / up.dot(ray);
        let km = (from + ray * far).length() * cosmos_reference::planets::UNIT_KM;
        let part = PARTS
            .iter()
            .position(|p| far > 0.0 && (p.1..p.2).contains(&km));
        if let Some(p) = part {
            let all = [a[0], b[0], a[1], b[1], 1.0].map(f64::from);
            (0..5).for_each(|i| sums[p][i] += all[i]);
        }
    }
    let text = |(p, s): (&(&str, f64, f64), &[f64; 5])| {
        let [a, b, c, d] = [0, 1, 2, 3].map(|i| s[i] / s[4].max(1.0));
        format!("{} {a:.4} {b:.4} | {c:.3} {d:.3}", p.0)
    };
    let all: Vec<_> = PARTS.iter().zip(&sums).map(text).collect();
    all.join("\n    ")
}

#[test]
#[ignore = "a table"]
fn seams_by_part() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut seam = Seam::new(ctx);
    let c = torn(ctx, 10_000_000, 0, 0.0);
    let map = crate::door::map_of(ctx, &c).unwrap().recv().unwrap();
    for (name, now) in [("today", RingNow::default()), ("counted", map)] {
        for (round, up, km) in [
            (33.0, 14.3, 285_000.0),
            (120.0, 40.0, 285_000.0),
            (33.0, -14.3, 285_000.0),
            (33.0, 14.3, 600_000.0),
        ] {
            let eye = seam.eye(round, up, km, [0.0; 2]);
            let both = seam.both(&c, &now, &eye, 1.0);
            println!("{name} {round} {up} {km}: light and cover, painted and grains");
            println!("    {}", by_part(&both, &eye));
        }
    }
}

/// Both sides of both change-overs, in numbers: today's ring against the particles that
/// were laid out by it, and torn rings against the maps that are made of them.
#[test]
#[ignore = "a table"]
fn seams_in_numbers() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let many = std::env::var("COSMOS_PARTICLES").map_or(10_000_000, |n| n.parse().unwrap());
    let mut seam = Seam::new(ctx);
    let print = |what: String, r: (f64, f64, f64)| {
        println!(
            "{what}: light {:.3}, hides {:.3}, alike {:.4}",
            r.0, r.1, r.2
        );
    };
    let c = torn(ctx, many, 0, 0.0);
    for (round, up) in [(33.0, 14.3), (120.0, 40.0), (33.0, -14.3), (150.0, 4.0)] {
        for km in [700_000.0, 400_000.0, 285_000.0, 200_000.0, 100_000.0] {
            let at = if km > 250_000.0 {
                [0.0; 2]
            } else {
                [0.5, 0.45]
            };
            let eye = seam.eye(round, up, km, at);
            for grain in [0.0, 1.0] {
                let both = seam.both(&c, &RingNow::default(), &eye, grain);
                print(
                    format!("today {round} {up} {km} grain {grain}"),
                    compare(&both),
                );
            }
        }
    }
    drop(c);
    for k in 0..4 {
        let c = torn(ctx, many, k, [0.5, 1.5, 4.0, 10.0][k]);
        let begun = Instant::now();
        let map = crate::door::map_of(ctx, &c).unwrap();
        let counted = begun.elapsed();
        let now = map.recv().unwrap();
        println!("counted in {counted:?}, all in {:?}", begun.elapsed());
        for (round, up) in [(33.0, 14.3), (120.0, 40.0), (33.0, -14.3)] {
            for km in [700_000.0, 400_000.0, 285_000.0, 200_000.0] {
                let eye = seam.eye(round, up, km, [0.0; 2]);
                let both = seam.both(&c, &now, &eye, 1.0);
                print(format!("torn {k} {round} {up} {km}"), compare(&both));
            }
        }
    }
}

/// How long the measured gaps and edges last in a ring of massless particles about a
/// point: with nobody in it, with a moon that waits outside, and after a throw. How many
/// particles there are in each gap for a hundred in as much of the ring beside it, and how
/// wide the outer edge of the A ring and the inner edge of the B ring are.
#[test]
#[ignore = "a table"]
fn how_long_the_gaps_last() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    const N: usize = 4_000_000;
    // The gap, and the ring beside it, in km.
    let gaps = [
        ("Huygens", [117_600.0, 117_780.0], [116_500.0, 117_300.0]),
        ("Encke", [133_440.0, 133_720.0], [132_900.0, 133_300.0]),
        ("Keeler", [136_490.0, 136_520.0], [136_100.0, 136_450.0]),
    ];
    type Add = (f64, [f64; 2]);
    let ways: [(&str, Option<Add>); 4] = [
        ("nobody", None),
        ("a moon outside, 5.7e21 kg", Some((1e-5, [0.0; 2]))),
        ("a moon as heavy as Mimas outside", Some((6.6e-8, [0.0; 2]))),
        ("a throw", Some((1e-5, [-0.2, 0.0]))),
    ];
    for (what, add) in ways {
        let mut c = torn(ctx, N, 0, 0.0);
        c.pending_moons
            .extend(add.map(|(mass, push)| crate::sim::MoonChange::Add {
                mass,
                pos: [1.0, 0.0],
                push,
            }));
        c.plan(0.0);
        assert!(c.error.is_none(), "{:?}", c.error);
        let days = c.dt() * cosmos_core::saturn::unit_days();
        for until in [0.0, 1.0, 10.0, 30.0, 100.0, 365.0] {
            while (c.run.tick() as f64) * days < until {
                c.run.frame(8).unwrap();
            }
            let state = c.sim().read_state(&ctx.client);
            let params = c.sim().read_params(&ctx.client);
            let r = state.iter().zip(&params).map(|(s, p)| p[0] * (1.0 + s[0]));
            let km: Vec<f64> = r.map(|r| r as f64 * cosmos_core::saturn::KM).collect();
            let within = |[a, b]: [f64; 2]| {
                km.iter().filter(|r| (a..b).contains(*r)).count() as f64 / (b * b - a * a)
            };
            let fill = |(name, gap, beside): &(&str, [f64; 2], [f64; 2])| {
                format!("{name} {:.1}", 100.0 * within(*gap) / within(*beside))
            };
            let all: Vec<_> = gaps.iter().map(fill).collect();
            // From how much of the ring's density to how much it falls off there.
            let edge = |full: [f64; 2], from: f64, by: f64| -> f64 {
                let full = within(full);
                let at = |share: f64| {
                    let one = |k: i32| {
                        let r = from + by * k as f64 * 5.0;
                        within([r - 5.0, r + 5.0]) < share * full
                    };
                    (0..4000)
                        .find(|k| one(*k))
                        .map_or(f64::NAN, |k| k as f64 * 5.0)
                };
                at(0.2) - at(0.8)
            };
            println!(
                "{what}, day {until}: {}; A edge {:.0} km",
                all.join(", "),
                edge([136_550.0, 136_700.0], 136_650.0, 1.0)
            );
        }
    }
}

/// How far out particles go after a throw, and how high.
#[test]
#[ignore = "a table"]
fn how_far_particles_are_thrown() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    for k in 0..8 {
        let c = torn(ctx, 1_000_000, k, [0.5, 1.5, 4.0, 10.0][k % 4]);
        let state = c.sim().read_state(&ctx.client);
        let params = c.sim().read_params(&ctx.client);
        let r = state.iter().zip(&params).map(|(s, p)| p[0] * (1.0 + s[0]));
        let r: Vec<f32> = r.collect();
        let over = |x: f32| r.iter().filter(|r| **r > x).count() as f64 / r.len() as f64;
        let tilts = c.sim().read_tilts(&ctx.client).unwrap();
        let hit = tilts.iter().filter(|t| **t != 0).count() as f64 / r.len() as f64;
        println!(
            "{k}: splashed {hit:.4}; beyond 0.86 {:.4}, 0.98 {:.4}, 1.2 {:.4}, 1.5 {:.4}, 2 {:.4}, \
             3 {:.4}, inside 0.45 {:.4}",
            over(0.86),
            over(0.98),
            over(1.2),
            over(1.5),
            over(2.0),
            over(3.0),
            1.0 - over(0.45)
        );
    }
}

/// How many pixels farther out the A ring ends in the second picture, as a mean over each
/// twelfth of the way round that is in view: the most of these.
fn edge_moves([a, b]: &[Picture; 2], (_, view, frame): &(Camera, View, Frame)) -> f64 {
    let km = |x: f64| x / cosmos_core::saturn::KM;
    let (w, h) = (Seam::SIZE.0 as f64, Seam::SIZE.1 as f64);
    let mut most = 0.0f64;
    for part in 0..12 {
        let (mut moved, mut n, mut inside) = (0.0, 0.0, 0.0);
        for k in 0..60 {
            let (s, c) = ((part * 60 + k) as f64 / 720.0 * std::f64::consts::TAU).sin_cos();
            let at = |r: f64| view.place(frame.place(DVec3::new(r * c, r * s, 0.0)));
            let (Some(from), Some(to)) = (at(km(136_000.0)), at(km(139_000.0))) else {
                continue;
            };
            let seen =
                |p: [f64; 3]| (4.0..w - 4.0).contains(&p[0]) && (4.0..h - 4.0).contains(&p[1]);
            let r = frame.place(DVec3::new(km(136_000.0) * c, km(136_000.0) * s, 0.0));
            let to_ring = r - view.eye;
            let near = (frame.r - view.eye).dot(to_ring) / to_ring.length_squared();
            let miss = (view.eye + to_ring * near.clamp(0.0, 1.0) - frame.r).length();
            let clear = near > 1.0 || miss > 0.4 * crate::saturn::LONG;
            if !seen(from) || !seen(to) || !clear {
                continue;
            }
            // Cover along the way out over the edge, in pixels.
            let long = (to[0] - from[0]).hypot(to[1] - from[1]);
            let steps = (long * 4.0).ceil() as usize;
            let all = |p: &Picture| -> f64 {
                let one = |i: usize| {
                    let t = (i as f64 + 0.5) / steps as f64;
                    let x = from[0] + (to[0] - from[0]) * t;
                    let y = from[1] + (to[1] - from[1]) * t;
                    p[y as usize * w as usize + x as usize][1] as f64
                };
                (0..steps).map(one).sum::<f64>() * long / steps as f64
            };
            moved += all(b) - all(a);
            // How much the ring hides just inside of its edge.
            inside += a[from[1] as usize * w as usize + from[0] as usize][1] as f64;
            n += 1.0;
        }
        if n > 20.0 && inside > 0.0 {
            most = most.max((moved / inside).abs());
        }
    }
    most
}

/// What the door may do to the picture: light within 2% on the whole and as alike as
/// 0.99 in squares of 3 pixels, and the edge of the ring where it was. From the ring as it
/// was measured to its particles, and from particles that moons have torn to their map.
#[test]
fn both_sides_of_the_door_look_the_same() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    // Built-in graphics have fewer, and fewer are grainier.
    let own = ctx.adapter.get_info().device_type == wgpu::DeviceType::DiscreteGpu;
    let (many, alike) = if own {
        (10_000_000, 0.99)
    } else {
        (2_000_000, 0.97)
    };
    let mut seam = Seam::new(ctx);
    // Where a flight ends, and from where one leaves.
    let eyes = [
        (33.0, 14.3, 285_000.0),
        (33.0, 14.3, 500_000.0),
        (100.0, 35.0, 400_000.0),
    ];
    let rings = if own { 5 } else { 3 };
    for k in 0..rings {
        let c = torn(ctx, many, k, [0.0, 0.4, 1.0, 3.0, 8.0][k]);
        let now = match k {
            0 => RingNow::default(),
            _ => crate::door::map_of(ctx, &c).unwrap().recv().unwrap(),
        };
        for (round, up, km) in eyes {
            let eye = seam.eye(round, up, km, [0.0; 2]);
            let both = seam.both(&c, &now, &eye, 1.0);
            let (light, hides, same) = compare(&both);
            let moved = edge_moves(&both, &eye);
            let what = format!(
                "ring {k} from {km} km, {up} up: light {light:.3}, hides {hides:.3}, alike \
                 {same:.4}, edge {moved:.2}"
            );
            println!("{what}");
            // What a moon has just thrown out of the plane lies flat in the map, and is seen
            // elsewhere: that goes within some turns.
            let (much, alike) = if k == 0 {
                (0.01, alike)
            } else {
                (0.05, alike - 0.02)
            };
            assert!((light - 1.0).abs() < much, "{what}");
            assert!((hides - 1.0).abs() < 0.03, "{what}");
            assert!(same > alike, "{what}");
            // Half a pixel where the ring has a sharp edge. One that has been torn has none.
            let most = if own && k == 0 { 0.5 } else { 1.0 };
            assert!(moved < most, "{what}");
        }
    }
}

/// Particles that would lie on each pixel, had nobody touched the ring: from the measured
/// ring and the straight lines of sight, in double precision.
fn laid_there(seam: &Seam, (_, view, frame): &(Camera, View, Frame), n: usize) -> Vec<f64> {
    let (w, h) = (Seam::SIZE.0 as usize, Seam::SIZE.1 as usize);
    let own = |v: DVec3| DVec3::from(frame.axes.map(|a| a.dot(v)));
    let eye = own(view.eye - seam.saturn.r) * cosmos_reference::planets::UNIT_KM;
    let meets = |x: f64, y: f64| {
        let d = own(view.ray((x, y)));
        let s = -eye.z / d.z;
        (s > 0.0).then(|| eye + d * s)
    };
    let hides = cosmos_core::saturn::hides_km2(n);
    let thick = |km: f64| match km {
        74_000.0..139_000.0 => ring_draw::today()
            .ice_at(km)
            .min(cosmos_core::saturn::THICKEST),
        _ => 0.0,
    };
    let one = |k: usize| {
        let (x, y) = ((k % w) as f64, (k / w) as f64);
        let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)].map(|(a, b)| meets(x + a, y + b));
        let [Some(a), Some(b), Some(c)] = corners else {
            return 0.0;
        };
        let km2 = (b - a).cross(c - a).length();
        // The ring over the pixel, which may have more than one ringlet.
        let ice = |i: usize| {
            let (u, v) = ((i % 6) as f64 / 6.0, (i / 6) as f64 / 6.0);
            thick((a + (b - a) * u + (c - a) * v).length())
        };
        (0..36).map(ice).sum::<f64>() / 36.0 * km2 / hides
    };
    (0..w * h).map(one).collect()
}

/// Where a moon has left a hole in the particles there is one in the picture, as deep and as
/// wide, and where it has not the ring is as it was: from low and from high, with the Sun
/// behind the eye and before it. Smoothing takes the noise of counting away and nothing else.
#[test]
fn a_hole_in_the_particles_is_a_hole_in_the_picture() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let own = ctx.adapter.get_info().device_type == wgpu::DeviceType::DiscreteGpu;
    let many = if own { 20_000_000 } else { 5_000_000 };
    let mut seam = Seam::new(ctx);
    let (w, h) = (Seam::SIZE.0 as usize, Seam::SIZE.1 as usize);
    // Pixels in a square, to either side.
    const WIDE: usize = 8;
    let mut found = vec![];
    let mean = |all: &[(f64, f64)]| {
        let n = all.len().max(1) as f64;
        let off = all.iter().map(|p| p.0).sum::<f64>() / n;
        (off, all.iter().map(|p| p.1).sum::<f64>() / n)
    };
    let part = |all: &[(f64, f64)], more: f64| {
        all.iter().filter(|p| p.0.abs() > more).count() as f64 / all.len().max(1) as f64
    };
    let frame = Frame::of(&seam.saturn).unwrap();
    let sun = DVec3::from(frame.axes.map(|a| a.dot(-seam.saturn.r)));
    let (s, co) = (sun.y.atan2(sun.x) + 170f64.to_radians()).sin_cos();
    // The moon of the film's shot `lane`, which leaves one, and one that is thrown out over
    // the A ring's edge.
    let film = || crate::sim::MoonChange::Add {
        mass: 4e-5,
        pos: [0.94 * co, 0.94 * s],
        push: [-0.31 * co, -0.31 * s],
    };
    for (k, turns) in [(0, 0.1), (0, 0.2), (0, 0.3), (1, 0.25)] {
        let c = match k {
            0 => torn_by(ctx, many, film(), turns),
            _ => torn(ctx, many, k, turns),
        };
        let moon = c.sim().shown_moons(c.tau())[0].r;
        for (round, up, km) in [
            (33.0, 14.3, 285_000.0),
            (40.0, 12.0, 60_000.0),
            (150.0, 12.0, 60_000.0),
            (150.0, 45.0, 90_000.0),
            (60.0, -25.0, 60_000.0),
        ] {
            let at = if km > 200_000.0 {
                [0.0; 2]
            } else {
                [moon.x, moon.y]
            };
            let eye = seam.eye(round, up, km, at);
            let light = crate::light_view(&eye.0, &Display::default(), Seam::SIZE, c.tau(), true);
            let image = c.sim().image(&ctx.client, light).unwrap();
            let bytes = ctx.client.read_one(image).unwrap();
            let words = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|w| u32::from_le_bytes(*w));
            let words: Vec<f64> = words
                .map(|w| w as f64 / cosmos_gpu::compact::UNITS as f64)
                .collect();
            let laid = laid_there(&seam, &eye, many);
            let [painted, drawn] = seam.both(&c, &RingNow::default(), &eye, 1.0);
            let (mut holes, mut whole) = (vec![], vec![]);
            for y in (0..h - WIDE).step_by(WIDE) {
                for x in (0..w - WIDE).step_by(WIDE) {
                    let all = || (0..WIDE * WIDE).map(|i| (y + i / WIDE) * w + x + i % WIDE);
                    let sum = |f: &dyn Fn(usize) -> f64| all().map(f).sum::<f64>();
                    let due = sum(&|k| laid[k]);
                    // Enough to tell, and Saturn is not before it.
                    if due < 20.0 || all().any(|k| painted[k][1] < 0.01) {
                        continue;
                    }
                    let there = sum(&|k| words[k] + words[w * h + k]);
                    let hides = |p: &Picture| sum(&|k| p[k][1] as f64) / (WIDE * WIDE) as f64;
                    let (was, is) = (hides(&painted), hides(&drawn));
                    // As much of the ice as there is of the particles. Of the marked ones each
                    // may have splashed, and then counts for ten and flies over the ring.
                    let least = sum(&|k| words[k] + 0.1 * words[w * h + k]);
                    let left = |n: f64| 1.0 - (1.0 - was).max(1e-6).powf(n / due);
                    let off = (is - left(there)).max(0.0) + (is - left(least)).min(0.0);
                    if there < 0.3 * due {
                        holes.push((off, was));
                    } else if [least, there]
                        .iter()
                        .all(|n| (n / due - 1.0).abs() < 2.0 / due.sqrt())
                    {
                        // Few particles do not tell a whole square from one that lacks some:
                        // either may be seen, and nothing else.
                        let (low, high) = (was.min(left(least)), was.max(left(there)));
                        whole.push(((is - high).max(0.0) + (is - low).min(0.0), was));
                    }
                }
            }
            let what = format!(
                "throw {k} after {turns}, {round} round, {up} up, {km} km: {} squares of holes, off by {:.3} \
                 where {:.3} was, {:.3} of them by more than 0.2; {} whole ones, off by {:.4}, \
                 {:.4} of them by more than 0.1",
                holes.len(),
                mean(&holes).0,
                mean(&holes).1,
                part(&holes, 0.2),
                whole.len(),
                mean(&whole).0,
                part(&whole, 0.1),
            );
            println!("{what}");
            found.extend_from_slice(&holes);
            assert!(whole.len() > 300, "{what}");
            assert!(mean(&whole).0.abs() < 0.02, "{what}");
            assert!(part(&whole, 0.1) < 0.02, "{what}");
        }
    }
    // One at the edge of a hole is half of it.
    let (n, off, bad) = (found.len(), mean(&found).0, part(&found, 0.2));
    let what = format!("{n} squares of holes, off by {off:.3}, {bad:.3} of them by more than 0.2");
    println!("{what}");
    assert!(n > 500 && off.abs() < 0.02 && bad < 0.05, "{what}");
}

/// Particles that a moon has just thrown out are seen as far as they fly, in any
/// direction, while the ring is still drawn with the map of before.
#[test]
fn what_is_thrown_out_is_not_cut_off() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut seam = Seam::new(ctx);
    let c = torn(ctx, 1_000_000, 1, 0.6);
    let eye = seam.eye(33.0, 14.3, 500_000.0, [0.0; 2]);
    let now = RingNow::default();
    let [_, seen] = seam.both(&c, &now, &eye, 1.0);
    let light = crate::light_view(&eye.0, &Display::default(), Seam::SIZE, c.tau(), true);
    let image = c.sim().image(&ctx.client, light).unwrap();
    let bytes = ctx.client.read_one(image).unwrap();
    let words: Vec<u32> = (bytes.as_chunks::<4>().0.iter())
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    // The square around the ring as it was measured, which is where they were cut off.
    let band = ring_draw::band(&now, &eye.1, &seam.saturn, -seam.saturn.r, 0.0, &[], false);
    let around = band.expect("in view");
    let (w, h) = (Seam::SIZE.0 as usize, Seam::SIZE.1 as usize);
    let (mut there, mut shown) = (0, 0);
    for (k, hides) in seen.iter().map(|p| p[1]).enumerate() {
        let x = 2.0 * ((k % w) as f32 + 0.5) / w as f32 - 1.0;
        let y = 1.0 - 2.0 * ((k / w) as f32 + 0.5) / h as f32;
        let within = x > around[0] && x < around[2] && y > around[1] && y < around[3];
        if !within && words[k] + words[w * h + k] > 0 {
            there += 1;
            shown += (hides > 0.0) as usize;
        }
    }
    println!("{shown} of {there} pixels with particles outside of it");
    assert!(there > 100, "{there}");
    assert!(shown as f64 > 0.98 * there as f64, "{shown} of {there}");
}

/// Light and cover of thrown ice that is the same in every pixel, seen from `eye`, while
/// the ring is painted as `now`: what is uneven in it, the drawing made. Without what is
/// painted besides.
fn even_ice(seam: &mut Seam, now: &RingNow, eye: &(Camera, View, Frame)) -> Picture {
    let [none, some] = [0, 2].map(|many| so_many(seam, now, eye, (|_| many, 40_000.0)));
    let less = |(a, b): (&[f32; 2], &[f32; 2])| [a[0] - b[0], a[1] - b[1]];
    some.iter().zip(&none).map(less).collect()
}

/// The ring as it is drawn from particles, of which there are `many` in each pixel, and
/// each hides so many square kilometres.
fn so_many(
    seam: &mut Seam,
    now: &RingNow,
    eye: &(Camera, View, Frame),
    (many, hides): (impl Fn(u32) -> u32, f64),
) -> Picture {
    let ctx = seam.easel.ctx();
    let (w, h) = Seam::SIZE;
    seam.easel.now = now.clone();
    let sun = -seam.saturn.r;
    let band = ring_draw::band(now, &eye.1, &seam.saturn, sun, 0.0, &[], true).unwrap();
    for _ in 0..8 {
        seam.easel.only_ring(&eye.1, Some(&band));
    }
    let bytes = w as u64 * h as u64 * 8;
    let image = ctx.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let all: Vec<u8> = (0..w * h * 2)
        .flat_map(|k| if k < w * h { many(k) } else { 0 }.to_le_bytes())
        .collect();
    ctx.queue.write_buffer(&image, 0, &all);
    let grains = Grains {
        real: 1.0,
        hides_km2: hides,
        units: 1,
        grain: 1.0,
        radial: false,
        size: (w, h),
        mark: None,
        brightness: 1.0,
        as_measured: 0.0,
    };
    let from = Some((grains, image.as_entire_buffer_binding()));
    let all = seam.easel.ring_from(&eye.1, Some(&band), from);
    let light = |p: &[f32; 4]| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
    all.iter().map(|p| [light(p), p[3]]).collect()
}

/// Where each pixel's line of sight comes to the ring's plane, in kilometres from Saturn's
/// middle (endless if it does not). And whether it passes Saturn and its shadow at some
/// distance, and does not go so high over the plane that no ice comes there.
fn where_seen(seam: &Seam, (_, view, frame): &(Camera, View, Frame)) -> Vec<(f64, bool)> {
    let (w, h) = (Seam::SIZE.0 as usize, Seam::SIZE.1 as usize);
    let own = |v: DVec3| DVec3::from(frame.axes.map(|a| a.dot(v)));
    let eye = own(view.eye - seam.saturn.r);
    let sun = own(-seam.saturn.r).normalize();
    // Saturn's radius at its equator.
    let unit = 60_268.0 / cosmos_reference::planets::UNIT_KM;
    let one = |k: usize| {
        let (x, y) = ((k % w) as f64 + 0.5, (k / w) as f64 + 0.5);
        let d = own(view.ray((x, y))).normalize();
        let s = -eye.z / d.z;
        let near = (eye - d * eye.dot(d)) / unit;
        let km = if s > 0.0 {
            (eye + d * s).length() / unit * 60_268.0
        } else {
            f64::INFINITY
        };
        // All along its way through what a moon may have thrown out.
        let lit = || {
            (-20..=20).all(|k| {
                let at = near + d * (k as f64 * 0.25);
                let far = at.z.abs() > 0.25 && k != 0;
                far || at.dot(sun) >= 0.0 || (at - sun * at.dot(sun)).length() > 1.25
            })
        };
        let clear = near.length() > 1.05 && near.z.abs() < 0.6 && lit();
        (km, clear)
    };
    (0..w * h).map(one).collect()
}

/// From the night side, from low and from far above.
const AROUND: [(f64, f64, f64); 7] = [
    (170.0, 14.0, 900_000.0),
    (150.0, 5.0, 700_000.0),
    (175.0, -9.0, 800_000.0),
    (120.0, -20.0, 900_000.0),
    (60.0, 32.0, 1_200_000.0),
    (80.0, -32.0, 1_200_000.0),
    (30.0, 3.0, 900_000.0),
];

/// Ice that a moon has thrown out is lit the same as the ice beside it, wherever one
/// looks from. Once a whole column of the picture got its light and shade from one place,
/// so that upright strips stood behind Saturn. Beyond the F ring all ice was taken for its
/// dust, which is 14 times as bright against the light. And seen from low down it lost its
/// colour at once.
#[test]
fn thrown_ice_has_no_edges_of_its_own() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut seam = Seam::new(ctx);
    let (w, h) = (Seam::SIZE.0 as usize, Seam::SIZE.1 as usize);
    let mut bad = vec![];
    for (round, up, km) in AROUND {
        let eye = seam.eye(round, up, km, [0.0; 2]);
        let light = even_ice(&mut seam, &RingNow::default(), &eye);
        let at = where_seen(&seam, &eye);
        // Outside the ring. A change in what is all but dark is none that anybody sees.
        let free = |k: usize| at[k].1 && at[k].0 > 190_000.0;
        let mut all: Vec<f32> = (0..w * h)
            .filter(|k| free(*k))
            .map(|k| light[k][0])
            .collect();
        all.sort_by(f32::total_cmp);
        let dark = 0.05 * all[all.len() * 9 / 10] as f64;
        let (mut most, mut pairs, mut place) = (0.0f64, 0, (0, 0, 0));
        for k in 0..w * h {
            let (x, y) = (k % w, k / w);
            if !(20..w - 20).contains(&x) || !(20..h - 20).contains(&y) || !free(k) {
                continue;
            }
            for next in [k + 1, k + w] {
                if free(next) {
                    let (a, b) = (light[k][0] as f64, light[next][0] as f64);
                    let step = (a - b).abs() / a.max(b).max(dark);
                    if step > most {
                        (most, place) = (step, (x, y, at[k].0 as i64));
                    }
                    pairs += 1;
                }
            }
        }
        // Just inside and outside the F ring, in the Sun and beside Saturn.
        let ring = |from: f64, to: f64| {
            let on = (0..w * h).filter(|k| at[*k].1 && (from..to).contains(&at[*k].0));
            let mut all: Vec<f32> = on.map(|k| light[k][0]).collect();
            all.sort_by(f32::total_cmp);
            all[all.len() * 3 / 4] as f64
        };
        let over = ring(141_500.0, 146_000.0) / ring(137_500.0, 139_300.0);
        let what = format!(
            "{round} from the Sun, {up} up: {most:.3} from pixel to pixel at {place:?}, {over:.2} \
             over the F ring"
        );
        println!("{what} ({pairs} pairs)");
        assert!(pairs > 30_000, "{what}");
        if most > 0.06 || !(0.7..1.4).contains(&over) {
            bad.push(what);
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// A map of what particles have left: `tau(km)` thick, in lumps of single particles.
fn laid(tau: impl Fn(f64) -> f64) -> RingNow {
    let (wide, round) = (2048u32, 2048u32);
    let step = (ring_map::THROWN_TO - ring_map::FROM) / wide as f64;
    let hides = cosmos_core::saturn::hides_km2(10_000_000);
    let mut dice = 7u64;
    let count: Vec<u32> = (0..wide * round)
        .map(|k| {
            let km = ring_map::FROM + ((k % wide) as f64 + 0.5) * step;
            let place = step * km * std::f64::consts::TAU / round as f64;
            // Knuth's way to numbers that fall at random with this mean.
            let (end, mut left, mut n) = ((-tau(km) * place / hides).exp(), 1.0, 0);
            loop {
                dice = dice
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                left *= (dice >> 11) as f64 / (1u64 << 53) as f64;
                if left <= end {
                    return n;
                }
                n += 1;
            }
        })
        .collect();
    let ice = ring_map::Ice::evened((wide, round), &count, hides, ring_draw::left_to_paint);
    RingNow::filled(ice.unwrap())
}

/// The light of the ring as it is painted from `now`.
fn painted(seam: &mut Seam, now: &RingNow, eye: &(Camera, View, Frame)) -> Vec<f64> {
    seam.easel.now = now.clone();
    let sun = -seam.saturn.r;
    let band = ring_draw::band(now, &eye.1, &seam.saturn, sun, 0.0, &[], false).unwrap();
    for _ in 0..8 {
        seam.easel.only_ring(&eye.1, Some(&band));
    }
    let all = seam.easel.ring_from(&eye.1, Some(&band), None);
    let light = |p: &[f32; 4]| (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]) as f64;
    all.iter().map(light).collect()
}

/// From the dark side, ice that a moon has thrown out gets fainter as it gets thinner,
/// down to nothing. Light that a dense ring lets through was given to every place that had
/// any ice: two years after a throw the last particles were tiles with hard edges, as
/// bright as the ring, and the end of the map was a sharp rim.
#[test]
fn thrown_ice_ends_softly_on_the_dark_side() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut seam = Seam::new(ctx);
    let (w, h) = (Seam::SIZE.0 as usize, Seam::SIZE.1 as usize);
    // Ever less from the F ring on: at 200,000 km a hundredth, and single particles later.
    let now = laid(|km| match km {
        km if km < 142_000.0 => 0.0,
        km => 0.3 * (-(km - 142_000.0) / 18_000.0).exp(),
    });
    for (round, up, km) in [(60.0, -14.0, 1_000_000.0), (120.0, -30.0, 1_000_000.0)] {
        let eye = seam.eye(round, up, km, [0.0; 2]);
        let light = painted(&mut seam, &now, &eye);
        let at = where_seen(&seam, &eye);
        let free = |k: usize| at[k].1 && (200_000.0..320_000.0).contains(&at[k].0);
        let mean = |from: f64, to: f64| {
            let on = (0..w * h).filter(|k| at[*k].1 && (from..to).contains(&at[*k].0));
            let all: Vec<f64> = on.map(|k| light[k]).collect();
            all.iter().sum::<f64>() / all.len() as f64
        };
        let (thick, thin) = (mean(150_000.0, 160_000.0), mean(235_000.0, 260_000.0));
        let mut most = 0.0f64;
        for k in (0..w * (h - 1)).filter(|k| k % w < w - 1 && free(*k)) {
            for next in [k + 1, k + w] {
                if free(next) {
                    most = most.max((light[k] - light[next]).abs() / thick);
                }
            }
        }
        println!(
            "{round} from the Sun, {up} up: {most:.3} from pixel to pixel, {:.3} left",
            thin / thick
        );
        assert!(thick > 0.001, "{thick}");
        assert!(
            most < 0.12 && thin < 0.1 * thick,
            "{most}, {thin} of {thick}"
        );
    }
}

/// Ice that a moon has thrown over the F ring hides nothing there: beside that ring there is
/// no ice today, and so no colour. What was thrown there got none, and stood as a black
/// double line in the ring that is painted from outside.
#[test]
fn no_black_line_beside_the_f_ring() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut seam = Seam::new(ctx);
    let now = laid(|km| if km < 120_000.0 { 0.0 } else { 0.6 });
    // The last view is so near that a pixel is some 100 km there, and begins at the A
    // ring's edge. Its last 400 km are darker, as measured, and get into the others' pixels.
    for (round, up, km, to, from) in [
        (33.0, 14.3, 600_000.0, [0.0; 2], 138_000.0),
        (100.0, 35.0, 600_000.0, [0.0; 2], 138_000.0),
        (33.0, 14.3, 900_000.0, [0.0; 2], 138_000.0),
        (33.0, 40.0, 200_000.0, [0.0, 0.87], 136_500.0),
    ] {
        let eye = seam.eye(round, up, km, to);
        let light = painted(&mut seam, &now, &eye);
        let at = where_seen(&seam, &eye);
        let mut near: Vec<f64> = (at.iter().zip(&light))
            .filter(|(a, _)| a.1 && (from..144_000.0).contains(&a.0))
            .map(|(_, l)| *l)
            .collect();
        near.sort_by(f64::total_cmp);
        assert!(near.len() > 1000, "{}", near.len());
        let (least, usual) = (near[0], near[near.len() / 2]);
        println!(
            "{km} km, {up} up: {least:.4} at least, {usual:.4} usually, {} pixels",
            near.len()
        );
        assert!(least > 0.5 * usual, "{least} for {usual}");
    }
}

/// The paint of the last way out does not shine through the particles on the next visit:
/// of what is painted only the F ring stays, whatever a moon has thrown to where it is.
#[test]
fn thrown_ice_is_not_there_twice() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut seam = Seam::new(ctx);
    // As much ice everywhere out to 230,000 km as in the C ring.
    let (wide, round) = (2048u32, 512u32);
    let step = (ring_map::THROWN_TO - ring_map::FROM) / wide as f64;
    let (hides, tau) = (400.0, 0.1);
    let count: Vec<u32> = (0..wide * round)
        .map(|k| {
            let km = ring_map::FROM + ((k % wide) as f64 + 0.5) * step;
            let place = step * km * std::f64::consts::TAU / round as f64;
            if (142_000.0..230_000.0).contains(&km) {
                (tau * place / hides) as u32
            } else {
                0
            }
        })
        .collect();
    let ice = ring_map::Ice::evened((wide, round), &count, hides, ring_draw::left_to_paint);
    let torn = RingNow::filled(ice.unwrap());
    for (round, up, km) in AROUND {
        let eye = seam.eye(round, up, km, [0.0; 2]);
        let at = where_seen(&seam, &eye);
        // Nothing but what is painted besides the particles, of which there are none.
        let [first, next] = [RingNow::default(), torn.clone()].map(|now| {
            let c = so_many(&mut seam, &now, &eye, (|_| 0, 400.0));
            let on = |from: f64, to: f64| {
                let some = (at.iter().zip(&c)).filter(|(a, _)| a.1 && (from..to).contains(&a.0));
                let all: Vec<f64> = some.map(|(_, p)| p[0] as f64).collect();
                all.iter().sum::<f64>() / all.len() as f64
            };
            [on(139_000.0, 141_500.0), on(150_000.0, 228_000.0)]
        });
        let what = format!("{round} from the Sun, {up} up: {first:.6?} and {next:.6?}");
        println!("{what}");
        // Less than this is not drawn at all.
        assert!(next[1] < 0.0002, "{what}");
        // Where a pixel is wide, the first has a little of the A ring's light in it.
        let off = (next[0] - first[0]).abs();
        assert!(off < 0.15 * first[0] + 0.001, "{what}");
    }
}

/// A single particle far out is a point. Once it was drawn out along the ring as those in
/// the ring are, into a dash, where it stands for about as much ice as there is room for in
/// a pixel.
#[test]
fn a_thrown_particle_is_a_point() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut seam = Seam::new(ctx);
    let w = Seam::SIZE.0;
    let apart = |k: u32| (k % w) % 24 == 12 && (k / w) % 24 == 12;
    let mut bad = vec![];
    for (round, up, km) in AROUND {
        let eye = seam.eye(round, up, km, [0.0; 2]);
        let at = where_seen(&seam, &eye);
        for hides in [1e5, 2e5] {
            let some = (|k| apart(k) as u32, hides);
            let light = so_many(&mut seam, &RingNow::default(), &eye, some);
            // What is softly around one is no light of its own.
            let soft = |k: usize| {
                let k = k as u32;
                let near = |x: u32, most: u32| (x / 24 * 24 + 12).min(most - 1);
                0.2 * light[(near(k / w, Seam::SIZE.1) * w + near(k % w, w)) as usize][0]
            };
            let (mut lit, mut dark, mut beside) = (0, 0, 0);
            for (k, (p, a)) in light.iter().zip(&at).enumerate() {
                // From where on nothing in the ring's plane is left to be drawn out.
                if !a.1 || a.0 < 200_000.0 {
                    continue;
                }
                match (apart(k as u32), p[0] > soft(k)) {
                    (true, true) => lit += 1,
                    (true, false) => dark += 1,
                    (false, true) => beside += 1,
                    _ => {}
                }
            }
            let what = format!(
                "{round} from the Sun, {up} up, {hides} km²: {lit} lit, {dark} not, {beside} \
                 beside"
            );
            println!("{what}");
            if lit < 25 || dark + beside > 0 {
                bad.push(what);
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// How many of 20 torn rings keep to what docs/FLIGHT.md asks for on the way out: light
/// within 2% and likeness above 0.99.
#[test]
#[ignore = "a table"]
fn twenty_torn_rings() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut seam = Seam::new(ctx);
    let eyes = [
        (33.0, 14.3, 400_000.0),
        (33.0, 14.3, 600_000.0),
        (120.0, 40.0, 400_000.0),
        (120.0, 40.0, 600_000.0),
    ];
    let mut all = vec![];
    for k in 0..20 {
        let turns = [0.3, 1.0, 3.0, 10.0, 30.0][k % 5];
        let c = torn(ctx, 10_000_000, k, turns);
        let splashed = c.sim().read_tilts(&ctx.client).unwrap();
        let hit = splashed.iter().filter(|t| **t != 0).count() as f64 / c.n as f64;
        let now = crate::door::map_of(ctx, &c).unwrap().recv().unwrap();
        for (round, up, km) in eyes {
            let eye = seam.eye(round, up, km, [0.0; 2]);
            let both = seam.both(&c, &now, &eye, 1.0);
            let (light, hides, same) = compare(&both);
            println!(
                "ring {k}, {turns} turns after, {:.2}% splashed, {km} km, {up} up: light \
                 {light:.3}, hides {hides:.3}, alike {same:.4}",
                100.0 * hit
            );
            all.push(((light - 1.0).abs(), same, turns));
        }
    }
    let good = |a: &&(f64, f64, f64)| a.0 < 0.02 && a.1 > 0.99;
    println!(
        "{} of {} keep to both",
        all.iter().filter(good).count(),
        all.len()
    );
    for turns in [0.3, 1.0, 3.0, 10.0, 30.0] {
        let of: Vec<_> = all.iter().filter(|a| a.2 == turns).collect();
        let most = of.iter().map(|a| a.0).fold(0.0, f64::max);
        let least = of.iter().map(|a| a.1).fold(1.0, f64::min);
        let n = of.iter().filter(|a| good(a)).count();
        println!(
            "{turns} turns: {n} of {}, light off by up to {most:.3}, alike from {least:.4}",
            of.len()
        );
    }
}

/// The camera is the same on both sides of the door, on the way in and out, and stays so
/// until somebody turns it: Saturn and its ring do not move by half a pixel. Then the
/// ring comes level by and by.
#[test]
fn nothing_moves_when_the_door_opens() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut hall = Hall::new(ctx, 1000, 200_000);
    hall.arrive();
    hall.frames(60, 1.0 / 60.0);
    hall.belt.paused = true;
    hall.frames(2, 0.0);
    // Where the outlines are: of Saturn, and of its ring at two distances.
    let marks = |hall: &Hall| -> Vec<[f64; 2]> {
        let t = *hall.belt.saturn().unwrap();
        let frame = Frame::of(&t).unwrap();
        let view = hall.belt.view(SCREEN);
        let round = |k: usize| (k as f64 / 40.0 * std::f64::consts::TAU).sin_cos();
        let ring = [0.55, 0.85].into_iter().flat_map(|r| {
            (0..40).map(move |k| {
                let (s, c) = round(k);
                DVec3::new(r * c, r * s, 0.0)
            })
        });
        let ball = (0..40).map(|k| {
            let (s, c) = round(k);
            t.r + (view.right * c + view.up * s) * t.radius
        });
        let ring = ring.map(|p| frame.place(p));
        let all = ring.chain(ball).map(|r| view.place(r).expect("ahead"));
        all.map(|p| [p[0], p[1]]).collect()
    };
    let far = |a: &[[f64; 2]], b: &[[f64; 2]]| {
        let one = |(a, b): (&[f64; 2], &[f64; 2])| (a[0] - b[0]).hypot(a[1] - b[1]);
        a.iter().zip(b).map(one).fold(0.0, f64::max)
    };
    let (before, was) = (marks(&hall), hall.belt.view(SCREEN));
    hall.enter();
    hall.frame(0.0, None);
    assert!(hall.door.is_inside());
    let now = hall.belt.view(SCREEN);
    for (a, b) in [
        (was.ahead, now.ahead),
        (was.up, now.up),
        (was.right, now.right),
    ] {
        assert!((a - b).length() < 1e-6, "{a} {b}");
    }
    // The card is told the same as well.
    let (card, _, _) = hall.camera.matrices(SCREEN.0 as f32 / SCREEN.1 as f32);
    let edge = card * glam::Vec4::new(0.85, 0.0, 0.0, 1.0);
    let edge = [
        (edge.x / edge.w * 0.5 + 0.5) as f64 * SCREEN.0 as f64,
        (0.5 - edge.y / edge.w * 0.5) as f64 * SCREEN.1 as f64,
    ];
    assert!(
        far(&[edge], &before[40..41]) < 0.5,
        "{edge:?} {:?}",
        before[40]
    );
    for k in 0..90 {
        hall.frame(1.0 / 60.0, None);
        let moved = far(&before, &marks(&hall));
        assert!(moved < 0.1, "frame {k}: {moved} pixels");
    }
    // Out again.
    hall.with(|door, w| door.leave(w));
    while hall.door.is_inside() {
        hall.frame(1.0 / 60.0, None);
    }
    hall.frames(60, 1.0 / 60.0);
    let moved = far(&before, &marks(&hall));
    assert!(moved < 0.1, "outside: {moved} pixels");
    // Back in, and a drag: it does not lean any more after that, and there is no jerk.
    hall.enter();
    hall.frames(40, 1.0 / 60.0);
    let lean = hall.camera.roll.by;
    assert!(lean.abs() > 0.1, "{lean}");
    hall.camera.orbit(1.0, 0.0);
    let mut last = lean;
    for k in 0..300 {
        hall.frame(1.0 / 60.0, None);
        let by = hall.camera.roll.by;
        assert!((by - last).abs() < 0.02, "frame {k}: from {last} to {by}");
        last = by;
    }
    assert!(last.abs() < 1e-3, "{last}");
}

/// Who throws a moon into the ring, leaves, flies about for a while and comes back finds
/// it as they left it, to the last bit, and reads from which day it is. The days go on
/// in the ring and outside as one calendar, and the belt takes the same steps as if
/// nobody had been in the ring.
#[test]
fn the_ring_waits_and_the_belt_catches_up() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut hall = Hall::new(ctx, 20_000, 200_000);
    hall.arrive();
    let day = |hall: &Hall| hall.belt.date().unwrap();
    let (tick, before) = (hall.belt.run.place().tick, day(&hall));
    hall.enter();
    hall.frames(40, 1.0 / 60.0);
    assert!(hall.belt.ring().is_today());
    // A moon from beside the ring, thrown.
    let at = hall.with(|door, w| door.place_beside(w));
    let at = at.expect("a place in view");
    assert!((at[0].hypot(at[1]) - 1.0).abs() < 1e-9);
    assert_eq!(hall.clock.moon_count(), 0);
    hall.clock.pending_moons.push(crate::sim::MoonChange::Add {
        mass: 1e-5,
        pos: at,
        push: [-0.2 * at[0], -0.2 * at[1]],
    });
    (hall.clock.speed, hall.clock.slow.on) = (20.0, false);
    let mut last = day(&hall);
    let begun = Instant::now();
    // Longer than a step of the belt, which is 64 days.
    while last < before + 80.0 {
        hall.frame(1.0 / 60.0, None);
        assert!(day(&hall) >= last, "{} after {last}", day(&hall));
        last = day(&hall);
        assert!(
            begun.elapsed().as_secs() < 60,
            "only {} days",
            last - before
        );
    }
    assert_eq!(hall.clock.moon_count(), 1);
    let stayed = last - before;
    let turned = hall.clock.moon_periods_elapsed() * std::f64::consts::TAU;
    let want = turned * cosmos_core::saturn::unit_days();
    assert!(
        (stayed - want).abs() < 0.2,
        "{stayed} days, and the ring {want}"
    );
    assert!(stayed > 30.0, "{stayed}");
    // The belt has not moved, and Saturn has.
    assert_eq!(hall.belt.run.place().tick, tick);
    let saturn = hall.belt.saturn().unwrap().r;

    hall.with(|door, w| door.leave(w));
    while hall.door.is_inside() {
        hall.frame(1.0 / 60.0, None);
    }
    hall.belt.paused = true;
    let left = hall.belt.date().unwrap();
    hall.frames(60, 1.0 / 60.0);
    assert!(hall.belt.sky.is_none(), "the belt is where the calendar is");
    assert!((day(&hall) - left).abs() < 1e-3 && left >= last);
    let there = hall.belt.saturn().unwrap().r;
    assert!((there - saturn).length() < 1e-6, "Saturn did not jump");
    assert!(hall.belt.run.place().tick > tick);
    // The ring that is painted now is the torn one, with the moon in it.
    assert!(!hall.belt.ring().is_today() && hall.belt.moons.len() == 1);
    let digest = |c: &Clock| crate::state_digest(&ctx.client, c.sim());
    let ring = digest(hall.door.ring_for_tests().unwrap());

    // Around for a year or so, and back.
    hall.belt.paused = false;
    // Not to the Sun: the planets wait while one stands before it.
    hall.belt.flight.home(&hall.belt.things);
    hall.frames(200, 1.0 / 60.0);
    // Time stays as slow as it was at Saturn, until somebody wants it faster.
    hall.belt.speed = 1.0;
    hall.frames(300, 1.0 / 60.0);
    let away = day(&hall);
    assert!(away > left + 30.0, "{away} {left}");
    let Sign::Open { left: said } = ({
        hall.arrive();
        hall.belt.door.clone()
    }) else {
        panic!("shut");
    };
    // The door counts the ring's whole steps, of some 20 minutes. Whoever leaves so soon
    // after midnight did so the day before.
    let days = [left, left - 0.015].map(|day| Some(hall.belt.day_text(day)));
    assert!(days.contains(&said), "{said:?}, not {days:?}");
    hall.belt.paused = true;
    hall.enter();
    hall.frame(0.0, None);
    assert_eq!(digest(&hall.clock), ring, "as they left it");
    assert!(day(&hall) > left + 30.0, "and it is today");

    // Another belt, without any of that, to the same step.
    let (tick, hash) = hash(&hall.belt);
    let mut alone = open(ctx, few(20_000));
    go(ctx, &mut alone, Goal::before(0));
    alone.paused = false;
    while alone.run.place().tick < tick {
        alone.run.go(Goal { tick, all: true }, None, 100).unwrap();
    }
    assert_eq!(
        (alone.run.place().tick, alone.run.belt().hash()),
        (tick, hash)
    );
}

impl Hall {
    /// Into the ring, and a moon thrown at it: until `days` have passed there.
    fn visit(&mut self, days: f64, at: f64) {
        self.enter();
        self.frames(40, 1.0 / 60.0);
        assert!(
            self.door.is_inside(),
            "{:?}, {:?}",
            self.belt.door,
            self.belt.said
        );
        // The ring has turned a little before the throw, also where time is slow.
        (self.clock.speed, self.clock.slow.on) = (10.0, false);
        self.frames(2, 1.0 / 60.0);
        let from = self.belt.date().unwrap();
        let (s, c) = at.sin_cos();
        self.clock.pending_moons.push(crate::sim::MoonChange::Add {
            mass: 1e-5,
            pos: [c, s],
            push: [-0.2 * c, -0.2 * s],
        });
        let begun = Instant::now();
        while self.belt.date().unwrap() < from + days {
            self.frame(1.0 / 60.0, None);
            assert!(begun.elapsed().as_secs() < 60);
        }
        assert!(self.clock.error.is_none(), "{:?}", self.clock.error);
    }

    fn leave(&mut self) {
        self.with(|door, w| door.leave(w));
        let begun = Instant::now();
        while self.door.is_inside() {
            self.frame(1.0 / 60.0, None);
            assert!(begun.elapsed().as_secs() < 60);
        }
    }

    fn fly_to(&mut self, name: &str) {
        let to = self.belt.things.iter().find(|t| t.name == name);
        let who = to.expect("there").who;
        self.belt.flight.fly(who, &self.belt.things);
    }

    fn ring_digest(&self) -> u64 {
        let ring = self.door.ring_for_tests().expect("a ring");
        crate::state_digest(&self.stage.ctx.client, ring.sim())
    }
}

/// A journey is saved into one file and opened again: the belt replays to its end by
/// itself, and at Saturn the ring is as it was left, with the same bits, from the same
/// day, and with all of its past to go back to. Saved from outside, and from inside the
/// ring while the belt is behind. A belt's own file still is one.
#[test]
fn a_journey_is_saved_and_opened_again() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("journey-{}", std::process::id()));
    // Of another run that had the same number.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut hall = Hall::new(ctx, 20_000, 200_000);
    hall.belt.path = dir.join(FILE).display().to_string();
    // Nobody has been in the ring: that is a belt and nothing else.
    hall.belt.asked = Some(Ask::Save);
    hall.frames(3, 1.0 / 60.0);
    let belt = PathBuf::from(&hall.belt.path);
    assert_eq!(belt, dir.join(FILE), "{:?}", hall.belt.file_status);
    // With the days since its last step, if there are any.
    let (_, _, (ring, ahead)) = read(&belt).unwrap();
    assert!(ring.is_none() && (0.0..66.0).contains(&ahead));

    hall.arrive();
    hall.visit(3.0, 0.4);
    hall.leave();
    hall.belt.paused = true;
    hall.frames(5, 1.0 / 60.0);
    let (day, ring) = (hall.belt.date().unwrap(), hall.ring_digest());
    let end = hash(&hall.belt);
    hall.belt.asked = Some(Ask::Save);
    hall.frames(3, 1.0 / 60.0);
    let outside = PathBuf::from(&hall.belt.path);
    assert_eq!(outside, dir.join(JOURNEY), "{:?}", hall.belt.file_status);

    // Back in, for long enough that the belt has steps to take after them, and saved from
    // there.
    hall.belt.paused = false;
    hall.arrive();
    hall.visit(80.0, 2.0);
    hall.clock.paused = true;
    hall.frames(2, 1.0 / 60.0);
    let inside = dir.join("from-inside.cosmosjourney");
    hall.with(|door, w| door.save_for_tests(w, &inside));
    assert!(inside.exists(), "{:?}", hall.display.file_status);
    let later = (
        hall.belt.date().unwrap(),
        crate::state_digest(&ctx.client, hall.clock.sim()),
        hall.clock.run.tick(),
    );
    drop(hall);

    for (file, day, ring, visits) in [(&outside, day, ring, 1), (&inside, later.0, later.1, 2)] {
        let mut hall = Hall::new(ctx, 1000, 100_000);
        hall.belt.path = file.display().to_string();
        hall.belt.asked = Some(Ask::Open);
        hall.frame(0.0, None);
        assert_eq!(hall.belt.asteroids(), 20_000, "{:?}", hall.belt.file_status);
        ready(ctx, &mut hall.belt);
        // The belt plays by itself.
        hall.belt.speed = 5.0;
        let begun = Instant::now();
        while hall.belt.run.is_behind() || hall.belt.sky.is_some() {
            hall.frame(1.0 / 60.0, None);
            assert!(begun.elapsed().as_secs() < 60);
        }
        if file == &outside {
            assert_eq!(hash(&hall.belt), end);
        }
        assert!(hall.belt.paused);
        let now = hall.belt.date().unwrap();
        assert!((now - day).abs() < 0.01, "{now} for {day}");
        assert_eq!(hall.door.visits_for_tests().len(), visits);
        hall.arrive();
        assert_eq!(hall.ring_digest(), ring, "another ring");
        assert!(!hall.belt.ring().is_today() && !hall.belt.moons.is_empty());
        let Sign::Open { left: Some(left) } = &hall.belt.door else {
            panic!("{:?}", hall.belt.door);
        };
        // As exact as above: near midnight that is one day or the other.
        let days = [day - 0.01, day + 0.01].map(|d| hall.belt.day_text(d));
        assert!(days.contains(left), "from {left} and not {days:?}");
        // It is live, and its whole past is there.
        hall.enter();
        hall.frame(0.0, None);
        assert!(!hall.clock.is_playback() && !hall.clock.looking_back());
        hall.clock.request_seek(ctx, 0).unwrap();
        while hall.clock.seeking() {
            hall.clock.step(0);
        }
        assert_eq!((hall.clock.run.tick(), hall.clock.moon_count()), (0, 0));
        assert!(hall.clock.looking_back());
    }

    // What is no journey, or damaged, leaves everything as it was.
    let mut hall = Hall::new(ctx, 1000, 100_000);
    let mut bad = std::fs::read(&inside).unwrap();
    let k = bad.len() / 2;
    bad[k] ^= 1;
    let damaged = dir.join("damaged.cosmosjourney");
    std::fs::write(&damaged, &bad).unwrap();
    hall.belt.path = damaged.display().to_string();
    hall.belt.asked = Some(Ask::Open);
    hall.frame(0.0, None);
    let (ok, why) = hall.belt.file_status.clone().unwrap();
    assert!(!ok && why.contains("damaged"), "{why}");
    assert_eq!(hall.belt.asteroids(), 1000);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Where the card is too small for both, the belt sleeps in ordinary memory while one is
/// at Saturn, time goes on for the planets, and flying away wakes it up; the ring sleeps
/// then, and neither has lost a bit. Where even that is not enough the door says so, and
/// offers fewer particles.
#[test]
fn on_a_small_card_belt_and_ring_take_turns() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    // Other programs may have taken it, and then the door rightly says no.
    if !cosmos_gpu::asleep::has_room(1 << 30) {
        println!("NOT TESTED: this computer has too little free memory just now");
        return;
    }
    const N: usize = 1_000_000;
    let need = cosmos_gpu::ring_session::compact_need(N as u64);
    let mut hall = Hall::new(ctx, 5_000_000, N);
    hall.belt.run.allow(0);
    let left = |hall: &mut Hall, bytes: u64| {
        let _ = crate::room::free(ctx);
        hall.door.card = Some(crate::room::reserved(ctx) + bytes);
    };
    // Not even with the belt asleep.
    left(&mut hall, need - 500_000_000);
    hall.frame(0.016, None);
    hall.fly_to("Saturn");
    while !matches!(hall.belt.door, Sign::Shut { .. }) {
        hall.frame(1.0 / 60.0, None);
    }
    let Sign::Shut { why, fewer } = hall.belt.door.clone() else {
        panic!("open");
    };
    assert!(
        why.contains("too little free memory") && fewer.is_none(),
        "{why}"
    );
    assert!(!hall.belt.is_asleep());

    // Only with it asleep.
    hall.fly_to("Sun");
    hall.frames(5, 0.016);
    left(&mut hall, need - 40_000_000);
    let before = (hall.belt.run.belt().hash(), hall.belt.date().unwrap());
    hall.belt.speed = 0.05;
    hall.arrive();
    assert!(hall.belt.is_asleep(), "the belt gave way");
    let asleep = Some(super::super::visit::ASLEEP);
    assert_eq!(hall.belt.said.as_deref(), asleep, "and says so by itself");
    let asleep_from = hall.belt.run.place().tick;
    hall.frames(30, 0.016);
    assert!(
        hall.belt.date().unwrap() > before.1,
        "and the planets go on"
    );
    assert_eq!(hall.belt.run.place().tick, asleep_from);
    // Nothing can be done to it meanwhile.
    for ask in [Ask::Again, Ask::Go(Goal::before(0))] {
        (hall.belt.asked, hall.belt.said) = (Some(ask), None);
        hall.frame(0.016, None);
        assert_eq!(hall.belt.said.as_deref(), asleep);
    }
    hall.belt.throw_for_me();
    assert!(hall.belt.is_asleep() && hall.belt.run.record().events().is_empty());
    hall.visit(2.0, 1.0);
    // All of it can be saved from there, and plays back to where the belt went to sleep.
    let name = format!("asleep-{}.cosmosjourney", std::process::id());
    let file = std::env::temp_dir().join(name);
    hall.with(|door, w| door.save_for_tests(w, &file));
    let saved = std::fs::read(&file).unwrap_or_else(|_| panic!("{:?}", hall.display.file_status));
    std::fs::remove_file(&file).unwrap();
    let journey = Journey::decode(&saved).unwrap();
    assert!(journey.ahead > 1.9 && journey.saturn.is_some_and(|p| p.visits.len() == 1));
    let (record, last) = Record::decode(&journey.belt).unwrap();
    let mut again = open(ctx, few(5_000_000));
    let goal = Goal {
        tick: record.end(),
        all: true,
    };
    again.run.go(goal, None, 100).unwrap();
    assert_eq!(record.end(), asleep_from);
    assert_eq!(
        again.run.belt().hash(),
        last.belt,
        "the end it was saved with"
    );
    drop(again);
    hall.leave();
    let ring = hall.ring_digest();
    assert!(hall.belt.is_asleep(), "still at Saturn");

    // Away, with no room for both: the ring sleeps now.
    left(&mut hall, 100_000_000);
    hall.fly_to("Sun");
    let begun = Instant::now();
    while hall.belt.is_asleep() || hall.belt.sky.is_some() {
        hall.frame(1.0 / 60.0, None);
        assert!(begun.elapsed().as_secs() < 60);
    }
    assert!(hall.door.is_asleep_for_tests());
    assert_ne!(hall.belt.said.as_deref(), asleep, "they are back");
    hall.belt.paused = true;
    let (tick, hash) = hash(&hall.belt);
    let mut alone = open(ctx, few(5_000_000));
    alone.run.go(Goal { tick, all: true }, None, 100).unwrap();
    assert_eq!(
        (alone.run.place().tick, alone.run.belt().hash()),
        (tick, hash)
    );
    drop(alone);

    // And back: it wakes up as it was.
    hall.belt.paused = false;
    left(&mut hall, 4_000_000_000);
    hall.arrive();
    assert!(!hall.door.is_asleep_for_tests());
    assert_eq!(hall.ring_digest(), ring);
}

/// Whatever somebody does at the wrong moment: they go out while the ring still turns up,
/// throw a moon and let time run while they leave, leave on the way to another moment,
/// begin the ring again, or send the belt back to before they were done in the ring.
/// What is painted is always the ring that is there, and nothing of it is lost unasked.
#[test]
fn every_moment_is_a_good_one_to_leave() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut hall = Hall::new(ctx, 20_000, 200_000);
    let digest = |hall: &Hall| crate::state_digest(&ctx.client, hall.clock.sim());
    hall.arrive();
    let day = hall.belt.date().unwrap();
    // Out again before it was there, on the same day or nearly so.
    hall.enter();
    hall.frames(10, 1.0 / 60.0);
    assert!(hall.door.is_turning() && !hall.door.is_leaving());
    hall.leave();
    assert!(hall.belt.ring().is_today() && hall.belt.date().unwrap() < day + 1.0);
    // Nobody paused anything.
    assert!(!hall.belt.paused);

    // A moon, and more of them and time while they leave.
    hall.frames(30, 1.0 / 60.0);
    hall.visit(3.0, 0.7);
    let (ring, step) = (digest(&hall), hall.clock.run.tick());
    hall.with(|door, w| door.leave(w));
    while hall.door.is_inside() {
        hall.clock.paused = false;
        hall.clock.pending_moons.push(crate::sim::MoonChange::Add {
            mass: 1e-5,
            pos: [0.0, 1.0],
            push: [0.0, 0.0],
        });
        hall.frame(1.0 / 60.0, None);
    }
    let left = hall.door.ring_for_tests().unwrap();
    assert_eq!((left.run.tick(), left.moon_count()), (step, 1));
    assert_eq!(hall.ring_digest(), ring, "it stood still");
    assert!(!hall.belt.ring().is_today());

    // On the way to another moment.
    hall.belt.paused = true;
    hall.frames(60, 1.0 / 60.0);
    hall.enter();
    hall.frame(0.0, None);
    hall.clock.request_seek(ctx, 1).unwrap();
    hall.with(|door, w| door.leave(w));
    assert!(!hall.clock.seeking());
    let at = hall.clock.run.tick();
    hall.leave();
    assert_eq!(hall.door.ring_for_tests().unwrap().run.tick(), at);

    // Begun again: the visits before are no more, and it is as it was measured.
    hall.frames(60, 1.0 / 60.0);
    hall.belt.paused = false;
    hall.enter();
    hall.frames(60, 1.0 / 60.0);
    let before = hall.belt.date().unwrap();
    hall.clock.restart(ctx, 200_000, SATURN, None).unwrap();
    hall.with(|door, w| door.begin_again(w));
    hall.frames(30, 1.0 / 60.0);
    assert!(hall.belt.date().unwrap() >= before, "the day goes on");
    hall.leave();
    assert!(hall.belt.ring().is_today() && hall.belt.moons.is_empty());
    assert_eq!(hall.door.visits_for_tests().len(), 1);

    // A long visit, and then the belt back to the middle of it.
    hall.frames(60, 1.0 / 60.0);
    let from = hall.belt.run.place().tick;
    // Longer than two steps of the belt, of 64 days each.
    hall.visit(130.0, 0.7);
    hall.leave();
    hall.belt.paused = true;
    hall.frames(60, 1.0 / 60.0);
    let to = hall.belt.run.place().tick;
    assert!(to > from + 1, "{from} {to}");
    hall.belt.asked = Some(Ask::Go(Goal::before(from + (to - from) / 2)));
    hall.frame(0.0, None);
    while hall.belt.seek.is_some() || hall.belt.maker.is_some() {
        hall.frame(0.0, None);
    }
    hall.frames(3, 0.0);
    // Only looking: it is all still there.
    assert_eq!(hall.belt.door, Sign::Behind);
    assert_eq!(hall.door.visits_for_tests().len(), 2);
    // Another way on from there.
    hall.door.forgets = false;
    hall.belt.throw_for_me();
    hall.frames(3, 0.0);
    assert!(hall.door.visits_for_tests().is_empty());
    assert!(hall.belt.ring().is_today() && hall.belt.moons.is_empty());
    assert_eq!(hall.belt.said.as_deref(), Some(crate::door::UNDONE));
    assert!(hall.door.forgets, "no undo into a ring that never was");
}

/// The moon in the hand is in the picture, where it is held and as large as it is said to
/// be, and in the Sun. So is one in the ring's run.
#[test]
fn a_moon_in_the_hand_can_be_seen() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let file = std::env::temp_dir().join(format!("door-moon-{}.png", std::process::id()));
    let mut hall = Hall::new(ctx, 1000, 200_000);
    hall.belt.show_hud = false;
    hall.arrive();
    hall.enter();
    hall.frames(40, 1.0 / 60.0);
    hall.clock.paused = true;
    let pos = hall.with(|door, w| door.place_beside(w));
    let pos = pos.expect("a place in view");
    hall.door.hand = Some((crate::hand::NEW, pos, 1e-5));
    for own in ["in the hand", "in the run"] {
        if own == "in the run" {
            hall.door.hand = None;
            let add = crate::sim::MoonChange::Add {
                mass: 1e-5,
                pos,
                push: [0.0; 2],
            };
            hall.clock.pending_moons.push(add);
            hall.frame(0.0, None);
            assert_eq!(hall.clock.moon_count(), 1);
        }
        hall.frame(0.0, Some(&file));
        let decoder =
            png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&file).unwrap()));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        let each = info.line_size / info.width as usize;
        let [(_, at, radius)] = hall.belt.moons[..] else {
            panic!("{:?}", hall.belt.moons);
        };
        let frame = Frame::of(hall.belt.saturn().unwrap()).unwrap();
        let view = hall.belt.view(SCREEN);
        let r = frame.place(at);
        let [x, y, _] = view.place(r).expect("in view");
        let across = radius * crate::saturn::LONG * view.pixel().recip() / (r - view.eye).length();
        assert!(across > 5.0, "{across} pixels");
        // Bright pixels around it: how many, and their middle.
        let (mut n, mut mx, mut my) = (0.0, 0.0, 0.0);
        let far = (1.2 * across) as i64;
        for (dx, dy) in (-far..=far).flat_map(|dx| (-far..=far).map(move |dy| (dx, dy))) {
            let (px, py) = (x as i64 + dx, y as i64 + dy);
            if (0..SCREEN.0 as i64).contains(&px) && (0..SCREEN.1 as i64).contains(&py) {
                let at = py as usize * info.line_size + px as usize * each;
                if pixels[at..at + 3].iter().all(|c| *c > 40) {
                    (n, mx, my) = (n + 1.0, mx + dx as f64, my + dy as f64);
                }
            }
        }
        let disc = std::f64::consts::PI * across * across;
        println!("{own}: {across:.1} pixels, {:.2} of it bright", n / disc);
        assert!((0.4..1.15).contains(&(n / disc)), "{own}: {n} of {disc}");
        assert!(
            (mx / n).hypot(my / n) < 0.5 * across,
            "{own}: {} {}",
            mx / n,
            my / n
        );
    }
    std::fs::remove_file(&file).unwrap();
}

/// Every state of the door has its words on the screen, and its button does what it says.
/// With `COSMOS_PICTURES` each is also a picture in that folder.
#[test]
fn the_door_says_what_it_does() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = std::env::var_os("COSMOS_PICTURES").map(PathBuf::from);
    let mut hall = Hall::new(ctx, 20_000, 200_000);
    hall.arrive();
    hall.belt.paused = true;
    hall.frames(30, 1.0 / 60.0);
    let open = |left: Option<&str>| Sign::Open {
        left: left.map(String::from),
    };
    let shut = Sign::Shut {
        why: crate::room::too_little(10_000_000, Some(2_000_000)),
        fewer: Some(2_000_000),
    };
    let into = "Into the ring (Enter)";
    let signs = [
        (hall.belt.door.clone(), into, Some(Knock::Enter)),
        (
            open(Some("4 May 2027")),
            "It is as you left it on 4 May 2027.",
            None,
        ),
        (open(Some("4 May 2027")), into, Some(Knock::Enter)),
        (
            Sign::Loading(0.42),
            "The ring's particles are on their way: 42%",
            None,
        ),
        (
            shut,
            "With 2 million particles",
            Some(Knock::Fewer(2_000_000)),
        ),
        (Sign::Behind, "Go to the end", Some(Knock::ToTheEnd)),
    ];
    let Hall { stage, belt, .. } = &mut hall;
    for (k, (sign, words, knock)) in signs.into_iter().enumerate() {
        (belt.door, belt.knocks) = (sign, None);
        stage.frames(belt, 40);
        let said = stage.words(belt);
        let line = said.iter().find(|t| t.0 == words);
        let line = line.unwrap_or_else(|| panic!("{words}: {said:?}"));
        assert_eq!(line.2, 1, "{words}: as narrow as what was said before");
        if let Some(folder) = &folder {
            stage.frame(
                belt,
                0.0,
                vec![],
                Some(&folder.join(format!("words-{k}.png"))),
            );
        }
        if knock.is_some() {
            stage.click(belt, words);
            assert_eq!(belt.knocks, knock, "{words}");
        }
    }
    // Away from Saturn it says nothing.
    belt.door = Sign::None;
    stage.frames(belt, 40);
    assert!(!stage.texts(belt).iter().any(|t| t.contains("ring (Enter)")));
}

/// The moons of Saturn keep their names, where they were, when the door opens and closes.
/// Inside, what is written below the ring leads out again and tells what is real.
#[test]
fn the_names_stay_and_the_words_inside_lead_out() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut hall = Hall::new(ctx, 1000, 200_000);
    hall.arrive();
    hall.belt.paused = true;
    hall.frames(60, 1.0 / 60.0);
    // Far enough out that more than one of them is in the picture.
    let Hall { belt, .. } = &mut hall;
    belt.flight
        .zoom(-6.0, None, (800.0, 480.0), SCREEN, &belt.things);
    hall.frames(120, 1.0 / 60.0);
    let called =
        |hall: &Hall| -> Vec<&'static str> { hall.belt.things.iter().map(|t| t.name).collect() };
    let known = called(&hall);
    type Named = Vec<(String, egui::Pos2)>;
    let names = |all: Vec<(String, egui::Pos2, usize)>| -> Named {
        let all = all.into_iter().filter(|t| known.contains(&t.0.as_str()));
        all.map(|t| (t.0, t.1)).collect()
    };
    let outside = |hall: &mut Hall| names(hall.stage.words(&mut hall.belt));
    let inside = |hall: &mut Hall| {
        let Hall { stage, belt, .. } = hall;
        names(stage.words_of(vec![], |ctx| belt.show_names_at_saturn(ctx, SCREEN)))
    };
    let same = |a: &Named, b: &Named| {
        assert_eq!(a.len(), b.len(), "{a:?}, {b:?}");
        for ((a, at), (b, there)) in a.iter().zip(b) {
            assert_eq!(a, b);
            assert!((*at - *there).length() < 0.5, "{a}: {at} {there}");
        }
    };
    let before = outside(&mut hall);
    let moons = before.iter().filter(|n| n.0 != "Saturn").count();
    assert!(moons >= 2, "{before:?}");
    hall.enter();
    hall.frame(0.0, None);
    assert!(hall.door.is_inside());
    same(&before, &inside(&mut hall));
    hall.frames(40, 1.0 / 60.0);
    same(&before, &inside(&mut hall));

    // What is written there, and a click on it.
    let click = |hall: &mut Hall, text: &str| -> bool {
        let Hall {
            stage, door, clock, ..
        } = hall;
        let mut leaves = false;
        let mut words = |events: Vec<egui::Event>| {
            stage.words_of(events, |ctx| {
                leaves |= door.say_where(ctx, clock, Some("4 May 2027"), 900.0);
            })
        };
        (0..3).for_each(|_| drop(words(vec![])));
        let all = words(vec![]);
        let at = all.iter().find(|t| t.0 == text);
        let at = at.unwrap_or_else(|| panic!("{text}: {all:?}")).1;
        words(vec![egui::Event::PointerMoved(at)]);
        for pressed in [true, false] {
            words(vec![egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }]);
        }
        leaves
    };
    let says = |hall: &mut Hall, text: &str| -> bool {
        let Hall {
            stage, door, clock, ..
        } = hall;
        let mut words = || {
            stage.words_of(vec![], |ctx| {
                door.say_where(ctx, clock, Some("4 May 2027"), 900.0);
            })
        };
        // The first time it only finds out how large it is.
        words();
        words().iter().any(|t| t.0.contains(text))
    };
    assert!(says(
        &mut hall,
        "You are in Saturn's ring: 200,000 particles."
    ));
    assert!(says(&mut hall, "4 May 2027") && !says(&mut hall, "Not simulated"));
    assert!(!click(&mut hall, "What is real here?"));
    assert!(says(&mut hall, "Not simulated") && says(&mut hall, "Cassini measured"));
    assert!(!click(&mut hall, "Close"));
    assert!(!says(&mut hall, "Not simulated"));
    assert!(click(&mut hall, "Back out to the planets (Esc)"));

    // Without panels at first, so that the ring stays in view, and nothing is said about
    // moons before there is one. The frame around the picture says where one is, on which
    // day, what is real and how to get out. The panels have their lid down.
    let panels = |hall: &mut Hall| -> Vec<String> {
        let Hall {
            stage,
            belt,
            clock,
            display,
            ..
        } = hall;
        let stats = crate::hud::Stats::default();
        let mut words = || {
            stage.words_of(vec![], |ctx| {
                crate::hud::ui(ctx, clock, display, &stats);
                belt.show_names_at_saturn(ctx, SCREEN);
            })
        };
        (0..3).for_each(|_| drop(words()));
        words().into_iter().map(|t| t.0).collect()
    };
    let has = |all: &[String], text: &str| all.iter().any(|t| t.contains(text));
    assert!(!hall.display.show_hud);
    hall.display.front.at_saturn = Some("4 May 2027".into());
    let all = panels(&mut hall);
    for text in [
        "Saturn's ring",
        "4 May 2027, 200,000 particles",
        "What is real here?",
        "Back to the planets",
        "Big moon",
    ] {
        assert!(has(&all, text), "{text}: {all:?}");
    }
    hall.display.show_hud = true;
    let all = panels(&mut hall);
    assert!(
        has(&all, "CONTROLS") && !has(&all, "Reset simulation"),
        "{all:?}"
    );
    let note = crate::hud::NOTE;
    assert!(!has(&all, "Moon 1") && !has(&all, note), "{all:?}");
    let pos = hall.with(|door, w| door.place_beside(w)).unwrap();
    hall.clock.pending_moons.push(crate::sim::MoonChange::Add {
        mass: 1e-5,
        pos,
        push: [0.0; 2],
    });
    hall.frames(3, 0.0);
    let all = panels(&mut hall);
    assert!(has(&all, "Moon 1") && has(&all, note), "{all:?}");
    hall.display.show_hud = false;
    let all = panels(&mut hall);
    assert!(has(&all, "Moon 1") && has(&all, note), "{all:?}");
    hall.display.show_hud = true;

    hall.leave();
    same(&before, &outside(&mut hall));
}

/// How long frames take at the door, each waited for until the card is done: on the way
/// there while the ring loads, at the painted ring, as it turns, inside, and on the way
/// out. As many particles as the card is given, or `COSMOS_PARTICLES`.
#[test]
#[ignore = "a table"]
fn what_the_door_costs() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let own = ctx.adapter.get_info().device_type == wgpu::DeviceType::DiscreteGpu;
    let usual = if own { 10_000_000 } else { 1_000_000 };
    let many = std::env::var("COSMOS_PARTICLES").map_or(usual, |n| n.parse().unwrap());
    let mut hall = Hall::new(ctx, 1_000_000, many);
    let done = || {
        let idle = ctx.device.poll(wgpu::PollType::wait_indefinitely());
        idle.expect("poll");
    };
    let timed = |hall: &mut Hall, dt: f64| -> f64 {
        let begun = Instant::now();
        hall.frame(dt, None);
        done();
        begun.elapsed().as_secs_f64() * 1e3
    };
    let say = |what: &str, mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        let at = |x: f64| times[((times.len() - 1) as f64 * x) as usize];
        println!(
            "  {what:<36} {:>5} frames, median {:>6.2} ms, 95% {:>6.2}, longest {:>6.2}",
            times.len(),
            at(0.5),
            at(0.95),
            at(1.0)
        );
    };
    println!(
        "{}\n{many} particles, 1000000 asteroids, {} x {}",
        ctx.adapter_summary(),
        SCREEN.0,
        SCREEN.1
    );
    const DT: f64 = 1.0 / 60.0;
    timed(&mut hall, DT);
    hall.fly_to("Saturn");
    let begun = Instant::now();
    let mut there = vec![];
    while hall.belt.flies() || !matches!(hall.belt.door, Sign::Open { .. }) {
        there.push(timed(&mut hall, DT));
        assert!(begun.elapsed().as_secs() < 120, "{:?}", hall.belt.door);
    }
    let took = begun.elapsed().as_secs_f64();
    say(&format!("on the way, the ring loads ({took:.1} s)"), there);
    let some =
        |hall: &mut Hall, n: usize| -> Vec<f64> { (0..n).map(|_| timed(hall, DT)).collect() };
    some(&mut hall, 30);
    say("at the painted ring", some(&mut hall, 120));
    hall.enter();
    say("the first one inside", some(&mut hall, 1));
    say("as it turns", some(&mut hall, 30));
    some(&mut hall, 30);
    hall.clock.paused = true;
    say("inside, time stands still", some(&mut hall, 120));
    hall.clock.paused = false;
    say("inside, time runs", some(&mut hall, 240));
    hall.clock.pending_moons.push(crate::sim::MoonChange::Add {
        mass: 1e-5,
        pos: [1.0, 0.0],
        push: [-0.2, 0.0],
    });
    say("inside, after a throw", some(&mut hall, 600));
    let begun = Instant::now();
    hall.with(|door, w| door.leave(w));
    done();
    println!(
        "  counting the particles: {:.1} ms",
        begun.elapsed().as_secs_f64() * 1e3
    );
    let mut out = vec![];
    while hall.door.is_inside() {
        out.push(timed(&mut hall, DT));
    }
    let took = begun.elapsed().as_secs_f64();
    say(&format!("on the way out ({took:.2} s in all)"), out);
    say("at the torn ring, painted", some(&mut hall, 120));
}

#[test]
fn what_a_script_does_inside_is_read() {
    use crate::door::Cue;
    assert_eq!(
        Cue::parse("2.5:throw=0.2,-0.1"),
        Some((2.5, Cue::Throw([0.2, -0.1], None)))
    );
    assert_eq!(
        Cue::parse("0:throw=0.2,0,3e-5"),
        Some((0.0, Cue::Throw([0.2, 0.0], Some(3e-5))))
    );
    assert_eq!(Cue::parse("7:leave"), Some((7.0, Cue::Leave)));
    assert_eq!(Cue::parse("7:clip"), Some((7.0, Cue::Clip)));
    for bad in [
        "7",
        "x:leave",
        "NaN:leave",
        "7:throw=1",
        "7:throw=a,b",
        "7:fly",
    ] {
        assert_eq!(Cue::parse(bad), None, "{bad}");
    }
}

impl Hall {
    /// A hall whose player has thrown a moon in the ring and is out again, with the belt
    /// standing still.
    fn after_a_visit(ctx: &'static GpuContext) -> Self {
        let mut hall = Hall::new(ctx, 20_000, 200_000);
        hall.arrive();
        hall.visit(3.0, 0.7);
        hall.out();
        hall
    }

    /// The same, and in the ring once more for some moments.
    fn in_again(ctx: &'static GpuContext) -> Self {
        let mut hall = Self::after_a_visit(ctx);
        hall.belt.paused = false;
        hall.enter();
        hall.frames(40, 1.0 / 60.0);
        assert!(hall.door.is_inside());
        hall
    }

    fn out(&mut self) {
        self.leave();
        self.belt.paused = true;
        self.frames(30, 0.016);
    }

    fn go(&mut self, goal: Goal) {
        self.belt.asked = Some(Ask::Go(goal));
        self.frame(0.0, None);
        while self.belt.seek.is_some() || self.belt.maker.is_some() || self.belt.sky.is_some() {
            self.frame(0.0, None);
        }
        self.frames(3, 0.0);
    }

    fn seek_ring(&mut self, to: u64) {
        self.clock.request_seek(self.stage.ctx, to).unwrap();
        while self.clock.seeking() {
            self.frame(0.0, None);
        }
        self.clock.paused = true;
        self.frame(0.0, None);
    }

    fn visits(&self) -> usize {
        self.door.visits_for_tests().len()
    }
}

/// Whoever goes back among the planets and to the end again has only looked: the day is
/// the same, and the ring is as they left it.
#[test]
fn looking_back_and_returning_keeps_the_ring() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut hall = Hall::after_a_visit(ctx);
    let (day, ring) = (hall.belt.date().unwrap(), hall.ring_digest());
    assert_eq!(hall.visits(), 1);
    // Twice, and once to the end while already there.
    for back in [true, true, false] {
        if back {
            hall.go(Goal::before(hall.belt.run.place().tick));
            assert_eq!(hall.visits(), 1);
        }
        hall.go(Goal::ON);
        assert_eq!(hall.visits(), 1, "{:?}", hall.belt.said);
        let now = hall.belt.date().unwrap();
        assert!((now - day).abs() < 1e-3, "{now} for {day}");
        assert_eq!(hall.ring_digest(), ring);
    }
}

/// A fast star makes the belt's steps shorter. The day is still that after the visit.
#[test]
fn a_fast_star_after_a_visit_keeps_the_ring() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut hall = Hall::new(ctx, 20_000, 200_000);
    hall.arrive();
    hall.visit(3.0, 0.7);
    while hall.belt.sky.as_ref().unwrap().tick().1 * cosmos_reference::planets::unit_days() < 50.0 {
        hall.frame(1.0 / 60.0, None);
    }
    hall.out();
    let long = hall.belt.run.belt().heavies().dt();
    let day = hall.belt.date().unwrap();
    let star = Moon {
        id: hall.belt.run.next_id(),
        gm: hall.belt.star,
        r: edge(),
        v: edge() * (-3.0 / edge().norm()),
    };
    hall.belt
        .put_star(earlier(star, hall.belt.tau()), Look::STAR);
    let now = hall.belt.date().unwrap();
    assert!((now - day).abs() < 0.05, "{now} for {day}");
    assert!(hall.belt.run.belt().heavies().dt() < long);
    hall.frames(3, 0.016);
    assert_eq!(hall.visits(), 1, "{:?}", hall.belt.said);
}

/// Back in the ring to before the present visit, and out: both visits stay.
#[test]
fn out_from_before_the_present_visit() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut hall = Hall::in_again(ctx);
    let from = hall.door.visits_for_tests()[1].from;
    hall.seek_ring(from - 60);
    hall.out();
    assert_eq!(hall.visits(), 2, "{:?}", hall.belt.said);
}

/// The same with another throw from there: it can be saved in the ring, and opened again.
#[test]
fn a_throw_from_before_the_present_visit_is_saved() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut hall = Hall::in_again(ctx);
    let from = hall.door.visits_for_tests()[1].from;
    hall.seek_ring(from - 60);
    hall.clock.pending_moons.push(crate::sim::MoonChange::Add {
        mass: 1e-5,
        pos: [-0.9, 0.0],
        push: [0.0; 2],
    });
    hall.clock.paused = false;
    hall.frame(0.0, None);
    hall.clock.paused = true;
    hall.frame(0.0, None);
    assert!(!hall.clock.looking_back() && hall.clock.run.tick() < from);
    let name = format!("thrown-anew-{}.cosmosjourney", std::process::id());
    let file = std::env::temp_dir().join(name);
    hall.with(|door, w| door.save_for_tests(w, &file));
    let (saved, said) = hall.display.file_status.clone().unwrap();
    assert!(saved, "{said}");
    let journey = Journey::decode(&std::fs::read(&file).unwrap()).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(journey.saturn.unwrap().visits.len(), 2);
    hall.out();
    assert_eq!(hall.visits(), 2, "{:?}", hall.belt.said);
}

/// On a card without room for both the ring goes to ordinary memory, also if they left it
/// at a moment before their first throw: that is still in its record.
#[test]
fn a_small_card_keeps_a_ring_with_a_record() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    // The ring sleeps there too, beside the asteroids.
    if !cosmos_gpu::asleep::has_room(1 << 30) {
        println!("NOT TESTED: this computer has too little free memory just now");
        return;
    }
    const N: usize = 1_000_000;
    let need = cosmos_gpu::ring_session::compact_need(N as u64);
    let mut hall = Hall::new(ctx, 5_000_000, N);
    hall.belt.run.allow(0);
    let leave_free = |hall: &mut Hall, bytes: u64| {
        let _ = crate::room::free(ctx);
        hall.door.card = Some(crate::room::reserved(ctx) + bytes);
    };
    leave_free(&mut hall, need - 40_000_000);
    hall.belt.speed = 0.05;
    hall.arrive();
    assert!(hall.belt.is_asleep());
    hall.visit(2.0, 0.7);
    hall.seek_ring(0);
    assert!(hall.clock.looking_back() && hall.clock.sim().edits.is_empty());
    hall.leave();
    leave_free(&mut hall, 100_000_000);
    hall.fly_to("Sun");
    let begun = Instant::now();
    while hall.belt.is_asleep() || hall.belt.sky.is_some() {
        hall.frame(1.0 / 60.0, None);
        assert!(begun.elapsed().as_secs() < 60);
    }
    assert_eq!(hall.visits(), 1);
    assert!(hall.door.ring_for_tests().is_some());
}

/// Saturn falls into the Sun while somebody is in its ring: they are among the planets
/// again at once, with a picture of them, and read why. Slowly at the end, so that the
/// planets' own step, which knows how it went, is still to come.
#[test]
fn out_of_the_ring_when_saturn_is_gone() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut hall = Hall::new(ctx, 20_000, 200_000);
    hall.frame(0.016, None);
    let m = *hall.belt.bodies_now().iter().find(|m| m.id == 1).unwrap();
    let v = m.r * (-3.0 / m.r.norm());
    assert!(hall.belt.act(Deed::Move { id: 1, r: m.r, v }));
    hall.belt.speed = 0.05;
    hall.arrive();
    hall.enter();
    hall.frames(40, 1.0 / 60.0);
    assert!(hall.door.is_inside());
    (hall.clock.speed, hall.clock.slow.on) = (300.0, false);
    let begun = Instant::now();
    while let Some(saturn) = hall.belt.saturn() {
        if saturn.r.length() < 0.2 {
            hall.clock.speed = 1.0;
        }
        hall.frame(1.0 / 60.0, None);
        assert!(begun.elapsed().as_secs() < 60);
    }
    hall.frame(1.0 / 60.0, None);
    assert!(!hall.door.is_inside());
    let said = hall.belt.said.clone().unwrap_or_default();
    assert!(said.contains("Saturn"), "at once: {said}");
    hall.frames(60, 1.0 / 60.0);
    let said = hall.belt.said.clone().unwrap_or_default();
    assert!(said.contains("Saturn"), "{said}");
}

/// A moon in the hand at Saturn, from near and nearer, into the folder that
/// `COSMOS_PICTURES` names. `COSMOS_MAPS` has the maps.
#[test]
#[ignore = "to look at"]
fn pictures_of_a_moon_in_the_hand() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let mut hall = Hall::new(ctx, 1000, 4_000_000);
    hall.belt.show_hud = false;
    hall.arrive();
    hall.enter();
    hall.frames(40, 1.0 / 60.0);
    hall.clock.paused = true;
    let pos = hall.with(|door, w| door.place_beside(w));
    let pos = pos.expect("a place in view");
    // From outside, so that the ring and Saturn stand behind it.
    hall.camera.goal.yaw = (pos[1].atan2(pos[0]) - 0.35) as f32;
    hall.camera.goal.pitch = 0.16;
    let side = hall.camera.goal.yaw;
    for (k, (gm, far, round)) in [
        (1e-5, 5.0, 0.0),
        (1e-5, 7.0, 0.8),
        (3e-5, 5.0, 0.4),
        (1.3e-4, 5.0, 0.4),
    ]
    .into_iter()
    .enumerate()
    {
        hall.door.hand = Some((if k < 2 { 1 } else { crate::hand::NEW }, pos, gm));
        hall.camera.goal.target = glam::Vec3::new(pos[0] as f32, pos[1] as f32, 0.0);
        hall.camera.goal.yaw = side + round;
        hall.camera.goal.distance = far * cosmos_gpu::compact::disc_radius(crate::MOON_DISC, gm);
        hall.camera.now = hall.camera.goal;
        for _ in 0..200 {
            // The mist of a jump through the ring goes with the time.
            hall.frame(1.0 / 60.0, None);
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        hall.frame(0.0, Some(&folder.join(format!("hand-{k}.png"))));
    }
}

/// The film's view: a moon that goes through the ring, from close behind it, low over the
/// ice and against the Sun. As above; `COSMOS_PARTICLES` says how many there are.
#[test]
#[ignore = "to look at"]
fn pictures_of_a_moon_against_the_sun() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let many = std::env::var("COSMOS_PARTICLES").map_or(10_000_000, |n| n.parse().unwrap());
    let mut hall = Hall::new(ctx, 1000, many);
    hall.belt.show_hud = false;
    hall.arrive();
    hall.enter();
    hall.frames(40, 1.0 / 60.0);
    let sun = hall.belt.sun_at_saturn().expect("at Saturn");
    // A quarter of the way round from under the Sun, so that Saturn's shadow is far.
    let at = f64::from(sun.y.atan2(sun.x)) + 1.1;
    let (s, c) = at.sin_cos();
    hall.clock.pending_moons.push(crate::sim::MoonChange::Add {
        mass: 1e-5,
        pos: [0.8 * c, 0.8 * s],
        push: [-0.08 * c, -0.08 * s],
    });
    (hall.clock.speed, hall.clock.slow.on) = (1.0, false);
    hall.frames(50, 1.0 / 60.0);
    hall.clock.paused = true;
    hall.frame(0.0, None);
    let (_, at, radius) = hall.belt.moons[0];
    let up = if sun.z < 0.0 { -1.0 } else { 1.0 };
    println!("the Sun: {sun}, the moon: {at}, {radius}");
    for (k, (round, pitch, far)) in [
        (0.12, 0.20, 9.0),
        (0.12, 0.20, 4.5),
        (0.9, 0.25, 6.0),
        (2.6, 0.30, 6.0),
        (0.12, -0.30, 8.0),
    ]
    .into_iter()
    .enumerate()
    {
        let goal = &mut hall.camera.goal;
        goal.target = at.as_vec3() + glam::Vec3::Z * (0.4 * up * radius as f32);
        goal.yaw = (-sun.y).atan2(-sun.x) + round;
        goal.pitch = up * pitch;
        goal.distance = far * radius as f32;
        hall.camera.now = hall.camera.goal;
        for _ in 0..150 {
            // The mist of a jump through the ring goes with the time.
            hall.frame(1.0 / 60.0, None);
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        hall.frame(0.0, Some(&folder.join(format!("sun-{k}.png"))));
    }
}
