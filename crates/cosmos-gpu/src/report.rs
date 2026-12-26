//! Labelled measurement report of a replayed ring run (milestone 2,
//! package F).
//!
//! The viewer's inspection panel and `cosmos-bench replay report` build the
//! same [`Report`] from the same inputs, so every number shown on screen is
//! also in the exported JSON with its label: observable, sample, duration,
//! control, comparator and status. Status is `pass` or `fail` only where a
//! stated criterion exists, `unknown` where none does, and `exploratory` for
//! anything measured in an edited epoch or comparing an edit with its
//! control (no protocol covers it yet).

use crate::ring::Summary;
use crate::ring_session::hill_radius;
use cosmos_core::replay::{CloseRule, Event, Header, Replay};
use cosmos_core::run4::{MoonEvent, TracerMethod};
use cosmos_core::scenario::RING_MOON_A;
use cosmos_core::timeline::Timeline;
use cosmos_reference::lanes;
use cosmos_reference::profile::RadialHistogram;
use serde::Serialize;

pub const SCHEMA: &str = "cosmos-m2-report/1";

/// Below this many control tracers in a searched bin the Poisson z of
/// `lanes::deficit` is not meaningful.
pub const MIN_POISSON_COUNT: u64 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Fail,
    Unknown,
    Exploratory,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Fail => "fail",
            Status::Unknown => "unknown",
            Status::Exploratory => "exploratory",
        }
    }
}

/// What a number means and how far it can be trusted.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Label {
    pub observable: String,
    pub sample: String,
    /// Ticks the number covers (from tick 0 of this ring to `tick`).
    pub duration_ticks: u64,
    pub control: String,
    pub comparator: String,
    pub status: Status,
}

