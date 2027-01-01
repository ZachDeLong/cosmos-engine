//! What the program opens on when it is started without any choice, as by a
//! double click: a ring that something is happening to, and one thing to do.
//!
//! It is an ordinary live run. Everything done to it is in its record, made the
//! way a player would make it, and the timeline goes back to its first step.
//! Tests, benchmarks and anything started from the command line begin as they
//! always did, unless `--opening` asks for this.

use crate::camera::{Camera, Pose};
use crate::guides::project;
use crate::sim::{Clock, MoonChange};
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::disc_radius;
use cosmos_reference::moons::Moon;
use egui::{Align2, Color32, FontId};
use glam::{DVec3, Mat4, Vec3, Vec4};

pub struct Opening {
    /// Made at the first step.
    pub(crate) changes: &'static [MoonChange],
    /// Steps already done when the window opens.
    pub(crate) run_up: u64,
    /// In starting-moon periods per second.
    speed: f64,
    /// The view turns with the first moon and moves from one of these to the
    /// other: yaw from the moon, pitch, distance, and the share of the moon's
    /// place that it looks at (0 is the planet).
    view: [[f32; 4]; 2],
    seconds: f32,
    /// Seconds before it asks for the moon to be grabbed.
    ask: f64,
}

/// The one a start without a choice gets, a place in [`OPENINGS`]: two moons
/// meet. Zach picked it on 22 December 2026; `--opening 2` shows the other.
const CHOSEN: usize = 0;

/// The opening for these command line arguments: only for none at all.
pub fn unasked(arguments: &[String]) -> Option<usize> {
    arguments.is_empty().then_some(CHOSEN)
}

pub const OPENINGS: [Opening; 3] = [
    // A moon dives into the ring and hits another.
    Opening {
        changes: &[
            MoonChange::Throw {
                id: 0,
                pos: [0.400, -0.895],
                push: [-0.219, 0.121],
            },
            MoonChange::Add {
                mass: 1e-5,
                pos: [0.011, -0.720],
                push: [0.0; 2],
            },
        ],
        run_up: 0,
        speed: 0.03,
        // From the side, square to the line between the moons as they touch: so that both are
        // seen whole until then, and the place where they do.
        view: [[-1.4, 0.36, 0.95, 0.91], [-0.92, 0.5, 2.3, 0.55]],
        seconds: 10.0,
        ask: 7.0,
    },
    // A heavy moon has been at work in the ring for a while.
    Opening {
        changes: &[
            MoonChange::Mass { id: 0, mass: 1e-4 },
            MoonChange::Throw {
                id: 0,
                pos: [0.65, 0.0],
                push: [0.0, 0.118],
            },
        ],
        run_up: 848,
        speed: 0.05,
        view: [[-0.35, 0.14, 1.0, 0.9], [-0.5, 0.45, 2.3, 0.2]],
        seconds: 8.0,
        ask: 1.5,
    },
    // The first, but the second moon is 1.4 degrees farther along its orbit: they meet 40
    // degrees off the middle, and not 14 (research/notes/ring-moons-break.md).
    Opening {
        changes: &[
            MoonChange::Throw {
                id: 0,
                pos: [0.400, -0.895],
                push: [-0.219, 0.121],
            },
            MoonChange::Add {
                mass: 1e-5,
                pos: [0.0286, -0.7195],
                push: [0.0; 2],
            },
        ],
        run_up: 0,
        speed: 0.03,
        view: [[-0.5, 0.12, 0.8, 1.0], [-0.55, 0.42, 2.0, 0.3]],
        seconds: 9.0,
        ask: 7.0,
    },
];

/// Steps in one batch of the run-up: where the timeline can stop in it.
const RUN_UP_BATCH: u64 = 8;

impl Opening {
    /// Take a new run of the ring's own moon to where the window opens on it.
    pub fn begin(&self, ctx: &GpuContext, clock: &mut Clock) {
        clock.pending_moons = self.changes.to_vec();
        clock.plan(0.0);
        // It begins like this, and nobody has done anything yet.
        clock.thrown = false;
        clock.deeds = Default::default();
        for k in 1..=self.run_up / RUN_UP_BATCH {
            clock.step(RUN_UP_BATCH);
            if k.is_multiple_of(8) {
                // In between the card draws, if there is a window already.
                let _ = cubecl::future::block_on(ctx.client.sync());
            }
        }
        (clock.speed, clock.selected) = (self.speed, 0);
        // Reads back, so it waits until all of that is done. The window cannot
        // be set up while the GPU is busy.
        clock.summary = clock.sim().summary(&ctx.client);
        clock.summary_tick = clock.run.tick();
        clock.summary_edits = clock.sim().edits.len();
    }

