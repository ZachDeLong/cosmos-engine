//! Heads-up display: telemetry and controls. Restrained dark styling;
//! numbers in monospace; colour only where something needs attention.

use crate::loading;
use crate::opening::Guide;
use crate::presets::PRESETS;
use crate::render::Theme;
use crate::sim::MoonChange;
use crate::sim::{Clock, STEPS_PER_INNER_ORBIT, hill_radius, limit_message, limit_notice};
use crate::spray::TOO_FAST;
use cosmos_core::replay::{CloseRule, MoonMove};
use cosmos_core::run4::{End, MAX_MOONS, MOST_DENSE, MoonEvent, TracerMethod};
use cosmos_core::saturn;
use cosmos_core::scenario::{RING_MOON_A, RING_MOON_MASS, RING_PLANET_MASS, RingKind};
use cosmos_core::session::Mode;
use cosmos_gpu::report::{self, Label, Number, RunId, Status, Value};
use cosmos_gpu::ring::{RingSim, Summary};
use cosmos_reference::comparison::moon_period;
use cosmos_reference::guides::{self, GuideSet, MoonOrbit, Validity};
use cosmos_reference::lanes;
use cosmos_reference::moons::{Moon, outgrows_its_disc};
use egui::{Color32, RichText};

pub struct Display {
    pub color_mode: u32,
    /// Ring colours by density.
    pub theme: Theme,
    pub color_gain: f32,
    pub intensity: f32,
    pub sprite_px: f32,
    pub exposure: f32,
    pub show_orbit: bool,
    /// Resonance guides (2:1, 3:2, 4:3) and, separately, timestep aliases.
    pub show_guides: bool,
    pub show_aliases: bool,
    pub show_hud: bool,
    /// With the panels closed, nothing but warnings is on the picture: for a
    /// recording.
    pub bare: bool,
    /// Hints when the program was started without a choice, until the panels are
    /// opened.
    pub guide: Option<Guide>,
    /// Every telemetry row, not just the few a player needs.
    pub details: bool,
    /// Device bytes free for a new ring, found out when the list of counts
    /// opens and forgotten when it closes.
    pub room: Option<u64>,
    /// Why the last count asked for was refused.
    pub start_error: Option<String>,
    /// What is loading beside this run.
    pub loading: Option<loading::Shown>,
    /// The run stands until the graphics card is ready for it ([`crate::kernels::Wait`]).
    pub waits: bool,
    /// Moon mass ratio m_moon / m_planet being edited (applied on request).
    pub moon_ratio: f64,
    /// The moon it was last set from.
    pub ratio_of: Option<u32>,
    /// Tint tracers that passed close to a moon. Off until asked for (Zach,
    /// 22 December 2026); the warning always shows.
    pub tint: bool,
    /// The flash and debris when moons collide.
    pub flash: bool,
    /// Moons that meet hard break to pieces.
    pub breaks: bool,
    /// Turn the view with the selected moon.
    pub follow: bool,
    /// Particles splash off the moons, in this run or from the next one on.
    pub solid: bool,
    /// The player wants that. A ring that has no room for it goes without, and
    /// the next one tries again.
    pub wants_solid: bool,
    /// The player has thrown a moon since the program was started.
    pub thrown: bool,
    /// A moon is being aimed, or is to be from now on.
    pub aim: bool,
    /// Run file path for Save and Open.
    pub run_path: String,
    /// Result of the last file action: (ok, message).
    pub file_status: Option<(bool, String)>,
    /// Tick typed into the transport's "go to" box.
    pub goto_tick: u64,
    /// Tick under a drag on the timeline (seek on release).
    pub scrub: Option<u64>,
    /// This machine's adapter, for the inspection panel.
    pub adapter: String,
    /// What stands around the ring while the panels are closed.
    pub front: crate::frame::Front,
    /// Window rectangles from the previous frame, for fitting small windows.
    pub layout: Layout,
    /// Open the inspection panel at startup.
    pub inspect: bool,
    /// EXP-050 addendum 1, validation builds only: suppress the limit
    /// notification (the visibility check's negative control).
    #[cfg(feature = "validation")]
    pub hide_limit_notice: bool,
}

/// Where the HUD windows ended up last frame. Each window's height is
/// capped so it never runs under the timeline or a neighbour; windows that
/// do not fit scroll (milestone 3 small-window fix).
#[derive(Clone, Copy, Debug, Default)]
pub struct Layout {
    pub timeline: Option<egui::Rect>,
    pub comparison: Option<egui::Rect>,
    pub inspection: Option<egui::Rect>,
    /// The simulation-limit notification (live runs at the limit only).
    pub notice: Option<egui::Rect>,
    pub telemetry: Option<egui::Rect>,
    pub controls: Option<egui::Rect>,
    /// The note (after the first moon move).
    pub moved: Option<egui::Rect>,
}

const MARGIN: f32 = 14.0;
/// Title bar and frame padding of a window, for height caps.
const CHROME: f32 = 72.0;

impl Layout {
    /// Top of the space reserved at the bottom of the screen.
    fn floor(&self, screen: egui::Rect) -> f32 {
        let both = [self.timeline, self.notice];
        let tops = both.iter().flatten().map(|r| r.top());
        tops.fold(screen.bottom(), f32::min)
    }
}

impl Default for Display {
    fn default() -> Self {
        Self {
            color_mode: 0,
            theme: Theme::default(),
            color_gain: 6000.0,
            intensity: 0.018,
            sprite_px: 1.25,
            exposure: 1.3,
            show_orbit: true,
            show_guides: true,
            show_aliases: false,
            show_hud: true,
            bare: false,
            guide: None,
            details: true,
            room: None,
            start_error: None,
            loading: None,
            waits: false,
            moon_ratio: RING_MOON_MASS / RING_PLANET_MASS,
            ratio_of: None,
            tint: false,
            flash: true,
            breaks: false,
            follow: false,
            solid: false,
            wants_solid: false,
            thrown: false,
            aim: false,
            run_path: "ring-run.cosmosrp".into(),
            file_status: None,
            goto_tick: 0,
            scrub: None,
            adapter: String::new(),
            front: Default::default(),
            layout: Layout::default(),
            inspect: false,
            #[cfg(feature = "validation")]
            hide_limit_notice: false,
        }
    }
}

impl Display {
    /// A new run has begun. `make_solid` sees to its moons and says whether they
    /// are as wanted.
    pub fn begin_run(
        &mut self,
        clock: &mut Clock,
        make_solid: impl FnOnce(&mut Clock, bool) -> bool,
    ) {
        self.solid = self.wants_solid;
        if !make_solid(clock, self.solid) {
            self.solid = clock.run.is_solid();
            // The new run itself is fine.
            let why = clock.error.take().unwrap_or_default();
            self.start_error = Some(format!("Started without solid moons: {why}"));
        }
    }
}

/// Frame statistics shown in the HUD.
#[derive(Default)]
pub struct Stats {
    pub fps: f64,
    pub frame_ms_mean: f64,
    pub frame_ms_p95: f64,
    pub frame_ms_p99: f64,
    pub physics_ms_per_step: Option<f64>,
    pub render_ms: Option<f64>,
    pub actual_speed: f64,
    pub surface: (u32, u32),
    pub present_mode: String,
}

#[derive(Default)]
pub struct Actions {
    /// What the card at a moon asks for.
    pub card: Option<crate::card::Do>,
    /// Start a new live run with this many tracers.
    pub start: Option<usize>,
    /// Start a new live run from this preset.
    pub preset: Option<usize>,
    /// Find out [`Display::room`].
    pub find_room: bool,
    pub reset_camera: bool,
    pub save_run: bool,
    pub open_run: bool,
    pub restart_replay: bool,
    /// Seek the replay to this tick.
    pub seek: Option<u64>,
    /// Take the last deed back, or do again what was taken back.
    pub undo: bool,
    pub do_again: bool,
    /// Out of Saturn's ring.
    pub leave_ring: bool,
    /// From the ring to the planets and the Sun.
    pub to_planets: bool,
    /// To the black hole.
    pub to_hole: bool,
    /// Open the comparison view (with the unedited twin when true).
    pub open_compare: Option<bool>,
    pub close_compare: bool,
    pub export_report: bool,
    pub cancel_seek: bool,
    pub cancel_loading: bool,
    pub save_clip: bool,
    /// Make the moons solid or not, as [`Display::solid`] says.
    pub solid: bool,
    /// Whether the ring stops the spray was changed.
    pub spray: bool,
    /// Open the ring patch.
    pub open_patch: bool,
}

/// Closest approach of any tracer to the moon, cumulative since reset.
///
/// Always given in simulation length units (the moon's initial orbital
/// radius is 1). Hill radii are added only when every step since reset used
/// the fixture moon (no edits) and it has mass, so the minimum's epoch and
/// normalization are known; after an edit or with a massless moon there is
/// no Hill conversion, no division by zero and no infinity. Once the moon has
/// been moved the minimum restarts at every change of the moon, so it is
/// given in Hill radii of the current orbit, radius `moon_r`. Returns the
/// text and whether any tracer was flagged.
pub fn closest_approach(sum: &Summary, gm_moon: f64, edits: usize, moon_r: f64) -> (String, bool) {
    let flagged = sum.encounter_tracers > 0;
    let d = sum.min_moon_distance;
    let lead = if flagged {
        format!("{} tracers flagged", grouped(sum.encounter_tracers))
    } else {
        "none".to_string()
    };
    if !d.is_finite() {
        return (lead, flagged);
    }
    if sum.close_rule.is_some() {
        let rh = hill_radius(gm_moon, moon_r);
        let near = if rh > 0.0 {
            format!("{:.2} R_Hill", d / rh)
        } else {
            format!("{d:.3e} length units")
        };
        let text = format!("{lead}  (closest {near} since last change)");
        return (text, flagged);
    }
    let mut text = format!("{lead}  (closest {d:.3e} length units since reset");
    let rh = hill_radius(gm_moon, RING_MOON_A);
    if edits == 0 && rh > 0.0 {
        let h = d / rh;
        if h.is_finite() {
            text.push_str(&format!(", {h:.2} R_Hill"));
        }
    }
    text.push(')');
    (text, flagged)
}

/// "2 edits", or "2 edits, 1 move" once the moon has been moved. Each item
/// is where a move or throw put the moon, or `None` for a mass edit.
fn changes(items: impl Iterator<Item = Option<f64>>) -> String {
    let (moves, edits): (Vec<_>, Vec<_>) = items.partition(Option::is_some);
    let mut s = match edits.len() {
        1 => "1 edit".to_string(),
        n => format!("{n} edits"),
    };
    match moves.len() {
        0 => {}
        1 => s.push_str(", 1 move"),
        n => s.push_str(&format!(", {n} moves")),
    }
    s
}

/// Why no resonance guide is drawn after a move, if none is. `q` is the
/// moon's mass ratio.
fn moved_guides_note(moved: Option<MoonOrbit>, q: f64) -> Option<&'static str> {
    let orbit = moved?;
    match guides::validity(q * RING_PLANET_MASS, 1, moved) {
        Validity::MovedOrbit => GuideSet::for_orbit(orbit.a, q)
            .physical
            .is_empty()
            .then_some("Hidden: 2:1, 3:2 and 4:3 all fall outside the ring for this moon orbit."),
        _ if q > 0.0 => Some("Hidden: they need a circular moon orbit."),
        _ => Some("Hidden: the moon is massless."),
    }
}

fn moon_name(id: u32) -> String {
    format!("moon {}", id + 1)
}

fn ended_text(id: u32, how: End) -> String {
    let name = moon_name(id);
    match how {
        End::Merged { into } => format!("{name} merged into {}", moon_name(into)),
        End::HitPlanet => format!("{name} fell onto the planet"),
        End::Escaped => format!("{name} escaped"),
    }
}

/// What a timeline marker did.
pub fn marker_text(m: &cosmos_core::timeline::Marker) -> String {
    let at = |p: [f64; 2]| p[0].hypot(p[1]);
    let ratio = |mass: f64| mass / RING_PLANET_MASS;
    if let Some(e) = &m.moons {
        return match *e {
            MoonEvent::Mass {
                id, before, after, ..
            } => format!(
                "{} m/M {:.2e} -> {:.2e}",
                moon_name(id),
                ratio(before),
                ratio(after)
            ),
            MoonEvent::Move { id, pos, .. } => {
                format!("{} put or thrown at radius {:.3}", moon_name(id), at(pos))
            }
            MoonEvent::HandOver { .. } => "moons begin to pull on each other".into(),
            MoonEvent::Add { moon, .. } => format!(
                "{} added at radius {:.3}, m/M {:.2e}",
                moon_name(moon.id),
                at(moon.pos),
                ratio(moon.mass)
            ),
            MoonEvent::Remove { id, .. } => format!("{} removed", moon_name(id)),
            MoonEvent::Left { moon, .. } | MoonEvent::Split { moon, .. } => format!(
                "{} left of a break, m/M {:.2e}",
                moon_name(moon.id),
                ratio(moon.mass)
            ),
            MoonEvent::Density { depth, .. } => format!("ring density {depth:.2}"),
            MoonEvent::Ended { id, how, .. } => ended_text(id, how),
        };
    }
    match (m.moved_to, m.thrown) {
        (Some(r), None) => format!("moon moved to orbit radius {r:.3}"),
        (Some(r), Some([near, far])) => {
            format!("moon thrown at radius {r:.3} into an orbit from {near:.3} to {far:.3}")
        }
        (None, _) => format!(
            "m/M {:.2e} -> {:.2e}",
            m.before / RING_PLANET_MASS,
            m.after / RING_PLANET_MASS
        ),
    }
}

/// Beside the moon while it is dragged: the orbit of `m`, and what the shaded
/// band of half-width `limit` means.
pub fn drag_text(m: &MoonMove, mass: f64, limit: f64) -> String {
    let orbit = match m.thrown_range(mass) {
        Some([near, far]) => format!("throw: orbit from {near:.3} to {far:.3}"),
        None => format!("orbit radius {:.3}", m.radius()),
    };
    if limit > 0.0 {
        format!("{orbit} · shaded: tracers here pass close to it")
    } else {
        format!("{orbit} · massless moon, disturbs nothing")
    }
}

/// The telemetry panel's description of the moon's present orbit.
fn orbit_text(a: f64, e: f64) -> String {
    // A mass edit alone makes the orbit slightly eccentric; not worth saying.
    if e < 0.005 {
        format!("orbit radius {a:.3}")
    } else {
        format!("orbit from {:.3} to {:.3}", a * (1.0 - e), a * (1.0 + e))
    }
}

/// What is said for the rest of a run once the moon has been moved, and why.
/// [`note_line`] is what always shows of it. `outside`: a moon was pushed from outside 1, which no test of
/// the method had (ADR-053).
pub fn moved_text(
    sum: &Summary,
    rule: CloseRule,
    tracers: usize,
    several: bool,
    (method, outside): (TracerMethod, bool),
) -> (String, String) {
    let moon = if several { "a moon" } else { "the moon" };
    let share = |count: u64| 100.0 * count as f64 / tracers.max(1) as f64;
    let hill = cosmos_core::replay::ENCOUNTER_HILL_FACTOR;
    match rule {
        CloseRule::Remove => (
            format!(
                "Exploratory: {} tracers removed near the moon ({:.1}%).",
                grouped(sum.removed_tracers),
                share(sum.removed_tracers)
            ),
            format!(
                "The moon was moved in this older run file. Since then, a tracer that comes \
                 within {hill} Hill radii of the moon is removed for the rest of the run, because \
                 this simulation does not resolve such close passes. Real particles would \
                 scatter, not vanish: the cleared lane shows this rule and is not a prediction of \
                 a gap."
            ),
        ),
        CloseRule::Mark => {
            let close = share(sum.marked_tracers);
            let close = if sum.marked_tracers > 0 && close < 1.0 {
                "Under 1%".to_string()
            } else {
                format!("{close:.0}%")
            };
            let (why, tested) = match method {
                TracerMethod::AboutMoons => (
                    "the exact path of a single one cannot be predicted",
                    "For the ring as a whole, tests against a much finer method found the lost \
                     within 1% of the ring and the density of every narrow band within 10%, for \
                     up to 100 moon periods after the last change. In much longer runs a heavy \
                     moon loses too many.",
                ),
                TracerMethod::Solid => (
                    "a simple made-up rule says where those go that splash off it",
                    "Against steps 16 times shorter, the share that sprays far is right within \
                     1.5% of the ring for one moon, for up to 100 moon periods. This checks the \
                     steps, not the rule.",
                ),
                TracerMethod::Kicks => (
                    "the version that made this run did not resolve such close passes",
                    "In reality almost all of those would stay. Compared with a much finer method \
                     over 20 moon periods, the heaviest moon threw out up to 8% of the ring \
                     instead of almost none, and more in longer runs. New runs no longer do that.",
                ),
            };
            let how_far = match outside {
                true => {
                    "A moon was pushed from outside radius 1. How right the ring as a whole is \
                     after that was only tried for one mass."
                }
                false => tested,
            };
            (
                format!(
                    "Exploratory: {close} of the ring has passed close to {moon}. Their exact \
                     paths are not reliable."
                ),
                format!(
                    "Since a moon was first moved or added, {} tracers have come within {hill} \
                     Hill radii of {moon}. T tints them (in the Density colours). Their paths are \
                     not reliable, because {why}. {} of them are lost: their orbit failed or \
                     escaped, and they are no longer drawn. {how_far}",
                    grouped(sum.marked_tracers),
                    grouped(sum.lost_tracers)
                ),
            )
        }
    }
}

