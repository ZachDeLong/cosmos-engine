//! Going back in a live run without saving it first (ADR-041): the player
//! drags the timeline back, and playing shows again what happened, to the same
//! bits, until the run goes on past its old end. Or a moon is thrown another way:
//! only that, or another change of a moon, drops what came after.
//!
//! The run replays its own record for this, so it saves and replays as if what
//! was dropped had never been ([`cosmos_core::session::Session::look_back`]).

use crate::frame::{INK, PRESS};
use crate::hud::{Actions, DIM, Display, WARN, marker_text};
use crate::presets::{PRESETS, Throw};
use crate::sim::{Clock, MoonChange};
use cosmos_core::replay::{CloseRule, MOVE_R_MAX, MOVE_R_MIN, MoonMove, is_valid_mass};
use cosmos_core::run4::{MAX_MOONS, MoonEvent};
use cosmos_core::session::{Later, Mode};
use cosmos_core::timeline::{Marker, Timeline};
use cosmos_gpu::ring_session::{SeekCandidates, default_candidates};
use cosmos_reference::comparison::moon_period;
use egui::{Color32, RichText};

/// How far one press of an arrow key goes, in seconds at the present speed.
pub const JUMP_SECONDS: f64 = 5.0;

/// How a live ring seeks: like a replay, and always with a copy of its start.
/// Keyframes would outlive what they show once the run goes on from before
/// them.
pub fn candidates() -> SeekCandidates {
    SeekCandidates {
        restore: true,
        keyframes: false,
        ..default_candidates()
    }
}

/// A run that looked back records again, and this undoes it: what came after, the
/// time it had shown past its last step, and what its preset had still to do.
pub(crate) struct WentOn {
    later: Later,
    owed: f64,
    throw: Option<Throw>,
}

impl Clock {
    pub fn looking_back(&self) -> bool {
        self.run.mode() == Mode::LookingBack
    }

    /// Pause or play. During a seek this says what happens once it lands.
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        if let Some(s) = self.seek.as_mut() {
            s.resume = !self.paused;
        }
    }

    /// Where an arrow key goes: [`JUMP_SECONDS`] back or `ahead`, and at least
    /// one recorded step. During a seek it starts from where that will land.
    pub fn jump(&self, ahead: bool) -> Option<u64> {
        let tl = self.timeline.as_ref()?;
        let from = self.seek.map_or(self.run.tick(), |s| s.landing.tick);
        let steps = JUMP_SECONDS * self.speed * moon_period() / self.dt();
        let steps = steps.max(1.0) as u64;
        if !ahead {
            return (from > 0).then(|| from.saturating_sub(steps));
        }
        let next = tl.boundaries.partition_point(|&b| b <= from);
        let next = tl.boundaries.get(next)?;
        Some((from + steps).max(*next))
    }

    /// Just before the last throw or push up to now, or up to where a seek will land.
    /// So once more goes to before the one before that. What has happened at the very
    /// start is not the player's.
    pub fn before_the_last_throw(&self) -> Option<u64> {
        let now = self.seek.map_or(self.run.tick(), |s| s.landing.tick);
        let all = self.timeline.as_ref()?.markers.iter().rev();
        let mut thrown = all.filter(|m| m.moved_to.is_some() && m.tick > 0);
        Some(thrown.find(|m| m.tick <= now)?.tick - 1)
    }

    /// Whole steps that it shows past the last recorded one: more than none only
    /// where a recorded batch is seen again slower than it was.
    pub fn steps_shown(&self) -> u64 {
        (self.tau() / self.dt() + 1e-9) as u64
    }

    /// If this live run looks back and is about to change, it records again from
    /// here. [`Clock::went_on`] or [`Clock::drop_later`] must follow.
    pub(crate) fn go_on(&mut self) -> Option<WentOn> {
        if !self.looking_back() || self.seek.is_some() {
            return None;
        }
        // Between two recorded steps it shows a moment that the new record has yet
        // to get to.
        let (owed, tau, throw) = (self.owed, self.tau(), self.throw);
        match self.run.go_on() {
            Ok(later) => {
                self.owed = tau;
                // What the preset does later is still to come, unless a moon is
                // changed before.
                let at = self.run.tick();
                if self.sim().edits.is_empty() {
                    self.throw = PRESETS[self.preset].throw.filter(|t| t.tick >= at);
                }
                Some(WentOn { later, owed, throw })
            }
            Err(e) => {
                self.error = Some(e.to_string());
                None
            }
        }
    }

    /// Take the whole steps that were shown already, now that the run records again.
    /// A change then comes at the last step the player has seen, and nothing else
    /// jumps back to where the recorded batch began. There is no way back from this.
    pub(crate) fn catch_up(&mut self) {
        let steps = (self.owed / self.dt() + 1e-9) as u64;
        if steps == 0 {
            return;
        }
        match self.run.frame(steps) {
            Ok(_) => self.owed = (self.owed - steps as f64 * self.dt()).max(0.0),
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    /// Whether every change that the player asks for is one, and one that the run
    /// takes. If this is too strict, the run still decides, but what it shows jumps.
    pub(crate) fn takes_all(&self) -> bool {
        let moons = self.sim().shown_moons(self.tau());
        let get = |id: u32| moons.iter().find(|m| m.id == id);
        let weighs = |id, gm: f64| {
            get(id).is_some_and(|m| is_valid_mass(gm) && gm.to_bits() != m.gm.to_bits())
        };
        let reach = MOVE_R_MIN - 1e-9..=MOVE_R_MAX + 1e-9;
        let within = |p: [f64; 2]| reach.contains(&p[0].hypot(p[1]));
        let takes = |c: &MoonChange| match *c {
            MoonChange::Add { mass, pos, .. } => {
                moons.len() < MAX_MOONS && is_valid_mass(mass) && within(pos)
            }
            MoonChange::Mass { id, mass } => weighs(id, mass),
            MoonChange::Throw { id, pos, .. } => get(id).is_some() && within(pos),
            MoonChange::Remove { id } => get(id).is_some(),
            MoonChange::Steer { id, pos, vel } => get(id).is_some_and(|m| {
                let (tick, close) = (0, CloseRule::Mark);
                MoonMove {
                    tick,
                    pos,
                    vel,
                    close,
                }
                .fits(m.gm)
            }),
        };
        let id = self.selected().map_or(0, |m| m.id);
        self.pending_gm.is_none_or(|gm| weighs(id, gm)) && self.pending_moons.iter().all(takes)
    }

    /// Drop what came after, or keep it if the change was refused. Whether it was dropped.
    pub(crate) fn went_on(&mut self, on: Option<WentOn>) -> bool {
        let Some(on) = on else {
            return false;
        };
        let same = self.run.take_back(on.later);
        match same {
            true => (self.owed, self.throw) = (on.owed, on.throw),
            false => self.drop_later(),
        }
        !same
    }

    pub(crate) fn drop_later(&mut self) {
        self.last_landing = None;
        self.timeline = self.run.replay().ok().map(|r| Timeline::new(&r));
    }

    /// Back at the end of its record, a live run is as if it had never looked
    /// back.
    pub(crate) fn back_at_the_end(&mut self) {
        if !self.looking_back() || !self.run.is_finished() {
            return;
        }
        // Steps that were due when the record was over.
        let left = self.run.player().map_or(0, |p| p.credit());
        match self.run.go_on() {
            Ok(_) => self.owed += left as f64 * self.dt(),
            Err(e) => self.error = Some(e.to_string()),
        }
    }
}

/// What ends looking back.
fn drops(clock: &Clock) -> &'static str {
    match clock.can_want_solid() {
        true => {
            "Throw, push, add or change a moon, or switch Solid moons, and what came after is \
             dropped."
        }
        false => "Throw, push, add or change a moon, and what came after is dropped.",
    }
}