    /// [`Opening::begin`] once more, in a new run: with the invitation if that is
    /// still on screen (`guided`), and otherwise at the run's usual speed.
    pub fn begin_again(
        &'static self,
        ctx: &GpuContext,
        clock: &mut Clock,
        guided: bool,
    ) -> Option<Guide> {
        // Whoever made the run may have taken it there.
        let usual = clock.opened.take().unwrap_or_else(|| {
            let usual = clock.speed;
            self.begin(ctx, clock);
            usual
        });
        if !guided {
            clock.speed = usual;
        }
        guided.then(|| Guide::new(self, clock))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// Asks for the moon to be grabbed.
    Grab,
    /// It was thrown: watch it for a while.
    Watch,
    /// Says that the timeline goes back.
    Back,
    Done,
}

/// Behind white text on the picture.
const SHADE: Color32 = Color32::from_black_alpha(170);
/// Seconds to watch the throw before the next hint, and how long that stays.
const WATCH: f64 = 6.0;
const HINT: f64 = 15.0;
/// Speed once the moon has been thrown, in starting-moon periods per second.
const AFTER: f64 = 1.0 / crate::pace::ROUND;

/// Shown in place of the panels until the player opens them.
pub struct Guide {
    pub opening: &'static Opening,
    stage: Stage,
    /// Seconds in this stage.
    time: f64,
    /// Seconds into the camera's move, until it ends or the player takes over.
    camera: Option<f32>,
    /// The speed it set. If the player sets another, that stays.
    speed: f64,
    /// The player took a moon from the bottom instead.
    another: bool,
    follows: Option<Follows>,
}

/// What the camera goes round with: the first moon, but without its jumps. When two become one
/// it is at once in the middle of both, and what a break has left is elsewhere again.
struct Follows {
    moon: Moon,
    /// Time in the ring, and how many moons there were.
    now: f64,
    moons: usize,
    /// From the moon to where the camera takes it to be. It fades.
    off: DVec3,
}

/// Seconds in which most of a jump is made up for.
const MAKES_UP: f64 = 1.0;

impl Follows {
    /// The place at `now`, `dt` seconds after the last.
    fn next(last: Option<Self>, moons: &[Moon], now: f64, dt: f64) -> Option<Self> {
        let at = |m: &Moon| DVec3::new(m.r.x, m.r.y, 0.0);
        let Some(last) = last else {
            let (moon, off) = (*moons.first()?, DVec3::ZERO);
            return Some(Self {
                moon,
                now,
                moons: moons.len(),
                off,
            });
        };
        // Where the last one is by now, on a circle.
        let mut on = last.moon;
        let (r, v) = (on.r, on.v);
        let turn = (r.x * v.y - r.y * v.x) / (r.x * r.x + r.y * r.y) * (now - last.now);
        let (s, c) = turn.sin_cos();
        let by = |a: cosmos_core::Vec3| {
            cosmos_core::Vec3::new(a.x * c - a.y * s, a.x * s + a.y * c, a.z)
        };
        (on.r, on.v) = (by(r), by(v));
        // Without any it goes on by itself.
        let moon = moons.first().copied().unwrap_or(on);
        let mut off = last.off;
        if moons.len() != last.moons {
            off += at(&on) - at(&moon);
        }
        off *= (-dt / MAKES_UP).exp();
        Some(Self {
            moon,
            now,
            moons: moons.len(),
            off,
        })
    }

    fn at(&self) -> DVec3 {
        DVec3::new(self.moon.r.x, self.moon.r.y, 0.0) + self.off
    }
}

impl Guide {
    pub fn new(opening: &'static Opening, clock: &Clock) -> Self {
        Self {
            opening,
            stage: Stage::Grab,
            time: 0.0,
            camera: Some(0.0),
            speed: clock.speed,
            another: false,
            follows: None,
        }
    }