/// The rule for particles close to a moon, if there is anything to say about it: the ring
/// at Saturn begins without a moon.
pub fn rule_to_tell(clock: &Clock) -> Option<CloseRule> {
    let sim = clock.sim();
    let had_one = clock.kind() == RingKind::Standard || !sim.edits.is_empty();
    sim.close_rule().filter(|_| had_one)
}

/// The line about a run whose moon has been moved, in the window and in clips. A
/// click on it opens what it means.
pub const NOTE: &str = "Exploratory: to look at, not to measure.";

/// That line under the rule that the run follows. A run from before marks were made
/// has lost what came near a moon, which shows, so there the line says that.
pub fn note_line(rule: CloseRule, said: &str) -> String {
    match rule {
        CloseRule::Mark => NOTE.into(),
        CloseRule::Remove => said.into(),
    }
}

/// The same without the panels, for somebody who has never been in a laboratory: as true,
/// and what was counted and measured is under Numbers.
fn plain_text(
    sum: &Summary,
    rule: CloseRule,
    clock: &Clock,
    (method, outside): (TracerMethod, bool),
) -> (String, [String; 2]) {
    let sim = clock.sim();
    let share = |count: u64| match 100.0 * count as f64 / sim.n.max(1) as f64 {
        s if count > 0 && s < 1.0 => "Less than 1%".to_string(),
        s => format!("{s:.0}%"),
    };
    let mut far =
        String::from(" Throws, and moons that were moved or added, go beyond what was tested.");
    if clock.moon_out_of_range() {
        far.push_str(" One moon is on a path that was never tested.");
    }
    if sim.splashes() {
        far.push_str(match sim.density() > 0.0 {
            true => " Ice that splashes off a moon follows a simple rule, and so does what of it hits the ring.",
            false => " Ice that splashes off a moon follows a simple rule, and flies through other ice.",
        });
        let moons = sim.moons();
        if moons.is_some_and(|all| all.list.iter().any(|m| outgrows_its_disc(m.gm))) {
            far.push_str(" Off a moon as heavy as this one it sprays far too much or too little.");
        }
    }
    let numbers = " What was measured is under Numbers.";
    if rule == CloseRule::Remove {
        let gone = share(sum.removed_tracers);
        return (
            "Exploratory: the ice near the moon was taken out.".into(),
            [
                format!(
                    "This is an older run. {gone} of the ring came close to the moon and was \
                     taken out.{far}"
                ),
                format!(
                    "Real ice would be thrown about and not vanish. So the empty lane shows this \
                     rule, and not what would happen.{numbers}"
                ),
            ],
        );
    }
    let (why, tested) = match method {
        TracerMethod::AboutMoons => (
            "so close to a moon the smallest difference leads somewhere else",
            "The ring as a whole can be trusted more. Next to a much finer calculation every part \
             of it was as full as it should be to within 10%, for up to 100 orbits after the last \
             change. In much longer runs a heavy moon loses too much ice.",
        ),
        TracerMethod::Solid => (
            "a simple made-up rule says where it goes when it hits a moon",
            "How much of the ring sprays far away is worked out right to within 1.5% of the ring, \
             for one moon and up to 100 orbits. That is about the sums, and not about the \
             made-up rule.",
        ),
        TracerMethod::Kicks => (
            "the version that made this run did not look closely enough there",
            "In reality almost all of it would stay in the ring. In this older run the heaviest \
             moon threw out up to 8% of the ring, and more in long runs. New runs no longer do \
             that.",
        ),
    };
    let tested = match outside {
        true => {
            "A moon was pushed from far outside. How right the ring as a whole is after that was \
             only tried with one size of moon."
        }
        false => tested,
    };
    let close = share(sum.marked_tracers);
    (
        NOTE.into(),
        [
            format!(
                "{close} of the ring has come close to a moon. Do not rely on where each piece \
                 of that ice goes: {why}.{far}"
            ),
            format!("{tested}{numbers}"),
        ],
    )
}

/// Added to [`moved_text`].
const OUT_OF_RANGE: &str = " A moon has left the tested range of orbits.";
const UNTESTED: &str = " Throws and moved or added moons go beyond what was tested.";

/// The same while the moons are solid (ADR-043).
const SPLASHES: &str =
    " Particles splash off the moon by a simple rule and pass through each other.";
/// The same while the ring stops the spray (ADR-048).
const HITS: &str = " Particles splash off the moon and hit the ring by a simple rule. What comes \
                    down later passes through.";
const TOO_HEAVY: &str = " Off a moon this heavy they spray far too much or too little.";

/// What is added for the moons there are now.
fn solid_text(sim: &RingSim) -> String {
    let heavy = |m: &Moon| outgrows_its_disc(m.gm);
    let moons = sim.moons().filter(|_| sim.splashes());
    moons.map_or(String::new(), |all| {
        let more = if all.list.iter().any(heavy) {
            TOO_HEAVY
        } else {
            ""
        };
        let what = if sim.density() > 0.0 { HITS } else { SPLASHES };
        format!("{what}{more}")
    })
}

/// Added to [`moved_text`] while the colours in use cannot show the tint.
const TINT_HIDDEN: &str = " Their tint shows only in the Density colours.";

/// A note in amber, on one line if there is room. A click on it opens what it
/// `means`, and one anywhere else closes that.
pub fn note(ui: &mut egui::Ui, line: &str, means: &[String]) {
    let text = RichText::new(line).color(WARN);
    if means.is_empty() {
        ui.label(text);
        return;
    }
    let label = egui::Label::new(text.underline()).selectable(false);
    let label = ui.add(label.sense(egui::Sense::click()));
    let label = label.on_hover_cursor(egui::CursorIcon::PointingHand);
    let label = label.on_hover_text("Click to see what this means.");
    egui::Popup::from_toggle_button_response(&label)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(NOTE_WIDTH)
        .show(|ui| {
            ui.set_max_width(NOTE_WIDTH);
            for text in means {
                ui.add(egui::Label::new(text).wrap());
            }
        });
}

/// As wide as what a note means gets, in points.
const NOTE_WIDTH: f32 = 400.0;

/// Draw a [`note`] at the top of the screen, between the two top windows, also
/// with the HUD hidden.
pub fn moved_line(
    ctx: &egui::Context,
    layout: Layout,
    show_hud: bool,
    line: &str,
    means: &[String],
) -> egui::Rect {
    const PAD: f32 = 8.0;
    let screen = ctx.content_rect();
    let (mut left, mut right) = (screen.left(), screen.right());
    if show_hud {
        left = layout.telemetry.map_or(left, |r| r.right());
        right = layout.controls.map_or(right, |r| r.left());
    }
    let room = (right - left - 2.0 * (MARGIN + PAD)).clamp(90.0, 460.0);
    egui::Area::new(egui::Id::unique("moved-moon"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(egui::pos2((left + right) * 0.5, screen.top() + MARGIN))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(20, 18, 12))
                .stroke(egui::Stroke::new(1.0, WARN))
                .corner_radius(4)
                .inner_margin(PAD)
                .show(ui, |ui| {
                    ui.set_max_width(room);
                    note(ui, line, means);
                });
        })
        .response
        .rect
}

/// What EXP-044 qualified (docs/validation/release-qualification.md): ten
/// outputs of 39 steps, called ten moon periods there, for the unedited ring
/// at one seed, three tracer counts and one GPU.
const QUALIFIED_TICKS: u64 = 390;
const QUALIFIED_SEED: u64 = 20_261_217;
const QUALIFIED_TRACERS: [usize; 3] = [10_000, 100_000, 1_000_000];
const QUALIFIED_GPU: &str = "RTX 5060 Ti";

/// Whether the shipped path was qualified for this seed, count and GPU.
fn is_qualified_setup(seed: u64, tracers: usize, shipped_kernel: bool, adapter: &str) -> bool {
    shipped_kernel
        && seed == QUALIFIED_SEED
        && QUALIFIED_TRACERS.contains(&tracers)
        && adapter.contains(QUALIFIED_GPU)
}

/// The Accuracy row: what is known about the accuracy of the run at `tick`,
/// and whether that is less than EXP-044 established.
fn accuracy_text(
    qualified_setup: bool,
    tick: u64,
    edits: usize,
    moved: bool,
) -> (&'static str, bool) {
    if moved {
        ("exploratory: moon moved, no accuracy claim", true)
    } else if edits > 0 {
        ("exploratory: edited run, no accuracy claim", true)
    } else if !qualified_setup {
        ("not qualified for this seed, tracer count or GPU", true)
    } else if tick > QUALIFIED_TICKS {
        (
            "past the qualified 10 moon periods, no accuracy claim",
            true,
        )
    } else {
        ("qualified to 10 moon periods, p99 error < 0.1%", false)
    }
}

/// Hover text of the Accuracy row: the exact scope.
fn accuracy_scope() -> String {
    format!(
        "EXP-044 compared the shipped GPU path with a much finer integration, for {} sampled tracers \
         over 10 moon periods (to step {QUALIFIED_TICKS}). At every check 99% of them were within \
         0.1% of their starting radius of the right position.\n\n\
         It covers the unedited ring with seed {QUALIFIED_SEED}, at 10,000, 100,000 and 1,000,000 \
         tracers, on an {QUALIFIED_GPU}. Longer runs, runs with a mass edit or a moved moon, and \
         other seeds, counts and GPUs carry no accuracy claim.",
        grouped(1024)
    )
}

/// One line describing the run: recording, replay progress or why not.
fn run_line(clock: &Clock) -> (String, Color32) {
    let run = &clock.run;
    if let Some(why) = run.halted() {
        return (format!("stopped: {why}"), BAD);
    }
    let edits = changes(clock.sim().edits.iter().map(|e| e.moved_to));
    match run.mode() {
        Mode::Recording => (
            format!("recording  ·  tick {}  ·  {}", grouped(run.tick()), edits),
            ACCENT,
        ),
        Mode::Unrecorded(why) => (format!("not recorded: {why}"), DIM),
        Mode::LookingBack => {
            let end = run.player().map_or(0, |p| p.replay().final_tick());
            let (tick, end) = (grouped(run.tick()), grouped(end));
            (format!("looking back  ·  tick {tick} of {end}"), WARN)
        }
        Mode::Playback => {
            let p = run.player().expect("playback");
            let end = p.replay().final_tick();
            let file = clock
                .source
                .as_ref()
                .and_then(|s| s.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "file".into());
            if p.is_finished() {
                (
                    format!("replay of {file} finished at tick {}", grouped(end)),
                    ACCENT,
                )
            } else {
                let next = p
                    .next_batch()
                    .map(|n| {
                        format!(
                            "  ·  next batch {} (credit {})",
                            grouped(n),
                            grouped(p.credit())
                        )
                    })
                    .unwrap_or_default();
                (
                    format!(
                        "replaying {file}  ·  tick {} of {}{next}",
                        grouped(run.tick()),
                        grouped(end)
                    ),
                    WARN,
                )
            }
        }
    }
}

pub const ACCENT: Color32 = Color32::from_rgb(150, 178, 214);
pub const DIM: Color32 = Color32::from_rgb(170, 176, 188);
pub const WARN: Color32 = Color32::from_rgb(230, 170, 90);
pub const BAD: Color32 = Color32::from_rgb(235, 100, 90);
/// The smallest type on screen, in points.
pub const SMALLEST: f32 = 12.0;

pub fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.window_fill = Color32::from_rgb(10, 12, 16);
    v.panel_fill = v.window_fill;
    v.window_stroke = egui::Stroke::new(1.0, Color32::from_rgb(34, 38, 46));
    v.override_text_color = Some(Color32::from_rgb(208, 212, 220));
    v.selection.bg_fill = Color32::from_rgb(54, 72, 98);
    v.widgets.inactive.bg_fill = Color32::from_rgb(26, 29, 36);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(26, 29, 36);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(38, 43, 52);
    v.window_shadow = egui::Shadow::NONE;
    v.window_corner_radius = egui::CornerRadius::same(4);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 5.0);
        s.spacing.window_margin = egui::Margin::same(12);
        let small = egui::FontId::proportional(SMALLEST);
        s.text_styles.insert(egui::TextStyle::Small, small);
    });
}

/// Hover labels for the telemetry rows, by row name.
type Hovers = std::collections::HashMap<&'static str, String>;

fn row(hv: &Hovers, ui: &mut egui::Ui, label: &str, value: RichText) {
    ui.label(RichText::new(label).color(DIM));
    let r = ui.label(value.monospace());
    if let Some(h) = hv.get(label) {
        r.on_hover_text(h.as_str());
    }
    ui.end_row();
}

/// Every number the viewer shows about the run, labelled (package F): the
/// ring's state and diagnostics from the shared report model plus this
/// session's development timings.
pub fn viewer_numbers(clock: &Clock, st: &Stats) -> Vec<Number> {
    let sim = clock.sim();
    let id = RunId {
        seed: clock.seed,
        tracers: clock.n as u64,
        encounter_hill_factor: cosmos_core::replay::ENCOUNTER_HILL_FACTOR,
    };
    // Every ring number describes the tick the diagnostics were reduced at;
    // a replay's epoch and mass come from its timeline at that tick.
    let t = clock.summary_tick;
    let replayed = clock.timeline.as_ref();
    let (epoch, mass) = match replayed.filter(|_| clock.run.player().is_some()) {
        Some(tl) => (tl.epoch_at(t), tl.mass_at(t)),
        None => (sim.edits.len() as u32, sim.moon_gm() / RING_PLANET_MASS),
    };
    let mut out = report::ring_numbers(id, t, epoch, mass, &clock.summary, epoch as usize);
    let timing = |observable: &str| Label {
        observable: observable.into(),
        sample: "this session on this machine".into(),
        duration_ticks: clock.run.tick(),
        control: "none".into(),
        comparator: "none (development measurement; release floors are milestone 3)".into(),
        status: Status::Unknown,
    };
    out.push(Number {
        key: "frame_ms_mean",
        name: "Frame time, mean",
        value: Value::Number(st.frame_ms_mean),
        unit: "ms",
        label: timing(
            "wall time between presented frames over the last 240 frames (vsync-limited)",
        ),
    });
    out.push(Number {
        key: "frame_ms_p99",
        name: "Frame time, p99",
        value: Value::Number(st.frame_ms_p99),
        unit: "ms",
        label: timing("99th percentile of the last 240 frame times"),
    });
    if let Some(m) = st.physics_ms_per_step {
        out.push(Number {
            key: "physics_ns_per_tracer_step",
            name: "GPU physics",
            value: Value::Number(m * 1e6 / sim.n as f64),
            unit: "ns per tracer-step",
            label: timing("GPU timestamp of the last profiled physics frame divided by its steps and tracers (twins included when comparing)"),
        });
    }
    out
}