/// Ticks as moon periods.
fn periods(clock: &Clock, tick: u64) -> String {
    format!("{:.1}", tick as f64 * clock.dt() / moon_period())
}

/// The timeline of a live run, along the bottom of the screen. Of a replay too,
/// while the panels are closed.
pub fn bar(
    ctx: &egui::Context,
    clock: &mut Clock,
    d: &mut Display,
    act: &mut Actions,
) -> Option<egui::Rect> {
    let back = clock.jump(false);
    let tl = clock.timeline.take()?;
    let width = (ctx.content_rect().width() - 40.0).max(400.0);
    let shown = egui::Window::new("rewind")
        .title_bar(false)
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -14.0])
        .resizable(false)
        .min_width(width)
        .max_width(width)
        .show(ctx, |ui| {
            // What comes and goes is above the buttons. The bar stands on the bottom
            // of the screen, so they stay where they are, under the pointer.
            if clock.seek.is_some() {
                ui.horizontal(|ui| {
                    act.cancel_seek |= ui.button("Stop").clicked();
                    // In an opened file nothing can be.
                    if !clock.is_playback() {
                        let text = "Nothing is lost until you change a moon.";
                        ui.label(RichText::new(text).color(WARN));
                    }
                });
            } else if clock.looking_back() {
                ui.horizontal(|ui| {
                    if ui.button("Back to the end").clicked() {
                        act.seek = Some(tl.final_tick);
                    }
                    let text = match clock.paused {
                        true => "You went back. Press Space to see it again.",
                        false => "You see again what happened.",
                    };
                    let text = format!("{text} {}", drops(clock));
                    ui.label(RichText::new(text).color(WARN));
                });
            }
            ui.horizontal(|ui| buttons_and_track(ui, clock, &tl, back, d, act));
        });
    clock.timeline = Some(tl);
    shown.map(|r| r.response.rect)
}

fn buttons_and_track(
    ui: &mut egui::Ui,
    clock: &mut Clock,
    tl: &Timeline,
    back: Option<u64>,
    d: &mut Display,
    act: &mut Actions,
) {
    let undo = d.front.can_undo(clock);
    let undo = undo.map(|words| format!("Take back: {words}. Or press Ctrl + Z."));
    let button = ui.add_enabled(undo.is_some(), egui::Button::new("Undo"));
    let button = button.on_hover_text(undo.unwrap_or_default());
    act.undo |= button.clicked();
    let button = ui.add_enabled(back.is_some(), egui::Button::new("Back 5 s"));
    if button
        .on_hover_text("Left arrow. Right arrow goes ahead.")
        .clicked()
    {
        act.seek = back;
    }
    let label = match (clock.paused, clock.looking_back()) {
        (false, _) => "Pause",
        (true, false) => "Play",
        (true, true) => "Play from here",
    };
    // As wide as its longest label.
    let play = egui::Button::new(label).min_size(egui::vec2(104.0, 0.0));
    if ui.add(play).clicked() {
        clock.toggle_pause();
    }
    crate::clip::button(ui, clock, act);
    let (tick, end) = (clock.run.tick(), tl.final_tick);
    let text = match clock.looking_back() || clock.is_playback() {
        true => format!(
            "{} of {} periods",
            periods(clock, tick),
            periods(clock, end)
        ),
        false => format!("{} periods", periods(clock, end)),
    };
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.label(RichText::new(text).monospace());
        let size = egui::vec2(ui.available_width(), 26.0);
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let mark = |m: &Marker| Mark {
            tick: m.tick,
            before: m.tick.saturating_sub(1),
            text: marker_text(m),
            ended: matches!(m.moons, Some(MoonEvent::Ended { .. })),
        };
        let line = Line {
            now: tick,
            end,
            marks: tl.markers.iter().map(mark).collect(),
        };
        let say = |tick| format!("{} periods", periods(clock, tick));
        if let Some(tick) = line.show(ui, rect, resp, &mut d.scrub, say) {
            act.seek = Some(tick);
        }
    });
}

/// Something that was done, on the line.
pub struct Mark {
    pub tick: u64,
    /// It happened by itself: moons met, or one is gone.
    pub ended: bool,
    /// Where to go to do it another way.
    pub before: u64,
    pub text: String,
}

/// The line of a timeline that a player drags along, for a ring or a belt.
pub struct Line {
    pub now: u64,
    pub end: u64,
    pub marks: Vec<Mark>,
}