    /// Whoever puts in a moon from the bottom knows how, and is asked no more.
    pub fn took_another(&mut self) {
        self.another = true;
    }

    /// The player moved the view.
    pub fn leave_camera(&mut self) {
        self.camera = None;
    }

    /// It is over, or the player has opened the panels: from here on the run goes
    /// at the usual speed, unless the player has set another.
    pub fn leave(&self, clock: &mut Clock) {
        if clock.speed == self.speed {
            clock.ease_to_usual_speed();
        }
    }

    /// It says that the timeline goes back.
    pub fn says_back(&self) -> bool {
        self.stage == Stage::Back
    }

    /// Its moons are there, after so many steps.
    pub fn has_begun(&self, tick: u64) -> bool {
        tick > self.opening.run_up
    }

    /// It has nothing left to say.
    pub fn is_over(&self) -> bool {
        self.stage == Stage::Done
    }

    pub fn asks_for_the_moon(&self) -> bool {
        self.stage == Stage::Grab
    }

    /// Seconds since the screen has said so.
    fn asked(&self) -> Option<f64> {
        let since = self.time - self.opening.ask;
        (self.stage == Stage::Grab && since >= 0.0).then_some(since)
    }

    /// Before a frame. Returns whether the moon has just been thrown.
    pub fn tick(&mut self, dt: f64, clock: &mut Clock, camera: &mut Camera) -> bool {
        self.time += dt;
        let next = match self.stage {
            Stage::Grab if clock.thrown || self.another => Stage::Watch,
            Stage::Watch if self.time > WATCH => Stage::Back,
            Stage::Back if self.time > HINT || clock.looking_back() => Stage::Done,
            same => same,
        };
        let thrown = next == Stage::Watch && self.stage == Stage::Grab;
        if next != self.stage {
            (self.stage, self.time) = (next, 0.0);
            if next == Stage::Done {
                self.leave(clock);
            }
        }
        // Slow enough to catch the moon, then fast enough to see what it does.
        if self.stage == Stage::Watch && clock.speed == self.speed {
            let share = ((self.time - 2.0) / (WATCH - 2.0)).clamp(0.0, 1.0);
            let from = self.opening.speed;
            clock.speed = from * (AFTER / from).powf(share);
            self.speed = clock.speed;
        }
        self.move_camera(dt, clock, camera);
        thrown
    }

    fn move_camera(&mut self, dt: f64, clock: &Clock, camera: &mut Camera) {
        let moons = clock.sim().shown_moons(clock.tau());
        let now = clock.run.tick() as f64 * clock.dt() + clock.tau();
        self.follows = Follows::next(self.follows.take(), &moons, now, dt);
        let (Some(t), Some(follows)) = (self.camera.as_mut(), self.follows.as_ref()) else {
            return;
        };
        let at = follows.at();
        *t += dt as f32;
        let x = (*t / self.opening.seconds).min(1.0);
        let ease = x * x * (3.0 - 2.0 * x);
        let [a, b] = self.opening.view;
        let [yaw, pitch, distance, look] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * ease);
        // The camera's own axes turn with the moon.
        let angle = at.y.atan2(at.x) as f32 - camera.turn;
        camera.goal = Pose {
            target: Vec3::new(angle.cos(), angle.sin(), 0.0) * at.length() as f32 * look,
            yaw: angle + yaw,
            pitch,
            distance,
        };
        camera.now = camera.goal;
        if x >= 1.0 {
            self.camera = None;
        }
    }

    /// Where the moon that it asks for is on the screen, and how large the circle about it,
    /// from the start and not only once the screen says so.
    pub fn target(
        &self,
        ppp: f32,
        moons: &[Moon],
        view: Mat4,
        size: (f32, f32),
    ) -> Option<(egui::Pos2, f32)> {
        let m = moons.first().filter(|_| self.asks_for_the_moon())?;
        let p = project(view, m.r.x as f32, m.r.y as f32, size, ppp)?;
        // Around its disc, as large as that looks from here.
        let deep = view * Vec4::new(m.r.x as f32, m.r.y as f32, 0.0, 1.0);
        let scale = view.row(1).truncate().length() * 0.5 * size.1 / ppp;
        let disc = disc_radius(crate::MOON_DISC, m.gm) * scale / deep.w;
        Some((p, (disc + 9.0).max(24.0)))
    }