fn hovers(numbers: &[Number]) -> Hovers {
    let get = |k: &str| {
        numbers
            .iter()
            .filter(|n| n.key == k || n.key.starts_with(k))
            .map(|n| {
                format!(
                    "{}: {} {}\n{}",
                    n.name,
                    n.value.show(),
                    n.unit,
                    n.label.text()
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    };
    let conf = "configuration, not a measurement".to_string();
    let mut h = Hovers::new();
    h.insert("Frame rate", get("frame_ms"));
    h.insert("Frame time", get("frame_ms"));
    h.insert("GPU physics", get("physics_ns"));
    h.insert(
        "GPU render",
        "GPU timestamp of the last profiled render pass; development measurement, status unknown"
            .into(),
    );
    h.insert("Surface", conf.clone());
    h.insert("Tracers", conf.clone());
    h.insert("Integrator", conf);
    h.insert("Step", get("tick"));
    h.insert(
        "Simulated",
        "tick × Δt / T_moon: state, not a measurement".into(),
    );
    h.insert("Accuracy", accuracy_scope());
    h.insert(
        "Speed",
        "presentation rate; it sets frame budgets and never enters the record".into(),
    );
    h.insert("Moon", format!("{}\n\n{}", get("moon_mass"), get("epoch")));
    h.insert(
        "Encounters",
        format!(
            "{}\n\n{}",
            get("closest_approach"),
            get("encounter_tracers")
        ),
    );
    h.insert(
        "Numerics",
        format!(
            "{}\n\n{}\n\n{}",
            get("unresolved"),
            get("newton"),
            get("non_finite")
        ),
    );
    h.insert(
        "Run",
        "run state: recording, replay progress or why not recorded".into(),
    );
    h
}

fn mono(s: impl Into<String>) -> RichText {
    RichText::new(s.into()).monospace()
}

pub fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The counts on offer. The largest is well inside what a run may have.
pub const COUNTS: [usize; 6] = [
    1_000_000,
    5_000_000,
    10_000_000,
    25_000_000,
    50_000_000,
    100_000_000,
];

/// "50 million", or all digits if it is not whole millions.
pub fn count_text(n: usize) -> String {
    match n {
        1_000_000.. if n.is_multiple_of(1_000_000) => format!("{} million", n / 1_000_000),
        _ => grouped(n as u64),
    }
}

/// The list of tracer counts. Those that do not fit are greyed out.
fn count_list(ui: &mut egui::Ui, n: usize, d: &mut Display, act: &mut Actions) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Particles").color(DIM));
        let list = egui::ComboBox::from_id_salt("count")
            .selected_text(count_text(n))
            // A click on a greyed-out count keeps the list open.
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                for count in COUNTS {
                    let room = d.room.unwrap_or(u64::MAX);
                    // Where only solid moons do not fit, it starts without them.
                    let fits = crate::loading::fits(count as u64, false, room);
                    let mut text = count_text(count);
                    if fits.is_err() {
                        text.push_str("  (not enough graphics memory)");
                    }
                    let item = ui
                        .add_enabled(fits.is_ok(), egui::Button::selectable(count == n, text))
                        .on_hover_text("Starts a new run. Save this one first to keep it.");
                    if let Err(e) = fits {
                        item.on_disabled_hover_text(e);
                    } else if item.clicked() {
                        act.start = Some(count);
                        ui.close();
                    }
                }
            });
        let open = list.inner.is_some();
        act.find_room = open && d.room.is_none();
        if !open {
            d.room = None;
        }
    });
    if let Some(e) = &d.start_error {
        ui.label(RichText::new(e.as_str()).color(BAD).small());
    }
}

/// The runs to start from, and what there is to see in this one.
fn preset_list(ui: &mut egui::Ui, now: usize, act: &mut Actions) {
    let kind = PRESETS[now].kind;
    if kind != RingKind::Standard {
        return;
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new("Start with").color(DIM));
        egui::ComboBox::from_id_salt("preset")
            .selected_text(PRESETS[now].name)
            .width(190.0)
            .show_ui(ui, |ui| {
                let some = PRESETS.iter().enumerate().filter(|p| p.1.kind == kind);
                for (k, p) in some {
                    let item = ui.selectable_label(k == now, p.name);
                    let hint = "Starts a new run. Save this one first to keep it.";
                    if item.on_hover_text(hint).clicked() {
                        act.preset = Some(k);
                    }
                }
            });
    });
    if !PRESETS[now].note.is_empty() {
        ui.label(RichText::new(PRESETS[now].note).color(DIM).small());
    }
}

/// The moons: choose, weigh, add and remove them.
fn moon_controls(ui: &mut egui::Ui, clock: &mut Clock, d: &mut Display, act: &mut Actions) {
    let chosen = clock.selected();
    let id = chosen.map(|m| m.id);
    if d.ratio_of != id {
        // The slider starts from the mass of the moon it is about.
        d.ratio_of = id;
        let mass = clock.moon_mass() / RING_PLANET_MASS;
        d.moon_ratio = if mass > 0.0 { mass } else { d.moon_ratio };
    }
    let live = !clock.is_playback() && !clock.seeking();
    ui.label(RichText::new("Moons: number, mass m/M, orbit radius").color(DIM));
    let at_saturn = clock.kind() == RingKind::Saturn;
    let far = |r: f64| grouped((r * saturn::KM / 100.0).round() as u64 * 100);
    for m in clock.sim().shown_moons(clock.tau()) {
        let orbit = match m.orbit(RING_PLANET_MASS) {
            Some((a, e)) if at_saturn && e < 0.02 => format!("{} km", far(a)),
            Some((a, e)) if at_saturn => {
                format!("{} to {} km", far(a * (1.0 - e)), far(a * (1.0 + e)))
            }
            Some((a, e)) if e < 0.02 => format!("{a:.4}"),
            Some((a, e)) => format!("{:.3} to {:.3}", a * (1.0 - e), a * (1.0 + e)),
            None => "escaping".into(),
        };
        let mass = m.gm / RING_PLANET_MASS;
        let text = mono(format!("{}   {mass:.2e}   {orbit}", m.id + 1));
        if ui.selectable_label(id == Some(m.id), text).clicked() {
            clock.selected = m.id;
        }
    }
    if chosen.is_none() {
        ui.label(RichText::new("none").color(DIM));
    }
    if let Some(MoonEvent::Ended { tick, id, how }) = clock.run.backend().last_ended
        && tick <= clock.run.tick()
    {
        let text = format!("At step {}, {}.", grouped(tick), ended_text(id, how));
        ui.label(RichText::new(text).color(WARN).small());
    }
    ui.horizontal(|ui| {
        let add = ui.add_enabled(clock.can_add_moon(), egui::Button::new("Add a moon"));
        let hint = "With the mass below, on a free orbit in the ring. Then drag or throw it.";
        if add.on_hover_text(hint).clicked() {
            clock.add_moon(d.moon_ratio * RING_PLANET_MASS);
        }
        let can = clock.can_move_moon() && chosen.is_some();
        let remove = ui.add_enabled(can, egui::Button::new("Remove"));
        if let Some(id) = id
            && remove.on_hover_text("The selected moon.").clicked()
        {
            clock.pending_moons.push(MoonChange::Remove { id });
        }
        let aim = egui::Button::new("Aim a push").selected(d.aim);
        let hint = "Time stops. Point away from the selected moon and click to push it that way. \
                    Or pull at any moon with the right mouse button.";
        d.aim ^= ui.add_enabled(can, aim).on_hover_text(hint).clicked();
    });
    ui.label(RichText::new("Moon mass  m/M  (applied at the next step)").color(DIM));
    ui.add(
        egui::Slider::new(&mut d.moon_ratio, 1e-7..=3e-4)
            .logarithmic(true)
            .custom_formatter(|v, _| format!("{v:.2e}")),
    );
    ui.horizontal(|ui| {
        ui.add_enabled_ui(live && chosen.is_some(), |ui| {
            if ui.button("Apply").clicked() {
                clock.pending_gm = Some(d.moon_ratio * RING_PLANET_MASS);
            }
            if ui.button("Massless").clicked() {
                clock.pending_gm = Some(0.0);
            }
            if ui.button("Fixture").clicked() {
                d.moon_ratio = RING_MOON_MASS / RING_PLANET_MASS;
                clock.pending_gm = Some(RING_MOON_MASS);
            }
        });
    });
    if clock.is_playback() {
        ui.label(
            RichText::new("Edits come from the run file during a replay.")
                .color(DIM)
                .small(),
        );
    }
    if clock.can_move_moon() {
        ui.label(
            RichText::new("Drag a moon to a new circular orbit (radius 0.45 to 1.0), or let go while moving to throw it. Pull at it with the right mouse button to aim a push. Esc cancels. Moons pull on each other and merge when they touch. Exploratory: from then on, T tints the tracers that come within 3 Hill radii of a moon.")
                .color(DIM)
                .small(),
        );
    }
    ui.checkbox(&mut d.follow, "Turn the view with the selected moon");
    // Before the first throw this only tells the run what to do then.
    let still = clock.can_want_solid();
    let back = clock.looking_back();
    let can = live && (!back || still);
    let mut solid = if can && !back {
        d.solid
    } else {
        clock.run.is_solid()
    };
    let hint = "On from the start. Particles that meet a moon's disc splash off it, up and sideways, \
                by a simple made-up rule: exploratory. Without it they go through the moon. A ring \
                whose moon nobody has moved is the same either way.";
    let text = "Solid moons: the ring splashes";
    let mut tick = ui.add_enabled(can, egui::Checkbox::new(&mut solid, text));
    if back {
        let text = "Not here. Go back to before the first throw, or to the end.";
        tick = tick.on_disabled_hover_text(text);
    }
    let drops = match back {
        true => "This drops what came after. ",
        false => "",
    };
    let changed = tick.on_hover_text(format!("{drops}{hint}")).changed();
    if changed {
        (d.solid, d.wants_solid) = (solid, solid);
    }
    let differs = d.solid != clock.run.is_solid();
    // In a run that looks back this drops what came after, so only when asked.
    act.solid |= still && differs && (changed || !back);
    if live && !still && differs {
        let how = if d.solid { "with" } else { "without" };
        let text = format!("Start a new run {how} solid moons");
        let text = RichText::new(text).color(Color32::BLACK).strong();
        let button = egui::Button::new(text).fill(WARN);
        let hint = "Or press R. This run goes on as it began, because a moon has been moved in it. \
                    Save it first to keep it.";
        if ui.add(button).on_hover_text(hint).clicked() {
            act.start = Some(clock.n);
        }
    }
    if solid {
        let text = "Slow motion when a thrown moon reaches the ring";
        ui.checkbox(&mut clock.slow.on, text);
        // Not at Saturn, whose ring is not equally dense everywhere.
        if clock.kind() == RingKind::Standard {
            spray_controls(ui, clock, act, live);
        }
    }
}

/// The optical depths on offer for a ring that stops the spray.
pub const DEPTHS: std::ops::RangeInclusive<f64> = 0.05..=MOST_DENSE;

/// Whether what splashes off a solid moon hits the ring, how dense that is, and
/// why it may pass through all the same.
fn spray_controls(ui: &mut egui::Ui, clock: &mut Clock, act: &mut Actions, live: bool) {
    let recorded = clock.sim().density();
    let mut on = if live { clock.spray.on } else { recorded > 0.0 };
    let hint = "Exploratory. What splashes off the moon can hit the ring on its way, and knocks on \
                what it hits. This rule is made up too: real ice would shatter and partly turn to \
                vapour. Spray that comes down later still passes through.";
    let tick = ui.add_enabled(
        live,
        egui::Checkbox::new(&mut on, "The ring stops the spray"),
    );
    if tick.on_hover_text(hint).changed() {
        clock.spray.on = on;
        act.spray = true;
    }
    if !on {
        return;
    }
    ui.label(RichText::new("How dense the ring is (optical depth)").color(DIM));
    let id = ui.scope_id().with("spray depth");
    let held: Option<f64> = ui.data(|d| d.get_temp(id));
    let now = if live { clock.spray.depth } else { recorded };
    let mut depth = held.unwrap_or(now);
    let slider = egui::Slider::new(&mut depth, DEPTHS).max_decimals(2);
    let hint =
        "About 0.1 as in Saturn's C ring, 0.5 as in the A ring, 1.5 as in much of the B ring.";
    let r = ui.add_enabled(live, slider).on_hover_text(hint);
    // Every value goes into the record, so it waits until the slider is let go.
    if r.dragged() {
        ui.data_mut(|d| d.insert_temp(id, depth));
    } else {
        ui.data_mut(|d| d.remove::<f64>(id));
        if live {
            clock.spray.depth = depth;
        }
    }
    if let Some((text, colour)) = spray_state(clock, live) {
        ui.label(RichText::new(text).color(colour).small());
    }
}

/// What becomes of the spray now, if that is not what the box says, or what it
/// costs.
fn spray_state(clock: &Clock, live: bool) -> Option<(String, Color32)> {
    let moons = clock.sim().moons();
    if moons.is_some_and(crate::spray::too_many) {
        let text = "With more than one moon over the ring, the spray passes through it.";
        return Some((text.into(), WARN));
    }
    let slowly = clock.slow.active().is_some();
    if live && clock.speed >= TOO_FAST && !slowly {
        let text = format!("From {TOO_FAST} periods / s up, the spray passes through the ring.");
        return Some((text, WARN));
    }
    let speed = clock.spray.held()?;
    let text = format!(
        "Time runs at {speed:.2} periods / s while the moon is in the ring, to keep the picture \
         smooth."
    );
    Some((text, ACCENT))
}

/// What is on screen with the panels closed: at the top left the name of the
/// place and what `more` adds, at the top right the button that opens them.
/// Whether that was clicked.
pub fn closed(ctx: &egui::Context, name: String, more: impl FnOnce(&mut egui::Ui)) -> bool {
    let area = |name: &str, side: egui::Align2, by: [f32; 2]| {
        egui::Area::new(egui::Id::unique(name)).anchor(side, by)
    };
    area("name", egui::Align2::LEFT_TOP, [18.0, 16.0]).show(ctx, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.label(RichText::new(name).color(ACCENT).size(15.0));
        more(ui);
    });
    let button = area("panels", egui::Align2::RIGHT_TOP, [-MARGIN, MARGIN]).show(ctx, |ui| {
        let button = egui::Button::new(RichText::new("Numbers").size(15.0));
        ui.add(button).on_hover_text("Or press H.").clicked()
    });
    button.inner
}

/// Say how far a seek is, over everything else.
pub fn loading_box(ctx: &egui::Context, text: &str) {
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("loading"));
    let painter = ctx.layer_painter(layer);
    let font = egui::FontId::proportional(20.0);
    let text = painter.layout_no_wrap(text.to_owned(), font, Color32::WHITE);
    let rect = egui::Rect::from_center_size(ctx.content_rect().center(), text.size());
    painter.rect(
        rect.expand2(egui::vec2(24.0, 16.0)),
        4.0,
        Color32::from_rgb(10, 12, 16),
        egui::Stroke::new(1.0, ACCENT),
        egui::StrokeKind::Outside,
    );
    painter.galley(rect.min, text, Color32::WHITE);
}

/// Say calmly, with its top at `top`, that the run goes on soon.
fn waiting(ctx: &egui::Context, top: f32) {
    let area = egui::Area::new(egui::Id::unique("waiting"))
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(egui::pos2(ctx.content_rect().center().x, top))
        .interactable(false);
    area.show(ctx, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        let back = egui::Frame::new()
            .fill(Color32::from_black_alpha(200))
            .corner_radius(4.0)
            .inner_margin(egui::Margin::symmetric(10, 4));
        let text = RichText::new(crate::kernels::WAITS).size(16.0);
        back.show(ui, |ui| ui.label(text.color(Color32::from_gray(200))));
    });
}