impl Line {
    /// Draw it in `rect`. Returns where to go when the pointer lets go. `scrub`:
    /// where it is until then. `say`: a tick, as a player counts.
    pub fn show(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        resp: egui::Response,
        scrub: &mut Option<u64>,
        say: impl Fn(u64) -> String,
    ) -> Option<u64> {
        let (left, width) = (rect.left() + 8.0, rect.width() - 16.0);
        let end = self.end.max(1) as f64;
        let x_of = |tick: u64| left + width * (tick as f64 / end) as f32;
        let y = rect.center().y + 4.0;
        let p = ui.painter_at(rect);
        let line = |from: f32, to: f32, color| {
            let ends = [egui::pos2(from, y), egui::pos2(to, y)];
            p.line_segment(ends, egui::Stroke::new(3.0, color));
        };
        let now = x_of(self.now);
        line(left, left + width, Color32::from_rgb(56, 56, 58));
        line(left, now, PRESS);
        for m in &self.marks {
            let at = egui::pos2(x_of(m.tick), y - 9.0);
            match m.ended {
                true => p.circle_stroke(at, 3.2, egui::Stroke::new(1.8, INK)),
                false => p.circle_filled(at, 4.0, INK),
            };
        }
        let size = if resp.hovered() || resp.dragged() {
            9.0
        } else {
            7.5
        };
        p.circle_filled(egui::pos2(now, y), size, PRESS);

        // A click takes the mark it is meant for. A drag passes marks, and has to get
        // to the moments right after them too.
        let drags = resp.dragged() || resp.drag_stopped();
        let reach = if drags { 2.5 } else { 7.0 };
        let target = |x: f32| {
            let (share, reach) = ((x - left) / width, reach / width);
            place_at(&self.marks, self.end, share, reach)
        };
        if let Some(pos) = resp.interact_pointer_pos() {
            *scrub = Some(target(pos.x).0);
        }
        if let Some(k) = *scrub {
            let ends = [egui::pos2(x_of(k), y - 9.0), egui::pos2(x_of(k), y + 9.0)];
            p.line_segment(ends, egui::Stroke::new(2.0, Color32::WHITE));
        }
        let done = resp.drag_stopped() || resp.clicked();
        let to = if done { scrub.take() } else { None };
        if let Some(pos) = resp.hover_pos().or(resp.interact_pointer_pos()) {
            let (tick, change) = target(pos.x);
            let text = match change {
                Some(m) => format!("Just before: {}", m.text),
                None => say(tick),
            };
            resp.on_hover_ui(|ui| {
                ui.label(text);
                ui.label(RichText::new("Drag to go back.").color(DIM));
            });
        }
        to
    }
}