impl Label {
    /// One line for a hover or a log.
    pub fn text(&self) -> String {
        format!(
            "observable: {}\nsample: {}\nduration: {} ticks\ncontrol: {}\ncomparator: {}\nstatus: {}",
            self.observable,
            self.sample,
            self.duration_ticks,
            self.control,
            self.comparator,
            self.status.word()
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Number(f64),
    Count(u64),
    Text(String),
}

impl Value {
    pub fn show(&self) -> String {
        match self {
            Value::Number(v) if *v == 0.0 => "0".into(),
            Value::Number(v) if (1e-2..1e5).contains(&v.abs()) => format!("{v:.4}"),
            Value::Number(v) => format!("{v:.3e}"),
            Value::Count(v) => v.to_string(),
            Value::Text(s) => s.clone(),
        }
    }
}

/// One displayed number.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Number {
    pub key: &'static str,
    pub name: &'static str,
    pub value: Value,
    pub unit: &'static str,
    pub label: Label,
}

#[derive(Clone, Debug, Serialize)]
pub struct EditOut {
    pub tick: u64,
    pub epoch: u32,
    pub mass_before: f64,
    pub mass_after: f64,
    /// Where the moon was put, when this is a move: its distance from the
    /// planet, which is also the radius of a circular orbit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_to_radius: Option<f64>,
    /// Nearest and farthest distance of a thrown moon's orbit (ADR-038).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thrown_range: Option<[f64; 2]>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RunInfo {
    pub source: String,
    pub seed: u64,
    pub tracers: u64,
    pub fixture: String,
    pub initial_hash: String,
    pub kernel: String,
    pub dt: f64,
    pub encounter_hill_factor: f64,
    pub initial_moon_mass: f64,
    pub final_tick: u64,
    pub events: usize,
    pub edits: Vec<EditOut>,
    pub recorded_revision: String,
    pub recorded_backend: String,
    pub recorded_driver: String,
}

impl RunInfo {
    pub fn new(replay: &Replay, source: &str) -> Self {
        let h = replay.header();
        let t = Timeline::new(replay);
        Self {
            source: source.into(),
            seed: h.seed,
            tracers: h.tracers,
            fixture: format!(
                "ring generator {}, seed {}, {} tracers, with moon",
                h.generator_version, h.seed, h.tracers
            ),
            initial_hash: format!("{:#018x}", h.initial_hash),
            kernel: format!(
                "{:?} (frozen), dt {:e}, 16 steps per inner orbit",
                h.kernel, h.dt
            ),
            dt: h.dt,
            encounter_hill_factor: h.encounter_hill_factor,
            initial_moon_mass: h.moon_mass,
            final_tick: replay.final_tick(),
            events: replay.events().len(),
            edits: t
                .markers
                .iter()
                .map(|m| EditOut {
                    tick: m.tick,
                    epoch: m.epoch,
                    mass_before: m.before,
                    mass_after: m.after,
                    moved_to_radius: m.moved_to,
                    thrown_range: m.thrown,
                })
                .collect(),
            recorded_revision: replay.receipt().revision.clone(),
            recorded_backend: replay.receipt().backend.clone(),
            recorded_driver: replay.receipt().driver.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Series {
    pub run: &'static str,
    /// Contract order: 300 bins, below, above, non-finite.
    pub counters: Vec<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProfileOut {
    pub tick: u64,
    pub epoch: u32,
    pub measured_by: &'static str,
    pub series: Vec<Series>,
    pub deficit_vs_control: Vec<f64>,
    pub z_vs_control: Vec<f64>,
    pub deepest_bin: usize,
    pub deepest_r: f64,
    pub deepest_deficit: f64,
    pub deepest_z: f64,
    pub bins_below_lane_z: usize,
    pub min_control_count: u64,
    pub label: Label,
}

/// Deficit summary over the lane-search range (edge bins excluded).
pub fn profile_out(
    header: &Header,
    epoch: u32,
    tick: u64,
    primary: &RadialHistogram,
    control: &RadialHistogram,
    unedited: Option<&RadialHistogram>,
) -> ProfileOut {
    let (d, z) = lanes::deficit(&primary.bins, &control.bins);
    let guard = lanes::EDGE_GUARD..lanes::BINS - lanes::EDGE_GUARD;
    let (deepest_z, i) = guard
        .clone()
        .map(|i| (z[i], i))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((0.0, 0));
    let mut series = vec![
        Series {
            run: "primary",
            counters: primary.counters(),
        },
        Series {
            run: "control",
            counters: control.counters(),
        },
    ];
    if let Some(u) = unedited {
        series.push(Series {
            run: "unedited",
            counters: u.counters(),
        });
    }
    ProfileOut {
        tick,
        epoch,
        measured_by: "GPU integer histogram of the f32 polar radius (cosmos_gpu::profile)",
        series,
        deepest_bin: i,
        deepest_r: lanes::bin_center(i),
        deepest_deficit: d[i],
        deepest_z,
        bins_below_lane_z: guard.clone().filter(|&k| z[k] < lanes::LANE_Z).count(),
        min_control_count: guard.map(|k| control.bins[k]).min().unwrap_or(0),
        deficit_vs_control: d,
        z_vs_control: z,
        label: Label {
            observable: "radial counts, 300 bins of 0.001 over [0.55, 0.85)".into(),
            sample: format!(
                "seed {}, all {} tracers, matched labels",
                header.seed, header.tracers
            ),
            duration_ticks: tick,
            control: "no-moon twin derived from the record (mass 0 from tick 0, same batches)"
                .into(),
            comparator: "primary / control − 1 per bin, Poisson z (lanes::deficit)".into(),
            status: Status::Exploratory,
        },
    }
}

/// Which run a number describes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunId {
    pub seed: u64,
    pub tracers: u64,
    pub encounter_hill_factor: f64,
}

impl From<&Header> for RunId {
    fn from(h: &Header) -> Self {
        Self {
            seed: h.seed,
            tracers: h.tracers,
            encounter_hill_factor: h.encounter_hill_factor,
        }
    }
}

/// The ring's state and diagnostics as labelled numbers. `epoch` is the
/// number of edits applied by `tick`; `edits_applied` counts those this
/// ring executed (for the Hill-radius rule).
pub fn ring_numbers(
    header: impl Into<RunId>,
    tick: u64,
    epoch: u32,
    moon_mass: f64,
    sum: &Summary,
    edits_applied: usize,
) -> Vec<Number> {
    let header: RunId = header.into();
    let edited = epoch > 0;
    let diag = if edited {
        Status::Exploratory
    } else {
        Status::Unknown
    };
    let sample = format!("seed {}, all {} tracers", header.seed, header.tracers);
    let moved = sum.close_rule.is_some();
    let since = match sum.close_rule {
        Some(CloseRule::Remove) => {
            "this GPU ring since tick 0, leaving out tracers removed near the moved moon"
        }
        Some(CloseRule::Mark) => {
            "this GPU ring since tick 0, leaving out tracers lost after passing close to the moved moon"
        }
        None => "this GPU ring since tick 0 (a seek back replays from the fixture)",
    };
    let lab = |observable: &str, comparator: &str, status: Status| Label {
        observable: observable.into(),
        sample: sample.clone(),
        duration_ticks: tick,
        control: "none".into(),
        comparator: comparator.into(),
        status,
    };
    let mut out = vec![
        Number {
            key: "tick",
            name: "Tick",
            value: Value::Count(tick),
            unit: "steps",
            label: lab("completed fixed steps", "none (state)", Status::Unknown),
        },
        Number {
            key: "epoch",
            name: "Epoch",
            value: Value::Count(epoch as u64),
            unit: "edits applied",
            label: lab(
                if moved {
                    "moon-mass edits and moon moves applied by this tick; epoch > 0 is an edited run"
                } else {
                    "moon-mass edits applied by this tick; epoch > 0 is an edited run"
                },
                "none (state)",
                diag,
            ),
        },
        Number {
            key: "moon_mass",
            name: "Moon mass",
            value: Value::Number(moon_mass),
            unit: "planet masses",
            label: lab("moon mass in force at this tick", "none (state)", diag),
        },
        Number {
            key: "unresolved_events",
            name: "Unresolved events",
            value: Value::Count(
                sum.encounter_tracers + sum.failed_tracers + sum.non_finite_tracers,
            ),
            unit: "tracers (upper bound)",
            label: lab(
                &format!(
                    "tracers flagged within {} R_Hill of the moon (the encounter fallback is not validated, so their near-moon motion is not resolved) plus tracers with a failed Kepler solve plus non-finite tracers, {since}",
                    header.encounter_hill_factor
                ),
                "none; zero is not a pass criterion",
                diag,
            ),
        },
        Number {
            key: "encounter_tracers",
            name: "Encounter-flagged tracers",
            value: Value::Count(sum.encounter_tracers),
            unit: "tracers",
            label: lab(
                &format!(
                    "tracers that came within {} R_Hill of a massive moon, {since}",
                    header.encounter_hill_factor
                ),
                "none",
                diag,
            ),
        },
        Number {
            key: "newton_failures",
            name: "Kepler-solve failures",
            value: Value::Count(sum.newton_failures),
            unit: "tracer-steps",
            label: lab(
                &format!("tracer-steps whose Newton solve did not converge, {since}"),
                "none",
                diag,
            ),
        },
        Number {
            key: "non_finite_tracers",
            name: "Non-finite tracers",
            value: Value::Count(sum.non_finite_tracers),
            unit: "tracers",
            label: lab(
                &format!("tracers whose state became NaN or infinite, {since}"),
                "none",
                diag,
            ),
        },
    ];
    if sum.close_rule == Some(CloseRule::Remove) {
        out.push(Number {
            key: "removed_tracers",
            name: "Removed tracers",
            value: Value::Count(sum.removed_tracers),
            unit: "tracers",
            label: lab(
                &format!(
                    "tracers removed for coming within {} R_Hill of the moon after it was first moved (ADR-037); a display rule, not a physical loss: real particles would scatter",
                    header.encounter_hill_factor
                ),
                "none",
                Status::Exploratory,
            ),
        });
    }
    if sum.close_rule == Some(CloseRule::Mark) {
        let factor = header.encounter_hill_factor;
        for (key, name, count, observable) in [
            (
                "marked_tracers",
                "Tracers that passed close",
                sum.marked_tracers,
                format!(
                    "tracers that have come within {factor} R_Hill of the moon since it was first moved, including lost ones (ADR-038); their exact paths are not reliable"
                ),
            ),
            (
                "lost_tracers",
                "Lost tracers",
                sum.lost_tracers,
                format!(
                    "of the tracers that came within {factor} R_Hill of the moved moon, those whose orbit became unbound or whose solve failed; they are no longer shown"
                ),
            ),
        ] {
            out.push(Number {
                key,
                name,
                value: Value::Count(count),
                unit: "tracers",
                label: lab(&observable, "none", Status::Exploratory),
            });
        }
    }
    let d = sum.min_moon_distance;
    out.push(Number {
        key: "closest_approach",
        name: "Closest approach",
        value: if d.is_finite() {
            Value::Number(d)
        } else {
            Value::Text("none recorded".into())
        },
        unit: "length units (moon's initial orbit = 1)",
        label: lab(
            &if moved {
                "smallest distance from the moon of the tracers still in the ring, since the moon was last moved or edited".to_string()
            } else {
                format!(
                    "smallest tracer–moon distance seen by the GPU kernel, updated only while the moon has mass, {since}"
                )
            },
            "none",
            diag,
        ),
    });
    // Hill radii only before any edit and with a massive moon (the
    // existing rule): otherwise the minimum's normalisation is unknown.
    let rh = hill_radius(moon_mass, RING_MOON_A);
    if edits_applied == 0 && rh > 0.0 && d.is_finite() && (d / rh).is_finite() {
        out.push(Number {
            key: "closest_approach_hill",
            name: "Closest approach",
            value: Value::Number(d / rh),
            unit: "Hill radii of the fixture moon at its orbit",
            label: lab(
                "the closest approach divided by the fixture moon's Hill radius (shown only before any edit and with a massive moon)",
                "none",
                Status::Unknown,
            ),
        });
    }
    out
}

/// The model's stated limits, reported with every measurement.
pub const MODEL_LIMITS: &[&str] = &[
    "Planet and moon are point masses; tracers are massless test particles with no self-gravity or collisions; the ring is planar.",
    "GPU integration is f32 polar Wisdom–Holman (wh_polar) at 16 steps per inner orbit. It fails the long-horizon trust gates A6/A8 (few-percent effect per E1); edited-run accuracy is not established beyond the existing 5e-6 bound at the seed-12 test card.",
    "Close encounters within the encounter radius are flagged, not resolved: no encounter fallback is validated (ADR-029 deferred).",
    "A moon-mass edit keeps positions and velocities and restarts the moon's two-body orbit with the new mass.",
    "Profiles bin the f32 polar radius; the f64 Cartesian radius can fall in a neighbouring bin within a few ulps of an edge.",
    "Deficits against the no-moon control are exploratory: no pre-registered protocol covers lane depth after an edit.",
    "Run files (format 1) carry no checksum.",
    "Development timings are not release floors (milestone 3).",
];

/// Further limits of a format 2 run, in which moving the moon removes tracers
/// (ADR-037).
pub const REMOVE_LIMITS: &[&str] = &[
    "The moon was moved by hand (exploratory, ADR-037). From the first move on, tracers that come within the encounter radius are removed. The cleared lane shows that rule; it is not a prediction of a gap.",
    "Removed tracers are missing from the radial profiles and are counted there as non-finite.",
    "This run file is format 2, because it moves the moon.",
];

/// Further limits of a run from before steps about the moons, in which the moon
/// was moved or thrown and close tracers are marked (ADR-038).
pub const MARK_LIMITS: &[&str] = &[
    "The moon was moved or thrown by hand (exploratory, ADR-038). Tracers that come within the encounter radius after that stay in the ring and are marked. Their close passes are not resolved, so their exact paths are not reliable.",
    "A moon in the ring throws out tracers that should stay. In an exploratory f64 comparison over 20 moon periods (research/notes/heavy-moon.md), the heaviest moon threw out up to 8% of the ring where almost none is really lost, and the ring's density was off by up to 40% in its worst radial bin.",
    "Lost tracers are missing from the radial profiles and are counted there as non-finite.",
    "This run was made by a version from before steps about the moons (file format 3 or 4), and is stepped as it was then.",
];

/// Further limits of a run in which a moon was moved, thrown or added and tracers
/// take steps about it when they come close (ADR-046).
pub const ABOUT_LIMITS: &[&str] = &[
    "A moon was moved, thrown or added by hand (exploratory, ADR-038). A tracer that comes close to a moon after that follows an orbit about it for that step (ADR-046). Those that come within the encounter radius are marked. The exact path of a single one is not a prediction.",
    "For the ring as a whole, EXP-055 compares with a much finer method: tracers lost and scattered far within 1 percentage point, and the number in every 0.02-wide band within 10%. That is for one to seven moons, masses up to 3e-4 of the planet and up to 100 periods after the last change, and for up to 1,000 periods only for what a moon of 1e-5 loses.",
    "Known to be wrong: in much longer runs a heavy thrown moon loses too many tracers. A moon heavier than 3e-4, which only mergers make, was not judged.",
    "Lost tracers are missing from the radial profiles and are counted there as non-finite.",
    "This run file is format 5. Versions up to 0.2.0 refuse it.",
];

/// Further limits of a run that may have several moons (ADR-040).
pub const SEVERAL_LIMITS: &[&str] = &[
    "Several moons (exploratory, ADR-040): up to eight, in one plane, pulling on each other. Their paths are computed in f64; the tracers feel each of them once a step.",
    "Two moons merge when the discs they are drawn as touch. The discs are about four times the size moons as dense as the planet would have, and wider than the distance at which they could swing each other round, so close passes mostly end in mergers. The merged moon keeps their mass and momentum; real moons may bounce, break up or be torn apart by tides.",
    "Where close moons go is chaotic: a run repeats exactly from its file, but a tiny change of the start gives another history.",
];

/// Further limits of a run in which a solid moon was moved, thrown or added.
pub const SPLASH_LIMITS: &[&str] = &[
    "A moon was moved, thrown or added by hand (exploratory, ADR-038). Tracers that come within the encounter radius after that are marked. The exact path of a single one is not a prediction.",
    "Lost tracers are missing from the radial profiles and are counted there as non-finite.",
    "This run file is format 5. Versions up to 0.2.0 refuse it.",
];

/// The further limits of a run with solid moons (ADR-043).
pub const SOLID_LIMITS: &[&str] = &[
    "Solid moons (exploratory, ADR-043): a tracer that meets a moon's disc splashes off it by a simple rule, with 20 to 60% of the speed it came with, scattered around the surface's normal. The rule is invented. Real ice would break and partly turn to vapour.",
    "Splashed tracers fly through the ring and through each other. In a dense ring they would soon hit another particle. The moon is not slowed down.",
    "Compared with steps 16 times shorter (exploratory, research/notes/solid-moons-far.md), the share of the ring that sprays onto far orbits is right within 1.5 percentage points for one moon of up to 3e-4 of the planet, for up to 100 periods. This checks the steps, not the rule.",
    "Known to be wrong: off a moon that three or more of the heaviest have merged into, far too much or too little sprays.",
];

/// While the ring stops the spray (ADR-048).
pub const DENSE_LIMITS: &[&str] = &[
    "A ring that stops the spray (exploratory, ADR-048): within four disc radii of a thrown moon, what has just splashed hits the ring with the chance that the optical depth you set gives, and both fly on with 30% of the speed between them. This rule is invented too. Real ice would shatter and partly turn to vapour.",
    "Only the ice of the present hit does this. Spray that has left the moon's surroundings and comes down later passes through the ring, and so does everything while a second moon is over the ring or time runs at 3 periods a second or more.",
];

/// What a run in which a moon was pushed from outside 1 says in place of how
/// right tests found the ring to be.
pub const OUTSIDE_LIMIT: &str = "A moon was pushed while it was outside radius 1 (exploratory, ADR-053). How right the ring as a whole is after that was only tried for one mass (research/notes/pushed-moon.md). That its path has to come within radius 1.1 is a limit of the game and says nothing about that.";

/// The limits of such a run.
pub fn from_outside(mut limits: Vec<&'static str>) -> Vec<&'static str> {
    let tests = ["EXP-055", "solid-moons-far.md"];
    limits.retain(|l| !tests.iter().any(|t| l.contains(t)));
    limits.push(OUTSIDE_LIMIT);
    limits
}

/// The further limits that go with a run's [`CloseRule`] and [`TracerMethod`].
pub fn move_limits(rule: Option<CloseRule>, method: TracerMethod) -> &'static [&'static str] {
    match (rule, method) {
        (None, _) => &[],
        (Some(CloseRule::Remove), _) => REMOVE_LIMITS,
        (Some(CloseRule::Mark), TracerMethod::Kicks) => MARK_LIMITS,
        (Some(CloseRule::Mark), TracerMethod::AboutMoons) => ABOUT_LIMITS,
        (Some(CloseRule::Mark), TracerMethod::Solid) => SPLASH_LIMITS,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub schema: &'static str,
    pub generated_by: String,
    pub run: RunInfo,
    pub machine: String,
    pub tick: u64,
    pub epoch: u32,
    pub edited_epoch: bool,
    pub numbers: Vec<Number>,
    pub profiles: Vec<ProfileOut>,
    pub limits: Vec<&'static str>,
    /// Run status worth reporting, e.g. the simulation limit (EXP-050).
    /// Absent otherwise, so ordinary reports are unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

impl Report {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        generated_by: &str,
        replay: &Replay,
        source: &str,
        machine: String,
        tick: u64,
        numbers: Vec<Number>,
        mut profiles: Vec<ProfileOut>,
    ) -> Self {
        let timeline = Timeline::new(replay);
        let epoch = timeline.epoch_at(tick);
        // Runs with several moons mark from the first tick there may be two.
        let several = replay.several().is_some();
        let rule = replay.moves().next().map(|m| m.close);
        let rule = rule.or(several.then_some(CloseRule::Mark));
        for p in profiles.iter_mut().filter(|p| timeline.moved_at(p.tick)) {
            p.label.observable.push_str(match rule {
                Some(CloseRule::Mark) => {
                    "; tracers lost after passing close to the moved moon are missing from the bins and counted as non-finite"
                }
                _ => {
                    "; tracers removed near the moved moon are missing from the bins and counted as non-finite"
                }
            });
        }
        let mut limits = MODEL_LIMITS.to_vec();
        limits.extend(move_limits(rule, replay.method()));
        if several {
            limits.extend(SEVERAL_LIMITS);
        }
        if replay.method() == TracerMethod::Solid {
            limits.extend(SOLID_LIMITS);
        }
        let dense = |e: &Event| matches!(e, Event::Moons(MoonEvent::Density { .. }));
        if replay.events().iter().any(dense) {
            limits.extend(DENSE_LIMITS);
        }
        if replay.pushes_from_outside() {
            limits = from_outside(limits);
        }
        Self {
            schema: SCHEMA,
            generated_by: generated_by.into(),
            run: RunInfo::new(replay, source),
            machine,
            tick,
            epoch,
            edited_epoch: epoch > 0,
            numbers,
            profiles,
            limits,
            status: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hill_radii_only_before_edits_with_a_massive_moon() {
        let h = Header::ring(12, 512).unwrap();
        let sum = Summary {
            min_moon_distance: 0.004,
            ..Default::default()
        };
        let has = |n: &[Number]| n.iter().any(|x| x.key == "closest_approach_hill");
        assert!(has(&ring_numbers(&h, 10, 0, 1e-5, &sum, 0)));
        assert!(!has(&ring_numbers(&h, 10, 1, 6e-5, &sum, 1)));
        assert!(!has(&ring_numbers(&h, 10, 0, 0.0, &sum, 0)));
        let none = Summary {
            min_moon_distance: f64::INFINITY,
            ..Default::default()
        };
        let n = ring_numbers(&h, 10, 0, 1e-5, &none, 0);
        assert!(!has(&n));
        let ca = n.iter().find(|x| x.key == "closest_approach").unwrap();
        assert_eq!(ca.value, Value::Text("none recorded".into()));
    }

    #[test]
    fn edited_epochs_are_exploratory_and_every_number_is_labelled() {
        let h = Header::ring(12, 512).unwrap();
        let sum = Summary {
            encounter_tracers: 2,
            failed_tracers: 1,
            min_moon_distance: 0.01,
            ..Default::default()
        };
        for (epoch, want) in [(0, Status::Unknown), (2, Status::Exploratory)] {
            let n = ring_numbers(&h, 400, epoch, 6e-5, &sum, epoch as usize);
            for x in &n {
                assert!(!x.label.observable.is_empty() && !x.label.comparator.is_empty());
                assert!(!x.label.sample.is_empty() && !x.label.control.is_empty());
                assert_eq!(x.label.duration_ticks, 400);
            }
            let u = n.iter().find(|x| x.key == "unresolved_events").unwrap();
            assert_eq!(u.value, Value::Count(3));
            assert_eq!(u.label.status, want);
        }
    }

    #[test]
    fn profile_summary_is_exploratory_and_counts_lane_bins() {
        let h = Header::ring(12, 512).unwrap();
        let mut a = RadialHistogram::empty();
        let mut b = RadialHistogram::empty();
        for i in 0..lanes::BINS {
            a.bins[i] = 1000;
            b.bins[i] = 1000;
        }
        a.bins[100] = 500;
        let p = profile_out(&h, 1, 400, &a, &b, None);
        assert_eq!(p.deepest_bin, 100);
        assert_eq!(p.bins_below_lane_z, 1);
        assert_eq!(p.label.status, Status::Exploratory);
        assert_eq!(p.series.len(), 2);
        assert_eq!(p.series[0].counters.len(), lanes::BINS + 3);
    }

    #[test]
    fn a_run_with_a_move_reports_what_its_rule_does() {
        use cosmos_core::replay::{Event, MoonMove, Receipt};
        let h = Header::ring(12, 512).unwrap();
        let hist = RadialHistogram::empty();
        let by = |m: Option<MoonMove>, sum: &Summary, method| {
            let mut events = vec![Event::Advance(100)];
            events.extend(m.map(Event::Move));
            let replay = Replay::new(h, events, Receipt::default()).unwrap();
            let replay = replay.with_method(method).unwrap();
            let n = ring_numbers(&h, 100, 0, 1e-5, sum, 0);
            let p = profile_out(&h, 0, 100, &hist, &hist, None);
            Report::new("test", &replay, "x", "m".into(), 100, n, vec![p])
        };
        let make = |m, sum: &Summary| by(m, sum, TracerMethod::Kicks);
        let plain = format!("{:?}", make(None, &Summary::default()));
        for word in ["removed", "moved_to", "lost", "thrown"] {
            // Fields that are absent from the output print as `None`.
            let shown = plain.replace("moved_to_radius: None", "");
            assert!(!shown.contains(word), "{word}: {plain}");
        }
        let count = |rep: &Report, key: &str| {
            let n = rep.numbers.iter().find(|n| n.key == key)?;
            assert_eq!(n.label.status, Status::Exploratory);
            Some(n.value.clone())
        };
        let thrown = MoonMove::thrown(100, [0.7, 0.0], [0.0, 0.1], 1e-5);
        let [near, far] = thrown.thrown_range(1e-5).unwrap();
        assert!((near - 0.7).abs() < 1e-9 && far > 0.8);
        let sum = Summary {
            close_rule: Some(CloseRule::Mark),
            marked_tracers: 77,
            lost_tracers: 5,
            ..Default::default()
        };
        let rep = make(Some(thrown), &sum);
        assert_eq!(count(&rep, "marked_tracers"), Some(Value::Count(77)));
        assert_eq!(count(&rep, "lost_tracers"), Some(Value::Count(5)));
        assert_eq!(count(&rep, "removed_tracers"), None);
        assert_eq!(rep.run.edits[0].moved_to_radius, Some(0.7));
        assert_eq!(rep.run.edits[0].thrown_range, Some([near, far]));
        assert_eq!(rep.limits.len(), MODEL_LIMITS.len() + MARK_LIMITS.len());
        assert!(rep.profiles[0].label.observable.contains("lost"));
        let new = by(Some(thrown), &sum, TracerMethod::AboutMoons);
        assert_eq!(new.limits.len(), MODEL_LIMITS.len() + ABOUT_LIMITS.len());
        assert!(new.limits.iter().any(|l| l.contains("EXP-055")));
        assert!(!rep.limits.iter().any(|l| l.contains("EXP-055")));
        // None of its cases has a moon that was pushed out there. One that was at
        // 1 then can be a little farther out in the record.
        for (r, quoted) in [(1.04, true), (1.3, false)] {
            let vel = [0.0, 0.85 / f64::sqrt(r)];
            let pos = [r, 0.0];
            let pushed = MoonMove { pos, vel, ..thrown };
            let rep = by(Some(pushed), &sum, TracerMethod::AboutMoons);
            assert_eq!(rep.limits.len(), new.limits.len());
            let quotes = rep.limits.iter().any(|l| l.contains("EXP-055"));
            assert_eq!(quotes, quoted);
            assert_eq!(rep.limits.contains(&OUTSIDE_LIMIT), !quoted);
        }
        // With solid moons there is another test that did not have it.
        let solid = from_outside(SOLID_LIMITS.to_vec());
        assert_eq!(solid[..2], SOLID_LIMITS[..2]);
        assert!(solid[2].starts_with("Known to be wrong"));
        assert_eq!(solid[3..], [OUTSIDE_LIMIT]);

        let old = MoonMove {
            close: CloseRule::Remove,
            ..MoonMove::circular(100, [0.7, 0.0], 1e-5)
        };
        let sum = Summary {
            close_rule: Some(CloseRule::Remove),
            removed_tracers: 77,
            ..Default::default()
        };
        let rep = make(Some(old), &sum);
        assert_eq!(count(&rep, "removed_tracers"), Some(Value::Count(77)));
        assert_eq!(count(&rep, "marked_tracers"), None);
        assert_eq!(rep.run.edits[0].thrown_range, None);
        assert_eq!(rep.limits.len(), MODEL_LIMITS.len() + REMOVE_LIMITS.len());
        assert!(rep.profiles[0].label.observable.contains("removed"));
    }
}