pub fn ui(ctx: &egui::Context, clock: &mut Clock, d: &mut Display, st: &Stats) -> Actions {
    let mut act = Actions::default();
    if d.show_hud
        && let Some(g) = d.guide.take()
    {
        // The panels take over from here.
        g.leave(clock);
        (d.follow, d.show_guides) = (false, true);
    }
    let tick = clock.run.tick();
    let seek = clock.seek.as_ref();
    let seek = seek.and_then(|s| s.progress(tick, s.started.elapsed().as_secs_f64()));
    let line = d.layout.moved;
    let line = line.map_or(ctx.content_rect().top(), |r| r.bottom());
    if let Some(loading) = &d.loading {
        act.cancel_loading = loading::show(ctx, loading, line + MARGIN);
    } else if d.waits {
        waiting(ctx, line + MARGIN);
    }
    if let Some(text) = &seek {
        loading_box(ctx, text);
    }
    // Outside every panel, and drawn even with the HUD hidden.
    let at_limit = clock.limit_reached.map(|limit| {
        let mode = clock.run.mode();
        (limit_notice(limit, mode), limit_message(limit, mode))
    });
    let shown = at_limit.as_ref();
    #[cfg(feature = "validation")]
    let shown = shown.filter(|_| !d.hide_limit_notice);
    // With the panels closed a few things stay ([`crate::frame::show`]).
    let quiet = !d.show_hud && (!d.bare || d.guide.is_some());
    if !d.show_hud && !quiet {
        d.layout.timeline = None;
    }
    let above = d.layout.timeline.map_or(0.0, |r| r.height() + MARGIN);
    d.layout.notice = shown.map(|(body, _)| limit_window(ctx, body, above));
    let mut warning = None;
    let moved = rule_to_tell(clock).map(|rule| {
        let several = clock.sim().moons().is_some();
        let (n, method) = (clock.sim().n, clock.sim().method_now().unwrap_or_default());
        let how = (method, clock.sim().pushed_from_outside());
        if quiet {
            warning = Some(plain_text(&clock.summary, rule, clock, how));
            return None;
        }
        let (mut said, why) = moved_text(&clock.summary, rule, n, several, how);
        let line = note_line(rule, &said);
        said.push_str(UNTESTED);
        if clock.moon_out_of_range() {
            said.push_str(OUT_OF_RANGE);
        }
        if d.color_mode != 0 && d.tint && clock.summary.marked_tracers > 0 {
            said.push_str(TINT_HIDDEN);
        }
        said.push_str(&solid_text(clock.sim()));
        let means = [said, why];
        // A picture without the panels is said about elsewhere.
        #[cfg(feature = "validation")]
        if d.hide_limit_notice && !d.show_hud {
            return None;
        }
        Some(moved_line(ctx, d.layout, d.show_hud, &line, &means))
    });
    d.layout.moved = moved.flatten();
    if !d.show_hud {
        if quiet {
            crate::frame::show(ctx, clock, d, &mut act, warning);
        }
        return act;
    }
    let numbers = viewer_numbers(clock, st);
    let hv = hovers(&numbers);
    let sim = clock.sim();
    let sum = &clock.summary;
    let moved = sim.moon_moved();
    let guides_note = moved_guides_note(clock.moved_orbit(), clock.moon_mass() / RING_PLANET_MASS);
    let screen = ctx.content_rect();
    let floor = d.layout.floor(screen);
    let left_floor = d.layout.inspection.map_or(floor, |r| r.top()).min(floor);
    let right_floor = d.layout.comparison.map_or(floor, |r| r.top()).min(floor);

    let setup = is_qualified_setup(clock.seed, sim.n, clock.kernel.is_none(), &d.adapter);
    let (acc, less) = match sim.moons() {
        Some(_) if sim.splashes() => ("exploratory: solid moons, no accuracy claim", true),
        Some(_) => ("exploratory: chosen moons, no accuracy claim", true),
        None => accuracy_text(setup, clock.run.tick(), sim.edits.len(), moved),
    };
    let acc = mono(acc);
    let acc = if less { acc.color(WARN) } else { acc };
    // The limit has its own notification, not a row here.
    let error = clock
        .error
        .as_ref()
        .filter(|e| at_limit.as_ref().is_none_or(|(_, message)| message != *e));

    let at_saturn = clock.kind() == RingKind::Saturn;
    let title = match at_saturn {
        true => "SATURN'S RING",
        false => "COSMOS ENGINE  ·  RING",
    };
    d.layout.telemetry = egui::Window::new(RichText::new(title).color(ACCENT).strong())
        // It would stay as wide as all the details are.
        .id(egui::Id::unique(("telemetry", d.details)))
    .anchor(egui::Align2::LEFT_TOP, [MARGIN, MARGIN])
    .resizable(false)
    .collapsible(true)
    .title_bar(true)
    .show(ctx, |ui| {
        egui::ScrollArea::vertical()
            .max_height((left_floor - screen.top() - 2.0 * MARGIN - CHROME).max(80.0))
            .show(ui, |ui| {
                if let Some(text) = &clock.may_differ {
                    ui.scope(|ui| {
                        ui.set_max_width(285.0);
                        ui.add(egui::Label::new(RichText::new(text).color(WARN)).wrap());
                    });
                }
                if !d.details {
                    // Small enough to leave the planet in view.
                    ui.set_max_width(285.0);
                    let body = egui::TextStyle::Body;
                    let count = count_text(sim.n);
                    ui.label(format!("{:.0} fps  ·  {count} particles", st.fps));
                    ui.label(RichText::new("Accuracy").color(DIM).small());
                    ui.add(egui::Label::new(acc.text_style(body.clone())).wrap())
                        .on_hover_text(accuracy_scope());
                    let bad = sum.newton_failures + sum.non_finite_tracers;
                    let failed = (bad > 0).then(|| format!("{} particles failed", grouped(bad)));
                    for text in failed.iter().chain(error) {
                        let text = RichText::new(text.as_str()).color(BAD).text_style(body.clone());
                        ui.add(egui::Label::new(text).wrap());
                    }
                    if ui.small_button("More details").clicked() {
                        d.details = true;
                    }
                    return;
                }
                if ui.small_button("Fewer details").clicked() {
                    d.details = false;
                }
                egui::Grid::new("telemetry")
            .num_columns(2)
            .spacing([18.0, 4.0])
            .show(ui, |ui| {
                row(&hv, ui, "Frame rate", mono(format!("{:>6.1} fps", st.fps)));
                row(
                    &hv,
                    ui,
                    "Frame time",
                    mono(format!(
                        "{:.2} ms  p95 {:.2}  p99 {:.2}",
                        st.frame_ms_mean, st.frame_ms_p95, st.frame_ms_p99
                    )),
                );
                let phys = st
                    .physics_ms_per_step
                    .map(|m| {
                        if sim.is_compact() {
                            let steps = clock.steps_last_frame;
                            return format!("{m:.3} ms/step with drawing  ({steps} steps this frame)");
                        }
                        format!(
                            "{:.3} ms/step  ({:.3} ns/tracer-step, {} steps this frame)",
                            m,
                            m * 1e6 / sim.n as f64,
                            clock.steps_last_frame
                        )
                    })
                    .unwrap_or_else(|| "–".into());
                row(&hv, ui, "GPU physics", mono(phys));
                row(
                    &hv,
                    ui,
                    "GPU render",
                    mono(
                        st.render_ms
                            .map(|m| format!("{m:.3} ms"))
                            .unwrap_or("–".into()),
                    ),
                );
                row(
                    &hv,
                    ui,
                    "Surface",
                    mono(format!(
                        "{}×{}  {}",
                        st.surface.0, st.surface.1, st.present_mode
                    )),
                );
                ui.separator();
                ui.end_row();
                row(
                    &hv,
                    ui,
                    "Tracers",
                    mono(format!("{}  GPU-resident", grouped(sim.n as u64))),
                );
                row(
                    &hv,
                    ui,
                    "Integrator",
                    mono(format!(
                        "Wisdom–Holman, polar f32, {STEPS_PER_INNER_ORBIT:.0} steps/inner orbit"
                    )),
                );
                row(
                    &hv,
                    ui,
                    "Step",
                    mono(format!("{}  (Δt {:.5})", grouped(sim.step), sim.dt)),
                );
                row(
                    &hv,
                    ui,
                    "Simulated",
                    mono(format!("{:.3} starting-moon periods", clock.moon_periods_elapsed())),
                );
                row(&hv, ui, "Accuracy", acc);
                let speed = if clock.paused {
                    RichText::new("paused").monospace().color(DIM)
                } else if clock.limited {
                    mono(format!(
                        "{:.2} / {:.2} periods/s  physics-limited",
                        st.actual_speed, clock.speed
                    ))
                    .color(WARN)
                } else {
                    mono(format!("{:.2} periods/s", st.actual_speed))
                };
                row(&hv, ui, "Speed", speed);
                row(
                    &hv,
                    ui,
                    "Moon",
                    mono(match sim.moons() {
                        Some(m) => format!(
                            "{} of at most {MAX_MOONS}   {}",
                            m.list.len(),
                            changes(sim.edits.iter().map(|e| e.moved_to))
                        ),
                        None => format!(
                            "m/M = {:.2e}   {}   {}",
                            sim.moon_gm() / RING_PLANET_MASS,
                            orbit_text(sim.two_body.orbit.a, sim.two_body.orbit.e),
                            changes(sim.edits.iter().map(|e| e.moved_to))
                        ),
                    }),
                );
                ui.separator();
                ui.end_row();
                let (enc, flagged) = closest_approach(
                    sum,
                    sim.moon_gm(),
                    sim.edits.len(),
                    sim.hill_distance(),
                );
                let enc = if flagged {
                    mono(enc).color(WARN)
                } else {
                    mono(enc)
                };
                row(&hv, ui, "Encounters", enc);
                let bad = sum.newton_failures + sum.non_finite_tracers;
                let num = mono(format!(
                    "{} {}, {} non-finite  (max {} iter)",
                    sum.newton_failures,
                    // A large ring counts tracers, not solves.
                    if sim.is_compact() { "failed tracers" } else { "Newton failures" },
                    sum.non_finite_tracers,
                    sum.newton_max
                ));
                row(
                    &hv,
                    ui,
                    "Numerics",
                    if bad > 0 { num.color(BAD) } else { num },
                );
                ui.separator();
                ui.end_row();
                let (line, color) = run_line(clock);
                row(&hv, ui, "Run", mono(line).color(color));
                if let Some(e) = error {
                    row(&hv, ui, "", mono(e.clone()).color(BAD));
                }
            });
            });
    })
    .map(|r| r.response.rect);

    let mut open = true;
    let controls = egui::Window::new(RichText::new("CONTROLS").color(ACCENT).strong());
    // It would cover the ring just when that turns from paint to particles.
    let controls = match at_saturn {
        true => controls
            .id(egui::Id::unique("controls at Saturn"))
            .default_open(false),
        false => controls,
    };
    d.layout.controls = controls
        .anchor(egui::Align2::RIGHT_TOP, [-MARGIN, MARGIN])
        .resizable(false)
        .collapsible(true)
        .open(&mut open)
        .default_width(270.0)
        // As tall as the contents, up to the scroll area's limit.
        .default_height(2000.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height((right_floor - screen.top() - 2.0 * MARGIN - CHROME).max(80.0))
                .show(ui, |ui| {
            ui.horizontal(|ui| {
                let label = if clock.paused { "Resume" } else { "Pause" };
                if ui.button(label).clicked() {
                    clock.toggle_pause();
                }
                if ui.button("Reset simulation").clicked() {
                    act.start = Some(clock.n);
                }
                if ui.button("Reset view").clicked() {
                    act.reset_camera = true;
                }
            });
            count_list(ui, clock.n, d, &mut act);
            preset_list(ui, clock.preset, &mut act);
            act.open_patch = !at_saturn && ui
                .button("Ring patch: see particles up close")
                .on_hover_text("A small square of ring where particles collide and attract each other. This ring waits meanwhile.")
                .clicked();
            ui.add_space(4.0);
            ui.label(RichText::new("Simulation speed (starting-moon periods / s)").color(DIM));
            // It rounds what it is given, and only a hand on it may change the speed.
            let mut speed = clock.speed;
            let slider = egui::Slider::new(&mut speed, 0.01..=300.0)
                .logarithmic(true)
                .max_decimals(3);
            if ui.add(slider).changed() && (speed - clock.speed).abs() > 0.00051 {
                clock.speed = speed;
            }
            if let Some(slow) = clock.slow.active() {
                let slow = slow.min(clock.speed);
                let text = format!("Slow motion: {slow} periods / s until the moon has passed.");
                ui.label(RichText::new(text).color(ACCENT).small());
            }
            ui.add_space(6.0);
            moon_controls(ui, clock, d, &mut act);
            ui.add_space(6.0);
            // A journey is opened among the planets, where the whole of it is.
            let title = match at_saturn {
                true => "Journey file: the planets and this ring",
                false => "Run file (record and replay)",
            };
            ui.label(RichText::new(title).color(DIM));
            ui.add(egui::TextEdit::singleline(&mut d.run_path).desired_width(250.0));
            ui.horizontal(|ui| {
                let can_save = !matches!(clock.run.mode(), Mode::Unrecorded(_));
                if ui.add_enabled(can_save, egui::Button::new("Save")).clicked() {
                    act.save_run = true;
                }
                if at_saturn {
                    return;
                }
                if ui.button("Open and replay").clicked() {
                    act.open_run = true;
                }
                if ui
                    .add_enabled(clock.is_playback(), egui::Button::new("Restart replay"))
                    .clicked()
                {
                    act.restart_replay = true;
                }
            });
            if let Some((ok, msg)) = &d.file_status {
                ui.label(
                    RichText::new(msg.as_str())
                        .color(if *ok { ACCENT } else { BAD })
                        .small(),
                );
            }
            let text = match at_saturn {
                true => "Open it in the asteroid belt. Reset starts a new recorded run.",
                false => "Reset starts a new recorded run. A bad file leaves the running one untouched.",
            };
            ui.label(
                RichText::new(text)
                    .color(DIM)
                    .small(),
            );
            ui.add_space(6.0);
            ui.label(RichText::new("Display").color(DIM));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut d.color_mode, 0, "Density");
                ui.selectable_value(&mut d.color_mode, 1, "Radial velocity");
            });
            if d.color_mode == 0 {
                if !at_saturn {
                    ui.horizontal(|ui| {
                        for theme in Theme::ALL {
                            ui.selectable_value(&mut d.theme, theme, theme.name());
                        }
                    });
                }
                ui.checkbox(&mut d.tint, "Tint tracers that passed close to a moon");
                if clock.summary.marked_tracers > 0 && d.tint {
                    let c = d.theme.mark();
                    let c = c / c.max_element();
                    ui.label(
                        RichText::new("This colour: passed close to a moon")
                            .color(egui::Rgba::from_rgb(c.x, c.y, c.z))
                            .small(),
                    );
                }
                let text = match at_saturn {
                    true => "Each particle stands for thousands of square kilometres of ice, and light goes by how much of it there is. Colour and brightness go by distance from Saturn, as Voyager and Hubble saw them. How moons go on after a collision is worked out; the debris is drawn, though it flies on true paths.",
                    false => "Brightness shows how many tracers there are. Those that splashed off a solid moon shine brighter, as broken ice would. Colours and shadows are decoration. How moons go on after a collision is worked out; the debris is drawn, though it flies on true paths.",
                };
                ui.label(RichText::new(text).color(DIM).small());
            }
            ui.label(
                RichText::new("Star positions and colours are from a catalogue; faint stars are brightened.")
                    .color(DIM)
                    .small(),
            );
            if d.color_mode == 1 {
                ui.add(
                    egui::Slider::new(&mut d.color_gain, 100.0..=200000.0)
                        .logarithmic(true)
                        .text("gain"),
                );
                ui.label(
                    RichText::new("v_r / |v|: blue inward, amber outward, measured from the simulation.")
                        .color(DIM)
                        .small(),
                );
            }
            ui.add(egui::Slider::new(&mut d.intensity, 0.005..=0.5).logarithmic(true).text("brightness"));
            ui.add_enabled(
                !clock.sim().is_compact(),
                egui::Slider::new(&mut d.sprite_px, 0.75..=4.0).text("sprite px"),
            )
            .on_disabled_hover_text(
                "Above 1 million tracers each one lights its nearest pixels instead of being a sprite.",
            );
            ui.add(egui::Slider::new(&mut d.exposure, 0.2..=6.0).logarithmic(true).text("exposure"));
            ui.checkbox(&mut d.show_orbit, "Moon orbits and numbers");
            ui.checkbox(&mut d.flash, "Flash and debris when moons collide");
            ui.add_enabled(
                guides_note.is_none(),
                egui::Checkbox::new(&mut d.show_guides, "Resonance guides"),
            );
            if let Some(note) = guides_note {
                ui.label(RichText::new(note).color(DIM).small());
            }
            ui.add_enabled(
                d.show_guides && !moved,
                egui::Checkbox::new(&mut d.show_aliases, "Timestep aliases (integrator artefacts)"),
            )
            .on_disabled_hover_text(
                "Needs the resonance guides. Hidden once the moon has been moved: they are only worked out for its starting orbit.",
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Drag: orbit view · Drag a moon: new orbit, to the bottom: put away, Esc cancels\nRight/middle drag: pan · Wheel: zoom\nSpace pause · Left/Right arrow back/ahead 5 s · Ctrl + Z undo, Ctrl + Y again · R reset · C view\nUp/Down or ] [ speed · M colour · H HUD\nA add a moon · T tint · F turn with the moon · V save a clip\nThe planet's bands, the sunlight, the haze and collision effects are decoration. The untouched ring is even: its bands are the brightness and colour of Saturn's ice (Voyager, Hubble), not its density. The planet and moons pull as points, and merge when their discs touch. Star data: Bright Star Catalogue, 5th Revised Ed. (Hoffleit & Warren 1991), via VizieR, CDS Strasbourg. T_moon = {:.4}",
                    moon_period()
                ))
                .color(DIM)
                .small(),
            );
        });
        })
        .map(|r| r.response.rect);
    d.show_hud = open;
    d.layout.timeline = match clock.is_playback() {
        true => transport(ctx, clock, d, &mut act),
        false => crate::rewind::bar(ctx, clock, d, &mut act),
    };
    d.layout.comparison = comparison(ctx, clock, d.layout, &mut act);
    d.layout.inspection = inspection(ctx, clock, d, &numbers, &mut act);
    act
}

/// Solid fill of the limit notification. No other part of the HUD uses it
/// (the EXP-050 visibility check looks for it).
const NOTICE_FILL: Color32 = Color32::from_rgb(64, 46, 12);
/// Widest the notification's text gets, in points.
const NOTICE_WIDTH: f32 = 620.0;

/// The simulation-limit notification (EXP-050 addendum 1): its own
/// foreground layer at the bottom centre, wrapped, never scrolled and never
/// under a panel, `above` the bottom of the screen by the timeline's height.
/// Returns where it is, so the bottom panels stay above it.
fn limit_window(ctx: &egui::Context, body: &str, above: f32) -> egui::Rect {
    const PAD: f32 = 14.0;
    let width = NOTICE_WIDTH.min(ctx.content_rect().width() - 2.0 * (MARGIN + PAD));
    egui::Area::new(egui::Id::unique("limit-notice"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -MARGIN - above])
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(NOTICE_FILL)
                .stroke(egui::Stroke::new(1.5, WARN))
                .corner_radius(4)
                .inner_margin(PAD)
                .show(ui, |ui| {
                    ui.set_max_width(width);
                    ui.label(
                        RichText::new("Simulation limit reached")
                            .color(WARN)
                            .size(18.0)
                            .strong(),
                    );
                    ui.add(egui::Label::new(RichText::new(body).color(Color32::WHITE)).wrap());
                });
        })
        .response
        .rect
}