/// The step at `share` of the bar, or if a change is within `reach` of that the one
/// before it, so that it can be made another way, and the change. The two ends of
/// the bar are the ends of the run, whatever has changed there.
fn place_at(marks: &[Mark], end: u64, share: f32, reach: f32) -> (u64, Option<&Mark>) {
    if share >= 1.0 {
        return (end, None);
    }
    let away = |m: &&Mark| (m.tick as f32 / end.max(1) as f32 - share).abs();
    let near = marks.iter().filter(|m| away(m) < reach);
    if let Some(m) = near.min_by(|a, b| away(a).total_cmp(&away(b))) {
        return (m.before, Some(m));
    }
    ((share.max(0.0) as f64 * end as f64).round() as u64, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::MoonChange;
    use cosmos_gpu::GpuContext;

    fn state(c: &Clock) -> (u64, u64, usize) {
        let ring = c.run.backend();
        let sum = ring.sim.checksum_live(ring.client());
        (c.run.tick(), sum, c.sim().edits.len())
    }

    /// Frames at a fixed rate, as `redraw` runs them.
    fn play(c: &mut Clock, frames: usize) {
        for _ in 0..frames {
            let budget = c.plan(1.0 / 60.0);
            c.step(budget);
            assert!(c.error.is_none(), "{:?}", c.error);
        }
    }

    fn go(gpu: &GpuContext, c: &mut Clock, tick: u64) {
        c.request_seek(gpu, tick).unwrap();
        while c.seeking() {
            play(c, 1);
        }
        assert!(c.paused, "the player goes on, not the run");
    }

    fn timeline_fits(c: &Clock) {
        let whole = Timeline::new(&c.run.replay().unwrap());
        assert_eq!(c.timeline.as_ref(), Some(&whole));
    }

    /// A preset's own throw comes again after going back to before it, and the run
    /// ends as if it had never gone back.
    #[test]
    fn going_back_leaves_no_trace_in_a_preset() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let new = || {
            let mut c = Clock::new(gpu, 4096, 7, None, None, 4).unwrap();
            c.speed = 6.0;
            c
        };
        let mut plain = new();
        play(&mut plain, 500);
        assert!(plain.run.tick() > 1700 && plain.sim().edits.len() == 1);

        let mut c = new();
        play(&mut c, 500);
        let end = state(&c);
        assert_eq!(end, state(&plain));
        timeline_fits(&c);
        go(gpu, &mut c, 700);
        assert!(c.looking_back() && c.sim().edits.is_empty());
        play(&mut c, 3);
        assert!(c.looking_back(), "it waits");
        go(gpu, &mut c, u64::MAX);
        assert_eq!((c.looking_back(), state(&c)), (false, end));
        go(gpu, &mut c, 0);
        c.toggle_pause();
        while c.looking_back() {
            play(&mut c, 1);
        }
        assert_eq!(state(&c), end);
        assert_eq!(c.run.encode().unwrap(), plain.run.encode().unwrap());
        timeline_fits(&c);
    }

    #[test]
    fn a_throw_replaces_what_came_after_and_a_refused_change_does_not() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        c.speed = 6.0;
        play(&mut c, 20);
        let throw = |x: f64| MoonChange::Throw {
            id: 0,
            pos: [x, 0.1],
            push: [0.1, 0.1],
        };
        c.pending_moons.push(throw(0.7));
        play(&mut c, 100);
        let end = c.run.tick();
        go(gpu, &mut c, 50);
        let at = c.run.tick();

        // The mass it has already, and a moon that is not there.
        c.pending_gm = Some(c.moon_mass());
        play(&mut c, 1);
        assert!(c.looking_back());
        c.pending_moons.push(MoonChange::Remove { id: 5 });
        let budget = c.plan(0.02);
        assert!(budget == 0 && c.looking_back() && c.error.take().is_some());
        assert_eq!(c.timeline.as_ref().unwrap().final_tick, end);

        c.pending_moons.push(throw(0.6));
        play(&mut c, 1);
        assert_eq!((c.looking_back(), c.run.tick()), (false, at));
        timeline_fits(&c);
        assert_eq!(c.timeline.as_ref().unwrap().markers.len(), 1);
        c.paused = false;
        play(&mut c, 50);
        let path = std::env::temp_dir().join(format!("back-{}.cosmosrp", std::process::id()));
        c.save(&path).unwrap();
        let mut again = Clock::open(gpu, &path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let last = again.timeline.as_ref().unwrap().final_tick;
        again.request_seek(gpu, last).unwrap();
        while again.seeking() {
            play(&mut again, 1);
        }
        assert_eq!(state(&again), state(&c));
        assert!(again.is_playback());
    }

    /// What a player does in a run, one thing after another: throw, add, throw one at
    /// the other so that they merge, push, weigh, add and remove. What the ring was
    /// like wherever it stood, by the number of events so far.
    fn long_run(c: &mut Clock) -> std::collections::BTreeMap<usize, (u64, u64, usize)> {
        let mut seen = std::collections::BTreeMap::new();
        for k in 0..260 {
            let first = c.sim().shown_moons(0.0)[0];
            let (mass, pos, push) = (1e-5, [0.62, 0.0], [0.0, 0.05]);
            let id = first.id;
            let act = match k {
                20 => Some(MoonChange::Throw { id, pos, push }),
                50 => Some(MoonChange::Add {
                    mass,
                    pos: [0.0, 0.8],
                    push,
                }),
                80 => {
                    let to = c.sim().shown_moons(0.0)[1].r;
                    let pos = [to.x + 0.05, to.y];
                    let push = [-0.1, 0.0];
                    Some(MoonChange::Throw { id, pos, push })
                }
                120 => {
                    let v = first.v * 1.03;
                    let (pos, vel) = ([first.r.x, first.r.y], [v.x, v.y]);
                    Some(MoonChange::Steer { id, pos, vel })
                }
                150 => Some(MoonChange::Mass { id, mass: 4e-5 }),
                180 => Some(MoonChange::Add { mass, pos, push }),
                220 => Some(MoonChange::Remove { id }),
                _ => None,
            };
            c.pending_moons.extend(act);
            let budget = c.plan(1.0 / 60.0);
            seen.insert(c.run.place(), state(c));
            c.step(budget);
            assert!(c.error.is_none(), "{:?}", c.error);
            seen.insert(c.run.place(), state(c));
        }
        assert!(c.run.events().len() > 100 && c.moon_count() == 1);
        seen
    }

    /// After going back, playing shows again what happened, moons, throws and pushes
    /// included: every step it stops at is to the last bit the one that was there. So
    /// also after going back twice, at another speed, in a small ring and a large one,
    /// with solid moons and without. Then the run goes on past its old end, and saves
    /// and replays as one that never looked back.
    #[test]
    fn playing_shows_again_what_happened() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let large = cosmos_gpu::ring_session::LARGE_RING + 5;
        for (n, solid) in [(4096, true), (4096, false), (large, true)] {
            let mut c = Clock::new(gpu, n, 7, None, None, 0).unwrap();
            (c.speed, c.slow.on) = (2.0, false);
            assert!(c.want_solid(gpu, solid));
            let seen = long_run(&mut c);
            let (end, file) = (state(&c), c.run.encode().unwrap());
            let marks = c.timeline.clone().unwrap();
            // Play again from `tick` on, up to a step or to the old end.
            let again = |c: &mut Clock, tick: u64, until: u64| {
                go(gpu, c, tick);
                c.toggle_pause();
                let mut stops = 0;
                while c.looking_back() && c.run.tick() < until {
                    play(c, 1);
                    let at = c.run.place();
                    assert_eq!(seen.get(&at), Some(&state(c)), "{n}, event {at}");
                    assert_eq!(c.timeline.as_ref(), Some(&marks), "the marks stay");
                    stops += 1;
                }
                assert_eq!(c.run.encode().unwrap(), file, "nothing is lost");
                stops
            };
            // To before the first throw, and from the middle of that back again.
            let throw = marks.markers[0].tick;
            assert!(again(&mut c, throw - 1, end.0 / 2) > 40 && c.looking_back());
            c.speed = 0.7;
            assert!(again(&mut c, throw - 1, u64::MAX) > 200);
            assert_eq!((c.looking_back(), c.paused, state(&c)), (false, false, end));
            // To the very start, faster than it was, and on past the old end.
            c.speed = 30.0;
            again(&mut c, 0, u64::MAX);
            assert_eq!((c.looking_back(), state(&c)), (false, end));
            c.speed = 2.0;
            play(&mut c, 60);
            assert!(c.run.tick() > end.0 && !c.looking_back());
            timeline_fits(&c);

            let name = format!("again-{}-{n}-{solid}.cosmosrp", std::process::id());
            let path = std::env::temp_dir().join(name);
            c.save(&path).unwrap();
            let mut copy = Clock::open(gpu, &path).unwrap();
            std::fs::remove_file(&path).unwrap();
            go_in_replay(gpu, &mut copy, u64::MAX);
            assert_eq!(state(&copy), state(&c), "{n}, solid {solid}");
        }
    }

    fn go_in_replay(gpu: &GpuContext, c: &mut Clock, tick: u64) {
        c.request_seek(gpu, tick).unwrap();
        while c.seeking() {
            play(c, 1);
        }
    }

    /// The window compiled the kernels for moons that came in a run it played again, and
    /// stopped for up to 0.2 s: only mergers were seen before they happened.
    #[test]
    fn a_run_that_is_played_again_says_which_moons_come() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        (c.speed, c.slow.on) = (2.0, false);
        assert!(c.want_solid(gpu, true));
        long_run(&mut c);
        let end = c.run.tick();
        for speed in [0.5, 2.0, 30.0] {
            go(gpu, &mut c, 0);
            c.toggle_pause();
            c.speed = speed;
            let all: Vec<_> = c.recorded().collect();
            assert_eq!(all, [2, 1, 2, 1]);
            let (mut now, mut seen) = (c.moon_count(), vec![]);
            while c.looking_back() {
                let soon = c.soon();
                play(&mut c, 1);
                let is = c.moon_count();
                assert!(
                    soon.iter().any(|s| s.0 == is),
                    "{is} moons, not in {soon:?}"
                );
                if std::mem::replace(&mut now, is) != is {
                    seen.push(is);
                }
                c.steps_last_frame = 1;
            }
            assert_eq!((c.run.tick(), &seen), (end, &all));
        }
        // All that a jump goes past.
        go(gpu, &mut c, 0);
        c.request_seek(gpu, end).unwrap();
        assert!(c.soon().iter().any(|s| s.0 == 2));
    }

    /// While it plays again, each thing that a player can do to a moon drops what came
    /// after, and the marks on the line with it. What is refused, or changes nothing,
    /// does not.
    #[test]
    fn only_a_new_act_drops_what_came_after() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let (id, pos, push, mass) = (0, [0.7, 0.1], [0.0, 0.1], 2e-5);
        type Act<'a> = &'a dyn Fn(&mut Clock);
        let acts: [(&str, Act); 6] = [
            ("throw", &|c| {
                c.pending_moons.push(MoonChange::Throw { id, pos, push })
            }),
            ("push", &|c| {
                let m = c.sim().shown_moons(0.0)[0];
                let (pos, vel) = ([m.r.x, m.r.y], [m.v.x, m.v.y]);
                c.pending_moons.push(MoonChange::Steer { id, pos, vel })
            }),
            ("add", &|c| c.add_moon(mass)),
            ("mass", &|c| c.pending_gm = Some(mass)),
            ("remove", &|c| {
                c.pending_moons.push(MoonChange::Remove { id })
            }),
            ("solid", &|c| assert!(c.want_solid(gpu, true))),
        ];
        for (name, act) in acts {
            let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
            c.speed = 2.0;
            play(&mut c, 30);
            c.pending_moons.push(MoonChange::Throw { id, pos, push });
            play(&mut c, 60);
            let (end, file) = (c.run.tick(), c.run.encode().unwrap());
            go(gpu, &mut c, 5);
            c.toggle_pause();
            play(&mut c, 5);
            let at = c.run.tick();
            assert!(c.looking_back() && at > 5);

            c.pending_gm = Some(c.moon_mass());
            play(&mut c, 1);
            c.pending_moons.push(MoonChange::Remove { id: 5 });
            let budget = c.plan(1.0 / 60.0);
            c.step(budget);
            assert!(c.error.take().is_some() && c.looking_back(), "{name}");
            assert_eq!(c.run.encode().unwrap(), file);
            assert_eq!(c.timeline.as_ref().unwrap().final_tick, end);
            assert!(!c.can_want_solid() || !c.sim().moon_moved());

            act(&mut c);
            play(&mut c, 2);
            assert!(!c.looking_back() && c.run.tick() < end, "{name}");
            timeline_fits(&c);
            let marks = &c.timeline.as_ref().unwrap().markers;
            assert_eq!(marks.len(), usize::from(name != "solid"), "{name}");
        }
    }

    /// Slower than it was, it shows moments within a recorded batch of steps. Whatever
    /// the player does to one moon in such a moment, the others and the particles stay
    /// where they are seen, up to the last whole step as in any run. What is refused
    /// or changes nothing still drops nothing.
    #[test]
    fn a_change_within_a_batch_moves_nothing_else() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let (id, pos, push, mass) = (0, [0.6, 0.1], [0.0, 0.1], 2e-5);
        let acts: [(&str, MoonChange); 5] = [
            ("throw", MoonChange::Throw { id, pos, push }),
            ("add", MoonChange::Add { mass, pos, push }),
            ("mass", MoonChange::Mass { id, mass }),
            ("remove", MoonChange::Remove { id }),
            ("nobody", MoonChange::Remove { id: 5 }),
        ];
        for ((name, act), solid) in acts.into_iter().flat_map(|a| [(a, false), (a, true)]) {
            let mut c = Clock::new(gpu, 20_000, 7, None, None, 0).unwrap();
            assert!(c.want_solid(gpu, solid));
            let other = MoonChange::Add {
                mass,
                pos: [-0.75, 0.0],
                push,
            };
            c.pending_moons.push(other);
            play(&mut c, 1);
            (0..20).for_each(|_| _ = c.step(12));
            let from = c.timeline.as_ref().unwrap().landing(120).tick;
            go(gpu, &mut c, from);
            c.toggle_pause();
            (c.speed, c.slow.on) = (1.0, false);
            for _ in 0..100 {
                if c.tau() < 7.5 * c.dt() {
                    let budget = c.plan(1.0 / 60.0);
                    c.look_ahead(gpu, budget, 1.0 / 60.0, false);
                    c.step(budget);
                    // Drawing makes the copy that goes ahead.
                    c.sim().sprites(&gpu.client, c.tau());
                }
            }
            let (tau, dt) = (c.tau(), c.dt());
            let whole = (tau / dt) as u64;
            assert!(c.run.tick() == from && whole >= 7, "{name}, {tau}");
            let seen = c.sim().shown_moons(whole as f64 * dt)[1];
            let file = c.run.encode().unwrap();
            c.paused = true;
            c.pending_moons.push(act);
            c.plan(0.0);
            if name == "nobody" {
                assert!(c.error.take().is_some() && c.looking_back());
                assert_eq!((c.tau(), c.run.encode().unwrap() == file), (tau, true));
                continue;
            }
            assert!(c.error.is_none() && !c.looking_back(), "{:?}", c.error);
            assert_eq!(c.run.tick(), from + whole, "{name}, solid {solid}");
            let now = c.sim().shown_moons(0.0);
            assert_eq!(now.iter().find(|m| m.id == 1), Some(&seen), "{name}");
            let part = match name {
                "throw" | "add" => 0.0,
                _ => tau - whole as f64 * dt,
            };
            assert!((c.tau() - part).abs() < 1e-9);
            timeline_fits(&c);
            c.paused = false;
            play(&mut c, 30);
            let path = std::env::temp_dir();
            let path = path.join(format!("within-{}.cosmosrp", std::process::id()));
            c.save(&path).unwrap();
            let mut copy = Clock::open(gpu, &path).unwrap();
            std::fs::remove_file(&path).unwrap();
            go_in_replay(gpu, &mut copy, u64::MAX);
            assert_eq!(state(&copy), state(&c), "{name}, solid {solid}");
        }
    }

    /// Whoever goes back to the start of a preset and changes only whether moons are
    /// solid still gets the throw that the panel promises. A changed moon cancels it,
    /// as the panel says, and a refused change does not.
    #[test]
    fn a_preset_keeps_its_throw() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let throw = crate::presets::PRESETS[4].throw.unwrap();
        let mut c = Clock::new(gpu, 4096, 7, None, None, 4).unwrap();
        c.speed = 100.0;
        assert!(c.want_solid(gpu, true));
        let past = |c: &mut Clock| {
            for _ in 0..200 {
                if c.run.tick() <= throw.tick {
                    play(c, 1);
                }
            }
            assert!(c.run.tick() > throw.tick);
            c.sim().edits.len()
        };
        assert_eq!(past(&mut c), 1);
        go(gpu, &mut c, 0);
        assert!(c.want_solid(gpu, false) && !c.looking_back() && !c.run.is_solid());
        c.paused = false;
        assert_eq!(past(&mut c), 1, "it never came");

        // One that is still to come, after the end of the record.
        go(gpu, &mut c, 0);
        c.pending_gm = Some(2e-5);
        c.plan(0.0);
        assert_eq!((c.throw, c.error.take()), (None, None));
        let mut c = Clock::new(gpu, 4096, 7, None, None, 4).unwrap();
        play(&mut c, 60);
        go(gpu, &mut c, 20);
        c.pending_moons.push(MoonChange::Remove { id: 5 });
        c.plan(0.0);
        assert!(c.error.take().is_some() && c.looking_back());
        assert_eq!(c.throw, Some(throw));
    }

    /// Slower than it was, it shows moments between two recorded steps. A moon that is
    /// pushed in such a moment goes on from where it is seen.
    #[test]
    fn a_push_between_two_recorded_steps_does_not_jump() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let within = || {
            let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
            (0..20).for_each(|_| _ = c.step(12));
            go(gpu, &mut c, 120);
            c.toggle_pause();
            c.speed = 1.0;
            for _ in 0..100 {
                if c.tau() < 7.5 * c.dt() {
                    play(&mut c, 1);
                }
            }
            assert!(c.run.tick() == 120 && c.steps_shown() == 7);
            c
        };
        let mut c = within();
        let (seen, tau) = (c.sim().shown_moons(c.tau())[0], c.tau());
        assert!(c.want_solid(gpu, true) && !c.looking_back());
        assert!(c.run.tick() == 127 && (7.0 * c.dt() + c.tau() - tau).abs() < 1e-9);

        let mut c = within();
        let m = c.sim().shown_moons(7.0 * c.dt())[0];
        let (id, pos, vel) = (0, [m.r.x, m.r.y], [m.v.x, m.v.y]);
        c.pending_moons.push(MoonChange::Steer { id, pos, vel });
        play(&mut c, 1);
        assert_eq!((c.looking_back(), c.run.tick() >= 127), (false, true));
        let time = (c.run.tick() - 120) as f64 * c.dt() + c.tau();
        let frame = moon_period() / 60.0;
        assert!((time - tau - frame).abs() < 1e-9, "{time} after {tau}");
        let now = c.sim().shown_moons(c.tau())[0];
        assert!((now.r - seen.r).norm() < 1.1 * frame, "it jumped");
    }

    /// Going back takes the splash back too, tilts and all, and playing brings it
    /// again. Before its first throw the run is still one with solid moons, and a
    /// throw there ends as in a run that never went on.
    #[test]
    fn a_splash_goes_back_and_comes_again() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 20_000, 7, None, None, 0).unwrap();
        (c.speed, c.slow.on) = (1.0, false);
        assert!(c.want_solid(gpu, true));
        // At this speed a frame takes one step at most.
        let play_to = |c: &mut Clock, tick: u64| {
            while c.run.tick() < tick {
                play(c, 1);
            }
            assert_eq!(c.run.tick(), tick);
        };
        play_to(&mut c, 32);
        let hit = |c: &Clock| {
            let ring = c.run.backend();
            let tilts = ring.sim.read_tilts(ring.client()).unwrap_or_default();
            tilts.iter().filter(|t| **t != 0).count()
        };
        let throw = |c: &mut Clock| {
            c.pending_moons.push(MoonChange::Throw {
                id: 0,
                pos: [0.95, 0.0],
                push: [-0.28, 0.0],
            });
            play_to(c, 160);
            (state(c), hit(c), c.run.encode().unwrap())
        };
        let end = throw(&mut c);
        assert!(end.1 > 50, "{} splashed", end.1);
        go(gpu, &mut c, 80);
        assert!(c.looking_back() && c.run.is_solid());
        assert!((1..end.1).contains(&hit(&c)), "{} splashed", hit(&c));
        go(gpu, &mut c, u64::MAX);
        assert_eq!((state(&c), hit(&c)), (end.0, end.1));

        // To just before the throw.
        go(gpu, &mut c, 31);
        assert!(c.looking_back() && c.run.is_solid(), "as it was ticked");
        assert_eq!((state(&c).2, hit(&c)), (0, 0));
        c.paused = false;
        play_to(&mut c, 160);
        assert!((state(&c), hit(&c), c.run.encode().unwrap()) == end);
        assert!(!c.looking_back());

        go(gpu, &mut c, 31);
        c.paused = false;
        let mut new = Clock::new(gpu, 20_000, 7, None, None, 0).unwrap();
        (new.speed, new.slow.on) = (1.0, false);
        assert!(new.want_solid(gpu, true));
        play_to(&mut new, 31);
        assert!(
            throw(&mut c) == throw(&mut new),
            "the same throw, the same splash"
        );
    }

    /// Back at a moment between the throw and the hit, or in the middle of the
    /// hit, it plays in slow motion again, and so does the second one. Later ones
    /// do not.
    #[test]
    fn a_hit_is_slow_again_after_going_back() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        c.speed = 0.5;
        assert!(c.want_solid(gpu, true));
        c.pending_moons.push(MoonChange::Throw {
            id: 0,
            pos: [0.95, 0.0],
            push: [-0.28, 0.0],
        });
        let over = |c: &Clock| c.sim().shown_moons(c.tau())[0].r.norm() < 0.86;
        // The steps at which it comes over the ring and leaves it, and the frames
        // in between.
        let pass = |c: &mut Clock| {
            let mut frames = 0u32;
            while !over(c) {
                play(c, 1);
            }
            let from = c.run.tick();
            while over(c) {
                play(c, 1);
                frames += 1;
            }
            (from, c.run.tick(), frames)
        };
        let first: Vec<_> = (0..4).map(|_| pass(&mut c)).collect();
        println!("live: {first:?}");
        let usual = first[3].2;
        assert!(first[0].2 > 3 * usual && first[1].2 > 3 * usual / 2);
        for (k, &(from, to, frames)) in first.iter().enumerate().rev() {
            let middle = (from + to) / 2;
            let before = if k == 0 { 1 } else { from - 10 };
            for tick in [middle, before] {
                go(gpu, &mut c, tick);
                c.paused = false;
                play(&mut c, 1);
                let slow = c.slow.active();
                if tick == middle {
                    assert_eq!(slow, [Some(0.1), Some(0.2), None, None][k], "in hit {k}");
                }
            }
            let seen = pass(&mut c).2;
            println!("hit {k} from step {before}: {seen} frames, {frames} live");
            assert!(seen.abs_diff(frames) <= 2 + frames / 8, "hit {k}");
        }
    }

    #[test]
    fn arrow_keys_go_at_least_one_recorded_step() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        assert_eq!((c.jump(false), c.jump(true)), (None, None));
        for _ in 0..4 {
            c.step(100);
        }
        // 0.5 periods a second, 39.2 steps a period.
        c.speed = 0.5;
        assert_eq!((c.jump(false), c.jump(true)), (Some(400 - 98), None));
        go(gpu, &mut c, 302);
        assert_eq!(c.run.tick(), 300);
        // Again and again, faster than it gets there.
        c.request_seek(gpu, c.jump(false).unwrap()).unwrap();
        assert_eq!(c.seek.unwrap().landing.tick, 200);
        c.request_seek(gpu, c.jump(false).unwrap()).unwrap();
        assert_eq!(c.seek.unwrap().landing.tick, 100);
        assert_eq!(c.jump(true), Some(200), "98 steps are less than a batch");
        go(gpu, &mut c, 100);
        c.speed = 0.01;
        let next = c.jump(true).unwrap();
        go(gpu, &mut c, next);
        assert_eq!(c.run.tick(), 200);
    }

    /// Ctrl + Z goes to just before the last throw or push, also a second time, and
    /// from the middle of the way there. A moon that was added or weighed since does
    /// not count, nor does what an opening did at the start.
    #[test]
    fn undo_goes_to_just_before_the_last_throw() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        assert_eq!(c.before_the_last_throw(), None);
        let (id, push) = (0, [0.0; 2]);
        let throw = |c: &mut Clock, x: f64| {
            let pos = [x, 0.0];
            c.pending_moons.push(MoonChange::Throw { id, pos, push });
            play(c, 1);
        };
        throw(&mut c, 0.9);
        assert_eq!(c.before_the_last_throw(), None, "at the start");
        (0..10).for_each(|_| _ = c.step(10));
        throw(&mut c, 0.8);
        (0..10).for_each(|_| _ = c.step(10));
        let m = c.sim().shown_moons(0.0)[0];
        let (pos, vel) = ([m.r.x, m.r.y], [m.v.x, m.v.y]);
        c.pending_moons.push(MoonChange::Steer { id, pos, vel });
        play(&mut c, 1);
        let marks = c.timeline.as_ref().unwrap().markers.clone();
        let at: Vec<u64> = marks.iter().map(|m| m.tick).collect();
        assert_eq!(at, [0, 100, 200]);
        (0..5).for_each(|_| _ = c.step(10));
        c.add_moon(1e-6);
        c.pending_gm = Some(2e-5);
        play(&mut c, 1);
        (0..5).for_each(|_| _ = c.step(10));

        let undo = |c: &Clock| c.before_the_last_throw();
        assert_eq!(undo(&c), Some(199));
        c.request_seek(gpu, 199).unwrap();
        assert_eq!(undo(&c), Some(99), "twice, faster than it gets there");
        go(gpu, &mut c, 199);
        assert_eq!((c.run.tick(), c.sim().edits.len()), (190, 2));
        assert_eq!(undo(&c), Some(99));
        go(gpu, &mut c, 99);
        assert_eq!((c.run.tick(), undo(&c)), (90, None));
        // Seen again, it can be undone again.
        go(gpu, &mut c, 210);
        assert_eq!(undo(&c), Some(199));
    }

    /// Drag the bar with a pointer, at both ends and onto a change.
    #[test]
    fn the_bar_goes_where_it_is_dragged() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        (0..50).for_each(|_| _ = c.step(10));
        let push = [0.0; 2];
        let pos = [0.7, 0.0];
        c.pending_moons.push(MoonChange::Throw { id: 0, pos, push });
        c.plan(0.0);
        (0..50).for_each(|_| _ = c.step(10));
        let ctx = egui::Context::default();
        crate::hud::style(&ctx);
        let mut d = Display::default();
        let mut frame = |c: &mut Clock, events: Vec<egui::Event>| {
            let size = egui::vec2(1600.0, 960.0);
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let (mut act, mut rect) = (Actions::default(), None);
            let mut out = ctx.run_ui(raw, |ui| rect = bar(ui.ctx(), c, &mut d, &mut act));
            out.textures_delta.clear();
            (act.seek, rect.expect("a bar"))
        };
        let mut rect = egui::Rect::NOTHING;
        (0..4).for_each(|_| rect = frame(&mut c, vec![]).1);
        assert!(rect.bottom() <= 960.0 && rect.height() < 60.0, "{rect:?}");
        let mut drag = |from: f32, to: f32| {
            let at = |x: f32| egui::pos2(x, rect.center().y);
            let button = |x, pressed| egui::Event::PointerButton {
                pos: at(x),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            let there = |x| egui::Event::PointerMoved(at(x));
            frame(&mut c, vec![there(from)]);
            frame(&mut c, vec![button(from, true)]);
            for k in 1..=5 {
                let x = from + (to - from) * k as f32 / 5.0;
                assert_eq!(frame(&mut c, vec![there(x)]).0, None, "not yet");
            }
            frame(&mut c, vec![button(to, false)]).0
        };
        let (left, middle) = (rect.left() + 460.0, rect.center().x);
        assert_eq!(drag(middle, 5.0), Some(0));
        let end = drag(left, rect.right() - 90.0).unwrap();
        let some = drag(middle, left).unwrap();
        assert!((950..=1000).contains(&end) && (100..400).contains(&some));
        // The button is the second thing on the bar, after undo.
        let button = rect.left() + 110.0;
        assert_eq!(
            drag(button, button),
            Some(1000 - 12),
            "5 s at the usual speed"
        );
        // Somewhere the pointer meets the throw at step 500, and no further than
        // that from it the bar is free.
        let near = (0..60).filter_map(|k| drag(left, middle - 60.0 + 4.0 * k as f32));
        let near: Vec<_> = near.collect();
        assert!(near.contains(&499));
        assert!(near.iter().any(|t| (501..=505).contains(t)), "{near:?}");
    }

    /// The buttons stay where they are when a player goes back and plays on: a second
    /// click hits the same one.
    #[test]
    fn the_buttons_stay_under_the_pointer() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        (0..50).for_each(|_| _ = c.step(10));
        let ctx = egui::Context::default();
        crate::hud::style(&ctx);
        let mut d = Display::default();
        // The words on the bar and where they begin.
        let mut words = |c: &mut Clock| {
            let mut out = None;
            for _ in 0..4 {
                let size = egui::vec2(1600.0, 960.0);
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let mut o = ctx.run_ui(raw, |ui| {
                    bar(ui.ctx(), c, &mut d, &mut Actions::default());
                });
                o.textures_delta.clear();
                out = Some(o);
            }
            let shapes = out.unwrap().shapes;
            let all = shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    let place = t.visual_bounding_rect().min;
                    Some((t.galley.text().to_owned(), place))
                }
                _ => None,
            });
            all.collect::<Vec<_>>()
        };
        let place = |words: &[(String, egui::Pos2)], name: &str| {
            let one = words.iter().find(|(w, _)| w == name);
            one.unwrap_or_else(|| panic!("{name} in {words:?}")).1
        };
        let live = words(&mut c);
        let path = std::env::temp_dir();
        let path = path.join(format!("bar-{}.cosmosrp", std::process::id()));
        c.save(&path).unwrap();
        c.request_seek(gpu, 302).unwrap();
        let seeks = words(&mut c);
        go(gpu, &mut c, 300);
        let back = words(&mut c);
        assert!(place(&seeks, "Stop").y < place(&seeks, "Back 5 s").y);
        assert!(place(&back, "Back to the end").y < place(&back, "Back 5 s").y);
        for name in ["Back 5 s", "Save clip"] {
            for now in [&seeks, &back] {
                let moved = (place(now, name) - place(&live, name)).length();
                assert!(moved < 0.5, "{name} moved by {moved}");
            }
        }
        // It says what is lost, and only where something can be.
        let says = |words: &[(String, egui::Pos2)], part: &str| {
            let mut all = words.iter();
            all.any(|(w, _)| w.contains(part))
        };
        assert!(says(&seeks, "Nothing is lost") && says(&back, "is dropped"));
        assert!(says(&back, "Solid moons"), "{back:?}");
        let (id, push) = (0, [0.0; 2]);
        let pos = [0.7, 0.0];
        c.pending_moons.push(MoonChange::Throw { id, pos, push });
        c.paused = false;
        play(&mut c, 60);
        let last = c.run.tick();
        go(gpu, &mut c, last - 1);
        assert!(c.looking_back() && c.sim().moon_moved());
        let later = words(&mut c);
        assert!(says(&later, "is dropped") && !says(&later, "Solid moons"));
        let mut file = Clock::open(gpu, &path).unwrap();
        std::fs::remove_file(&path).unwrap();
        file.request_seek(gpu, 302).unwrap();
        let seeks = words(&mut file);
        assert!(says(&seeks, "Stop") && !says(&seeks, "lost"), "{seeks:?}");
    }

    /// Changes close to each other, or to the end of the run, leave room for the
    /// moments between them.
    #[test]
    fn marks_do_not_hold_the_bar() {
        let marks = [200, 210, 995].map(|tick| Mark {
            tick,
            before: tick - 1,
            text: String::new(),
            ended: false,
        });
        // A bar of 1000 points: a point to a step.
        let to = |x: f32, reach: f32| place_at(&marks, 1000, x / 1000.0, reach / 1000.0).0;
        assert_eq!([194.0, 200.0, 206.0].map(|x| to(x, 7.0)), [199, 199, 209]);
        assert_eq!([198.0, 205.0, 215.0].map(|x| to(x, 2.5)), [199, 205, 215]);
        assert_eq!([0.0, 998.0, 1000.0].map(|x| to(x, 2.5)), [0, 998, 1000]);
        assert_eq!(to(1000.0, 7.0), 1000, "the end is the end");
    }
}