    /// The invitation, at the moon.
    pub fn paint(
        &self,
        ctx: &egui::Context,
        moons: &[Moon],
        view: Mat4,
        size: (f32, f32),
        clip: Option<egui::Rect>,
    ) {
        let Some(asked) = self.asked() else {
            return;
        };
        let fade = (asked as f32 / 0.6).min(1.0);
        let white = Color32::WHITE.gamma_multiply(fade);
        let ppp = ctx.pixels_per_point();
        let Some((p, r)) = self.target(ppp, moons, view, size) else {
            return;
        };
        let mut painter = ctx.layer_painter(egui::LayerId::background());
        if let Some(c) = clip {
            painter = painter.with_clip_rect(c);
        }
        let beat = (self.time * 2.2).sin() as f32;
        let r = r + 3.0 * beat;
        painter.circle_stroke(p, r, egui::Stroke::new(2.0, white));
        let font = FontId::proportional(20.0);
        let text = match moons.len() {
            1 => "Grab this moon and throw it",
            _ => "Grab this moon and throw it at another one",
        };
        let text = painter.layout_no_wrap(text.into(), font, white);
        let rect = beside(p, r, text.size());
        painter.rect_filled(
            rect.expand2(egui::vec2(10.0, 5.0)),
            6.0,
            SHADE.gamma_multiply(fade),
        );
        painter.galley(rect.min, text, white);
    }
}