/// Bottom-anchored window placement above the timeline: (offset y, max
/// height, width) for a window that may take `share` of the free height.
fn above_timeline(ctx: &egui::Context, layout: Layout, share: f32, width: f32) -> (f32, f32, f32) {
    let screen = ctx.content_rect();
    let floor = layout.floor(screen);
    let offset = -(screen.bottom() - floor + 10.0);
    let free = floor - 10.0 - screen.top() - MARGIN;
    // Leave the top windows room for their title bar and two rows.
    let top_min = CHROME + 70.0 + MARGIN;
    let max_h = ((free * share).min(free - top_min) - CHROME).max(60.0);
    // Two bottom windows side by side never overlap.
    let w = width.min((screen.width() - 3.0 * MARGIN) / 2.0).max(260.0);
    (offset, max_h, w)
}

fn status_color(s: Status) -> Color32 {
    match s {
        Status::Pass => Color32::from_rgb(120, 200, 140),
        Status::Fail => BAD,
        Status::Unknown => DIM,
        Status::Exploratory => WARN,
    }
}

/// The measurement panel (package F): run identity, hardware, every
/// labelled number with its status, the model's limits, and JSON export.
fn inspection(
    ctx: &egui::Context,
    clock: &Clock,
    d: &mut Display,
    numbers: &[Number],
    act: &mut Actions,
) -> Option<egui::Rect> {
    let (dy, max_h, w) = above_timeline(ctx, d.layout, 0.62, 520.0);
    egui::Window::new(RichText::new("INSPECTION").color(ACCENT).strong())
        .anchor(egui::Align2::LEFT_BOTTOM, [MARGIN, dy])
        .resizable(false)
        .collapsible(true)
        .default_open(d.inspect)
        .min_width(w)
        .max_width(w)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height(max_h)
                .show(ui, |ui| {
            let replay = clock.run.player().map(|p| p.replay());
            egui::Grid::new("inspection-run")
                .num_columns(2)
                .spacing([14.0, 3.0])
                .show(ui, |ui| {
                    let kv = |ui: &mut egui::Ui, k: &str, v: String| {
                        ui.label(RichText::new(k).color(DIM));
                        ui.label(mono(v).small());
                        ui.end_row();
                    };
                    kv(ui, "Seed", clock.seed.to_string());
                    kv(ui, "Tracers", grouped(clock.n as u64));
                    kv(
                        ui,
                        "Kernel",
                        match clock.kernel {
                            None => format!("wh_polar (frozen), Δt {:.6e}, 16 steps per inner orbit", clock.dt()),
                            Some(k) => format!("candidate {k:?} (unrecorded)"),
                        },
                    );
                    kv(ui, "This machine", d.adapter.clone());
                    if let Some(r) = replay {
                        let h = r.header();
                        kv(ui, "Run file", clock.source.as_ref().map(|p| p.display().to_string()).unwrap_or_default());
                        kv(ui, "Fixture", format!("ring generator {}, hash {:#018x}", h.generator_version, h.initial_hash));
                        kv(ui, "Recorded by", format!("{} · {} · {}", r.receipt().revision, r.receipt().backend, r.receipt().driver));
                        let tl = clock.timeline.as_ref();
                        let edits = tl
                            .map(|t| {
                                t.markers
                                    .iter()
                                    .map(|m| format!("E{} @ {}: {}", m.epoch, grouped(m.tick), marker_text(m)))
                                    .collect::<Vec<_>>()
                                    .join("; ")
                            })
                            .unwrap_or_default();
                        kv(ui, "Edits", if edits.is_empty() { "none".into() } else { edits });
                    } else {
                        kv(ui, "Run", "live run (open a saved file for the full report)".into());
                    }
                });
            ui.separator();
            egui::Grid::new("inspection-numbers")
                .num_columns(3)
                .spacing([14.0, 3.0])
                .show(ui, |ui| {
                    for n in numbers {
                        ui.label(RichText::new(n.name).color(DIM));
                        ui.label(mono(format!("{} {}", n.value.show(), n.unit)).small())
                            .on_hover_text(n.label.text());
                        ui.label(
                            RichText::new(n.label.status.word())
                                .color(status_color(n.label.status))
                                .small(),
                        )
                        .on_hover_text(n.label.text());
                        ui.end_row();
                    }
                });
            ui.label(
                RichText::new("Hover a value for its observable, sample, duration, control and comparator. Diagnostics cover this GPU ring since tick 0.")
                    .color(DIM)
                    .small(),
            );
            ui.collapsing("Model limits", |ui| {
                let sim = clock.sim();
                let method = sim.method_now().unwrap_or_default();
                let more = report::move_limits(sim.close_rule(), method);
                let several: &[&str] = match clock.sim().moons() {
                    Some(_) => report::SEVERAL_LIMITS,
                    None => &[],
                };
                let solid: &[&str] = match clock.sim().splashes() {
                    true => report::SOLID_LIMITS,
                    false => &[],
                };
                let dense: &[&str] = match clock.sim().density() > 0.0 {
                    true => report::DENSE_LIMITS,
                    false => &[],
                };
                let all = report::MODEL_LIMITS.iter().chain(more).chain(several);
                let mut all: Vec<_> = all.chain(solid).chain(dense).copied().collect();
                if sim.pushed_from_outside() {
                    all = report::from_outside(all);
                }
                for l in all {
                    ui.label(RichText::new(format!("• {l}")).color(DIM).small());
                }
            });
            ui.horizontal(|ui| {
                let can = clock.run.player().is_some() || matches!(clock.run.mode(), Mode::Recording);
                if ui
                    .add_enabled(can, egui::Button::new("Export report"))
                    .on_hover_text("Write every number above, the comparison profiles (if open) and the model limits as JSON beside the run file")
                    .clicked()
                {
                    act.export_report = true;
                }
                ui.label(RichText::new(format!("{}.report.json", d.run_path.trim())).color(DIM).small());
            });
        });
        })
        .map(|r| r.response.rect)
}

const CONTROL: Color32 = Color32::from_rgb(225, 225, 225);
const UNEDITED: Color32 = Color32::from_rgb(120, 190, 140);
/// Lane threshold used for highlighting (the ring-lanes protocol's z).
const LANE_Z: f64 = lanes::LANE_Z;
/// Below this many control tracers in a bin the Poisson z is unreliable.
const MIN_POISSON_COUNT: u64 = 20;

/// Primary and control radial profiles on shared axes at the current tick,
/// with the deficit below (package E). Every number is labelled with its
/// observable, sample, tick, control, comparator and status.
fn comparison(
    ctx: &egui::Context,
    clock: &mut Clock,
    layout: Layout,
    act: &mut Actions,
) -> Option<egui::Rect> {
    if !clock.is_playback() {
        return None;
    }
    let (dy, max_h, w) = above_timeline(ctx, layout, 0.62, 560.0);
    egui::Window::new(RichText::new("COMPARISON").color(ACCENT).strong())
        .anchor(egui::Align2::RIGHT_BOTTOM, [-MARGIN, dy])
        .resizable(false)
        .collapsible(true)
        .default_open(clock.compare.is_some())
        .min_width(w)
        .max_width(w)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height(max_h)
                .show(ui, |ui| {
            let Some(c) = clock.compare.as_ref() else {
                ui.label(
                    RichText::new(
                        "Replays the derived twins of this run in lockstep: the no-moon control \
                         (the same fixture with the moon's mass set to 0 at tick 0 and the same \
                         recorded batches) and optionally the unedited twin (the same batches, \
                         every edit removed). Each twin is a second GPU ring.",
                    )
                    .color(DIM)
                    .small(),
                );
                if clock.n > cosmos_gpu::ring_session::LARGE_RING {
                    ui.label("Limited to 1 million tracers.");
                    return;
                }
                ui.horizontal(|ui| {
                    if ui.button("Compare with the no-moon control").clicked() {
                        act.open_compare = Some(false);
                    }
                    if ui.button("+ unedited twin").clicked() {
                        act.open_compare = Some(true);
                    }
                });
                return;
            };
            ui.horizontal(|ui| {
                if ui.button("Close comparison").clicked() {
                    act.close_compare = true;
                }
                ui.label(
                    RichText::new(format!(
                        "{} in lockstep  ·  primary tick {}",
                        if c.unedited.is_some() { "control and unedited twin" } else { "control" },
                        grouped(clock.run.tick())
                    ))
                    .color(DIM),
                );
            });
            if let Some(e) = &c.error {
                ui.label(mono(e.clone()).color(BAD));
                return;
            }
            let Some(sm) = &c.samples else {
                ui.label(mono("measuring…").color(DIM));
                return;
            };
            let prim = &sm.primary.hist;
            let ctrl = &sm.control.hist;
            let (dvec, zvec) = lanes::deficit(&prim.bins, &ctrl.bins);
            let n = lanes::BINS;

            // Profiles on shared axes.
            let ymax = prim
                .bins
                .iter()
                .chain(&ctrl.bins)
                .chain(sm.unedited.iter().flat_map(|u| u.hist.bins.iter()))
                .copied()
                .max()
                .unwrap_or(1)
                .max(1) as f32;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 150.0), egui::Sense::hover());
            let plot = rect.shrink2(egui::vec2(4.0, 6.0));
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 2.0, Color32::from_rgb(16, 18, 23));
            let bx = |i: usize| plot.left() + plot.width() * (i as f32 + 0.5) / n as f32;
            let line = |bins: &[u64], color: Color32| {
                let pts: Vec<egui::Pos2> = bins
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| egui::pos2(bx(i), plot.bottom() - plot.height() * v as f32 / ymax))
                    .collect();
                p.add(egui::Shape::line(pts, egui::Stroke::new(1.2, color)));
            };
            if let Some(u) = &sm.unedited {
                line(&u.hist.bins, UNEDITED);
            }
            line(&prim.bins, ACCENT);
            line(&ctrl.bins, CONTROL);
            let font = egui::FontId::monospace(SMALLEST);
            p.text(plot.left_top(), egui::Align2::LEFT_TOP, format!("{}", ymax as u64), font.clone(), DIM);
            p.text(
                plot.right_top(),
                egui::Align2::RIGHT_TOP,
                "counts per bin: primary, control, unedited",
                font.clone(),
                DIM,
            );

            // Deficit below.
            let (drect, dresp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 90.0), egui::Sense::hover());
            let dp = ui.painter_at(drect);
            dp.rect_filled(drect, 2.0, Color32::from_rgb(16, 18, 23));
            let dplot = drect.shrink2(egui::vec2(4.0, 6.0));
            let dy = |v: f64| dplot.center().y - dplot.height() * 0.5 * v.clamp(-1.0, 1.0) as f32;
            dp.line_segment(
                [egui::pos2(dplot.left(), dy(0.0)), egui::pos2(dplot.right(), dy(0.0))],
                egui::Stroke::new(1.0, DIM),
            );
            let w = (dplot.width() / n as f32).max(1.0);
            for i in 0..n {
                if ctrl.bins[i] == 0 || prim.bins[i] == 0 {
                    continue;
                }
                let x = dplot.left() + dplot.width() * (i as f32 + 0.5) / n as f32;
                let lane = zvec[i] < LANE_Z && (lanes::EDGE_GUARD..n - lanes::EDGE_GUARD).contains(&i);
                let col = if lane { WARN } else { ACCENT };
                dp.line_segment(
                    [egui::pos2(x, dy(0.0)), egui::pos2(x, dy(dvec[i]))],
                    egui::Stroke::new(w, col),
                );
            }
            dp.text(dplot.left_top(), egui::Align2::LEFT_TOP, "+1", font.clone(), DIM);
            dp.text(dplot.left_bottom(), egui::Align2::LEFT_BOTTOM, "−1", font.clone(), DIM);
            dp.text(
                dplot.right_top(),
                egui::Align2::RIGHT_TOP,
                format!("deficit D = primary/control − 1  (amber: z < {LANE_Z})"),
                font.clone(),
                DIM,
            );
            let r0 = format!("{:.2}", lanes::R_MIN);
            let r1 = format!("{:.2}", lanes::R_MAX);
            dp.text(dplot.left_bottom() + egui::vec2(24.0, 0.0), egui::Align2::LEFT_BOTTOM, r0, font.clone(), DIM);
            dp.text(dplot.right_bottom(), egui::Align2::RIGHT_BOTTOM, r1, font.clone(), DIM);

            // Hover read-out.
            for (r, rp) in [(plot, &resp), (dplot, &dresp)] {
                if let Some(pos) = rp.hover_pos() {
                    let i = (((pos.x - r.left()) / r.width()) * n as f32).clamp(0.0, n as f32 - 1.0) as usize;
                    let u = sm
                        .unedited
                        .as_ref()
                        .map(|u| format!(", unedited {}", u.hist.bins[i]))
                        .unwrap_or_default();
                    rp.clone().on_hover_text(format!(
                        "bin {i}, r {:.4} (length units)\nprimary {}, control {}{u}\nD {:+.3}, z {:.2}  [exploratory]",
                        lanes::bin_center(i),
                        prim.bins[i],
                        ctrl.bins[i],
                        dvec[i],
                        zvec[i]
                    ));
                }
            }

            // Labelled summary.
            let guard = lanes::EDGE_GUARD..n - lanes::EDGE_GUARD;
            let (zmin, imin) = guard
                .clone()
                .map(|i| (zvec[i], i))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or((0.0, 0));
            let lane_bins = guard.clone().filter(|&i| zvec[i] < LANE_Z).count();
            let min_ctrl = guard.clone().map(|i| ctrl.bins[i]).min().unwrap_or(0);
            let h = clock.run.player().expect("playback").replay().header();
            let epoch = clock.timeline.as_ref().map(|t| t.epoch_at(sm.tick)).unwrap_or(0);
            ui.label(
                mono(format!(
                    "deepest bin D {:+.3} at r {:.4} (z {:.2}); {} bin(s) with z < {}  [exploratory]",
                    dvec[imin],
                    lanes::bin_center(imin),
                    zmin,
                    lane_bins,
                    LANE_Z
                ))
                .color(WARN),
            );
            let mut caveats = Vec::new();
            if clock.timeline.as_ref().is_some_and(|t| t.moved_at(sm.tick)) {
                let caveat = match clock.sim().close_rule() {
                    Some(CloseRule::Remove) => {
                        "the moon was moved: tracers removed near it are missing from the primary \
                         (counted below as non-finite), so a deficit there shows the removal rule, \
                         not a predicted gap"
                    }
                    _ if clock.sim().steps_about_moons() && clock.sim().pushed_from_outside() => {
                        "a moon was pushed from outside radius 1: how right the densities are \
                         after that was only tried for one mass; lost tracers are counted below \
                         as non-finite"
                    }
                    _ if clock.sim().steps_about_moons() => {
                        "the moon was moved: a finer method gave densities up to about 10% \
                         different in a bin; lost tracers are counted below as non-finite"
                    }
                    _ if clock.sim().splashes() => {
                        "the moon is solid: what splashed off it is where a simple made-up rule \
                         sent it; lost tracers are counted below as non-finite"
                    }
                    _ => {
                        "the moon was moved in this older run: it throws out tracers that really \
                         stay, and a finer method gave densities up to 40% different in a bin; \
                         lost tracers are counted below as non-finite"
                    }
                };
                caveats.push(caveat.to_string());
            }
            if min_ctrl < MIN_POISSON_COUNT {
                caveats.push(format!(
                    "Poisson z unreliable: a control bin holds {min_ctrl} tracers (< {MIN_POISSON_COUNT})"
                ));
            }
            let out = prim.out_of_range() + ctrl.out_of_range();
            if out > 0 {
                caveats.push(format!(
                    "out of range: primary {} below / {} above / {} non-finite, control {} / {} / {}",
                    prim.below, prim.above, prim.non_finite, ctrl.below, ctrl.above, ctrl.non_finite
                ));
            }
            for cv in caveats {
                ui.label(mono(cv).color(DIM).small());
            }
            ui.label(
                RichText::new(format!(
                    "observable: radial counts, 300 bins of 0.001 over [0.55, 0.85), f32 polar radius, GPU integer histogram\n\
                     sample: seed {}, all {} tracers, matched labels  ·  tick {} (epoch {epoch}{})\n\
                     control: no-moon twin derived from the record, same batches  ·  comparator: primary/control − 1 per bin, Poisson z\n\
                     status: exploratory — no protocol covers lane depth after an edit; pass/fail unknown",
                    h.seed,
                    grouped(h.tracers),
                    grouped(sm.tick),
                    if epoch > 0 { ", edited" } else { "" }
                ))
                .color(DIM)
                .small(),
            );
        });
        })
        .map(|r| r.response.rect)
}

/// Speed presets on the transport bar, in starting-moon periods per second.
const SPEED_PRESETS: [f64; 5] = [0.1, 0.5, 2.0, 10.0, 100.0];

/// x position of `tick` on a track spanning `rect`.
fn tick_x(rect: egui::Rect, tick: u64, end: u64) -> f32 {
    let f = if end == 0 {
        0.0
    } else {
        tick as f64 / end as f64
    };
    rect.left() + rect.width() * f as f32
}

/// The timeline and transport bar of a replay (package B): recorded
/// boundaries, edit markers with their epochs, the playhead, the terminal
/// tick, scrub-to-seek and marker navigation. Shown during playback only.
fn transport(
    ctx: &egui::Context,
    clock: &mut Clock,
    d: &mut Display,
    act: &mut Actions,
) -> Option<egui::Rect> {
    let tl = clock.timeline.clone()?;
    let width = (ctx.content_rect().width() - 40.0).max(400.0);
    egui::Window::new(RichText::new("TIMELINE").color(ACCENT).strong())
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -14.0])
        .resizable(false)
        .collapsible(true)
        .min_width(width)
        .max_width(width)
        .show(ctx, |ui| {
            let tick = clock.run.tick();
            let end = tl.final_tick;
            let seeking = clock.seek;
            ui.horizontal(|ui| {
                ui.add_enabled_ui(true, |ui| {
                    if ui.button("|< Start").on_hover_text("Seek to tick 0").clicked() {
                        act.seek = Some(0);
                    }
                    let prev = tl.prev_edit(tick);
                    if ui
                        .add_enabled(prev.is_some(), egui::Button::new("< Edit"))
                        .on_hover_text("Seek to the previous edit")
                        .clicked()
                    {
                        act.seek = prev;
                    }
                    let label = if clock.paused { "Play" } else { "Pause" };
                    if ui.button(label).clicked() {
                        clock.toggle_pause();
                    }
                    let next = tl.next_edit(tick);
                    if ui
                        .add_enabled(next.is_some(), egui::Button::new("Edit >"))
                        .on_hover_text("Seek to the next edit")
                        .clicked()
                    {
                        act.seek = next;
                    }
                    if ui.button("End >|").on_hover_text("Seek to the final tick").clicked() {
                        act.seek = Some(end);
                    }
                });
                ui.separator();
                ui.label(RichText::new("speed").color(DIM));
                for v in SPEED_PRESETS {
                    let on = (clock.speed - v).abs() < 1e-9;
                    if ui.selectable_label(on, format!("{v}")).clicked() {
                        clock.speed = v;
                    }
                }
                ui.label(RichText::new("periods/s").color(DIM));
                ui.separator();
                ui.label(RichText::new("go to tick").color(DIM));
                ui.add(
                    egui::DragValue::new(&mut d.goto_tick)
                        .range(0..=end)
                        .speed(1.0),
                );
                if ui.button("Go").clicked() {
                    act.seek = Some(d.goto_tick);
                }
                ui.separator();
                crate::clip::button(ui, clock, act);
            });

            // Track.
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 50.0), egui::Sense::click_and_drag());
            let track = rect.shrink2(egui::vec2(8.0, 0.0));
            let p = ui.painter_at(rect);
            let mid = track.top() + 30.0;
            p.line_segment(
                [egui::pos2(track.left(), mid), egui::pos2(track.right(), mid)],
                egui::Stroke::new(2.0, Color32::from_rgb(52, 58, 70)),
            );
            // Recorded boundaries, when they are sparse enough to see.
            if tl.boundaries.len() as f32 <= track.width() / 3.0 {
                for &b in &tl.boundaries {
                    let x = tick_x(track, b, end);
                    p.line_segment(
                        [egui::pos2(x, mid - 3.0), egui::pos2(x, mid + 3.0)],
                        egui::Stroke::new(1.0, DIM),
                    );
                }
            }
            // Played part.
            let xh = tick_x(track, tick, end);
            p.line_segment(
                [egui::pos2(track.left(), mid), egui::pos2(xh, mid)],
                egui::Stroke::new(2.0, ACCENT),
            );
            // Edit markers with epoch numbers.
            let font = egui::FontId::monospace(SMALLEST);
            for m in &tl.markers {
                let x = tick_x(track, m.tick, end);
                let tri = vec![
                    egui::pos2(x, mid - 4.0),
                    egui::pos2(x - 5.0, mid - 13.0),
                    egui::pos2(x + 5.0, mid - 13.0),
                ];
                p.add(egui::Shape::convex_polygon(tri, WARN, egui::Stroke::NONE));
                p.text(
                    egui::pos2(x, mid - 15.0),
                    egui::Align2::CENTER_BOTTOM,
                    format!("E{}", m.epoch),
                    font.clone(),
                    WARN,
                );
            }
            // Terminal tick.
            p.text(
                egui::pos2(track.right(), mid + 6.0),
                egui::Align2::RIGHT_TOP,
                grouped(end),
                font.clone(),
                DIM,
            );
            p.text(
                egui::pos2(track.left(), mid + 6.0),
                egui::Align2::LEFT_TOP,
                "0",
                font.clone(),
                DIM,
            );
            // Seek target.
            if let Some(s) = seeking {
                let x = tick_x(track, s.landing.tick, end);
                p.line_segment(
                    [egui::pos2(x, mid - 10.0), egui::pos2(x, mid + 10.0)],
                    egui::Stroke::new(2.0, WARN),
                );
            }
            if let Some(k) = d.scrub {
                let x = tick_x(track, k, end);
                p.line_segment(
                    [egui::pos2(x, mid - 10.0), egui::pos2(x, mid + 10.0)],
                    egui::Stroke::new(1.0, Color32::from_rgb(230, 230, 230)),
                );
            }
            // Playhead.
            p.circle_filled(egui::pos2(xh, mid), 5.0, ACCENT);
            let to_tick = |x: f32| -> u64 {
                let f = ((x - track.left()) / track.width()).clamp(0.0, 1.0) as f64;
                (f * end as f64).round() as u64
            };
            if let Some(pos) = resp.interact_pointer_pos() {
                d.scrub = Some(to_tick(pos.x));
            }
            if (resp.drag_stopped() || resp.clicked())
                && let Some(k) = d.scrub.take()
            {
                act.seek = Some(k);
            }
            if let Some(pos) = resp.hover_pos() {
                let k = to_tick(pos.x);
                let near = tl
                    .markers
                    .iter()
                    .min_by_key(|m| m.tick.abs_diff(k))
                    .filter(|m| (tick_x(track, m.tick, end) - pos.x).abs() < 8.0);
                let text = match near {
                    Some(m) => format!(
                        "edit E{} at tick {}: {}",
                        m.epoch,
                        grouped(m.tick),
                        marker_text(m)
                    ),
                    None => {
                        let l = tl.landing(k);
                        if l.exact() {
                            format!("tick {} (a recorded boundary)", grouped(k))
                        } else {
                            format!(
                                "tick {} lies inside a recorded batch; a seek lands at {}",
                                grouped(k),
                                grouped(l.tick)
                            )
                        }
                    }
                };
                resp.on_hover_text(text);
            }

            // Twin rows: what each twin receives, on the same tick axis.
            if let Some(c) = &clock.compare {
                let rows: Vec<(&str, Color32, Option<&str>)> = std::iter::once((
                    "no-moon control: moon mass 0 from tick 0, same batches",
                    CONTROL,
                    Some("m=0"),
                ))
                .chain(c.unedited.as_ref().map(|_| {
                    ("unedited twin: same batches, no edits", UNEDITED, None)
                }))
                .collect();
                for (label, color, mark) in rows {
                    let (r, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 16.0),
                        egui::Sense::hover(),
                    );
                    // Same tick axis as the track; the label sits after it.
                    let t = egui::Rect::from_min_max(
                        egui::pos2(r.left() + 8.0, r.top()),
                        egui::pos2(r.right() - 8.0, r.bottom()),
                    );
                    let pr = ui.painter_at(r);
                    let y = t.center().y;
                    let xh = tick_x(t, tick, end);
                    pr.line_segment(
                        [egui::pos2(t.left(), y), egui::pos2(t.right(), y)],
                        egui::Stroke::new(1.0, Color32::from_rgb(52, 58, 70)),
                    );
                    pr.line_segment([egui::pos2(t.left(), y), egui::pos2(xh, y)], egui::Stroke::new(2.0, color));
                    if mark.is_some() {
                        pr.circle_filled(egui::pos2(t.left(), y), 3.5, color);
                    }
                    let g = pr.layout_no_wrap(label.to_string(), font.clone(), color);
                    let at = egui::pos2(t.right() - g.size().x, y - g.size().y * 0.5);
                    pr.rect_filled(
                        egui::Rect::from_min_size(at - egui::vec2(4.0, 0.0), g.size() + egui::vec2(8.0, 0.0)),
                        2.0,
                        Color32::from_rgb(20, 22, 28),
                    );
                    pr.galley(at, g, color);
                }
            }

            // Status line.
            let epoch = tl.epoch_at(tick);
            let mass = clock.run.moon_mass();
            let mut line = format!(
                "tick {} of {}  ·  epoch {} of {}  ·  moon m/M {:.2e}  ·  {} batches, {}",
                grouped(tick),
                grouped(end),
                epoch,
                tl.markers.len(),
                mass / RING_PLANET_MASS,
                grouped(tl.boundaries.len() as u64 - 1),
                changes(tl.markers.iter().map(|m| m.moved_to))
            );
            if epoch > 0 {
                line.push_str("  ·  edited epoch: exploratory");
            }
            ui.label(mono(line));
            if let Some(s) = seeking {
                let how = if s.restarted {
                    "replaying from the fixture"
                } else {
                    "continuing forward"
                };
                let mut t = format!(
                    "seeking to tick {} ({how}, whole recorded batches)  ·  now at {}  ·  edits disabled",
                    grouped(s.landing.tick),
                    grouped(tick)
                );
                if !s.landing.exact() {
                    t.push_str(&format!(
                        "  ·  {} lies inside a recorded batch",
                        grouped(s.landing.requested)
                    ));
                }
                ui.horizontal(|ui| {
                    if ui
                        .button("Cancel seek")
                        .on_hover_text("Stop at the recorded boundary reached so far (Esc)")
                        .clicked()
                    {
                        act.cancel_seek = true;
                    }
                    ui.label(mono(t).color(WARN));
                });
            } else if let Some(l) = clock.last_landing {
                let t = if clock.last_seek_cancelled {
                    format!(
                        "seek to {} cancelled at tick {}, a recorded boundary; paused",
                        grouped(l.requested),
                        grouped(l.tick)
                    )
                } else if l.exact() {
                    format!("seek landed exactly at tick {}", grouped(l.tick))
                } else {
                    format!(
                        "seek to {} landed at {}, the last recorded boundary before it (a replay never splits a batch)",
                        grouped(l.requested),
                        grouped(l.tick)
                    )
                };
                ui.label(mono(t).color(DIM));
            }
        })
        .map(|r| r.response.rect)
}

#[cfg(test)]
#[path = "hud_pictures.rs"]
mod pictures;

#[cfg(test)]
mod tests {
    use super::*;

    /// How new runs and those from before step the ring once a moon was moved.
    const HOW: (TracerMethod, bool) = (TracerMethod::AboutMoons, false);
    const OLD: (TracerMethod, bool) = (TracerMethod::Kicks, false);
    const SIZES: [(f32, f32); 2] = [(1600.0, 960.0), (1280.0, 720.0)];