/// Where the words of this size go: over the circle, or under it where the buttons at the
/// top are.
fn beside(at: egui::Pos2, circle: f32, size: egui::Vec2) -> egui::Rect {
    /// So far down reach the buttons, and a bit of air.
    const TOP: f32 = 62.0;
    let away = egui::vec2(0.0, circle + 14.0);
    let over = Align2::CENTER_BOTTOM.anchor_size(at - away, size);
    match over.top() < TOP {
        true => Align2::CENTER_TOP.anchor_size(at + away, size),
        false => over,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{self, Display};
    use cosmos_core::replay::{MOVE_R_MAX, MOVE_R_MIN};

    #[test]
    fn anything_on_the_command_line_starts_as_it_always_did() {
        assert_eq!(unasked(&[]), Some(CHOSEN));
        for one in ["--bench", "--tracers", "--frames", "--replay", "--preset"] {
            assert_eq!(unasked(&[one.into()]), None);
        }
    }

    /// Both openings are recorded runs that replay to the same words. The moon
    /// can be caught for as long as the screen asks for it, and in the first
    /// one two moons merge while the view is close. With solid moons, as they are
    /// in a start without a choice, the ring splashes, and every frame shows the
    /// moons where it shows them without: slow motion leaves it alone.
    #[test]
    fn openings_are_ordinary_runs() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut before = None;
        let all = OPENINGS.iter().enumerate();
        for ((k, o), solid) in all.flat_map(|o| [(o, false), (o, true)]) {
            let mut c = Clock::new(gpu, 4096, crate::SEED, None, None, 0).unwrap();
            assert!(c.want_solid(gpu, solid));
            o.begin(gpu, &mut c);
            let mut shown = Vec::new();
            assert_eq!((c.run.tick(), c.error.as_ref()), (o.run_up, None));
            let mut merged = None;
            for frame in 0..60 * 60 {
                let seconds = frame as f64 / 60.0;
                let budget = c.plan(1.0 / 60.0);
                c.step(budget);
                assert!(c.error.is_none(), "{:?}", c.error);
                let moon = c.selected().unwrap();
                assert_eq!(moon.id, 0);
                shown.push((c.run.tick(), c.tau(), moon));
                if c.moon_count() == 1 {
                    merged.get_or_insert(seconds);
                }
                if seconds > o.ask {
                    let r = moon.r.norm();
                    assert!((MOVE_R_MIN..=MOVE_R_MAX).contains(&r), "{k}: {r}");
                }
            }
            let merged = merged.expect("one moon in the end");
            assert_eq!((3.0..5.5).contains(&merged), k != 1, "{k}: {merged}");
            let hit = c.sim().read_tilts(&gpu.client);
            let hit = hit.map_or(0, |all| all.iter().filter(|t| **t != 0).count());
            println!("opening {k}: {hit} of 4096 splashed");
            assert_eq!(hit > 100, solid);
            let sum = |c: &Clock| {
                let ring = c.run.backend();
                (c.run.tick(), ring.sim.checksum_live(ring.client()))
            };
            let end = sum(&c);
            c.request_seek(gpu, 0).unwrap();
            while c.seeking() {
                c.step(0);
            }
            assert_eq!(c.run.tick(), 0, "the timeline goes back to the start");
            c.request_seek(gpu, u64::MAX).unwrap();
            while c.seeking() {
                c.step(0);
            }
            assert_eq!((sum(&c), c.looking_back()), (end, false));

            let Some(b) = before.take().filter(|_| solid) else {
                before = Some(shown);
                continue;
            };
            for (frame, (a, b)) in b.iter().zip(&shown).enumerate() {
                // The throw is rounded in another way, and a pixel is about 1e-3.
                let same = (a.0, a.1) == (b.0, b.1) && (a.2.r - b.2.r).norm() < 1e-4;
                assert!(same, "{k}, frame {frame}: {a:?} and {b:?}");
            }
        }
    }

    /// Two moons become one, that one two others, and those are gone: the camera goes on as if
    /// nothing had happened, and is with the first moon again soon after.
    #[test]
    fn the_camera_does_not_jump_with_the_moon() {
        use cosmos_core::Vec3 as V;
        let moon = |angle: f64, now: f64| {
            let m = Moon::circular(0, 1e-5, V::new(0.7, 0.0, 0.0), 1.0);
            let (s, c) = (angle + now * m.v.y / 0.7).sin_cos();
            let by = |a: V| V::new(a.x * c - a.y * s, a.x * s + a.y * c, 0.0);
            Moon {
                r: by(m.r),
                v: by(m.v),
                ..m
            }
        };
        let (dt, each) = (1.0 / 60.0, 0.003);
        let mut last: Option<Follows> = None;
        for k in 0..600 {
            let now = f64::from(k) * each;
            let list = match k {
                0..100 => vec![moon(0.0, now), moon(0.06, now)],
                100..200 => vec![moon(0.03, now)],
                200..400 => vec![moon(-0.05, now), moon(0.1, now)],
                _ => vec![],
            };
            let before = last.as_ref().map(Follows::at);
            let next = Follows::next(last.take(), &list, now, dt).unwrap();
            if let Some(before) = before {
                let went = before.distance(next.at());
                assert!((0.0005..0.007).contains(&went), "{went} at {k}");
            }
            if k == 399 {
                assert!(
                    next.at()
                        .distance(DVec3::new(list[0].r.x, list[0].r.y, 0.0))
                        < 0.003
                );
            }
            last = Some(next);
        }
    }

    /// Before a recording begins, sixty frames of any length pass. The opening's moons come and
    /// then wait for it.
    #[test]
    fn a_recording_begins_with_the_opening() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let o = &OPENINGS[0];
        let mut c = Clock::new(gpu, 4096, crate::SEED, None, None, 0).unwrap();
        o.begin(gpu, &mut c);
        let g = Guide::new(o, &c);
        for _ in 0..60 {
            let budget = c.plan(if g.has_begun(c.run.tick()) { 0.0 } else { 0.05 });
            c.step(budget);
        }
        let first = c.run.tick();
        assert!(g.has_begun(first) && c.sim().shown_moons(0.0).len() == 2);
        assert!(first <= o.run_up + 4, "{first} steps before it");
    }

    /// Whichever way a player leaves an opening, the run gets to the usual speed,
    /// and by and by. One that the player has set stays.
    #[test]
    fn every_way_out_leads_to_the_usual_speed() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let o = &OPENINGS[0];
        let usual = crate::presets::PRESETS[0].speed;
        let throw = |c: &mut Clock| {
            let (id, pos, push) = (0, [0.8, 0.0], [0.0; 2]);
            c.pending_moons.push(MoonChange::Throw { id, pos, push });
        };
        type Way<'a> = &'a dyn Fn(usize, &mut Clock, &mut Display);
        // What the player does in each tenth of a second, and the speed in the end.
        let ways: [(&str, Way, f64); 5] = [
            ("H at once", &|k, _, d| d.show_hud = k > 2, usual),
            (
                "H after the throw",
                &|k, c, d| {
                    if k == 20 {
                        throw(c);
                    }
                    d.show_hud = k > 60;
                },
                usual,
            ),
            (
                "to the end",
                &|k, c, _| {
                    if k == 20 {
                        throw(c);
                    }
                },
                usual,
            ),
            (
                "a speed of their own, then H",
                &|k, c, d| {
                    if k == 2 {
                        c.speed = 0.24;
                    }
                    d.show_hud = k > 5;
                },
                0.24,
            ),
            (
                "H, then a speed of their own",
                &|k, c, d| {
                    d.show_hud = k > 2;
                    if k == 10 {
                        c.speed = 0.24;
                    }
                },
                0.24,
            ),
        ];
        let ctx = egui::Context::default();
        hud::style(&ctx);
        for (name, way, end) in ways {
            let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
            o.begin(gpu, &mut c);
            let mut d = Display {
                guide: Some(Guide::new(o, &c)),
                show_hud: false,
                ..Default::default()
            };
            let mut camera = Camera::new();
            let mut last = c.speed;
            for k in 0..300 {
                way(k, &mut c, &mut d);
                // A speed of their own is there at once.
                let own = c.speed != last;
                let before = if own { c.speed } else { last };
                if let Some(g) = d.guide.as_mut() {
                    g.tick(0.1, &mut c, &mut camera);
                }
                let budget = c.plan(0.1);
                c.step(budget);
                last = c.speed;
                let jump = c.speed / before;
                assert!((0.999..1.25).contains(&jump), "{name}: {jump} at {k}");
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    hud::ui(ui.ctx(), &mut c, &mut d, &hud::Stats::default());
                });
                out.textures_delta.clear();
                assert_eq!(c.speed, last, "{name}: the panels change it");
            }
            assert!(
                (c.speed - end).abs() < 1e-9,
                "{name}: {} periods/s",
                c.speed
            );
            assert!((c.speed_to_be() - end).abs() < 1e-9 && c.error.is_none());
        }

        // R and another number of particles: with the invitation if it is still
        // there, and otherwise at the usual speed from the first step on.
        for guided in [true, false] {
            let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
            let guide = o.begin_again(gpu, &mut c, guided);
            assert_eq!(guide.is_some(), guided);
            assert_eq!(c.speed, if guided { o.speed } else { usual });
            assert_eq!(c.moon_count(), 2);
        }
    }

    /// From the invitation to the hint, with few things on screen, until the
    /// panels are opened.
    #[test]
    fn the_guide_asks_for_one_thing_at_a_time() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let o = &OPENINGS[0];
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        o.begin(gpu, &mut c);
        let mut d = Display {
            guide: Some(Guide::new(o, &c)),
            show_hud: false,
            follow: true,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        hud::style(&ctx);
        let mut camera = Camera::new();
        let size = (1600.0, 960.0);
        let mut time = 0.0;
        // The words on screen after so many seconds.
        let mut after = |c: &mut Clock, d: &mut Display, seconds: usize| {
            let mut words = Vec::new();
            for _ in 0..seconds * 10 {
                if let Some(g) = d.guide.as_mut() {
                    g.tick(0.1, c, &mut camera);
                }
                time += 0.1;
                let raw = egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
                    ..Default::default()
                };
                let (view, _, _) = camera.matrices(size.0 / size.1);
                let mut out = ctx.run_ui(raw, |ui| {
                    if let Some(g) = &d.guide {
                        let moons = c.sim().shown_moons(0.0);
                        g.paint(ui.ctx(), &moons, view, size, None);
                    }
                    hud::ui(ui.ctx(), c, d, &hud::Stats::default());
                });
                out.textures_delta.clear();
                let text = out.shapes.iter().filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                });
                words = text.collect();
            }
            words
        };
        let has = |words: &[String], part: &str| words.iter().any(|w| w.contains(part));
        let quiet = after(&mut c, &mut d, 3);
        assert!(quiet.len() <= 12 && has(&quiet, "Exploratory"), "{quiet:?}");
        let asks = after(&mut c, &mut d, 6);
        assert!(asks.len() == quiet.len() + 1 && has(&asks, "Grab this moon"));
        let (id, pos, push) = (0, [0.8, 0.0], [0.0; 2]);
        c.pending_moons.push(MoonChange::Throw { id, pos, push });
        c.plan(0.0);
        assert!(!has(&after(&mut c, &mut d, 3), "Grab"));
        assert!(has(&after(&mut c, &mut d, 5), "Drag this line back"));
        assert!((c.speed - AFTER).abs() < 1e-9);
        let done = after(&mut c, &mut d, 20);
        assert!(!has(&done, "Drag this line") && has(&done, "Numbers"));
        assert!(has(&done, crate::frame::HINTS[0]), "{done:?}");
        d.show_hud = true;
        let all = after(&mut c, &mut d, 1);
        assert!(all.len() > 30 && d.guide.is_none() && !d.follow);
    }
    /// In a small window the moon may be right under the buttons.
    #[test]
    fn the_words_at_the_moon_keep_clear_of_the_buttons() {
        let size = egui::vec2(250.0, 26.0);
        let high = beside(egui::pos2(430.0, 95.0), 27.0, size);
        assert!(high.top() > 95.0 + 27.0);
        let low = beside(egui::pos2(430.0, 300.0), 27.0, size);
        assert!(low.bottom() < 300.0 - 27.0);
    }

    /// Six moons from the bottom were thrown, and it still asked for the first one.
    #[test]
    fn whoever_takes_another_moon_is_asked_no_more() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        OPENINGS[0].begin(gpu, &mut c);
        let mut g = Guide::new(&OPENINGS[0], &c);
        let mut camera = Camera::new();
        g.tick(10.0, &mut c, &mut camera);
        assert!(g.asked().is_some());
        g.took_another();
        g.tick(0.1, &mut c, &mut camera);
        assert!(!g.asks_for_the_moon());
        g.tick(WATCH, &mut c, &mut camera);
        assert!(c.speed > 0.99 * AFTER, "time goes on as after a throw");
    }

    /// Without the invitation the screen says how to begin: with a thing from the bottom,
    /// and then with a throw. Each until it is done.
    #[test]
    fn a_hint_stays_until_somebody_does_it() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let ctx = egui::Context::default();
        hud::style(&ctx);
        let words = |c: &mut Clock, d: &mut Display, frames: usize| {
            let mut words = Vec::new();
            for _ in 0..frames {
                let screen = egui::vec2(1366.0, 768.0);
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |x| {
                    hud::ui(x.ctx(), c, d, &hud::Stats::default());
                });
                out.textures_delta.clear();
                let text = out.shapes.iter().filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                });
                words = text.collect();
            }
            words.join("; ")
        };
        let [drag, throw, click] = crate::frame::HINTS;
        let new = |preset| Clock::new(gpu, 256, 7, None, None, preset).unwrap();
        let mut d = Display {
            show_hud: false,
            ..Default::default()
        };
        // A preset that throws its moon by itself is no throw of the player's.
        let mut c = new(4);
        c.speed = 100.0;
        (0..60).for_each(|_| {
            let budget = c.plan(0.02);
            c.step(budget);
        });
        assert!(c.sim().edits.len() == 1 && !c.thrown);
        assert!(!words(&mut c, &mut d, 4).contains(drag), "not at once");
        assert!(words(&mut c, &mut d, 100).contains(drag));

        let mut c = new(0);
        c.add_moon(1e-5);
        c.plan(0.0);
        d.front.added = true;
        let now = words(&mut c, &mut d, 4);
        assert!(!now.contains(drag) && now.contains(throw), "{now}");
        // Once is enough, in this run and in the next one.
        let (id, pos, push) = (0, [0.8, 0.0], [0.0; 2]);
        c.pending_moons.push(MoonChange::Throw { id, pos, push });
        c.plan(0.0);
        let now = words(&mut c, &mut d, 4) + &words(&mut new(0), &mut d, 100);
        assert!(!now.contains(drag) && !now.contains(throw), "{now}");
        assert!(now.contains(click), "{now}");
        d.front.chose = true;
        let now = words(&mut c, &mut d, 100);
        assert!(!now.contains(drag) && !now.contains(throw) && !now.contains(click));
    }
}