    /// Run `f` for a few frames of a headless screen (egui sizes a new area
    /// in its first frame) and return the last frame's output.
    fn frames(
        ctx: &egui::Context,
        (w, h): (f32, f32),
        mut f: impl FnMut(&egui::Context),
    ) -> egui::FullOutput {
        let mut out = None;
        for _ in 0..4 {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(w, h),
                )),
                ..Default::default()
            };
            let mut o = ctx.run_ui(raw, |ui| f(ui.ctx()));
            // Nothing is rendered here, and egui's debug builds panic if
            // texture updates are dropped unhandled.
            o.textures_delta.clear();
            out = Some(o);
        }
        out.unwrap()
    }

    /// Text shapes lying fully inside `rect` and inside their own clip
    /// rectangle: (text, rows).
    fn readable(out: &egui::FullOutput, rect: egui::Rect) -> Vec<(String, usize)> {
        out.shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => {
                    let r = t.visual_bounding_rect();
                    (rect.contains_rect(r) && c.clip_rect.contains_rect(r))
                        .then(|| (t.galley.text().to_owned(), t.galley.rows.len()))
                }
                _ => None,
            })
            .collect()
    }

    /// Text shapes and where they are, also those that are cut off.
    fn places(out: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
        let text = |c: &egui::epaint::ClippedShape| match &c.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect())),
            _ => None,
        };
        out.shapes.iter().filter_map(text).collect()
    }

    /// The frame after a click on the text that begins with `name`.
    fn click(
        ctx: &egui::Context,
        size: (f32, f32),
        name: &str,
        mut f: impl FnMut(&egui::Context),
    ) -> egui::FullOutput {
        let all = places(&frames(ctx, size, &mut f));
        let at = all.iter().rev().find(|(t, _)| t.starts_with(name));
        let pos = at.unwrap_or_else(|| panic!("{name} in {all:?}")).1.center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![egui::Event::PointerMoved(pos), button(true)],
            vec![button(false)],
        ] {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| f(ui.ctx()));
            out.textures_delta.clear();
        }
        frames(ctx, size, f)
    }

    /// While kernels are made the ring stands: it says so, with the panels and without, and
    /// not beside the words of a ring that loads.
    #[test]
    fn a_ring_that_waits_says_so() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        for size in SIZES {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
            for (waits, loads, show_hud) in [
                (false, false, true),
                (true, false, true),
                (true, false, false),
                (true, true, true),
            ] {
                let ctx = egui::Context::default();
                style(&ctx);
                let mut d = Display {
                    waits,
                    show_hud,
                    ..Default::default()
                };
                d.loading = loads.then(|| loading::Shown {
                    text: "Loading".into(),
                    share: 0.5,
                    note: None,
                });
                let out = frames(&ctx, size, |x| {
                    _ = ui(x, &mut c, &mut d, &Stats::default());
                });
                let says = |t: &(String, usize)| t.0 == crate::kernels::WAITS;
                let there = readable(&out, screen).iter().any(says);
                assert_eq!(there, waits && !loads, "{size:?}, panels {show_hud}");
                // Over nothing else that is written.
                let all = places(&out);
                if let Some(own) = all.iter().find(|t| t.0 == crate::kernels::WAITS) {
                    for (text, at) in all.iter().filter(|t| t.0 != own.0) {
                        assert!(!at.intersects(own.1), "over {text:?}, panels {show_hud}");
                    }
                }
            }
        }
    }

    /// Closing the panels brings back the few things that the program opens with:
    /// the name, the note, time, the things at the bottom and the button that opens them
    /// again. In a live run and in a replay, at the size of a small laptop too.
    #[test]
    fn closing_the_panels_leaves_a_way_back() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut live = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        live.step(50);
        let (id, pos, push) = (0, [0.7, 0.0], [0.0; 2]);
        live.pending_moons.push(MoonChange::Throw { id, pos, push });
        live.plan(0.0);
        live.step(50);
        let file = format!("quiet-{}.cosmosrp", std::process::id());
        let file = std::env::temp_dir().join(file);
        live.save(&file).unwrap();
        let mut replay = Clock::open(gpu, &file).unwrap();
        std::fs::remove_file(&file).unwrap();
        replay.request_seek(gpu, 50).unwrap();
        while replay.seeking() {
            replay.step(0);
        }
        for (c, name) in [(&mut live, "The ring"), (&mut replay, "A saved run")] {
            for size in [(1366.0, 768.0), (1024.0, 576.0)] {
                let ctx = egui::Context::default();
                style(&ctx);
                let mut d = Display::default();
                let mut show = |d: &mut Display, name: Option<&str>| {
                    let mut f = |x: &egui::Context| _ = ui(x, c, d, &Stats::default());
                    match name {
                        Some(name) => click(&ctx, size, name, f),
                        None => frames(&ctx, size, &mut f),
                    }
                };
                show(&mut d, None);
                d.show_hud = false;
                let out = show(&mut d, None);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
                let all = readable(&out, screen.shrink(4.0));
                assert_eq!(
                    all.len(),
                    out.shapes
                        .iter()
                        .filter(|s| matches!(s.shape, egui::Shape::Text(_)))
                        .count()
                );
                let speed = "one orbit in 16 s";
                for part in [
                    name,
                    "256 particles",
                    "Exploratory",
                    "What is real here?",
                    "Numbers",
                    "Save clip",
                    "Normal",
                    speed,
                    "Small moon",
                    "Big moon",
                ] {
                    let there = all.iter().any(|(t, _)| t.starts_with(part));
                    assert!(there, "{part} at {size:?}: {all:?}");
                }
                assert!(all.iter().all(|(_, rows)| *rows == 1), "{size:?}: {all:?}");
                assert!(d.layout.timeline.is_some());
                // The note opens and closes.
                for open in [true, false] {
                    let all = readable(&show(&mut d, Some(NOTE)), screen);
                    let has = |part: &str| all.iter().any(|(t, _)| t.contains(part));
                    let plain = [
                        "of the ring has come close to a moon. Do not rely on where each piece",
                        "Throws, and moons that were moved or added, go beyond what was tested.",
                        "every part of it was as full as it should be to within 10%",
                        "What was measured is under Numbers.",
                    ];
                    for part in plain {
                        assert_eq!(has(part), open, "{part} at {size:?}: {all:?}");
                    }
                    for word in [
                        "tracer",
                        "Hill",
                        "period",
                        "density",
                        "radius",
                        "orbit failed",
                    ] {
                        assert!(!has(word), "{word}: {all:?}");
                    }
                }
                show(&mut d, Some("Numbers"));
                assert!(d.show_hud, "the button opens them");
                let all = places(&show(&mut d, None));
                assert!(all.len() > 30 && !all.iter().any(|(t, _)| t == "Numbers"));
                // There the note says it in the words of a laboratory.
                let all = readable(&show(&mut d, Some(NOTE)), screen);
                let has = |part: &str| all.iter().any(|(t, _)| t.contains(part));
                assert!(has(UNTESTED) && has("Hill radii"), "{all:?}");
                show(&mut d, Some(NOTE));
            }
        }
    }

    /// On a small laptop, and on a large screen at 150%: nothing is smaller than
    /// 12 points, no word is cut off at its side, the panels keep off each other, and
    /// what does not scroll shows whole. With the panels open and closed, in a live
    /// run, one that looks back and a replay.
    #[test]
    fn everything_can_be_read_on_a_small_screen() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let light = |c: Color32| {
            let c = egui::Rgba::from(c);
            0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b() + 0.05
        };
        assert!(light(DIM) / light(Color32::from_rgb(10, 12, 16)) > 8.5);

        let mut live = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        live.step(50);
        let (id, pos, push) = (0, [0.7, 0.0], [0.0; 2]);
        live.pending_moons.push(MoonChange::Throw { id, pos, push });
        live.plan(0.0);
        live.step(50);
        let file = format!("small-{}.cosmosrp", std::process::id());
        let file = std::env::temp_dir().join(file);
        live.save(&file).unwrap();
        let mut replay = Clock::open(gpu, &file).unwrap();
        std::fs::remove_file(&file).unwrap();
        replay.open_compare(gpu, true).unwrap();
        for back in [false, true] {
            for c in [&mut live, &mut replay] {
                if back {
                    c.request_seek(gpu, 50).unwrap();
                    while c.seeking() {
                        c.step(0);
                    }
                }
                c.landed = true;
                c.sample_profiles(gpu);
            }
            let sizes = [(1366.0, 768.0), (1366.0, 690.0), (1280.0, 720.0)];
            for (size, k) in sizes.into_iter().flat_map(|s| (0..6).map(move |k| (s, k))) {
                let c = if k % 2 == 0 { &mut live } else { &mut replay };
                let ctx = egui::Context::default();
                style(&ctx);
                let mut d = Display {
                    show_hud: k < 4,
                    details: k < 2,
                    ..Default::default()
                };
                let out = frames(&ctx, size, |x| {
                    ui(x, c, &mut d, &Stats::default());
                });
                let what = format!("{size:?}, {k}, back: {back}");
                let l = d.layout;
                let panels = [
                    l.timeline,
                    l.comparison,
                    l.inspection,
                    l.telemetry,
                    l.controls,
                ];
                let panels: Vec<_> = panels.into_iter().chain([l.moved]).flatten().collect();
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
                for (i, a) in panels.iter().enumerate() {
                    assert!(screen.contains_rect(*a), "{what}: {a:?}");
                    // Every detail beside a comparison takes 1366 points.
                    let wide = k == 1 && size.0 < 1366.0;
                    for b in panels[..i].iter().filter(|_| !wide) {
                        assert!(!a.intersects(*b), "{what}: {a:?} and {b:?}");
                    }
                }
                let fixed = [l.timeline, l.moved, l.telemetry.filter(|_| k >= 2)];
                for s in &out.shapes {
                    let egui::Shape::Text(t) = &s.shape else {
                        continue;
                    };
                    let (text, at) = (t.galley.text(), t.visual_bounding_rect());
                    for part in &t.galley.job.sections {
                        assert!(part.format.font_id.size >= SMALLEST, "{what}: {text}");
                    }
                    let (x, clip) = (at.x_range(), s.clip_rect);
                    let cut = x.min < clip.left() - 0.5 || x.max > clip.right() + 0.5;
                    assert!(!cut, "{what}: {text} at {at:?} in {clip:?}");
                    let whole = clip.intersect(screen).expand(0.5).contains_rect(at);
                    let mut fixed = fixed.iter().flatten();
                    let fixed = fixed.any(|f| f.expand(2.0).contains_rect(clip));
                    assert!(
                        whole || k < 4 && !fixed,
                        "{what}: {text} at {at:?} in {clip:?}"
                    );
                }
            }
        }
    }

    /// EXP-050 addendum 1 V3: on screen, bounded, wrapped and unclipped at
    /// both sizes and for both kinds of live run.
    #[test]
    fn limit_notice_is_on_screen_and_wrapped() {
        for size in SIZES {
            for mode in [Mode::Recording, Mode::Unrecorded("test")] {
                let ctx = egui::Context::default();
                style(&ctx);
                let body = limit_notice(cosmos_core::replay::LAST_SUPPORTED_TICK, mode);
                let mut rect = egui::Rect::NOTHING;
                let out = frames(&ctx, size, |c| rect = limit_window(c, &body, 0.0));
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
                assert!(screen.shrink(4.0).contains_rect(rect), "{size:?} {rect:?}");
                assert!(rect.width() <= NOTICE_WIDTH + 40.0 && rect.width() > 400.0);
                let text = readable(&out, rect);
                assert!(text.iter().any(|(t, _)| t == "Simulation limit reached"));
                let rows = text.iter().find(|(t, _)| *t == body).expect("body").1;
                assert!(rows >= 2, "the body wraps");
            }
        }
    }

    #[test]
    fn limit_notice_names_only_available_actions() {
        let rec = limit_notice(7, Mode::Recording);
        assert!(rec.starts_with("Step 7 ") && rec.contains("Save it"));
        let un = limit_notice(7, Mode::Unrecorded("test"));
        assert!(un.contains("cannot be saved or rewound") && !un.contains("Save it"));
    }

    /// EXP-050 addendum 1 V3, through the whole HUD: absent below the
    /// limit; shown at it with the HUD on or hidden and without the error
    /// line. Needs a GPU for the run itself.
    #[test]
    fn limit_notice_does_not_depend_on_the_hud_or_the_error_line() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        let st = Stats::default();
        for size in SIZES {
            let ctx = egui::Context::default();
            style(&ctx);
            let mut d = Display::default();
            clock.limit_reached = None;
            frames(&ctx, size, |c| {
                ui(c, &mut clock, &mut d, &st);
            });
            assert!(d.layout.notice.is_none(), "below the limit");
            clock.limit_reached = Some(100_003);
            clock.error = None;
            for show_hud in [true, false] {
                d.show_hud = show_hud;
                let out = frames(&ctx, size, |c| {
                    ui(c, &mut clock, &mut d, &st);
                });
                let rect = d.layout.notice.expect("at the limit");
                let bar = d.layout.timeline.expect("a timeline");
                assert!(!bar.intersects(rect), "{bar:?} {rect:?}");
                let title = readable(&out, rect)
                    .iter()
                    .any(|(t, _)| t == "Simulation limit reached");
                assert!(title, "hud {show_hud} at {size:?}");
            }
        }
    }

    /// ADR-038: the line about close tracers is on screen, readable and clear
    /// of the two top windows, with the HUD shown and hidden.
    #[test]
    fn moved_line_shows_after_the_first_move_only() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(gpu, 4096, 12, None, None, 0).unwrap();
        clock.run.frame(100).unwrap();
        // The widest telemetry row, and 1280x720 at 125% display scaling.
        let st = Stats {
            physics_ms_per_step: Some(1.001),
            ..Default::default()
        };
        let sizes = SIZES.into_iter().chain([(1024.0, 576.0)]);
        for moved in [false, true] {
            if moved {
                clock.pending_moons.push(MoonChange::Throw {
                    id: 0,
                    pos: [0.7, 0.0],
                    push: [0.0, 0.1],
                });
                clock.plan(0.0);
                assert!(clock.error.is_none(), "{:?}", clock.error);
                assert!(clock.summary_outdated());
                clock.run.frame(300).unwrap();
                clock.summary = clock.sim().summary(&gpu.client);
                assert!(clock.summary.marked_tracers > 0);
            }
            for size in sizes.clone() {
                let ctx = egui::Context::default();
                style(&ctx);
                for (show_hud, details, color_mode) in [
                    (true, true, 0),
                    (true, false, 0),
                    (true, false, 1),
                    (false, true, 0),
                    (false, true, 1),
                ] {
                    let mut d = Display {
                        show_hud,
                        // As in a recording: this line and nothing else.
                        bare: true,
                        details,
                        color_mode,
                        // Asked for with T: the longest text.
                        tint: true,
                        ..Default::default()
                    };
                    let out = frames(&ctx, size, |c| {
                        ui(c, &mut clock, &mut d, &st);
                    });
                    assert_eq!(d.layout.moved.is_some(), moved);
                    let Some(rect) = d.layout.moved else {
                        continue;
                    };
                    // Beside all the details there is no room for it in one line.
                    let rows = readable(&out, rect);
                    let rows = rows.iter().find(|(t, _)| *t == NOTE).expect("the note").1;
                    assert!(rows == 1 || details && show_hud, "{size:?}: {rect:?}");
                    let ctx = egui::Context::default();
                    style(&ctx);
                    let out = click(&ctx, size, NOTE, |c| {
                        ui(c, &mut clock, &mut d, &st);
                    });
                    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
                    let all = readable(&out, screen);
                    let mut want = moved_text(&clock.summary, CloseRule::Mark, clock.n, false, HOW);
                    want.0.push_str(UNTESTED);
                    want.0.push_str(["", TINT_HIDDEN][color_mode as usize]);
                    for text in [want.0, want.1] {
                        let there = all.iter().any(|(t, _)| *t == text);
                        assert!(there, "hud {show_hud} at {size:?}: {all:?}");
                    }
                    // And away again.
                    let out = click(&ctx, size, NOTE, |c| {
                        ui(c, &mut clock, &mut d, &st);
                    });
                    let all = places(&out);
                    assert!(!all.iter().any(|(t, _)| t.contains(UNTESTED)));
                    for other in [d.layout.telemetry, d.layout.controls] {
                        assert!(
                            other.is_none_or(|o| !o.intersects(rect)),
                            "hud {show_hud} at {size:?}: {rect:?} over {other:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn accuracy_row_claims_only_what_was_qualified() {
        // The range is EXP-044's: ten outputs of 39 steps, inside ten periods.
        let dt = cosmos_core::replay::Header::ring(QUALIFIED_SEED, 1)
            .unwrap()
            .dt;
        let periods = QUALIFIED_TICKS as f64 * dt / moon_period();
        assert!((9.9..=10.0).contains(&periods), "{periods}");

        let gpu = "NVIDIA GeForce RTX 5060 Ti (Vulkan, driver NVIDIA 621.47)";
        for n in QUALIFIED_TRACERS {
            assert!(is_qualified_setup(QUALIFIED_SEED, n, true, gpu));
        }
        assert!(!is_qualified_setup(
            QUALIFIED_SEED + 1,
            1_000_000,
            true,
            gpu
        ));
        assert!(!is_qualified_setup(QUALIFIED_SEED, 999_999, true, gpu));
        assert!(!is_qualified_setup(QUALIFIED_SEED, 1_000_000, false, gpu));
        assert!(!is_qualified_setup(
            QUALIFIED_SEED,
            1_000_000,
            true,
            "Apple M4"
        ));

        let claims = |s, t, e, m| accuracy_text(s, t, e, m).0.starts_with("qualified");
        assert!(claims(true, 0, 0, false) && claims(true, QUALIFIED_TICKS, 0, false));
        assert!(!claims(true, QUALIFIED_TICKS + 1, 0, false));
        assert!(!claims(false, 0, 0, false));
        // An edited run is exploratory at any tick, a moved one says why.
        for t in [0, QUALIFIED_TICKS + 1] {
            for (e, m, word) in [(1, false, "edited run"), (1, true, "moon moved")] {
                let (text, less) = accuracy_text(true, t, e, m);
                assert!(less && text.starts_with("exploratory") && text.contains(word));
            }
        }
    }

    /// The row is on screen at both sizes, live, and follows the run: inside
    /// the range, past it, after a mass edit and after a move.
    #[test]
    fn accuracy_row_is_visible_and_follows_the_run() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(gpu, 10_000, QUALIFIED_SEED, None, None, 0).unwrap();
        let mut d = Display {
            adapter: format!("a {QUALIFIED_GPU}"),
            ..Default::default()
        };
        for stage in [
            "qualified to 10",
            "past the qualified 10",
            "edited run",
            "moon moved",
        ] {
            match stage {
                "past the qualified 10" => {
                    clock.run.frame(QUALIFIED_TICKS + 1).unwrap();
                }
                "edited run" => clock.pending_gm = Some(2e-5),
                "moon moved" => clock.pending_moons.push(MoonChange::Throw {
                    id: 0,
                    pos: [0.7, 0.0],
                    push: [0.0; 2],
                }),
                _ => {}
            }
            clock.plan(0.0);
            assert!(clock.error.is_none(), "{:?}", clock.error);
            // As if replayed from a file made elsewhere.
            let note = "Recorded with a different build, a different driver. It may not play back exactly.";
            clock.may_differ = Some(note.into());
            for (size, details) in SIZES.into_iter().flat_map(|s| [(s, true), (s, false)]) {
                d.details = details;
                let ctx = egui::Context::default();
                style(&ctx);
                let out = frames(&ctx, size, |c| {
                    ui(c, &mut clock, &mut d, &Stats::default());
                });
                let (left, right) = (d.layout.telemetry.unwrap(), d.layout.controls.unwrap());
                assert!(!left.intersects(right), "{size:?}");
                let row = readable(&out, left);
                assert!(
                    row.iter().any(|(t, _)| t.contains(stage)),
                    "{stage} at {size:?}: {row:?}"
                );
                assert!(row.iter().any(|(t, _)| t == note), "{size:?}: {row:?}");
                if stage == "qualified to 10" {
                    let list = readable(&out, right);
                    let moon = "1   1.00e-5   1.0000";
                    assert!(list.iter().any(|(t, _)| t == moon), "{size:?}: {list:?}");
                }
            }
        }
    }

    /// Eight moons: every one is listed, the warning says "a moon", and the
    /// panels stay apart. The mass slider follows the choice.
    #[test]
    fn eight_moons_fit_the_panels() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(gpu, 4096, 12, None, None, 0).unwrap();
        for k in 1..8 {
            assert!(clock.can_add_moon());
            clock.add_moon(k as f64 * 1e-7);
            clock.plan(0.0);
            assert!(clock.error.is_none(), "{:?}", clock.error);
            assert_eq!((clock.moon_count(), clock.selected), (k + 1, k as u32));
        }
        assert!(!clock.can_add_moon());
        clock.run.frame(50).unwrap();
        clock.summary = clock.sim().summary(&gpu.client);
        let mut d = Display::default();
        for size in [(1600.0, 1200.0), (1280.0, 720.0), (1024.0, 576.0)] {
            let ctx = egui::Context::default();
            style(&ctx);
            let out = frames(&ctx, size, |c| {
                ui(c, &mut clock, &mut d, &Stats::default());
            });
            assert!((d.moon_ratio - 7e-7).abs() < 1e-12);
            let [left, line, right] = [d.layout.telemetry, d.layout.moved, d.layout.controls];
            let [left, line, right] = [left, line, right].map(Option::unwrap);
            assert!(
                !line.intersects(left) && !line.intersects(right),
                "{size:?}"
            );
            let warning = readable(&out, line);
            assert!(warning.iter().any(|(t, _)| t == NOTE));
            let ctx = egui::Context::default();
            style(&ctx);
            let out = click(&ctx, size, NOTE, |c| {
                ui(c, &mut clock, &mut d, &Stats::default());
            });
            let all = places(&out);
            assert!(all.iter().any(|(t, _)| t.contains("close to a moon.")));
            if size.1 > 1000.0 {
                let rows = readable(&out, right);
                for k in 1..=8 {
                    let row = format!("{k}   ");
                    assert!(rows.iter().any(|(t, _)| t.starts_with(&row)), "{rows:?}");
                }
            }
        }
        // Everything can be removed, and nothing is left to select.
        for id in 0..8 {
            clock.pending_moons.push(MoonChange::Remove { id });
        }
        clock.plan(0.0);
        assert!(clock.error.is_none() && clock.selected().is_none());
        let ctx = egui::Context::default();
        frames(&ctx, SIZES[0], |c| {
            ui(c, &mut clock, &mut d, &Stats::default());
        });
        assert!(clock.can_add_moon());
    }

    /// Clicks through the list: it asks for the free memory once, offers what
    /// fits, and a greyed-out count does nothing.
    #[test]
    fn count_list_starts_only_what_fits() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut d = Display::default();
        // Free memory for 25 million tracers, but not for 50.
        let room = 3_000_000_000;
        let mut asked = 0;
        // One frame; returns the count started and where each text is.
        let mut frame = |events: Vec<egui::Event>| {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                events,
                ..Default::default()
            };
            let mut act = Actions::default();
            let mut out = ctx.run_ui(raw, |ui| count_list(ui, 1_000_000, &mut d, &mut act));
            out.textures_delta.clear();
            if act.find_room {
                asked += 1;
                d.room = Some(room);
            }
            let texts: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(t) => {
                        let at = t.visual_bounding_rect().center();
                        Some((t.galley.text().to_owned(), at))
                    }
                    _ => None,
                })
                .collect();
            (act.start, texts)
        };
        let mut click = |name: &str| {
            let (_, texts) = frame(vec![]);
            let at = texts.iter().rev().find(|(t, _)| t.starts_with(name));
            let pos = at.unwrap_or_else(|| panic!("{name} in {texts:?}")).1;
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(vec![egui::Event::PointerMoved(pos)]);
            frame(vec![button(true)]);
            let started = frame(vec![button(false)]).0;
            frame(vec![]);
            started
        };
        assert_eq!(click("1 million"), None, "opens the list");
        assert_eq!(click("50 million  (not enough"), None);
        assert_eq!(click("25 million"), Some(25_000_000));
        assert_eq!(asked, 1);
    }

    #[test]
    fn every_count_on_offer_can_be_recorded() {
        for n in COUNTS {
            assert!(n as u64 <= cosmos_core::replay::MAX_TRACERS);
        }
        assert_eq!(count_text(50_000_000), "50 million");
        assert_eq!(count_text(200_000), "200,000");
        assert_eq!(count_text(1_500_000), "1,500,000");
    }

    #[test]
    fn a_reason_is_given_when_a_move_leaves_no_guide() {
        let at = |a, e, q| moved_guides_note(Some(MoonOrbit { a, e }), q);
        assert_eq!(moved_guides_note(None, 1e-5), None);
        assert_eq!(at(0.9, 0.0, 1e-5), None);
        assert!(at(0.6, 0.0, 1e-5).unwrap().contains("outside the ring"));
        assert!(at(0.9, 0.2, 1e-5).unwrap().contains("circular"));
        assert!(at(0.9, 0.0, 0.0).unwrap().contains("massless"));
    }

    #[test]
    fn moved_moon_gives_hill_radii_of_its_own_orbit() {
        let sum = Summary {
            close_rule: Some(CloseRule::Mark),
            min_moon_distance: 0.04,
            ..Default::default()
        };
        let (text, _) = closest_approach(&sum, 1e-5, 2, 0.7);
        let rh = 0.7 * (1e-5f64 / 3.0).cbrt();
        assert!(text.contains("since last change"), "{text}");
        assert!(text.contains(&format!("{:.2} R_Hill", 0.04 / rh)), "{text}");
        assert_eq!(
            changes([None, Some(0.7), None].into_iter()),
            "2 edits, 1 move"
        );
        assert_eq!(changes(std::iter::empty()), "0 edits");
    }

    /// Solid moons are on for whoever starts the program. Until a moon is moved or
    /// added that changes nothing: the same kernel and bits, the same file, drawn the
    /// same way, the same Accuracy line. A plain ring and a large one, also with a new
    /// mass.
    #[test]
    fn an_untouched_ring_is_the_tested_one_with_solid_moons_on() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for n in [10_000, 1_000_005] {
            let run = |solid: bool| {
                let mut c = Clock::new(gpu, n, QUALIFIED_SEED, None, None, 0).unwrap();
                assert!(c.want_solid(gpu, solid) && c.run.is_solid() == solid);
                let mut d = Display {
                    adapter: format!("a {QUALIFIED_GPU}"),
                    solid,
                    ..Default::default()
                };
                let mut seen = Vec::new();
                // How far the sprites' shader moves a plain ring, in each frame.
                let mut moved = Vec::new();
                for (to, gm) in [(QUALIFIED_TICKS, None), (460, Some(2e-5))] {
                    c.pending_gm = gm;
                    c.speed = 5.0;
                    while c.run.tick() < to {
                        let budget = c.plan(1.0 / 60.0).min(to - c.run.tick());
                        let size = (64, 64);
                        let tau = c.tau_after(budget);
                        let view = cosmos_gpu::compact::View {
                            view_proj: glam::Mat4::IDENTITY.to_cols_array(),
                            eye: [0.0, 0.0, 50.0],
                            planet_radius: 0.26,
                            moon_radius: 0.022,
                            tau,
                            size,
                            radial: false,
                            gain: 1.0,
                        };
                        c.sim().want_image(view);
                        c.step(budget);
                        c.sim().image(&gpu.client, view);
                        let sprites = c.sim().sprites(&gpu.client, tau);
                        assert_eq!(sprites.is_none(), n > cosmos_gpu::ring_session::LARGE_RING);
                        moved.push(sprites.map(|s| (s.tau.to_bits(), c.sim().draws_finely())));
                    }
                    assert!(c.error.is_none() && !c.sim().splashes());
                    let ctx = egui::Context::default();
                    style(&ctx);
                    let out = frames(&ctx, SIZES[0], |e| {
                        ui(e, &mut c, &mut d, &Stats::default());
                    });
                    let row = readable(&out, d.layout.telemetry.unwrap());
                    let known = |t: &str| t.contains("qualified") || t.contains("edited run");
                    let row = row.into_iter().find(|(t, _)| known(t)).expect("a row").0;
                    let sum = c.sim().checksum_live(&gpu.client);
                    seen.push((sum, row, c.sim().dispatches, c.sim().upload_bytes));
                }
                (seen, c.run.encode().unwrap(), moved)
            };
            let (with, without) = (run(true), run(false));
            assert_eq!(with, without, "{n}");
            assert_eq!(with.0[0].1.starts_with("qualified"), n == 10_000);
        }
    }

    /// Whoever ticks the box too late gets a button that starts a run with it.
    #[test]
    fn solid_moons_too_late_start_a_new_run() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 12, None, None, 0).unwrap();
        let mut d = Display::default();
        let name = "Start a new run with solid moons";
        let shown = |c: &mut Clock, d: &mut Display| {
            let ctx = egui::Context::default();
            style(&ctx);
            let out = frames(&ctx, SIZES[0], |e| {
                assert!(ui(e, c, d, &Stats::default()).start.is_none());
            });
            let all = readable(&out, d.layout.controls.unwrap());
            all.iter().any(|(t, _)| t == name)
        };
        d.solid = true;
        assert!(c.want_solid(gpu, true) && !shown(&mut c, &mut d));
        assert!(c.want_solid(gpu, false));
        let (id, pos, push) = (0, [0.7, 0.0], [0.0; 2]);
        c.pending_moons.push(MoonChange::Throw { id, pos, push });
        c.plan(0.0);
        assert!(!c.want_solid(gpu, true) && shown(&mut c, &mut d));
        d.solid = false;
        assert!(!shown(&mut c, &mut d));
    }

    /// In a run that has gone back the box says what the run is. Before the first throw
    /// a click changes that, and drops what came after. Later it cannot be changed,
    /// instead of being changed for nothing.
    #[test]
    fn the_solid_moons_box_after_going_back() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 12, None, None, 0).unwrap();
        (0..3).for_each(|_| _ = c.step(2));
        let (id, pos, push) = (0, [0.7, 0.0], [0.0; 2]);
        c.pending_moons.push(MoonChange::Throw { id, pos, push });
        c.plan(0.0);
        c.step(4);
        let mut d = Display {
            details: false,
            ..Default::default()
        };
        // Click on the box; whether the screen offers a new run, and asks for the
        // moons to be changed in this one.
        let click = |c: &mut Clock, d: &mut Display| {
            let ctx = egui::Context::default();
            style(&ctx);
            let mut act = Actions::default();
            let out = frames(&ctx, SIZES[0], |e| act = ui(e, c, d, &Stats::default()));
            let named = |text: &str| {
                let all = out.shapes.iter().filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some((t.galley.text(), t.visual_bounding_rect())),
                    _ => None,
                });
                all.filter(|(t, _)| t.starts_with(text))
                    .map(|(_, r)| r.center())
                    .next()
            };
            let at = named("Solid moons: the ring").expect("the box");
            for pressed in [true, false] {
                let mut raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZES[0].into())),
                    ..Default::default()
                };
                raw.events = vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ];
                let mut out = ctx.run_ui(raw, |x| act = ui(x.ctx(), c, d, &Stats::default()));
                out.textures_delta.clear();
            }
            (named("Start a new run with").is_some(), act.solid)
        };
        // Too late for this run.
        click(&mut c, &mut d);
        assert!(d.solid && d.wants_solid && !c.run.is_solid());
        let go = |c: &mut Clock, tick| {
            c.request_seek(gpu, tick).unwrap();
            while c.seeking() {
                c.step(0);
            }
            assert!(c.looking_back());
        };
        go(&mut c, 8);
        assert!(c.sim().moon_moved());
        assert_eq!(click(&mut c, &mut d), (true, false));
        assert!(d.solid, "nothing was ticked");
        go(&mut c, 4);
        assert!(!c.sim().moon_moved());
        assert_eq!(click(&mut c, &mut d), (false, true));
        assert!(d.solid && c.looking_back(), "it is up to the window");
        assert!(c.want_solid(gpu, d.solid) && c.run.is_solid() && !c.looking_back());
        assert_eq!(c.timeline.as_ref().unwrap().final_tick, 4);
        // And back again, now that the run records.
        assert_eq!(click(&mut c, &mut d), (false, true));
        assert!(!d.solid && c.want_solid(gpu, false) && !c.run.is_solid());
    }

    /// A large ring may start without solid moons for want of memory. The next one
    /// has them again.
    #[test]
    fn a_ring_without_room_for_solid_moons_does_not_turn_them_off() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let new = || Clock::new(gpu, 256, 12, None, None, 0).unwrap();
        let (mut large, mut small) = (new(), new());
        let mut d = Display {
            wants_solid: true,
            ..Default::default()
        };
        d.begin_run(&mut large, |c, _| {
            c.error = Some("no room".into());
            false
        });
        assert!(!d.solid && d.start_error.take().unwrap().ends_with("no room"));
        d.begin_run(&mut small, |c, on| c.want_solid(gpu, on));
        assert!(d.solid && small.run.is_solid() && d.start_error.is_none());
    }

    /// The splash rule is named wherever it shows, and only there. Three of the
    /// heaviest moons merged get a warning.
    #[test]
    fn solid_moons_say_what_they_are() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 12, None, None, 0).unwrap();
        assert!(c.want_solid(gpu, true));
        assert_eq!(solid_text(c.sim()), "", "nothing splashes yet");
        for (mass, heavy) in [(3e-4, false), (6e-4, false), (9e-4, true)] {
            let (id, pos, push) = (0, [0.7, 0.0], [0.0; 2]);
            c.pending_moons.push(MoonChange::Mass { id, mass });
            c.pending_moons.push(MoonChange::Throw { id, pos, push });
            c.plan(0.0);
            assert!(c.error.is_none(), "{:?}", c.error);
            let text = solid_text(c.sim());
            assert!(text.contains("simple rule"));
            assert_eq!(text.contains("this heavy"), heavy, "{mass}: {text}");
        }
        c.spray.on = true;
        c.plan(0.0);
        assert!(solid_text(c.sim()).contains("hit the ring"));
        // Too fast for it: that goes into the record.
        (c.speed, c.slow.on) = (5.0, false);
        c.plan(0.0);
        assert!(solid_text(c.sim()).contains("through each other"));
        assert!(spray_state(&c, true).unwrap().0.contains("From 3 periods"));
    }

    #[test]
    fn moved_text_says_what_the_rule_does() {
        let sum = Summary {
            marked_tracers: 620_000,
            lost_tracers: 1_234,
            removed_tracers: 205_263,
            ..Default::default()
        };
        let (line, hover) = moved_text(&sum, CloseRule::Mark, 1_000_000, false, OLD);
        assert_eq!(
            line,
            "Exploratory: 62% of the ring has passed close to the moon. Their exact paths are \
             not reliable."
        );
        assert!(hover.contains("instead of almost none") && hover.contains(&grouped(1_234)));
        let (same, hover) = moved_text(&sum, CloseRule::Mark, 1_000_000, false, HOW);
        assert!(same == line && !hover.contains("instead of almost none"));
        assert!(hover.contains("loses too many") && hover.contains(&grouped(1_234)));
        assert!(hover.contains("within 10%"));
        // What was tested is not said of a run that goes beyond it.
        let how = (TracerMethod::AboutMoons, true);
        let (same, hover) = moved_text(&sum, CloseRule::Mark, 1_000_000, false, how);
        assert!(same == line && hover.contains("only tried for one mass"));
        assert!(!hover.contains("within 10%") && hover.contains(&grouped(1_234)));
        let (line, _) = moved_text(&sum, CloseRule::Remove, 1_000_000, false, OLD);
        assert!(line.contains("removed near the moon (20.5%)"), "{line}");
        let few = Summary {
            marked_tracers: 3,
            ..sum
        };
        let (line, _) = moved_text(&few, CloseRule::Mark, 1_000_000, true, HOW);
        assert!(line.contains("Under 1% of the ring"), "{line}");
        assert!(line.contains("close to a moon."), "{line}");

        let m = MoonMove::circular(0, [0.7, 0.0], 0.0);
        assert!(drag_text(&m, 0.0, 0.0).starts_with("orbit radius 0.700 · massless"));
        let m = MoonMove::thrown(0, [0.7, 0.0], [0.0, 0.1], 0.0);
        let text = drag_text(&m, 0.0, 0.03);
        assert!(
            text.starts_with("throw: orbit from 0.700 to 0.996"),
            "{text}"
        );
        assert_eq!(orbit_text(0.7, 1e-4), "orbit radius 0.700");
        assert_eq!(orbit_text(0.7, 0.2), "orbit from 0.560 to 0.840");
    }

    fn flagged() -> Summary {
        Summary {
            encounter_tracers: 3,
            encounter_steps: 40,
            min_moon_distance: 0.004,
            ..Default::default()
        }
    }

    #[test]
    fn unedited_run_shows_length_and_hill_units() {
        let (text, warn) = closest_approach(&flagged(), RING_MOON_MASS, 0, 1.0);
        assert!(warn);
        let rh = hill_radius(RING_MOON_MASS, 1.0);
        assert!(text.contains("4.000e-3 length units since reset"), "{text}");
        assert!(
            text.contains(&format!("{:.2} R_Hill", 0.004 / rh)),
            "{text}"
        );
    }

    /// Review 001 risk 2: a flagged run, then the moon's mass is changed and
    /// the moon removed while paused. The minimum stays in length units with
    /// no Hill conversion, infinity or NaN.
    #[test]
    fn flagged_run_then_mass_change_and_removal_drop_hill_units() {
        let sum = flagged();
        for (gm, edits) in [(6e-5, 1), (0.0, 2), (RING_MOON_MASS, 3)] {
            let (text, warn) = closest_approach(&sum, gm, edits, 1.0);
            assert!(warn);
            assert!(text.contains("4.000e-3 length units since reset"), "{text}");
            assert!(!text.contains("R_Hill"), "{text}");
            assert!(!text.contains("inf") && !text.contains("NaN"), "{text}");
        }
        // Massless fixture moon without edits: no normalization either.
        let (text, _) = closest_approach(&sum, 0.0, 0, 1.0);
        assert!(!text.contains("R_Hill") && !text.contains("inf"), "{text}");
    }

    #[test]
    fn no_minimum_yet_says_none() {
        let sum = Summary {
            min_moon_distance: f64::INFINITY,
            ..Default::default()
        };
        assert_eq!(
            closest_approach(&sum, RING_MOON_MASS, 0, 1.0),
            ("none".into(), false)
        );
    }
}
