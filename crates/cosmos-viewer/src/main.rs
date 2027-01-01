//! Cosmos Engine ring viewer (Phase 2A).
//!
//! ```text
//! cargo run --release -p cosmos-viewer                       # interactive, 1M tracers
//! cargo run --release -p cosmos-viewer -- --tracers 200000
//! cargo run --release -p cosmos-viewer -- --bench [--out baselines/phase2a-viewer.json]
//! cargo run --release -p cosmos-viewer -- --screenshot shot.png [--after 240]
//! cargo run --release -p cosmos-viewer -- --theme ice                  # ring colours: saturn, ice, grey
//! cargo run --release -p cosmos-viewer -- --run-file runs/a.cosmosrp     # path for Save/Open
//! cargo run --release -p cosmos-viewer -- --replay runs/a.cosmosrp       # replay a saved run
//! cargo run --release -p cosmos-viewer -- --tracers 100000 --frames 300 \
//!     --script-edit 100:6e-5 --script-edit 200:0 --save-on-exit runs/a.cosmosrp
//! ```
//!
//! `--turns first` goes before other programs also from behind them, and `--turns share`
//! never does (`turns.rs`); `--turns behind` also draws as rarely as behind others;
//! `--frame-log FILE` writes down where the time of every frame went (`frame_log.rs`);
//! `--frames N` exits after N frames; `--script-edit FRAME:MASS` requests a
//! moon-mass edit at that frame as the HUD's Apply button would;
//! `--script-move FRAME:X,Y` places the moon there as a drag would (ADR-037),
//! and `--script-move FRAME:X,Y,PX,PY` throws it from there with the velocity
//! (PX, PY) added to the circular one (ADR-038);
//! `--preset K` starts from the K-th preset of the Controls panel, and
//! `--follow-moon` turns the view with the first moon;
//! `--belt known` opens the asteroid belt (`belt_mode`), `--belt ASTEROIDS` a
//! made-up one, and
//! `--belt-open FILE` a saved run of it. `--belt-at SECOND:throw` throws a star,
//! `--no-break-worlds` has worlds that hit each other join, as in 0.4 (`--break-worlds`,
//! from when that was a trial, changes nothing any more),
//! `--own-system` begins with a star alone and what the player puts there,
//! and `--belt-at SECOND:fly=saturn` flies there, `fly=sun` to the Sun;
//! `--sun` shows a star by itself (`sun_mode`), and `--sun-set KEY=VALUE` sets
//! that up;
//! `--black-hole` shows a black hole by itself (`hole_mode`, a trial), and
//! `--hole-set KEY=VALUE` sets that up; key 1 there throws a star that is torn as gas
//! (`hole_gas`), with `--no-gas-star` the drawn one of 0.4 (`--gas-star`, from when that was a
//! trial, only begins at the hole);
//! `--sun-film SHOT` draws a film of the Sun without a window (`sun_film`),
//! and `--film-set KEY=VALUE` sets that up;
//! `--patch` opens the ring patch (docs/RING-PATCH.md), `--patch-set KEY=VALUE`
//! sets it up, `--patch-at SECOND:KEY=VALUE` changes it while it runs, and
//! `--patch-unpaced` does not hold it to 60 frames a second;
//! `--record FILE` records the window to a video as it runs (`record.rs`), and
//! `--record-master` does so almost without loss, to be converted afterwards;
//! `--script-moon FRAME:add,MASS,X,Y[,PX,PY]` adds a moon there, and
//! `mass,MOON,MASS`, `throw,MOON,X,Y[,PX,PY]` and `remove,MOON` change one by
//! its number, the first being 0 (ADR-040);
//! `--script-seek FRAME:TICK` seeks a replay at that frame as the timeline
//! would, `--script-count FRAME:N` picks another number of tracers, and
//! `--script-cancel FRAME` stops a seek or a load as Escape does;
//! `--script-aim FRAME:X,Y` pulls an arrow that far out of the selected moon, in
//! the ring's units, and `--script-aim FRAME:go` sends it off;
//! `--ring-at SECOND:throw=INWARD,FORWARD[,MASS]` throws a moon from beside
//! Saturn's ring, that many seconds after one has gone in, `SECOND:clip` saves a clip and
//! `SECOND:leave` leads out;
//! `--script-clip FRAME` saves a clip at that frame as its button would,
//! into `--clip-folder PATH` if given; `--compare` (or `--compare-unedited`) opens the comparison view
//! at startup; `--export-report PATH` writes the labelled report at exit; `--paused` starts paused; `--expect-tick T` makes a `--frames` run
//! succeed only if it ends at tick T (an unfinished replay is then not an
//! error);
//! `--save-on-exit PATH` saves the run when the viewer exits; `--speed X`
//! sets the initial speed in moon periods per second; `--count-steps` counts only
//! frames in which the run went on, here and for scripts. The process exits
//! with status 1 if a run error occurred, the save failed, or a replay had
//! not finished.
//!
//! A live run records its moon edits and step batches; the HUD's run-file
//! controls save it, open a saved run for faithful replay, and restart a
//! replay. Replays are checked headlessly with `cosmos-bench replay`
//! (docs/REPLAY-VERIFY.md).
//!
//! The tracer population never leaves the GPU during normal rendering: the
//! ring pass binds the simulation's output buffers directly. The only
//! per-frame transfers are the moon ephemeris window for the steps being
//! taken (tens of bytes per step), the frame uniform, and once a second a
//! 32-byte diagnostics record reduced on the GPU.

// The packaged download opens without a console window behind it.
#![cfg_attr(feature = "package", windows_subsystem = "windows")]

mod ahead;
mod aim;
mod belt_bar;
mod belt_mode;
mod bench;
mod breaking;
mod camera;
mod card;
mod clip;
mod compare;
mod curtain;
mod deeds;
mod door;
mod encbench;
mod encbench43;
mod even;
mod fatal;
mod flick;
mod flight_suns;
mod frame;
mod frame_log;
mod gpu_time;
mod guides;
mod hand;
mod hole;
mod hole_gas;
mod hole_mode;
mod hole_way;
mod hud;
mod kernels;
mod last_ring;
mod loading;
mod mp4;
mod opening;
mod pace;
mod past;
mod patch_draw;
mod patch_load;
mod patch_mode;
mod patch_pace;
mod patch_shapes;
mod presets;
mod qualify;
mod record;
mod render;
mod rewind;
#[cfg(test)]
mod ring_pictures;
mod room;
mod saturn;
mod sim;
mod slow;
mod spray;
mod sun;
mod sun_film;
mod sun_mode;
#[cfg(test)]
mod test_gpu;
mod tray;
mod turns;
mod way;
mod window_at;

use camera::Camera;
use cosmos_core::replay::{CloseRule, MoonMove};
use cosmos_core::run4::MAX_MOONS;
use cosmos_core::scenario::RingKind;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::disc_radius;
use cosmos_gpu::render::SharedAllocation;
use cosmos_reference::moons::{self, Moon};
use frame_log::{At, What};
use hand::NEW;
use loading::{Job, News};
use render::beside;
use render::stars;
use render::thrown::{self, Mark, Own};
use render::{FrameUniform, ORBIT_POINTS, Renderer, RingSource, Theme};
use sim::Clock;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

pub const SEED: u64 = 20261217;

/// A recording starts here, after the first uneven frames.
const RECORD_FROM: u64 = 60;

static PROCESS_START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// Milliseconds since `main` started.
pub fn process_ms() -> f64 {
    PROCESS_START
        .get()
        .map_or(0.0, |t| t.elapsed().as_secs_f64() * 1e3)
}
/// How close to a moon's disc a press must be to grab it, in points.
const GRAB_POINTS: f64 = 18.0;
/// A press that moves less than this, in points, is a click and leaves the moon
/// alone. A drag gives it a round orbit, whatever it had before.
const CLICK_POINTS: f64 = 8.0;
/// Radii of the discs that stand for the planet and the ring's own moon,
/// and where they touch.
const PLANET_DISC: f32 = moons::PLANET_DISC as f32;
const MOON_DISC: f32 = moons::MOON_DISC as f32;
/// Light one tracer's sprite adds at brightness 1 and the default size: the
/// sprite's falloff summed over its 1.25 px half-width.
const SPRITE_LIGHT: f32 = 1.082 * 1.25 * 1.25;

/// What a large ring is asked to draw for `camera`. At Saturn the picture itself knows
/// what stands before the ring.
fn light_view(
    camera: &Camera,
    display: &hud::Display,
    size: (u32, u32),
    tau: f64,
    at_saturn: bool,
) -> cosmos_gpu::compact::View {
    let (vp, _, _) = camera.matrices(size.0 as f32 / size.1 as f32);
    // Saturn is flat, and a ball stands for it here: the one that fits into it. The rest is
    // up to whoever draws the ring.
    let planet = if at_saturn {
        (0.902 * cosmos_core::saturn::DISC) as f32
    } else {
        PLANET_DISC
    };
    cosmos_gpu::compact::View {
        view_proj: vp.to_cols_array(),
        eye: camera.eye().to_array(),
        planet_radius: planet,
        moon_radius: MOON_DISC,
        tau,
        size,
        radial: display.color_mode == 1,
        gain: display.color_gain,
    }
}

/// How the ring's own window is seen: `n` particles on `size` pixels, of which `points` make a
/// point of the screen. `tau`: how far its sprites still have to go round.
fn ring_frame(
    camera: &Camera,
    d: &hud::Display,
    n: usize,
    size: (u32, u32),
    points: f32,
    tau: f64,
) -> FrameUniform {
    let (view_proj, right, up) = camera.matrices(size.0 as f32 / size.1 as f32);
    FrameUniform {
        view_proj,
        right,
        up,
        viewport: [size.0 as f32, size.1 as f32],
        sprite_px: d.sprite_px * points,
        tau: tau as f32,
        intensity: d.intensity,
        color_mode: d.color_mode as f32,
        color_gain: d.color_gain,
        exposure: d.exposure,
        line: [0.45, 0.55, 0.75, 0.35],
        light: d.intensity * SPRITE_LIGHT * points.powi(2)
            / (n as f32 * 1e-6)
            / cosmos_gpu::compact::UNITS as f32,
    }
}

/// What a key means while others are held.
#[derive(Debug, PartialEq)]
enum Pressed<'a> {
    Key(&'a Key),
    /// Take the last deed back.
    Undo,
    /// And do it again.
    DoAgain,
    Nothing,
}

/// With Ctrl no letter does what it does alone: whoever presses Ctrl + R wants no
/// new ring. AltGr, which many keyboards need for [ and ], comes as Ctrl and Alt.
/// A key that is held down `repeats`, and undoes only once.
fn pressed(key: &Key, held: ModifiersState, repeats: bool) -> Pressed<'_> {
    let ctrl = (held.control_key() || held.super_key()) && !held.alt_key();
    let undo = ctrl && !repeats;
    match key {
        Key::Character(c) if undo && matches!(c.as_str(), "z" | "Z") => match held.shift_key() {
            true => Pressed::DoAgain,
            false => Pressed::Undo,
        },
        Key::Character(c) if undo && matches!(c.as_str(), "y" | "Y") => Pressed::DoAgain,
        Key::Character(_) if ctrl => Pressed::Nothing,
        key => Pressed::Key(key),
    }
}

/// Seconds on the clock that times a [`Drag`]'s flick.
fn flick_time() -> f64 {
    #[cfg(test)]
    if let Some(time) = FILMED.get() {
        return time;
    }
    process_ms() * 1e-3
}

#[cfg(test)]
thread_local! {
    /// The time in a film that is drawn slower than it is shown.
    static FILMED: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

/// Points on a move's orbit, closed.
fn orbit_path(planet: f64, m: &MoonMove, mass: f64) -> Vec<[f64; 2]> {
    const POINTS: usize = 257;
    let [r, v] = [m.pos, m.vel].map(|q| cosmos_core::Vec3::new(q[0], q[1], 0.0));
    let (id, gm) = (0, mass);
    let path = cosmos_reference::moons::Moon { id, gm, r, v }.orbit_path(planet, POINTS);
    path.iter().map(|p| [p.x, p.y]).collect()
}

/// The encounter benchmark steps the simulation itself, outside the record.
const UNRECORDED_ENCOUNTER_BENCH: &str = "the encounter benchmark steps the simulation directly";

#[derive(Clone, Debug)]
pub struct Args {
    pub tracers: usize,
    pub bench: bool,
    /// EXP-040 Part E: frame budget with a CPU encounter fallback.
    pub encounter_bench: bool,
    /// EXP-043 Stage 3: moon radius (r_H), trials and trial length (s).
    pub enc_radius: Option<f64>,
    pub enc_trials: usize,
    pub enc_trial_s: f64,
    pub bench_out: PathBuf,
    /// EXP-050 addendum 1: the visibility check's negative control.
    #[cfg(feature = "validation")]
    pub hide_limit_notice: bool,
    pub screenshot: Option<PathBuf>,
    pub screenshot_after: u64,
    pub radial: bool,
    /// Ring colours by density.
    pub theme: Theme,
    /// Start from this preset, a place in [`presets::PRESETS`].
    pub preset: usize,
    /// Start as [`opening`] says, a place in [`opening::OPENINGS`].
    pub opening: Option<usize>,
    /// Turn the view with the first moon, also without a preset that does.
    pub follow: bool,
    /// Particles splash off the moons (ADR-043), as they do when the program is
    /// started without a choice.
    pub solid: bool,
    /// Moons of the ring that hit each other hard break to pieces. With `--merge-moons` they
    /// become one ball, as before.
    pub break_moons: bool,
    /// The ring stops the spray, as one of this optical depth (ADR-048).
    pub dense: Option<f64>,
    /// No slow motion when a thrown moon reaches the ring.
    pub no_slow: bool,
    /// Candidate stepping kernel (EXP-032), e.g. `X-I+X-D`.
    pub kernel: Option<cosmos_gpu::wh_x::XCfg>,
    /// Run file to replay at startup.
    pub replay: Option<PathBuf>,
    /// Initial path in the HUD's run-file box.
    pub run_file: Option<PathBuf>,
    /// Exit after this many frames.
    pub frames: Option<u64>,
    /// Go before other programs always, or never, and not only while in front.
    pub turns: Option<bool>,
    /// A script plays as if another window were in front of this one.
    pub behind: bool,
    /// Write down where the time of every frame went.
    pub frame_log: Option<PathBuf>,
    /// Scripted moon-mass edits: (frame, G·m).
    pub script_edits: Vec<(u64, f64)>,
    /// Scripted moon moves: (frame, planet-centred position, push).
    pub script_moves: Vec<(u64, [f64; 2], [f64; 2])>,
    /// Scripted changes of the moons: (frame, change).
    pub script_moons: Vec<(u64, sim::MoonChange)>,
    /// What happens in the ring at Saturn: (seconds in there, all visits together, what).
    pub ring_at: Vec<(f64, door::Cue)>,
    /// Save the run here when the viewer exits.
    pub save_on_exit: Option<PathBuf>,
    /// Initial speed in moon periods per second.
    pub speed: Option<f64>,
    /// Scripted seeks: (frame, tick).
    pub script_seeks: Vec<(u64, u64)>,
    /// Pick another number of tracers at these frames: (frame, tracers).
    pub script_counts: Vec<(u64, usize)>,
    /// Pause or play at these frames, as Space does.
    pub script_pauses: Vec<u64>,
    /// Save a clip at these frames, as its key does, and where to.
    pub script_clips: Vec<u64>,
    /// Pull the arrow this far out of the selected moon, or let go.
    pub script_aim: Vec<(u64, Option<[f64; 2]>)>,
    pub clip_folder: Option<PathBuf>,
    pub paused: bool,
    pub expect_tick: Option<u64>,
    /// Open the comparison at startup: Some(with the unedited twin).
    pub compare: Option<bool>,
    /// Write the derived control record here (validation).
    pub save_control: Option<PathBuf>,
    /// Write the labelled report here when the viewer exits.
    pub export_report: Option<PathBuf>,
    /// Cancel a running seek at these frames (as the Cancel button would).
    pub script_cancels: Vec<u64>,
    /// Interactive window size in physical pixels.
    pub window: Option<(u32, u32)>,
    /// Open the inspection panel at startup.
    pub inspect: bool,
    /// Release qualification trial (EXP-045).
    pub qualify: Option<qualify::Plan>,
    /// Record the window to a video file.
    pub record: Option<record::Plan>,
    /// End a `--frames` replay as soon as it finishes.
    pub until_finished: bool,
    /// Only frames in which the run went on count, for `--frames` and for what a script
    /// does at a frame: while a kernel is made there are hundreds in which it stands.
    pub count_steps: bool,
    /// Open the ring patch at startup.
    pub patch: Option<patch_mode::Plan>,
    /// Open the asteroid belt at startup, a trial.
    pub belt: Option<belt_mode::Plan>,
    /// Show a star by itself at startup.
    pub sun: Option<sun_mode::Plan>,
    /// Show a black hole by itself at startup, a trial.
    pub hole: Option<hole_mode::Plan>,
    /// Key 1 there throws a star that is torn as gas: not with `--no-gas-star`.
    pub gas_star: bool,
    /// Worlds that hit each other break: not with `--no-break-worlds`.
    pub breaks: bool,
    /// Draw a film of the Sun, without a window.
    pub film: Option<sun_film::Plan>,
    /// Let its frames follow each other as fast as they can, to time them.
    pub patch_unpaced: bool,
}

/// The run file that was dropped on the program, or that Windows opens with it:
/// then its path is all there is.
fn dropped(arguments: &[String]) -> Option<PathBuf> {
    match arguments {
        [path] if !path.starts_with('-') => Some(path.into()),
        _ => None,
    }
}

/// A saved run of the asteroid belt, or a journey that began there, by its name, and not
/// of a ring.
fn is_belt(path: &Path) -> bool {
    let kinds = [belt_mode::FILE, belt_mode::JOURNEY].map(|f| Path::new(f).extension());
    let same = |x: &std::ffi::OsStr| kinds.iter().flatten().any(|k| x.eq_ignore_ascii_case(k));
    path.extension().is_some_and(same)
}

fn parse_args() -> Args {
    parse(std::env::args().skip(1).collect())
}

/// What these arguments ask for.
fn parse(mut v: Vec<String>) -> Args {
    let mut a = Args {
        tracers: 1_000_000,
        bench: false,
        encounter_bench: false,
        enc_radius: None,
        enc_trials: 5,
        enc_trial_s: 30.0,
        bench_out: PathBuf::from("baselines/phase2a-viewer.json"),
        screenshot: None,
        screenshot_after: 240,
        radial: false,
        theme: Theme::default(),
        preset: 0,
        opening: None,
        follow: false,
        solid: false,
        break_moons: true,
        dense: None,
        no_slow: false,
        kernel: None,
        replay: None,
        run_file: None,
        frames: None,
        frame_log: None,
        turns: None,
        behind: false,
        script_edits: Vec::new(),
        script_moves: Vec::new(),
        script_moons: Vec::new(),
        ring_at: Vec::new(),
        save_on_exit: None,
        speed: None,
        script_seeks: Vec::new(),
        script_counts: Vec::new(),
        script_pauses: Vec::new(),
        script_clips: Vec::new(),
        script_aim: Vec::new(),
        clip_folder: None,
        paused: false,
        expect_tick: None,
        compare: None,
        save_control: None,
        export_report: None,
        script_cancels: Vec::new(),
        window: None,
        inspect: false,
        #[cfg(feature = "validation")]
        hide_limit_notice: false,
        qualify: None,
        record: None,
        until_finished: false,
        count_steps: false,
        patch: None,
        belt: None,
        sun: None,
        hole: None,
        gas_star: true,
        breaks: true,
        film: None,
        patch_unpaced: false,
    };
    let mut q_warm = 10.0;
    let mut q_trial = 30.0;
    let mut q_n = 1;
    let mut q_out = PathBuf::from("target/qualify/trial.json");
    let mut q_workload = None;
    let mut seek_flag: Option<String> = None;
    let mut rec = record::Plan {
        file: PathBuf::new(),
        seconds: 10.0,
        views: Vec::new(),
        hud: false,
        master: false,
        throws: Vec::new(),
        speeds: Vec::new(),
        rendered: false,
        shutter: 1,
        hidden: false,
        look: Default::default(),
    };
    a.opening = opening::unasked(&v);
    a.sun = sun_mode::unasked(&v);
    a.hole = hole_mode::unasked(&v);
    let file = dropped(&v);
    // Who starts the program without a choice gets moons that the ring splashes
    // off. Anything from the command line stays as it always was.
    a.solid = a.opening.is_some() || file.is_some();
    if file.is_some() {
        v.clear();
    }
    match file {
        Some(path) if is_belt(&path) => a.belt.get_or_insert_default().open = Some(path),
        file => a.replay = file,
    }
    let mut i = 0;
    while i < v.len() {
        let next = |i: usize| v.get(i + 1).cloned().expect("missing value");
        match v[i].as_str() {
            "--tracers" => {
                a.tracers = next(i).parse().expect("--tracers N");
                i += 1;
            }
            "--bench" => a.bench = true,
            "--encounter-bench" => {
                a.encounter_bench = true;
                a.tracers = 1_000_000 + 4096;
            }
            "--out" => {
                a.bench_out = PathBuf::from(next(i));
                i += 1;
            }
            "--radius" => {
                a.enc_radius = Some(next(i).parse().expect("--radius R (Hill radii)"));
                i += 1;
            }
            "--trials" => {
                a.enc_trials = next(i).parse().expect("--trials N");
                i += 1;
            }
            "--trial-secs" => {
                a.enc_trial_s = next(i).parse().expect("--trial-secs S");
                i += 1;
            }
            "--screenshot" => {
                a.screenshot = Some(PathBuf::from(next(i)));
                i += 1;
            }
            "--no-panels" => bench::hide_panels(),
            "--kernel" => {
                let k = next(i);
                a.kernel = Some(cosmos_gpu::wh_x::XCfg::parse(&k).expect("--kernel X-…"));
                i += 1;
            }
            "--color" => {
                a.radial = next(i) == "radial";
                i += 1;
            }
            "--theme" => {
                a.theme = Theme::parse(&next(i)).expect("--theme saturn|ice|grey");
                i += 1;
            }
            "--preset" => {
                let k = next(i).parse().ok();
                let k = k.filter(|k| (1..presets::PRESETS.len()).contains(k));
                a.preset = k.expect("--preset NUMBER, from 1");
                i += 1;
            }
            "--opening" => {
                let k = next(i).parse().ok().and_then(|k: usize| k.checked_sub(1));
                let k = k.filter(|k| *k < opening::OPENINGS.len());
                a.opening = Some(k.expect("--opening NUMBER, from 1"));
                i += 1;
            }
            "--follow-moon" => a.follow = true,
            "--solid" => a.solid = true,
            "--break-moons" => a.break_moons = true,
            "--merge-moons" => a.break_moons = false,
            "--dense" => {
                // Out of reach, the slider would show another number.
                let depth: f64 = next(i).parse().expect("--dense OPTICAL_DEPTH");
                a.dense = Some(depth.clamp(*hud::DEPTHS.start(), *hud::DEPTHS.end()));
                i += 1;
            }
            "--no-slow" => a.no_slow = true,
            "--patch" => drop(a.patch.get_or_insert_default()),
            "--patch-unpaced" => a.patch_unpaced = true,
            "--sun" => drop(a.sun.get_or_insert_default()),
            "--sun-set" => {
                let p = a.sun.get_or_insert_default();
                p.set(&next(i)).expect(sun_mode::Plan::USAGE);
                i += 1;
            }
            "--black-hole" => drop(a.hole.get_or_insert_default()),
            "--gas-star" => drop(a.hole.get_or_insert_default()),
            "--no-gas-star" => a.gas_star = false,
            "--hole-set" => {
                let p = a.hole.get_or_insert_default();
                p.set(&next(i)).expect(hole_mode::Plan::USAGE);
                i += 1;
            }
            "--sun-film" => {
                a.film = Some(sun_film::Plan::new(&next(i)).expect(sun_film::Plan::USAGE));
                i += 1;
            }
            "--film-set" => {
                let p = a.film.as_mut().expect("--sun-film comes first");
                p.set(&next(i)).expect(sun_film::Plan::USAGE);
                i += 1;
            }
            "--belt" => {
                let n = match next(i).as_str() {
                    "known" => None,
                    n => Some(n.parse().expect("--belt known, or --belt ASTEROIDS")),
                };
                a.belt.get_or_insert_default().asteroids = n;
                i += 1;
            }
            // They do without it.
            "--break-worlds" => {}
            "--no-break-worlds" => a.breaks = false,
            "--own-system" => a.belt.get_or_insert_default().own = true,
            "--belt-open" => {
                a.belt.get_or_insert_default().open = Some(next(i).into());
                i += 1;
            }
            "--belt-at" => {
                let p = a.belt.get_or_insert_default();
                p.set_at(&next(i)).expect(belt_mode::Plan::USAGE);
                i += 1;
            }
            "--patch-set" | "--patch-at" => {
                let p = a.patch.get_or_insert_default();
                let done = match v[i].as_str() {
                    "--patch-set" => p.set(&next(i)),
                    _ => p.set_at(&next(i)),
                };
                done.expect(patch_mode::Plan::USAGE);
                i += 1;
            }
            "--replay" => {
                a.replay = Some(PathBuf::from(next(i)));
                i += 1;
            }
            "--turns" => {
                a.turns = match next(i).as_str() {
                    "first" => Some(true),
                    "share" => Some(false),
                    "behind" => {
                        a.behind = true;
                        Some(false)
                    }
                    _ => panic!("--turns first|share|behind"),
                };
                i += 1;
            }
            "--frame-log" => {
                a.frame_log = Some(PathBuf::from(next(i)));
                i += 1;
            }
            "--frames" => {
                a.frames = Some(next(i).parse().expect("--frames N"));
                i += 1;
            }
            "--script-edit" => {
                let v = next(i);
                let (f, m) = v.split_once(':').expect("--script-edit FRAME:MASS");
                a.script_edits.push((
                    f.parse().expect("--script-edit FRAME:MASS"),
                    m.parse().expect("--script-edit FRAME:MASS"),
                ));
                i += 1;
            }
            "--script-move" => {
                let v = next(i);
                let usage = "--script-move FRAME:X,Y[,PX,PY]";
                let (f, p) = v.split_once(':').expect(usage);
                let p: Vec<f64> = p.split(',').map(|x| x.parse().expect(usage)).collect();
                let (pos, push) = match p[..] {
                    [x, y] => ([x, y], [0.0; 2]),
                    [x, y, px, py] => ([x, y], [px, py]),
                    _ => panic!("{usage}"),
                };
                a.script_moves.push((f.parse().expect(usage), pos, push));
                i += 1;
            }
            "--script-moon" => {
                let v = next(i);
                let parse = || {
                    let (f, c) = v.split_once(':')?;
                    Some((f.parse().ok()?, sim::MoonChange::parse(c)?))
                };
                let usage = || panic!("--script-moon {}", sim::MoonChange::USAGE);
                a.script_moons.push(parse().unwrap_or_else(usage));
                i += 1;
            }
            "--ring-at" => {
                let cue = door::Cue::parse(&next(i));
                a.ring_at
                    .push(cue.unwrap_or_else(|| panic!("--ring-at {}", door::Cue::USAGE)));
                i += 1;
            }
            "--script-seek" => {
                let v = next(i);
                let (f, t) = v.split_once(':').expect("--script-seek FRAME:TICK");
                a.script_seeks.push((
                    f.parse().expect("--script-seek FRAME:TICK"),
                    t.parse().expect("--script-seek FRAME:TICK"),
                ));
                i += 1;
            }
            "--script-count" => {
                let v = next(i);
                let (f, n) = v.split_once(':').expect("--script-count FRAME:N");
                a.script_counts.push((
                    f.parse().expect("--script-count FRAME:N"),
                    n.parse().expect("--script-count FRAME:N"),
                ));
                i += 1;
            }
            "--script-pause" => {
                let f = next(i).parse().expect("--script-pause FRAME");
                a.script_pauses.push(f);
                i += 1;
            }
            "--script-clip" => {
                let f = next(i).parse().expect("--script-clip FRAME");
                a.script_clips.push(f);
                i += 1;
            }
            "--script-aim" => {
                let v = next(i);
                let parse = || {
                    let (f, pull) = v.split_once(':')?;
                    let f = f.parse().ok()?;
                    if pull == "go" {
                        return Some((f, None));
                    }
                    let (x, y) = pull.split_once(',')?;
                    Some((f, Some([x.parse().ok()?, y.parse().ok()?])))
                };
                a.script_aim
                    .push(parse().expect("--script-aim FRAME:X,Y or FRAME:go"));
                i += 1;
            }
            "--clip-folder" => {
                a.clip_folder = Some(PathBuf::from(next(i)));
                i += 1;
            }
            "--record" => {
                rec.file = PathBuf::from(next(i));
                i += 1;
            }
            "--record-seconds" => {
                rec.seconds = next(i).parse().expect("--record-seconds S");
                i += 1;
            }
            "--record-view" => {
                let usage = "--record-view SECOND:YAW,PITCH,DISTANCE,FOLLOW[,SIDE,UP]";
                let v = next(i);
                let (t, p) = v.split_once(':').expect(usage);
                let mut p: Vec<f32> = p.split(',').map(|x| x.parse().expect(usage)).collect();
                if p.len() == 4 {
                    p.extend([0.0; 2]);
                }
                rec.views
                    .push((t.parse().expect(usage), p.try_into().expect(usage)));
                i += 1;
            }
            "--record-speed" => {
                let usage = "--record-speed SECOND:SPEED";
                let v = next(i);
                let (t, x) = v.split_once(':').expect(usage);
                rec.speeds
                    .push((t.parse().expect(usage), x.parse().expect(usage)));
                i += 1;
            }
            "--record-look" => {
                rec.look.set(&next(i)).expect(record::Look::USAGE);
                i += 1;
            }
            "--record-rendered" => rec.rendered = true,
            "--record-shutter" => {
                (rec.rendered, rec.shutter) = (true, next(i).parse().expect("--record-shutter N"));
                i += 1;
            }
            "--record-hidden" => (rec.rendered, rec.hidden) = (true, true),
            "--record-hud" => rec.hud = true,
            "--record-master" => rec.master = true,
            "--record-throw" => {
                let v = next(i);
                let usage = "--record-throw SECOND:OUTWARD,FORWARD";
                let (t, p) = v.split_once(':').expect(usage);
                let (o, f) = p.split_once(',').expect(usage);
                rec.throws.push((
                    t.parse().expect(usage),
                    o.parse().expect(usage),
                    f.parse().expect(usage),
                ));
                i += 1;
            }
            "--paused" => a.paused = true,
            "--seek-candidates" => {
                seek_flag = Some(next(i));
                i += 1;
            }
            "--compare" => a.compare = Some(false),
            "--inspect" => a.inspect = true,
            "--until-finished" => a.until_finished = true,
            "--count-steps" => a.count_steps = true,
            "--qualify" => {
                let w = next(i);
                q_workload = Some(qualify::Workload::parse(&w).expect(
                    "--qualify live|playback|compare1|compare2|edited|seek|stress100|stress300",
                ));
                i += 1;
            }
            "--warmup-seconds" => {
                q_warm = next(i).parse().expect("--warmup-seconds S");
                i += 1;
            }
            "--trial-seconds" => {
                q_trial = next(i).parse().expect("--trial-seconds S");
                i += 1;
            }
            "--trial" => {
                q_n = next(i).parse().expect("--trial N");
                i += 1;
            }
            "--qualify-out" => {
                q_out = PathBuf::from(next(i));
                i += 1;
            }
            "--compare-unedited" => a.compare = Some(true),
            "--script-cancel" => {
                a.script_cancels
                    .push(next(i).parse().expect("--script-cancel FRAME"));
                i += 1;
            }
            "--window" => {
                let v = next(i);
                let (w, h) = v.split_once('x').expect("--window WxH");
                a.window = Some((
                    w.parse().expect("--window WxH"),
                    h.parse().expect("--window WxH"),
                ));
                i += 1;
            }
            "--export-report" => {
                a.export_report = Some(PathBuf::from(next(i)));
                i += 1;
            }
            "--save-control" => {
                a.save_control = Some(PathBuf::from(next(i)));
                i += 1;
            }
            "--expect-tick" => {
                a.expect_tick = Some(next(i).parse().expect("--expect-tick T"));
                i += 1;
            }
            "--save-on-exit" => {
                a.save_on_exit = Some(PathBuf::from(next(i)));
                i += 1;
            }
            "--speed" => {
                a.speed = Some(next(i).parse().expect("--speed PERIODS_PER_S"));
                i += 1;
            }
            "--run-file" => {
                a.run_file = Some(PathBuf::from(next(i)));
                i += 1;
            }
            "--after" => {
                a.screenshot_after = next(i).parse().expect("--after FRAMES");
                i += 1;
            }
            // EXP-050 G2, validation builds only: lower the last supported
            // tick for this process (the same production guard refuses there).
            #[cfg(feature = "validation")]
            "--validation-hide-limit-notice" => a.hide_limit_notice = true,
            #[cfg(feature = "validation")]
            "--validation-limit" => {
                let n = next(i).parse().expect("--validation-limit TICK");
                cosmos_core::replay::set_validation_limit(n);
                eprintln!("validation build: effective last tick {n}");
                i += 1;
            }
            other => panic!("unknown argument {other}"),
        }
        i += 1;
    }
    if let Some(plan) = &mut a.belt {
        plan.breaks = a.breaks;
    }
    cosmos_gpu::ring_session::set_default_candidates(seek_candidates(seek_flag.as_deref()));
    if let Some(workload) = q_workload {
        assert!(
            !workload.needs_record() || a.replay.is_some(),
            "--qualify {workload:?} needs --replay FILE"
        );
        a.compare = workload.compare().or(a.compare);
        a.qualify = Some(qualify::Plan {
            workload,
            warmup_s: q_warm,
            trial_s: q_trial,
            trial: q_n,
            out: q_out,
        });
    }
    a.record = (!rec.file.as_os_str().is_empty()).then_some(rec);
    a
}

type PhysicsTiming = Pin<Box<dyn Future<Output = Option<f64>> + Send>>;

struct Gfx {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    ctx: GpuContext,
    renderer: Renderer,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    clock: Clock,
    in_front: bool,
    /// When the player last did something in the window.
    touched: Instant,
    /// What **R** starts again, unless the player has chosen a preset.
    opening: Option<&'static opening::Opening>,
    guides: guides::Overlay,
    camera: Camera,
    display: hud::Display,
    stats: hud::Stats,
    frame_times: std::collections::VecDeque<f64>,
    /// Every frame of a `--frames` run after the first [`SETTLE`].
    all_frame_times: Vec<f64>,
    last_frame: Instant,
    /// The last frame a large ring submitted.
    in_flight: Option<wgpu::SubmissionIndex>,
    frames: u64,
    /// The frame that a script's deeds are looked up by: none has this number twice.
    script: u64,
    /// Where the run was in the last frame that counted, with `--count-steps`.
    counted: Option<u64>,
    pending_physics: Option<(PhysicsTiming, u64)>,
    /// The same for the short steps around a moon.
    pending_spray: Option<(PhysicsTiming, u32)>,
    /// The same for placing the particles, in the exact way or the quick one.
    pending_place: Option<(PhysicsTiming, bool)>,
    last_summary: Instant,
    speed_window: (Instant, f64),
    orbit_edits: usize,
    /// The moon the view turns with, and where it was in the last frame.
    followed: Option<(u32, f64)>,
    /// The kernels that are ready for solid moons, and beside those the ones for a ring that
    /// stops the spray: plain rings, large rings.
    ready: [[kernels::Ready; 2]; 2],
    /// The same for moons that are not solid, without orbits about them and with those.
    others: [[kernels::Ready; 2]; 2],
    /// Compile those of a ring beside the window, and which one each is at.
    smiths: Vec<(kernels::Smith, kernels::Order)>,
    /// The ring has all it can need, and then come those of the planets. Whoever goes there
    /// takes them along.
    has_all: bool,
    crew: Option<ahead::Ahead>,
    /// Keeps the pictures of large rings at even times.
    even: even::Even,
    /// This frame does without the card's thread: see [`kernels::stands`].
    stands: bool,
    /// How long it has.
    wait: kernels::Wait,
    /// The ring waits for its first kernels, and there may be nothing of it to show yet.
    begins: bool,
    /// What such a frame draws the ring from.
    last_ring: Option<last_ring::LastRing>,
    mouse: (f64, f64),
    buttons: (bool, bool),
    /// Ctrl and the like, while they are down.
    held: ModifiersState,
    /// A moon that waits for a push.
    aim: Option<aim::Aim>,
    drag: Option<hand::Drag>,
    outline: hand::Outline,
    breaking: breaking::Breaking,
    /// What was clicked last in the picture, and when: twice is a double click.
    last_click: Option<(card::About, f64)>,
    /// Where the left button went down on nothing to take, until the pointer has left
    /// that place: the view does not turn before.
    press: Option<(f64, f64)>,
    /// The view stays with this moon, which was there then.
    goes_with: Option<(u32, Option<glam::Vec3>)>,
    /// The run on the screen only stands in for one that is loading.
    stands_in: bool,
    /// The runs before this one, in the ring and in Saturn's.
    past: [past::Past; 2],
    /// The last moon that ended, of which the game has spoken.
    ended: Option<cosmos_core::run4::MoonEvent>,
    /// What the hand does to time.
    hand: pace::Hand,
    /// The ring patch, while it is open.
    patch: Option<patch_mode::PatchMode>,
    /// The same on its way.
    ice: Option<Receiver<Result<Box<patch_mode::PatchMode>, String>>>,
    /// The asteroid belt, while it is open.
    belt: Option<belt_mode::BeltMode>,
    /// What the planets need is read, beside the window.
    to_planets: hole_way::Way<flight_suns::Suns>,
    /// The black hole on its way.
    to_hole: hole_way::Way<hole_mode::HoleMode>,
    /// A star thrown there is torn as gas.
    gas_star: bool,
    /// The way from there into Saturn's ring, and that ring.
    door: door::Door,
    /// A star by itself, while it is open.
    sun: Option<sun_mode::SunMode>,
    hole: Option<hole_mode::HoleMode>,
    /// Makes another one beside it.
    patch_loader: patch_load::Loader,
    /// Makes large rings and opens files beside the run on screen.
    loader: loading::Loader,
    bench: Option<bench::Recorder>,
    enc: Option<encbench::Enc>,
    qualify: Option<qualify::Driver>,
    /// Whose face each moon in the ring has.
    faces: std::cell::RefCell<thrown::Faces>,
    record: Option<record::Recorder>,
    clips: clip::Clips,
    /// The most milliseconds that the steps of one frame took, and how many they were.
    longest_steps: (f64, u64),
    /// GPU physics frame timestamps (ms) sampled in the measured window.
    qualify_physics: Vec<f64>,
    qualify_render: Vec<f64>,
    /// Fixture generation, preflight and GPU upload at startup, ms.
    clock_build_ms: f64,
    refresh_mhz: Option<u32>,
    /// Process exit status (scripted runs).
    exit_code: i32,
    finished: bool,
}

/// Frames at the start of a `--frames` run left out of its statistics: they
/// load the ring and compile kernels.
const SETTLE: u64 = 300;

impl Args {
    /// A window that is never shown: a recording, or a measurement.
    fn hidden(&self) -> bool {
        window_at::unseen() || self.record.as_ref().is_some_and(|r| r.hidden)
    }
}

/// From one picture to the next while another window is in front, and while this one is
/// minimised.
const BEHIND: Duration = Duration::from_millis(16);
const HIDDEN: Duration = Duration::from_millis(100);
/// Time in which the camera and the words in the picture have come to rest.
const STILL: Duration = Duration::from_secs(4);

/// What the window opens on instead of the ring.
enum First {
    Patch(Box<patch_mode::PatchMode>),
    Belt(Box<belt_mode::BeltMode>),
    Sun(Box<sun_mode::SunMode>),
    Hole(Box<hole_mode::HoleMode>),
}

struct App {
    args: Arc<Args>,
    gfx: Option<Gfx>,
}

/// The window's next picture, or nothing if this frame has to do without one.
fn picture(
    surface: &wgpu::Surface,
    ctx: &GpuContext,
    config: &wgpu::SurfaceConfiguration,
) -> Option<wgpu::SurfaceTexture> {
    match surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
            return Some(t);
        }
        // The card is more than a second behind, because it is slow or because
        // another program uses it too. The same picture comes in a later frame. Let
        // it catch up first, instead of giving it more to do.
        wgpu::CurrentSurfaceTexture::Timeout => {
            frame_log::note(What::Late);
            let _ = ctx.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(std::time::Duration::from_secs(1)),
            });
        }
        other => {
            fatal::if_lost(ctx);
            eprintln!("surface: {other:?}; reconfiguring");
            surface.configure(&ctx.device, config);
        }
    }
    None
}

fn poll_once(f: &mut PhysicsTiming) -> Poll<Option<f64>> {
    let mut cx = Context::from_waker(Waker::noop());
    f.as_mut().poll(&mut cx)
}

impl App {
    /// All that takes the driver a while the first time: a run with how many milliseconds
    /// it took, what draws, and what the window opens on.
    fn make(
        ctx: &GpuContext,
        args: &Args,
        format: wgpu::TextureFormat,
    ) -> ((Clock, f64), Renderer, Vec<First>) {
        let (device, queue) = (&ctx.device, &ctx.queue);
        let (clock, renderer) = std::thread::scope(|s| {
            // The run stays on this thread, for CubeCL's sake.
            let renderer = s.spawn(|| {
                let mut renderer = Renderer::new(device, queue, format);
                if args.break_moons {
                    renderer.moons_may_break(device);
                }
                renderer
            });
            let clock = Self::first_run(ctx, args);
            let renderer = renderer.join();
            let renderer = renderer.unwrap_or_else(|e| std::panic::resume_unwind(e));
            (clock, renderer)
        });
        // Some of these time the card, and so come last.
        let mut first = vec![];
        if let Some(plan) = &args.patch {
            let made = patch_mode::PatchMode::new(ctx, format, plan);
            let made = made.unwrap_or_else(|e| fatal::exit(&e));
            first.push(First::Patch(Box::new(made)));
        }
        if let Some(plan) = &args.belt {
            first.push(First::Belt(Box::new(belt_mode::BeltMode::new(ctx, plan))));
        }
        if let Some(plan) = &args.sun {
            let made = sun_mode::SunMode::new(device, queue, format, plan);
            first.push(First::Sun(Box::new(made)));
        }
        if let Some(plan) = &args.hole {
            let built_in = ctx.adapter.get_info().device_type != wgpu::DeviceType::DiscreteGpu;
            let made = hole_mode::HoleMode::new(device, queue, format, plan, built_in);
            let gas = args.gas_star && !built_in;
            let made = match gas {
                true => made.with_gas(hole_gas::card(ctx), format, plan),
                false => made,
            };
            first.push(First::Hole(Box::new(made)));
        }
        (clock, renderer, first)
    }

    fn first_run(ctx: &GpuContext, args: &Args) -> (Clock, f64) {
        let built = Instant::now();
        let clock = match &args.replay {
            Some(path) => {
                eprintln!("opening run file {}…", path.display());
                Clock::open(ctx, path)
                    .unwrap_or_else(|e| fatal::exit(&format!("cannot replay: {e}")))
            }
            None => {
                eprintln!("building {} tracers…", args.tracers);
                let mode = args.encounter_bench.then_some(UNRECORDED_ENCOUNTER_BENCH);
                Clock::new(ctx, args.tracers, SEED, args.kernel, mode, args.preset)
                    .unwrap_or_else(|e| fatal::exit(&format!("cannot start: {e}")))
            }
        };
        let mut clock = clock;
        let opening = args.opening.map(|k| &opening::OPENINGS[k]);
        let opening = opening.filter(|_| args.replay.is_none());
        // Before an opening moves its moons: after that it is too late.
        if args.solid && !clock.is_playback() {
            clock.want_solid(ctx, true);
        }
        if let Some(depth) = args.dense {
            clock.spray.depth = depth;
            clock.want_spray(ctx, true);
        }
        if let Some(o) = opening {
            o.begin(ctx, &mut clock);
        }
        let build_ms = built.elapsed().as_secs_f64() * 1e3;
        if let Some(v) = args.speed {
            clock.speed = v;
        }
        clock.paused = args.paused;
        clock.slow.on = !args.no_slow;
        if let Some(u) = args.compare
            && let Err(e) = clock.open_compare(ctx, u)
        {
            eprintln!("cannot compare: {e}");
            std::process::exit(2);
        }
        clock.sim().prepare_move(&ctx.client);
        // Its kernels are made while the curtain is up. The first picture would wait for
        // them, some 0.1 s.
        let _ = cubecl::future::block_on(ctx.client.sync());
        (clock, build_ms)
    }

    fn init(&mut self, el: &ActiveEventLoop) {
        let since = Instant::now();
        let fixed = self.args.bench || self.args.encounter_bench || self.args.qualify.is_some();
        let size = if fixed {
            PhysicalSize::new(1920, 1080)
        } else {
            let (w, h) = self.args.window.unwrap_or((1600, 960));
            PhysicalSize::new(w, h)
        };
        let window = Arc::new(
            window_at::create(
                el,
                Window::default_attributes()
                    .with_title("Cosmos Engine · ring")
                    .with_inner_size(size)
                    // At 150% display scaling the panels hide most of the ring
                    // in a window of the default size.
                    .with_maximized(cfg!(feature = "package") && self.args.window.is_none())
                    // A run from a script leaves the keyboard to whoever is
                    // using the computer.
                    .with_active(self.args.frames.is_none() && !self.args.hidden())
                    .with_visible(!self.args.hidden())
                    .with_resizable(!fixed),
            )
            .expect("window"),
        );
        let mut desc = wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(
            el.owned_display_handle(),
        ));
        desc.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(desc);
        let surface = instance
            .create_surface(window.clone())
            .unwrap_or_else(|e| fatal::no_gpu(&e.to_string()));
        let ctx = cubecl::future::block_on(GpuContext::from_instance(instance, Some(&surface)))
            .unwrap_or_else(|e| fatal::no_gpu(&e.to_string()));
        let caps = surface.get_capabilities(&ctx.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let present_mode = if self.args.bench || self.args.encounter_bench {
            wgpu::PresentMode::AutoNoVsync
        } else {
            wgpu::PresentMode::AutoVsync
        };
        let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        if caps.usages.contains(wgpu::TextureUsages::COPY_SRC) {
            usage |= wgpu::TextureUsages::COPY_SRC;
        }
        let inner = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage,
            format,
            width: inner.width.max(1),
            height: inner.height.max(1),
            present_mode,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        window_at::the_card_draws();
        surface.configure(&ctx.device, &config);
        if let Some(file) = &self.args.frame_log {
            frame_log::begin(file, &ctx.device, &ctx.queue);
        }
        let egui_ctx = egui::Context::default();
        hud::style(&egui_ctx);
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(ctx.device.limits().max_texture_dimension_2d as usize),
        );
        let mut egui_renderer = egui_wgpu::Renderer::new(&ctx.device, format, Default::default());
        let mut curtain = curtain::Curtain {
            window: &window,
            surface: &surface,
            ctx: &ctx,
            config: &config,
            egui: &egui_ctx,
            painter: &mut egui_renderer,
            shows: !(fixed || self.args.hidden() || self.args.record.is_some()),
            since,
        };
        let (args, beside) = (Arc::clone(&self.args), ctx.clone());
        let gas_star = args.gas_star;
        let ((clock, clock_build_ms), renderer, first) =
            curtain.during(move || Self::make(&beside, &args, format));
        let clock_preset = clock.preset;
        let breaking = {
            let film = self.args.record.as_ref().is_some_and(|r| r.rendered);
            breaking::Breaking::new(&ctx, self.args.break_moons, film, clock.n)
        };
        let opening = self.args.opening.map(|k| &opening::OPENINGS[k]);
        let opening = opening.filter(|_| self.args.replay.is_none());
        let adapter = ctx.adapter_summary();
        let bench = self.args.bench.then(bench::Recorder::new);
        let enc = self
            .args
            .encounter_bench
            .then(|| match self.args.enc_radius {
                None => encbench::Enc::E40(encbench::EncBench::new(self.args.tracers - 4096)),
                Some(r) => encbench::Enc::E43(encbench43::EncBench43::new(
                    self.args.tracers - 4096,
                    r,
                    self.args.enc_trials,
                    self.args.enc_trial_s,
                )),
            });
        let mut stats = hud::Stats {
            present_mode: format!("{present_mode:?}"),
            ..Default::default()
        };
        stats.surface = (config.width, config.height);
        let refresh_mhz = window
            .current_monitor()
            .and_then(|m| m.refresh_rate_millihertz());
        // The window hears of its first turn in front, if it has one.
        turns::go_first(self.args.turns == Some(true));
        self.gfx = Some(Gfx {
            window,
            surface,
            config,
            ctx,
            renderer,
            egui_ctx,
            egui_state,
            egui_renderer,
            in_front: !self.args.behind,
            touched: Instant::now(),
            guides: guides::Overlay::new(clock.dt()),
            opening,
            camera: Camera::new(),
            display: hud::Display {
                color_mode: self.args.radial as u32,
                theme: self.args.theme,
                follow: self.args.follow
                    || presets::PRESETS[clock_preset].follow
                    || opening.is_some(),
                solid: self.args.solid,
                wants_solid: self.args.solid,
                breaks: breaking.is_on(),
                run_path: self
                    .args
                    .run_file
                    .as_ref()
                    .or(self.args.replay.as_ref())
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| hud::Display::default().run_path),
                adapter: adapter.clone(),
                inspect: self.args.inspect,
                details: fixed || self.args.inspect,
                #[cfg(feature = "validation")]
                hide_limit_notice: self.args.hide_limit_notice,
                show_hud: self.args.record.as_ref().is_none_or(|r| r.hud) && opening.is_none(),
                bare: self.args.record.as_ref().is_some_and(|r| !r.hud),
                show_guides: self.args.record.as_ref().is_none_or(|r| r.hud) && opening.is_none(),
                guide: opening.map(|o| opening::Guide::new(o, &clock)),
                ..Default::default()
            },
            clock,
            stats,
            frame_times: Default::default(),
            all_frame_times: Vec::new(),
            last_frame: Instant::now(),
            in_flight: None,
            frames: 0,
            script: 0,
            counted: None,
            pending_physics: None,
            pending_spray: None,
            pending_place: None,
            last_summary: Instant::now(),
            speed_window: (Instant::now(), 0.0),
            orbit_edits: usize::MAX,
            followed: None,
            ready: Default::default(),
            others: Default::default(),
            smiths: vec![],
            has_all: false,
            crew: None,
            stands: false,
            wait: Default::default(),
            even: Default::default(),
            begins: false,
            last_ring: None,
            mouse: (0.0, 0.0),
            buttons: (false, false),
            held: ModifiersState::empty(),
            aim: None,
            drag: None,
            outline: Default::default(),
            breaking,
            last_click: None,
            press: None,
            goes_with: None,
            stands_in: false,
            past: Default::default(),
            ended: None,
            hand: pace::Hand::default(),
            patch: None,
            ice: None,
            belt: None,
            to_planets: Default::default(),
            to_hole: Default::default(),
            gas_star,
            door: Default::default(),
            sun: None,
            hole: None,
            patch_loader: Default::default(),
            loader: Default::default(),
            bench,
            enc,
            qualify: self.args.qualify.clone().map(qualify::Driver::new),
            faces: Default::default(),
            record: None,
            clips: clip::Clips::new(self.args.clip_folder.clone()),
            longest_steps: (0.0, 0),
            qualify_physics: Vec::new(),
            qualify_render: Vec::new(),
            clock_build_ms,
            refresh_mhz,
            exit_code: 0,
            finished: false,
        });
        if let (Some(g), Some(plan)) = (self.gfx.as_mut(), &self.args.record) {
            let (look, d) = (&plan.look, &mut g.display);
            d.exposure = look.exposure.unwrap_or(d.exposure);
            d.intensity = look.brightness.unwrap_or(d.intensity);
            d.sprite_px = look.sprite.unwrap_or(d.sprite_px);
            d.show_orbit &= !look.no_orbit;
            d.flash &= !look.no_flash;
            if let Some(lens) = look.lens {
                g.camera.fov_y = lens.to_radians();
            }
        }
        let g = self.gfx.as_mut().expect("just made");
        for place in first {
            match place {
                First::Patch(made) => g.open_patch(*made),
                First::Belt(made) => g.open_belt(*made),
                First::Sun(made) => g.open_sun(*made),
                First::Hole(made) => g.open_hole(*made),
            }
        }
    }
}

impl Gfx {
    /// The number of what is on the screen in [`frame_log::PLACES`].
    fn place(&self) -> usize {
        match () {
            () if self.clips.saving() => 6,
            () if self.sun.is_some() => 5,
            () if self.belt.as_ref().is_some_and(|b| b.is_at_sun()) => 5,
            () if self.hole.is_some() => 4,
            () if self.is_among_planets() => 1,
            () if self.patch.is_some() => 3,
            () if self.door.is_inside() => 2,
            () => 0,
        }
    }

    /// The run is paused, and nobody has done anything for a while: every picture would
    /// be like the last one.
    fn stands_still(&self) -> bool {
        let busy = self.clock.seeking() || self.loader.is_loading() || self.clips.saving();
        let held = self.aim.is_some() || self.drag.is_some();
        self.clock.paused
            && !(busy || held)
            && matches!(self.place(), 0 | 2)
            && self.touched.elapsed() > STILL
    }

    fn resize(&mut self, w: u32, h: u32) {
        // Windows also says so when nothing has changed, as before the first picture, and
        // whoever sets up the surface again waits until the card is idle: some 50 ms.
        if w == 0 || h == 0 || (w, h) == (self.config.width, self.config.height) {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.ctx.device, &self.config);
        frame_log::note(What::Resized);
        self.stats.surface = (w, h);
    }

    fn update_orbit(&mut self) {
        let sim = self.clock.sim();
        let paths: Vec<cosmos_core::Vec3> = if let Some(m) = sim.moons() {
            // They pull on each other, so their orbits keep changing.
            let gm = m.gm_central;
            let now = sim.shown_moons(self.clock.tau());
            let each = now.iter();
            each.flat_map(|x| x.orbit_path(gm, ORBIT_POINTS)).collect()
        } else {
            if self.orbit_edits == sim.edits.len() {
                return;
            }
            let tb = sim.two_body;
            let step = tb.orbit.period() / (ORBIT_POINTS - 1) as f64;
            let at = |i| tb.relative(tb.epoch + step * i as f64).expect("orbit");
            (0..ORBIT_POINTS).map(at).collect()
        };
        // A run with several moons may be followed by one with one.
        self.orbit_edits = match sim.moons() {
            Some(_) => usize::MAX,
            None => sim.edits.len(),
        };
        let paths: Vec<[f32; 3]> = paths
            .iter()
            .map(|r| [r.x as f32, r.y as f32, r.z as f32])
            .collect();
        self.renderer.set_orbit(&self.ctx.queue, &paths);
    }

    /// See to it that the kernels a ring needs are compiled before it needs them, for any
    /// number of moons. Writes nothing.
    fn prepare_moons(&mut self, args: &Args) {
        self.has_all = false;
        let sim = self.clock.sim();
        let measured = self.bench.is_some() || self.enc.is_some() || self.qualify.is_some();
        if measured {
            return;
        }
        // Also while another ring is loading: until then the smith counts as at work, and
        // every picture would be kept for the next.
        for (smith, order) in &mut self.smiths {
            if let Some(more) = smith.finished() {
                // It knows which of them it is for.
                let all = self.ready.iter_mut().chain(&mut self.others).flatten();
                all.for_each(|ready| ready.done(*order, more));
            }
        }
        // A small ring may only stand in for one that is loading.
        if self.loader.is_loading() {
            return;
        }
        let rehearsed = sim.is_compact() && self.loader.rehearses();
        // A video shows every moment, and so waits for the kernels.
        let beside = args.record.is_none() && self.record.is_none();
        let large = sim.is_compact() as usize;
        let solid = sim.is_solid();
        if !solid && rehearsed {
            self.clock.room_for = MAX_MOONS;
            self.has_all = true;
            return;
        }
        // Before the first throw a ring has the moon it was made with.
        let now = self.clock.moon_count();
        let (plain, dense) = match (solid, sim.is_near()) {
            (true, _) => self.ready[large].split_at_mut(1),
            (false, false) => self.others[large].split_at_mut(1),
            (false, true) => {
                let (kicks, about) = self.others[large].split_at_mut(1);
                (about, kicks)
            }
        };
        let (plain, dense) = (&mut plain[0], &mut dense[0]);
        // The ones for the spray only once a moon ploughs through the ring.
        let sprays = solid && self.clock.spray.is_needed();
        // A moon that is not solid and that nobody has touched needs none.
        let changes = self.clock.pending_gm.is_some() || !self.clock.pending_moons.is_empty();
        let touched = solid || changes || sim.moon_moved() || self.clock.is_playback();
        let mut lacks = touched && !plain.is(now);
        let goes = |c: &sim::MoonChange| matches!(c, sim::MoonChange::Remove { .. });
        let fewer = self.clock.pending_moons.iter().any(goes);
        lacks |= fewer && !plain.is(now.saturating_sub(1));
        // A moon more waits for its kernels, and never the ring for it. A video
        // waits for all.
        let has = |m: &usize| plain.is(*m) && (!sprays || dense.is(*m));
        self.clock.room_for = match beside {
            true => now + (now + 1..=MAX_MOONS).take_while(has).count(),
            false => MAX_MOONS,
        };
        let sim = self.clock.sim();
        // Each number of moons has all it needs before the next one gets any.
        let order = kernels::order(now, self.clock.recorded());
        let place = |m: usize| order.iter().position(|&o| o == m);
        let next = |plain: &kernels::Ready, dense: &kernels::Ready| {
            let dense = dense.next(&order).filter(|_| sprays);
            match (plain.next(&order), dense) {
                (Some(p), Some(d)) if place(d.moons) < place(p.moons) => Some((d, true)),
                (Some(p), _) => Some((p, false)),
                (None, d) => d.map(|d| (d, true)),
            }
        };
        if (0..=MAX_MOONS).all(|m| has(&m)) {
            self.has_all = true;
            return;
        }
        for (moons, ploughs) in self.clock.soon() {
            lacks |= touched && !plain.is(moons) || ploughs && sprays && !dense.is(moons);
        }
        if beside {
            frame_log::note(What::Kernels);
            for seat in 0..kernels::crew() {
                if self.smiths.get(seat).is_some_and(|s| s.0.is_busy()) {
                    continue;
                }
                let Some((order, spray)) = next(plain, dense) else {
                    break;
                };
                if seat == self.smiths.len() {
                    self.smiths
                        .push((kernels::Smith::at(&self.ctx, seat), order));
                }
                let (smith, at) = &mut self.smiths[seat];
                smith.order(kernels::Kernel::of(sim, order.moons, order.form, spray));
                *at = order;
                [&mut *plain, &mut *dense][spray as usize].ask(order);
            }
            // Without its own nothing moves. The very first picture may have no ring
            // to show yet, every other one has the last.
            self.stands |= lacks;
            self.begins = lacks;
            return;
        }
        // One a frame, and not where the window would show it.
        if (lacks || self.frames.is_multiple_of(20) && self.clock.slow.active().is_none())
            && let Some((order, spray)) = next(plain, dense)
        {
            frame_log::note(What::Kernels);
            let client = &self.ctx.client;
            let more = solid && sim.prepare_solid(client, order.moons, order.form, spray);
            if !solid {
                sim.prepare_moons(client, order.moons);
            }
            let ready = if spray { dense } else { plain };
            ready.ask(order);
            ready.done(order, more);
        }
    }

    /// Whoever plays at the ring may go to the planets next: once the ring has all of its own,
    /// their kernels are made beside it.
    fn prepare_planets(&mut self, args: &Args) {
        let played = args.record.is_none() && self.belt.is_none() && args.belt.is_none();
        if !self.has_all || !played {
            return;
        }
        let start =
            || cosmos_reference::planets::whole_on(0, 1, cosmos_reference::planets::today());
        let crew = self.crew.get_or_insert_with(|| ahead::Ahead::new(&start()));
        if !crew.is_done() {
            frame_log::note(What::Kernels);
            crew.tend(&self.ctx);
        } else if args.breaks {
            crew.tend_hits(&self.ctx, self.config.format);
        }
    }

    /// Turn the view as far as the selected moon has gone round since the last
    /// frame. The user can still turn it further. This frame's `budget` is
    /// still to be stepped, and a large ring needs its view before that.
    fn follow_moon(&mut self, budget: u64) {
        let id = match self.goes_with {
            Some((id, _)) => Some(id),
            None => self.clock.selected().map(|m| m.id),
        };
        let place = |ahead: f64| {
            let all = self.clock.sim().shown_moons(ahead);
            all.iter().find(|m| Some(m.id) == id).map(|m| m.r)
        };
        let round = |r: cosmos_core::Vec3| (id.unwrap_or_default(), r.y.atan2(r.x));
        let steps = self.clock.due(budget) as f64;
        let there = place(steps * self.clock.dt() + self.clock.tau_after(budget));
        let now = there.map(round);
        let angle = |ahead: f64| place(ahead).map(round);
        // In a new run nothing has been drawn yet.
        if let (Some((a, from)), Some((b, to))) = (self.followed.or_else(|| angle(0.0)), now)
            && a == b
            && (self.display.follow || self.goes_with.is_some())
        {
            let turn = self.camera.turn as f64 + to - from;
            self.camera.turn = turn.rem_euclid(std::f64::consts::TAU) as f32;
        }
        self.followed = now;
        self.stay_with(there);
    }

    /// Look at the moon that the view stays with, which is `there`, and at what it has
    /// become part of once it ran into another one.
    fn stay_with(&mut self, there: Option<cosmos_core::Vec3>) {
        let Some((id, was)) = self.goes_with else {
            return;
        };
        let Some(r) = there else {
            let last = self.clock.run.backend().last_ended;
            self.goes_with = match last {
                Some(cosmos_core::run4::MoonEvent::Ended {
                    id: gone,
                    how: cosmos_core::run4::End::Merged { into },
                    ..
                }) if gone == id => Some((into, None)),
                _ => None,
            };
            return;
        };
        // The poses know nothing of the turn.
        let at = glam::Vec3::new(r.x as f32, r.y as f32, 0.0);
        let at = glam::Quat::from_rotation_z(-self.camera.turn) * at;
        // So the view can be moved beside it, and moves on with it.
        let by = was.map_or(at - self.camera.goal.target, |was| at - was);
        self.camera.goal.target += by;
        if was.is_some() {
            self.camera.now.target += by;
        }
        self.goes_with = Some((id, Some(at)));
    }

    /// Show moon `id` from close by, and stay with it.
    pub(crate) fn go_there(&mut self, id: u32) {
        self.display.front.card = None;
        self.clock.selected = id;
        self.goes_with = Some((id, None));
        self.camera.calm = 1.0;
        if let Some(g) = self.display.guide.as_mut() {
            g.leave_camera();
        }
        let up = if self.camera.goal.pitch < 0.0 {
            -1.0
        } else {
            1.0
        };
        (self.camera.goal.distance, self.camera.goal.pitch) = (0.55, 0.3 * up);
        self.camera.roll.level();
    }

    /// The small piece of ring, from up close.
    pub(crate) fn see_the_ice(&mut self) {
        if self.door.is_inside() {
            return;
        }
        self.display.start_error = None;
        self.stop_loading();
        self.end_aim(false);
        if self.ice.is_some() {
            return;
        }
        let (hole, planets) = (&mut self.to_hole, &mut self.to_planets);
        hole_way::only(hole_way::Door::Ice, &mut self.ice, hole, planets);
        // It takes a moment, and longer the first time.
        let (tell, ice) = std::sync::mpsc::channel();
        let (ctx, format) = (self.ctx.clone(), self.config.format);
        beside::spawn(move || {
            let plan = patch_mode::Plan::default();
            let made = kernels::beside(|| patch_mode::PatchMode::new(&ctx, format, &plan));
            // Nobody waits for it once the window is closed.
            let _ = tell.send(made.map(Box::new));
        });
        self.ice = Some(ice);
    }

    /// Go to the ice once it is there.
    fn arrive_at_the_ice(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let Some(ice) = &self.ice else { return };
        let made = match ice.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("It could not be made.".into()),
            Ok(made) => made,
        };
        self.ice = None;
        match made {
            Ok(patch) => self.open_patch(*patch),
            Err(e) => {
                let text = format!("The ring patch did not open. {e}");
                self.display.start_error = Some(text);
            }
        }
    }

    /// Without the panels the picture makes room for the buttons at the bottom. Not at
    /// Saturn, which fills it: there the far side of the ring would go out of it at the top.
    fn lift_view(&mut self, dt: f32) {
        let screen = self.egui_ctx.content_rect();
        let bare = self.display.bare || self.door.is_inside();
        let free = !self.display.show_hud && !bare && screen.height() > 1.0;
        let lift = match free {
            true => frame::lift(screen),
            false => 0.0,
        };
        let dt = (self.frames > 2).then_some(dt);
        self.camera.lift_to(lift, dt);
    }

    /// When a moon has just ended, say how.
    fn tell_of_ends(&mut self) {
        let last = self.clock.run.backend().last_ended;
        let passes = self.clock.seeking() || self.clock.landed_this_frame();
        if std::mem::replace(&mut self.ended, last) == last || passes {
            return;
        }
        // The first words of the game are others.
        let guided = self.display.guide.as_ref().is_some_and(|g| !g.is_over());
        if let Some(e) = last
            && !guided
            && let Some(text) = frame::ended(&e)
        {
            let undo = self.clock.can_undo().is_some();
            self.display
                .front
                .say(text, undo.then_some(frame::Then::Undo));
        }
    }

    /// This frame's view of a large ring, for the pass that draws it.
    fn light_view(&self, size: (u32, u32), tau: f64) -> cosmos_gpu::compact::View {
        let at_saturn = self.door.is_inside();
        light_view(&self.camera, &self.display, size, tau, at_saturn)
    }

    fn frame_stats(&mut self, real_dt: f64) {
        self.frame_times.push_back(real_dt * 1e3);
        while self.frame_times.len() > 240 {
            self.frame_times.pop_front();
        }
        let mut v: Vec<f64> = self.frame_times.iter().copied().collect();
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        v.sort_by(f64::total_cmp);
        let q = |p: f64| v[((v.len() as f64 * p).ceil() as usize).clamp(1, v.len()) - 1];
        self.stats.frame_ms_mean = mean;
        self.stats.frame_ms_p95 = q(0.95);
        self.stats.frame_ms_p99 = q(0.99);
        self.stats.fps = 1e3 / mean;
    }

    fn redraw(&mut self, el: &ActiveEventLoop, args: &Args) {
        // A large ring's frame is mostly GPU time. Queuing several and then
        // waiting for all of them shows as a few quick frames and a long one,
        // so the next frame starts when the last one is done.
        if let Some(index) = self.in_flight.take() {
            let _ = self.ctx.device.poll(wgpu::PollType::Wait {
                submission_index: Some(index),
                timeout: None,
            });
        }
        frame_log::now(At::Held);
        // At any other pace the video would skip a frame now and then.
        if let Some(r) = &self.record {
            patch_mode::hold_until(self.last_frame + r.until_next());
        }
        frame_log::now(At::Loads);
        frame_log::note_if(self.loader.is_loading(), What::Loading);
        let now = Instant::now();
        let dispatches0 = self.clock.dispatches();
        let real_dt = (now - self.last_frame).as_secs_f64();
        let real_dt = self
            .record
            .as_ref()
            .map_or(real_dt, |r| r.since_last(real_dt));
        self.last_frame = now;
        let tick = args.count_steps.then(|| self.clock.run.tick());
        self.script = u64::MAX;
        if tick.is_none() || self.counted != tick {
            self.counted = tick;
            self.frames += 1;
            self.script = self.frames;
        }
        if self.frames > 2 {
            self.frame_stats(real_dt);
            if args.frames.is_some() && self.frames > SETTLE {
                self.all_frame_times.push(real_dt * 1e3);
            }
        }
        if let Err(e) = self.begin_recording(args) {
            return self.record_failed(el, e);
        } else if let Some(r) = self.record.as_mut() {
            let throw = r.tick(real_dt);
            // It follows and throws the first moon.
            let moons = self.clock.sim().shown_moons(self.clock.tau());
            let (id, gm, at) = moons
                .first()
                .map_or((0, 0.0, cosmos_core::Vec3::ZERO), |m| (m.id, m.gm, m.r));
            if let Some(v) = r.speed() {
                self.clock.speed = v;
            }
            if let Some([yaw, pitch, distance, follow, side, up]) = r.view() {
                // The sunlight turns with the camera's own axes, and nothing else is
                // to be seen of that.
                let turn = r.look().sun.unwrap_or(0.0).to_radians();
                self.camera.turn = turn;
                let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
                let past = glam::Vec3::new(-sy, cy, 0.0) * side
                    + glam::Vec3::new(-sp * cy, -sp * sy, cp) * up;
                let target = glam::Vec3::new(at.x as f32, at.y as f32, 0.0) * follow;
                self.camera.goal = camera::Pose {
                    target: glam::Quat::from_rotation_z(-turn) * (target + past * distance),
                    yaw: yaw - turn,
                    pitch,
                    distance,
                };
                self.camera.now = self.camera.goal;
            }
            if let Some((outward, forward)) = throw
                && !moons.is_empty()
            {
                let radius = at.x.hypot(at.y);
                let v = (gm + 1.0).sqrt() / (radius * radius.sqrt());
                let push = [
                    v * (outward * at.x - forward * at.y),
                    v * (outward * at.y + forward * at.x),
                ];
                let pos = [at.x, at.y];
                let throw = sim::MoonChange::Throw { id, pos, push };
                self.clock.pending_moons.push(throw);
            }
        }
        // Scripted edits enter exactly like the HUD's Apply button.
        for &(f, gm) in &args.script_edits {
            if f == self.script {
                self.clock.pending_gm = Some(gm);
            }
        }
        for &(f, pos, push) in &args.script_moves {
            if f == self.script {
                let throw = sim::MoonChange::Throw { id: 0, pos, push };
                self.clock.pending_moons.push(throw);
            }
        }
        for &(f, change) in &args.script_moons {
            if f == self.script {
                self.clock.pending_moons.push(change);
            }
        }

        self.play_inside(&args.ring_at, real_dt);

        // Scripted seeks enter exactly like the timeline's seek.
        for &(f, k) in &args.script_seeks {
            if f == self.script {
                self.seek(k);
            }
        }
        for &(f, pull) in &args.script_aim {
            if f == self.script {
                self.script_aim(pull);
            }
        }
        if args.script_cancels.contains(&self.script) {
            self.stop();
        }
        if args.script_pauses.contains(&self.script) {
            self.clock.toggle_pause();
        }
        for &(f, n) in &args.script_counts {
            if f == self.script {
                self.queue(Job::Start(n, self.clock.preset));
            }
        }
        self.loader.frame(real_dt);
        let ready = std::mem::take(&mut self.begins) || self.last_ring.is_some();
        self.stands = kernels::stands(ready);
        if !self.stands {
            self.take_loaded();
        }
        self.arrive_at_the_ice();
        let sync0 = self.clock.sync.ms;
        if let Some(q) = self.qualify.as_mut() {
            let counters = qualify::Counters {
                sync_calls: self.clock.sync.calls,
                sync_ms: self.clock.sync.ms,
                readback_bytes: self.clock.sync.readback_bytes,
                upload_bytes: self.clock.upload_bytes(),
                upload_wrapped: false,
                analytic_upload_bytes: self.clock.analytic_upload_bytes(),
                dispatches: self.clock.dispatches(),
                steps: 0,
                moon_periods: 0.0,
            };
            let req = q.tick(real_dt, &mut self.clock, &mut self.camera, counters);
            let done = q.done;
            match req {
                qualify::Request::None => {}
                qualify::Request::Seek(k) => self.seek(k),
                qualify::Request::Cancel => {
                    self.clock.cancel_seek();
                }
            }
            if done {
                self.finish_qualify(el);
                return;
            }
        }

        // Benchmark script drives speed and camera; otherwise the user does.
        if let Some(b) = self.bench.as_mut() {
            match b.tick(real_dt, &mut self.clock, &mut self.camera) {
                bench::Tick::Continue => {}
                bench::Tick::Finished => {
                    let summary = self.clock.sim().summary(&self.ctx.client);
                    b.write(
                        args,
                        &self.stats,
                        &self.ctx.adapter_summary(),
                        &self.clock,
                        &summary,
                    );
                    if args.screenshot.is_none() {
                        el.exit();
                        return;
                    }
                }
            }
        }
        self.camera.update(real_dt as f32);
        self.lift_view(real_dt as f32);
        if self.door.is_inside() && !self.turn_ring(real_dt) {
            return;
        }
        // A recording of the opening starts with it.
        if let Some(g) = self.display.guide.as_mut()
            && (args.record.is_none() || self.record.is_some())
        {
            let over = g.is_over();
            let thrown = g.tick(real_dt, &mut self.clock, &mut self.camera);
            self.display.front.untold |= g.is_over() && !over;
            self.display.follow &= !thrown;
        }
        self.prepare_moons(args);
        self.prepare_planets(args);
        let stands = self.stands;
        frame_log::note_if(stands, What::Stands);

        // Physics: whole steps only, fixed dt; timing sampled without blocking.
        // Every step and edit goes through the clock's run, which records it
        // (or replays a saved run in whole recorded batches).
        let seeking_before = self.clock.seeking();
        frame_log::now(match seeking_before {
            true => At::Replay,
            false => At::Steps,
        });
        let steps = if stands {
            0
        } else if let Some(e) = self.enc.as_mut() {
            self.camera.goal.yaw += (0.15 * real_dt) as f32;
            let ring = self
                .clock
                .run
                .unrecorded_backend_mut()
                .expect("the encounter benchmark runs unrecorded");
            e.physics(&self.ctx, &mut ring.sim)
        } else {
            if self.clock.spray_begins() {
                self.clock.want_spray(&self.ctx, true);
            }
            let scripted = args.record.is_some() || self.bench.is_some() || self.qualify.is_some();
            self.clock.hand = match scripted {
                true => 1.0,
                false => self.hand_on_time(real_dt),
            };
            let renderer = &self.renderer;
            let faces = &self.faces;
            let axes = |o: &mut Own| {
                faces.borrow().put_on(std::slice::from_mut(o));
                renderer.axes_of(o)
            };
            if !self.door.is_inside() {
                self.breaking.go(&mut self.clock, axes);
            }
            // Before a recording begins, frames of any length pass. The opening is not to run away
            // from it meanwhile.
            let early = args.record.is_some() && self.record.is_none() && !args.count_steps;
            let waits = early
                && (self.display.guide.as_ref())
                    .is_some_and(|g| g.has_begun(self.clock.run.tick()));
            let budget = self.clock.plan(if waits { 0.0 } else { real_dt });
            let loading = self.loader.is_loading();
            self.clock.look_ahead(&self.ctx, budget, real_dt, loading);
            if self.record.is_none() || self.display.guide.is_some() {
                self.follow_moon(budget);
            }
            // Now and then the pass that steps the ring leaves drawing it to one of its
            // own, which can be timed.
            let exact = self.clock.sim().draws_finely();
            let apart = self.clock.way.is_new(exact) || self.frames.is_multiple_of(64);
            if self.clock.sim().is_compact() && !apart {
                // The sub-step and camera of this frame are settled by now.
                let tau = self.clock.tau_after(budget);
                let size = (self.config.width, self.config.height);
                self.clock.sim().want_image(self.light_view(size, tau));
            }
            let due = self.clock.due(budget);
            let measured = self.bench.is_some() || self.qualify.is_some();
            let wants = measured || self.clock.wants_time(self.frames, due, real_dt);
            if due > 0 && wants && self.pending_physics.is_none() {
                let clock = &mut self.clock;
                let (done, prof) = self
                    .ctx
                    .client
                    .profile(|| clock.step(budget), "ring physics")
                    .expect("profile");
                let fut: PhysicsTiming = Box::pin(async move {
                    prof.resolve()
                        .await
                        .map(|t| t.duration().as_secs_f64() * 1e3)
                });
                self.pending_physics = Some((fut, done.max(1)));
                done
            } else {
                self.clock.step(budget)
            }
        };
        self.tell_of_ends();
        if !stands {
            self.fly(real_dt);
            self.look_at_past();
        }
        if self.enc.is_none() && !stands {
            self.place_particles();
        }
        self.clock.steps_last_frame = steps;
        frame_log::steps(steps);
        frame_log::note_if(self.clock.limited, What::Limited);
        frame_log::now(At::Reads);
        self.clips.saw(real_dt, &self.clock, &self.camera);
        if !stands && !self.breaking.computes() {
            self.clock.sample_profiles(&self.ctx);
        }
        if let Some(r) = self.clock.seek_report.take() {
            eprintln!("{r}");
            if self.clock.is_playback() {
                self.display.file_status = Some((true, r));
            }
        }
        if let Some((fut, n)) = self.pending_physics.as_mut()
            && let Poll::Ready(ms) = poll_once(fut)
        {
            if let Some(ms) = ms {
                let per_step = ms / *n as f64;
                self.stats.physics_ms_per_step = Some(per_step);
                self.clock.took(*n, ms);
                if ms > self.longest_steps.0 {
                    self.longest_steps = (ms, *n);
                }
                if let Some(b) = self.bench.as_mut() {
                    b.physics_sample(per_step);
                }
                if let Some(q) = self.qualify.as_mut()
                    && q.measuring()
                {
                    self.qualify_physics.push(ms);
                }
            }
            self.pending_physics = None;
            self.pending_spray = None;
        }
        // Diagnostics refresh once a second, and at once when a paused run or
        // a finished seek shows a tick they do not describe yet.
        let stale = (self.clock.summary_tick != self.clock.run.tick()
            && (self.clock.paused || self.clock.landed_this_frame())
            || self.clock.summary_outdated())
            && !self.clock.seeking();
        if !stands && (stale || self.last_summary.elapsed().as_secs_f64() > 1.0) {
            let t = Instant::now();
            self.clock.summary = self.clock.sim().summary(&self.ctx.client);
            self.clock.sync.calls += 1;
            self.clock.sync.ms += t.elapsed().as_secs_f64() * 1e3;
            self.clock.sync.readback_bytes += 32;
            self.clock.summary_tick = self.clock.run.tick();
            self.clock.summary_edits = self.clock.sim().edits.len();
            self.last_summary = Instant::now();
            let (t0, p0) = self.speed_window;
            let p1 = self.clock.moon_periods_elapsed();
            self.stats.actual_speed = (p1 - p0) / t0.elapsed().as_secs_f64();
            self.speed_window = (Instant::now(), p1);
        }
        frame_log::now(At::Encode);
        self.update_orbit();
        if self.door.is_inside() {
            let size = (self.config.width, self.config.height);
            self.lead_the_belt(real_dt, size, self.clock.tau());
        }

        frame_log::now(At::Screen);
        let acquire = Instant::now();
        let Some(tex) = picture(&self.surface, &self.ctx, &self.config) else {
            return;
        };
        let acquire_ms = acquire.elapsed().as_secs_f64() * 1e3;
        frame_log::now(At::Hud);
        let view = tex.texture.create_view(&Default::default());
        let size = (self.config.width, self.config.height);

        // The moons sit where they are at the displayed time.
        let tau = self.clock.tau();
        let moons = self.clock.sim().shown_moons(tau);
        let (vp, _, _) = self.camera.matrices(size.0 as f32 / size.1 as f32);

        // HUD.
        let raw = self.egui_state.take_egui_input(&self.window);
        let mut actions = hud::Actions::default();
        self.follow_aim();
        self.display.aim = self.aim.is_some();
        let sight = self.sight();
        let (dt, moon_mass) = (self.clock.dt(), self.clock.moon_mass());
        let edits = self.clock.sim().edits.len();
        let moved = self.clock.moved_orbit();
        self.show_hand();
        let planet = self.clock.sim().two_body.gm_central;
        let panels = self.display.show_hud;
        let drag = self.drag.as_ref().filter(|_| panels);
        let drag = drag.and_then(|d| hand::numbers(d, planet));
        self.display.loading = self.loader.shown();
        let stands = self.stands && !self.clock.paused;
        self.display.waits = self.wait.says(stands, Instant::now());
        // Numbers help once there is more than one, unless the planet is in
        // front.
        let eye = self.camera.eye();
        let selected = self.clock.selected().map(|m| m.id);
        let named = |m: &&cosmos_reference::moons::Moon| {
            let at = glam::Vec3::new(m.r.x as f32, m.r.y as f32, 0.0);
            let near = (-eye.dot(at - eye) / (at - eye).length_squared()).clamp(0.0, 1.0);
            eye.lerp(at, near).length() > self.clock.sim().planet_disc() as f32
        };
        let show = moons.len() > 1 && self.display.show_orbit && self.display.show_hud;
        // One behind the planet cannot be grabbed.
        let seen = moons.first().is_some_and(|m| named(&m));
        let names: Vec<_> = moons
            .iter()
            .filter(|m| show && named(m))
            .map(|m| {
                let at = [m.r.x as f32, m.r.y as f32];
                let size = disc_radius(MOON_DISC, m.gm);
                (format!("{}", m.id + 1), at, size, Some(m.id) == selected)
            })
            .collect();
        let free = self.drag.is_none() && self.aim.is_none();
        let grabbable = free && self.drag_from_pointer().is_some();
        let inside = self.door.is_inside();
        let mut leaves = false;
        let day = self.belt.as_ref().filter(|_| inside);
        let day = day.and_then(|b| Some(b.day_text(b.date()?)));
        self.display.front.at_saturn = day.clone();
        let guide = self.display.guide.as_ref();
        let guided = guide.is_some_and(|g| !g.is_over());
        self.display.front.away = !inside && !guided && self.camera.is_away();
        self.display.front.planets = self.belt.is_none() && !self.clock.is_playback();
        // Beside the invitation there are no other words.
        let asks = guide.is_some_and(|g| g.asks_for_the_moon());
        // At Saturn they are with the names of the other moons there.
        let quiet = !panels && !self.display.bare && !asks && !inside;
        self.display.front.names = quiet;
        // Neither the one in the hand nor the one with a card has its name beside it.
        let chosen = self.display.front.chosen;
        let held = self.moon_in_hand().map(|h| h.0);
        let held = held.or(chosen.map(|c| c.moon.id));
        let held = held.or(self.aim.as_ref().map(|a| a.moon()));
        let arrow = (
            self.has_arrow() && !self.display.front.sizes(),
            !self.display.front.pulled,
            (!self.egui_ctx.is_pointer_over_egui()).then(|| self.points()),
        );
        let wait: Vec<_> = self.clock.moons_waiting().collect();
        let mut out = self.egui_ctx.run_ui(raw, |ui| {
            let px = (size.0 as f32, size.1 as f32);
            frame::out_of_the_dark(ui.ctx());
            hand::waiting(ui.ctx(), &wait, self.clock.waits, &sight);
            if let Some(belt) = self.belt.as_mut().filter(|_| inside) {
                belt.show_names_at_saturn(ui.ctx(), size);
            }
            let screen = ui.ctx().content_rect();
            // Without the panels the bottom is see-through.
            let clip = self.display.layout.timeline.filter(|_| panels);
            let clip = clip
                .map(|t| egui::Rect::from_min_max(screen.min, egui::pos2(screen.max.x, t.top())));
            if self.display.show_guides && panels && self.aim.is_none() {
                let aliases = self.display.show_aliases;
                self.guides
                    .paint(ui.ctx(), dt, moon_mass, edits, moved, aliases, vp, px, clip);
            }
            if let Some(a) = self.aim.as_ref().filter(|_| panels) {
                a.paint(ui.ctx(), &sight, clip);
            }
            let ppp = ui.ctx().pixels_per_point();
            let guide = self.display.guide.as_ref();
            let target = guide.and_then(|g| g.target(ppp, &moons, vp, px));
            self.display.front.target = target;
            guides::paint_names(ui.ctx(), &names, vp, px, clip);
            if quiet {
                hand::names(ui.ctx(), &moons, &sight, held);
            }
            if let Some(g) = &self.display.guide
                && seen
            {
                g.paint(ui.ctx(), &moons, vp, px, clip);
            }
            if let Some((pos, orbit, limit, text)) = &drag {
                guides::paint_drag(ui.ctx(), *pos, orbit, *limit, text, vp, px);
            }
            if self.drag.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if grabbable && !ui.ctx().is_pointer_over_egui() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            actions = hud::ui(ui.ctx(), &mut self.clock, &mut self.display, &self.stats);
            // Over the dark behind the buttons, so that no way ends there, and under them.
            if !panels {
                match (&self.drag, &self.aim, chosen) {
                    (Some(d), ..) => hand::paint(ui.ctx(), d, &sight, planet),
                    (_, Some(a), _) => a.paint_plain(ui.ctx(), &sight),
                    (_, _, Some(c)) => {
                        let card = self.display.front.card.as_ref().and_then(|c| c.rect());
                        card::paint(ui.ctx(), &c, &sight, planet, arrow, card);
                    }
                    _ => {}
                }
            }
            // Without the panels the picture's own frame says so.
            if inside && self.display.show_hud {
                let floor = self.display.layout.timeline.map(|t| t.top());
                let floor = floor.unwrap_or(screen.bottom());
                let day = day.as_deref();
                leaves = self.door.say_where(ui.ctx(), &self.clock, day, floor);
            }
            let up = if panels { 130.0 } else { 170.0 };
            self.clips.show_note(ui.ctx(), up);
            if self.ice.is_some() {
                hud::loading_box(ui.ctx(), "Going down to the ice");
            }
        });
        self.egui_state
            .handle_platform_output(&self.window, out.platform_output);
        let jobs = self
            .egui_ctx
            .tessellate(bench::panels(out.shapes), out.pixels_per_point);
        // Drained, not just read: egui's debug builds panic if a texture
        // update is still listed when the output is dropped.
        for (id, deltas) in out.textures_delta.set.drain() {
            frame_log::note(What::Letters);
            for delta in &deltas {
                self.egui_renderer
                    .update_texture(&self.ctx.device, &self.ctx.queue, id, delta);
            }
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: out.pixels_per_point,
        };

        frame_log::now(At::Encode);
        let mut enc = self.ctx.device.create_command_encoder(&Default::default());
        let points = self.window.scale_factor() as f32;
        let shared = self.draw_scene(&mut enc, &view, size, points, tau);
        self.egui_renderer.update_buffers(
            &self.ctx.device,
            &self.ctx.queue,
            &mut enc,
            &jobs,
            &screen,
        );
        {
            let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.egui_renderer
                .render(&mut pass.forget_lifetime(), &jobs, &screen);
        }
        let shot = args
            .screenshot
            .as_ref()
            .filter(|_| match &self.bench {
                Some(b) => b.finished(),
                None => self.frames >= args.screenshot_after,
            })
            .map(|p| {
                (
                    p.clone(),
                    bench::encode_capture(&self.ctx.device, &mut enc, &tex.texture),
                )
            });
        let recorded = self
            .record
            .as_mut()
            .is_some_and(|r| r.capture(&self.ctx.device, &mut enc, &tex.texture));
        // A clip that is drawn after this frame needs the ring as it was at other times.
        self.stands = false;
        frame_log::now(At::Submit);
        let submitted = self.ctx.queue.submit([enc.finish()]);
        self.in_flight = self.clock.sim().is_compact().then_some(submitted);
        self.renderer.after_submit();
        self.after_saturn();
        if let Some(ms) = self.renderer.gpu_render_ms {
            self.stats.render_ms = Some(ms);
            self.clock.way.rest_took(ms);
            if self.qualify.as_ref().is_some_and(|q| q.measuring()) {
                self.qualify_render.push(ms);
            }
        }
        if let Some(b) = self.bench.as_mut() {
            b.frame(
                real_dt,
                steps,
                self.renderer.gpu_render_ms,
                self.clock.limited,
            );
        }
        if let Some(e) = self.enc.as_mut() {
            e.record(real_dt, self.renderer.gpu_render_ms);
        }
        for id in out.textures_delta.free.drain() {
            self.egui_renderer.free_texture(&id);
        }
        drop(shared);
        // Who measures or records wants every frame as it comes.
        let plays = self.bench.is_none() && self.enc.is_none() && self.qualify.is_none();
        let plays = plays && self.record.is_none() && self.clock.sim().is_compact();
        if plays {
            frame_log::now(At::Held);
            self.even.wait();
        }
        frame_log::now(At::Present);
        self.window.pre_present_notify();
        self.ctx.queue.present(tex);
        frame_log::shown();
        self.even.shown();
        if self.frames == 1 {
            window_at::has_a_picture(&self.window);
        }
        let _ = self.ctx.device.poll(wgpu::PollType::Poll);
        frame_log::now(At::Deeds);
        if self.go_on_recording(el, recorded) {
            return;
        }

        if let Some(e) = self.enc.as_ref()
            && e.finished()
        {
            e.write(
                &args.bench_out,
                &self.ctx.adapter_summary(),
                self.stats.surface,
                &self.stats.present_mode,
            );
            el.exit();
            return;
        }
        if let Some((path, cap)) = shot {
            bench::save_capture(&self.ctx.device, cap, &path, self.config.format);
            eprintln!("saved {}", path.display());
            el.exit();
        }

        if let Some(q) = self.qualify.as_mut() {
            let rebuild_ms = self.clock.last_rebuild_ms.take();
            q.frame(qualify::FrameRec {
                ms: real_dt * 1e3,
                steps,
                sync_ms: self.clock.sync.ms - sync0,
                acquire_ms,
                seeking: seeking_before || self.clock.seeking(),
                limited: self.clock.limited,
                work_ms: now.elapsed().as_secs_f64() * 1e3,
                dispatches: self.clock.dispatches().saturating_sub(dispatches0),
                seek_op: if rebuild_ms.is_some() {
                    self.clock.last_seek_op.take().unwrap_or("rebuild")
                } else {
                    ""
                },
                op_ms: rebuild_ms.unwrap_or(0.0),
            });
        }
        let finished_replay =
            args.until_finished && self.clock.is_playback() && self.clock.run.is_finished();
        if finished_replay || args.frames.is_some_and(|n| self.frames >= n) {
            self.finish(args);
            el.exit();
            return;
        }
        if self.display.aim != self.aim.is_some() {
            self.toggle_aim();
        }
        if let Some(what) = actions.card {
            self.do_with_moon(what);
        }
        if leaves || actions.leave_ring {
            self.leave_ring();
        }
        self.display.front.untold &= !actions.to_planets;
        self.go_to_planets(actions.to_planets, args.breaks);
        if !self.door.is_inside() {
            self.go_to_hole(actions.to_hole, hole_way::Side::Ring);
        }
        if actions.undo || actions.do_again {
            self.undo(actions.do_again);
        }
        if actions.cancel_loading {
            self.display.start_error = None;
            self.stop_loading();
        }
        if actions.open_patch {
            self.see_the_ice();
        }
        if actions.start.is_some() || actions.preset.is_some() {
            let n = actions.start.unwrap_or(self.clock.n);
            let preset = actions.preset.unwrap_or(self.clock.preset);
            self.opening = self.opening.filter(|_| actions.preset.is_none());
            self.queue(Job::Start(n, preset));
        }
        if actions.spray {
            let on = self.clock.spray.on;
            self.clock.want_spray(&self.ctx, on);
        }
        if actions.solid && !self.clock.want_solid(&self.ctx, self.display.solid) {
            // Refused, unless it only has to wait for the next run.
            if self.clock.run.can_use_method() {
                self.display.solid = self.clock.run.is_solid();
            }
        }
        // A ring on its way takes part of it, and asks for itself.
        if actions.find_room && !self.loader.is_loading() {
            let most = *hud::COUNTS.last().expect("counts");
            self.display.room = Some(self.clock.room(&self.ctx, most));
            self.loader.get_ready(&self.ctx, &self.clock);
        }
        if actions.save_run && self.door.is_inside() {
            self.save_journey();
        } else if actions.save_run {
            let path = sim::unused_path(&PathBuf::from(self.display.run_path.trim()));
            self.display.file_status = Some(match self.clock.save(&path) {
                Ok(msg) => {
                    self.display.run_path = path.display().to_string();
                    (true, msg)
                }
                Err(e) => (false, e),
            });
        }
        if actions.open_run {
            self.queue(Job::Open(self.display.run_path.trim().into()));
        }
        if actions.restart_replay {
            self.queue(Job::RestartReplay);
        }
        if actions.reset_camera {
            self.reset_view();
        }
        if actions.cancel_seek {
            self.clock.cancel_seek();
        }
        if actions.save_clip || args.script_clips.contains(&self.script) {
            self.save_clip();
        }
        if let Some(k) = actions.seek {
            self.seek(k);
        }
        if let Some(u) = actions.open_compare
            && let Err(e) = self.clock.open_compare(&self.ctx, u)
        {
            self.clock.error = Some(format!("comparison refused: {e}"));
        }
        if actions.close_compare {
            self.clock.retire_compare();
            self.clock.compare = None;
            self.clock.set_keyframe_caps();
        }
        if actions.export_report {
            let path = PathBuf::from(format!("{}.report.json", self.display.run_path.trim()));
            self.export_report(&path);
        }
    }

    /// Bring the spray around a moon to where this frame shows it, and time that.
    fn fly(&mut self, real_dt: f64) {
        if let Some((fut, steps)) = self.pending_spray.as_mut()
            && let Poll::Ready(ms) = poll_once(fut)
        {
            self.clock.spray.timed(*steps, ms.unwrap_or(0.0));
            self.pending_spray = None;
        }
        if self.clock.sim().density() == 0.0 || self.clock.seeking() {
            return;
        }
        let (tau, client) = (self.clock.tau(), &self.ctx.client);
        let sim = self.clock.sim();
        let known = self.clock.spray.is_timed() && self.clock.is_quick(self.frames, real_dt);
        let window = match self.pending_spray {
            None if !known => client.profile_start().ok(),
            _ => None,
        };
        let steps = sim.fly_to(client, tau).unwrap_or(0);
        let Some(window) = window else { return };
        if steps == 0 {
            // Without any work there is nothing to time.
            return client.profile_abandon(window);
        }
        if let Ok(prof) = client.profile_end(window) {
            let fut: PhysicsTiming = Box::pin(async move {
                let took = prof.resolve().await;
                took.map(|t| t.duration().as_secs_f64() * 1e3)
            });
            self.pending_spray = Some((fut, steps));
        }
    }

    /// Bring the particles to where this frame shows them, and time that. If the
    /// exact way was too slow, see now and then whether it still is.
    fn place_particles(&mut self) {
        if let Some((fut, exact)) = self.pending_place.as_mut()
            && let Poll::Ready(ms) = poll_once(fut)
        {
            if let Some(ms) = ms.filter(|ms| *ms > 0.0) {
                self.clock.way.timed(*exact, ms);
            }
            self.pending_place = None;
        }
        let (tau, client) = (self.clock.tau(), &self.ctx.client);
        let (sim, busy) = (self.clock.sim(), self.pending_place.is_some());
        let way = &self.clock.way;
        let tries = way.tries();
        let exact = tries || sim.draws_finely();
        // The quick way of a small ring is a matter of the sprites' shader.
        let work = exact || sim.is_compact() || sim.splashes();
        let stands = tau == 0.0 || self.clock.paused || self.clock.seeking();
        // The pass that steps a large ring draws it too, but for every 64th picture. To open
        // a measurement and drop it costs a round to the card's thread and a submission.
        let every = if sim.is_compact() { 64 } else { 8 };
        let wanted = way.is_new(exact) || tries || self.frames.is_multiple_of(every);
        if busy || stands || !work || !wanted {
            return;
        }
        let view = self.light_view((self.config.width, self.config.height), tau);
        let Ok(window) = client.profile_start() else {
            return;
        };
        if tries {
            sim.draw_finely(true);
        }
        let before = sim.pictures();
        let _ = sim.image(client, view);
        let _ = sim.sprites(client, tau);
        if tries {
            sim.draw_finely(false);
        }
        // The pass that stepped the ring may have drawn it, or it stands still.
        if sim.pictures() == before {
            return client.profile_abandon(window);
        }
        if let Ok(prof) = client.profile_end(window) {
            let fut: PhysicsTiming = Box::pin(async move {
                let took = prof.resolve().await;
                took.map(|t| t.duration().as_secs_f64() * 1e3)
            });
            self.pending_place = Some((fut, exact));
        }
    }

    /// Draw the ring, the planet, the moons and what surrounds them as they are
    /// `tau` after the present step, on `size` pixels, of which `points` make a
    /// point of the screen. What it returns has to live until `enc` is submitted.
    fn draw_scene(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
        points: f32,
        tau: f64,
    ) -> Vec<Rc<SharedAllocation>> {
        if self.door.is_inside() {
            self.set_impacts(tau);
            // A clip draws other moments and from elsewhere.
            self.lead_the_belt(0.0, size, tau);
            let light = size.0 as u64 * size.1 as u64 * 8;
            let last = self.last_ring.take().filter(|_| self.stands);
            let last = last.and_then(|l| l.still(self.clock.id, 0, light));
            let last = last.and_then(|(mut all, _)| all.pop());
            let shared = self.draw_saturn(enc, view, size, tau, last);
            if kernels::expected() && self.door.is_all_ring() {
                self.last_ring = Some(last_ring::LastRing {
                    run: self.clock.id,
                    shared: shared[..1].to_vec(),
                    tau,
                });
            }
            return shared;
        }
        let bytes = self.clock.sim().n as u64 * 16;
        let light = size.0 as u64 * size.1 as u64 * 8;
        let last = self.last_ring.take().filter(|_| self.stands);
        let last = last.and_then(|l| l.still(self.clock.id, bytes, light));
        let sprites = match self.stands {
            true => None,
            false => self.clock.sim().sprites(&self.ctx.client, tau),
        };
        let sprites_tau = match &last {
            Some((_, tau)) => *tau,
            None => sprites.as_ref().map_or(tau, |s| s.tau),
        };
        // They may still have to go round as far as that.
        let d = &self.display;
        let frame = ring_frame(&self.camera, d, self.clock.n, size, points, sprites_tau);
        self.renderer.theme = d.theme;
        self.renderer.tint = d.tint;
        self.renderer.turn = self.camera.turn;
        let mut discs = vec![([0.0; 3], PLANET_DISC, [0.50, 0.46, 0.41])];
        let grey = [0.78, 0.78, 0.80];
        let (mut own, marks) = self.moons_in_the_ring(tau);
        let breaks = self.breaking.shown(&self.clock, tau, &mut own);
        let card = (&self.ctx.device, &self.ctx.queue);
        self.renderer.set_broken(card, breaks);
        let disc = |o: &Own| (o.at.as_vec3().to_array(), o.radius as f32, grey);
        discs.extend(own.iter().map(disc));
        self.renderer.set_discs(&self.ctx.queue, &discs);
        let speeds = thrown::speeds(&own, &self.clock.sim().shown_moons(tau));
        let time = self.clock.sim().time() + tau;
        self.renderer.set_flows(&self.ctx.queue, &speeds, time);
        self.renderer.line = self.outline.line();
        self.renderer.set_moons(&own, &marks);
        self.set_impacts(tau);

        // Bind the simulation's own buffers; this also submits pending compute.
        let sim = self.clock.sim();
        let image = match self.stands {
            true => None,
            false => sim.image(&self.ctx.client, self.light_view(size, tau)),
        };
        let handles = match (image, sprites) {
            _ if last.is_some() => vec![],
            (Some(image), _) => vec![image],
            (None, Some(s)) => vec![s.pos, s.vel],
            // Nothing of a large ring is to be seen before its first kernel.
            (None, None) if sim.is_compact() => vec![],
            (None, None) => vec![sim.out_pos.clone(), sim.out_vel.clone()],
        };
        let new = |h| Rc::new(SharedAllocation::of_handle(&self.ctx, h));
        let shared: Vec<_> = match last {
            Some((all, _)) => all,
            None => handles.iter().map(new).collect(),
        };
        let nothing = shared.is_empty().then(|| {
            self.ctx.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("no ring yet"),
                size: light,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        });
        let ring = match (&shared[..], &nothing) {
            ([pos, vel], _) => {
                RingSource::Sprites([pos.binding(bytes), vel.binding(bytes)], sim.n as u32)
            }
            // Two planes of u32.
            ([image, ..], _) => RingSource::Light(image.binding(light), sim.n as u32),
            ([], none) => {
                RingSource::Light(none.as_ref().expect("made").as_entire_buffer_binding(), 0)
            }
        };
        if kernels::expected() && !shared.is_empty() {
            self.last_ring = Some(last_ring::LastRing {
                run: self.clock.id,
                shared: shared.clone(),
                tau: sprites_tau,
            });
        }
        self.renderer.splashes = sim.splashes();
        self.renderer.encode(
            &self.ctx.device,
            &self.ctx.queue,
            enc,
            view,
            size,
            &frame,
            ring,
            self.display.show_orbit,
        );
        shared
    }

    /// The usual view: at Saturn that is where a flight ends.
    fn reset_view(&mut self) {
        self.camera.reset();
        self.camera.calm = 1.0;
        self.goes_with = None;
        if let Some(sun) = self.belt.as_ref().and_then(|b| b.sun_at_saturn())
            && self.door.is_inside()
        {
            self.camera.goal = saturn::usual(sun);
            self.camera.turn = 0.0;
        }
    }

    /// The moons in the ring with the one in the hand, that last, and what hits have left
    /// on them.
    fn moons_in_the_ring(&self, tau: f64) -> (Vec<Own>, Vec<Mark>) {
        let sim = self.clock.sim();
        let hand = self.moon_in_hand();
        let all = sim.shown_moons(tau);
        let stays = |m: &&Moon| hand.is_none_or(|h| h.0 != m.id);
        let mut own: Vec<Own> = all.iter().filter(stays).map(Own::of).collect();
        let then = sim.shown_impacts(tau);
        if let Some(then) = &then {
            thrown::sink(&mut own, then, tau);
        }
        let mut faces = self.faces.borrow_mut();
        let events = self.clock.run.events();
        faces.read(
            self.clock.id,
            &events[..self.clock.run.place().min(events.len())],
        );
        faces.put_on(&mut own);
        own.extend(hand.map(|(id, [x, y], gm)| Own {
            // It keeps its face when it is let go.
            id: if id == NEW {
                self.clock.run.next_moon()
            } else {
                id
            },
            at: glam::DVec3::new(x, y, 0.0),
            radius: moons::disc_radius(gm),
            face: moons::disc_radius(gm),
        }));
        // And those that wait for the ring to take them.
        let wait = (self.clock.run.next_moon()..).zip(self.clock.moons_waiting());
        own.extend(wait.map(|(id, ([x, y], mass))| Own {
            id,
            at: glam::DVec3::new(x, y, 0.0),
            radius: moons::disc_radius(mass),
            face: moons::disc_radius(mass),
        }));
        let marks = then.map(|m| thrown::marks(&m, tau));
        (own, marks.unwrap_or_default())
    }

    /// What moons that hit something leave to draw, and what stands around it.
    fn set_impacts(&mut self, tau: f64) {
        let then = self.clock.sim().shown_impacts(tau);
        let then = then.filter(|_| self.display.flash);
        // Moons of ice that break have no flash: sunlit ice is brighter.
        let then = then.map(|mut m| {
            let draws = |i: &cosmos_reference::moons::Impact| {
                !self.door.is_inside() && self.breaking.draws(&self.clock, i.id, i.into)
            };
            m.impacts.retain(|i| !draws(i));
            m
        });
        let hits = then.map_or(vec![], |m| render::impact::scene(&m, tau));
        let mut around = render::impact::Around::default();
        if !hits.is_empty() {
            let at_saturn = self.belt.as_ref().filter(|_| self.door.is_inside());
            let sun = at_saturn.and_then(|b| b.sun_at_saturn());
            around.sun = sun.unwrap_or_else(|| self.renderer.sun());
            around
                .balls
                .push(([0.0; 3], PLANET_DISC, [0.60, 0.48, 0.32]));
            let (own, _) = self.moons_in_the_ring(tau);
            let moon = |o: &Own| (o.at.as_vec3().to_array(), o.radius as f32, [0.42; 3]);
            around.balls.extend(own.iter().map(moon));
        }
        self.renderer.impacts.set(hits, around);
    }

    /// The belt is on the screen, and nobody is in Saturn's ring.
    fn is_among_planets(&self) -> bool {
        self.belt.is_some() && !self.door.is_inside()
    }

    /// Once a picture of Saturn's ring is on its way.
    fn after_saturn(&mut self) {
        if let Some(belt) = self.belt.as_mut().filter(|_| self.door.is_inside()) {
            belt.painted_saturn(None);
        }
    }

    fn end_aim_and_drag(&mut self) {
        self.end_drag(false);
        self.end_aim(false);
    }

    /// End a qualification trial: save a live record, take the end-state
    /// digests and diagnostics (after the measured window), write the trial
    /// file and exit.
    fn finish_qualify(&mut self, el: &ActiveEventLoop) {
        #[derive(serde::Serialize)]
        struct Digest {
            run: &'static str,
            digest: String,
            tick: u64,
        }
        #[derive(serde::Serialize)]
        struct Out<'a> {
            schema: &'a str,
            pid: u32,
            seek_candidates: String,
            keyframes: Option<cosmos_gpu::ring_session::KeyframeStats>,
            snapshot_keyframe_bytes: u64,
            copy_bytes: u64,
            workload: qualify::Workload,
            trial: u32,
            tracers: usize,
            seed: u64,
            speed_requested: f64,
            warmup_s: f64,
            trial_s: f64,
            measured_s: f64,
            window_unix_ms: (u128, u128),
            git_commit: String,
            git_dirty: bool,
            adapter: String,
            present_mode: String,
            surface: (u32, u32),
            refresh_hz: Option<f64>,
            dt: f64,
            moon_period: f64,
            hud_visible: bool,
            compare: Option<bool>,
            source: Option<String>,
            init_clock_build_ms: f64,
            init_first_frame_ms: Option<f64>,
            frames: &'a [qualify::FrameRec],
            physics_frame_ms: &'a [f64],
            render_ms: &'a [f64],
            seeks: &'a [qualify::SeekRec],
            counters: qualify::Counters,
            end_tick: u64,
            end_digests: Vec<Digest>,
            run_error: Option<String>,
            halted: Option<String>,
            compare_error: Option<String>,
            newton_failures: u64,
            non_finite_tracers: u64,
            encounter_tracers: u64,
            saved_record: Option<String>,
            save_ms: Option<f64>,
            save_bytes: Option<u64>,
            replay_finished: Option<bool>,
        }
        let q = self.qualify.take().expect("qualify");
        let (git_commit, git_dirty) = sim::built_from();
        let client = self.ctx.client.clone();
        let summary = self.clock.sim().summary(&client);
        let mut digests = vec![Digest {
            run: "primary",
            digest: format!("{:#018x}", state_digest(&client, self.clock.sim())),
            tick: self.clock.run.tick(),
        }];
        if let Some(c) = &self.clock.compare {
            let runs = std::iter::once(("control", &c.control))
                .chain(c.unedited.as_ref().map(|u| ("unedited", u)));
            for (name, s) in runs {
                digests.push(Digest {
                    run: name,
                    digest: format!("{:#018x}", state_digest(&client, &s.backend().sim)),
                    tick: s.tick(),
                });
            }
        }
        let (mut saved, mut save_ms, mut save_bytes) = (None, None, None);
        if q.is_live() {
            let path = q.plan.out.with_extension("cosmosrp");
            let t = Instant::now();
            match self.clock.save(&path) {
                Ok(_) => {
                    save_ms = Some(t.elapsed().as_secs_f64() * 1e3);
                    save_bytes = std::fs::metadata(&path).ok().map(|m| m.len());
                    saved = Some(path.display().to_string());
                }
                Err(e) => self.clock.error = Some(format!("save failed: {e}")),
            }
        }
        let out = Out {
            schema: "cosmos-viewer/qualify-trial/v1",
            pid: std::process::id(),
            seek_candidates: cosmos_gpu::ring_session::default_candidates().label(),
            keyframes: self.clock.keyframe_report().0,
            snapshot_keyframe_bytes: self.clock.keyframe_report().1,
            copy_bytes: self.clock.sim().copy_bytes,
            workload: q.plan.workload,
            trial: q.plan.trial,
            tracers: self.clock.n,
            seed: self.clock.seed,
            speed_requested: q.plan.workload.speed(),
            warmup_s: q.plan.warmup_s,
            trial_s: q.plan.trial_s,
            measured_s: q.measured_s(),
            window_unix_ms: q.window_unix_ms(),
            git_commit,
            git_dirty,
            adapter: self.ctx.adapter_summary(),
            present_mode: self.stats.present_mode.clone(),
            surface: self.stats.surface,
            refresh_hz: self.refresh_mhz.map(|m| m as f64 / 1000.0),
            dt: self.clock.dt(),
            moon_period: cosmos_reference::comparison::moon_period(),
            hud_visible: self.display.show_hud,
            compare: self.clock.compare.as_ref().map(|c| c.unedited.is_some()),
            source: self.clock.source.as_ref().map(|p| p.display().to_string()),
            init_clock_build_ms: self.clock_build_ms,
            init_first_frame_ms: q.first_frame_ms,
            frames: &q.frames,
            physics_frame_ms: &self.qualify_physics,
            render_ms: &self.qualify_render,
            seeks: &q.seeks,
            counters: q.counters_delta(),
            end_tick: self.clock.run.tick(),
            end_digests: digests,
            run_error: self.clock.error.clone(),
            halted: self.clock.run.halted().map(str::to_string),
            compare_error: self.clock.compare.as_ref().and_then(|c| c.error.clone()),
            newton_failures: summary.newton_failures,
            non_finite_tracers: summary.non_finite_tracers,
            encounter_tracers: summary.encounter_tracers,
            saved_record: saved,
            save_ms,
            save_bytes,
            replay_finished: self.clock.run.player().map(|p| p.is_finished()),
        };
        if let Some(dir) = q.plan.out.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match std::fs::write(&q.plan.out, serde_json::to_string(&out).expect("json")) {
            Ok(()) => eprintln!("qualify: wrote {}", q.plan.out.display()),
            Err(e) => {
                eprintln!("qualify: cannot write {}: {e}", q.plan.out.display());
                self.exit_code = 2;
            }
        }
        if out.run_error.is_some() || out.halted.is_some() || out.compare_error.is_some() {
            self.exit_code = 1;
        }
        el.exit();
    }

    /// Refresh the diagnostics and write the labelled report.
    fn export_report(&mut self, path: &std::path::Path) -> bool {
        self.clock.summary = self.clock.sim().summary(&self.ctx.client);
        self.clock.summary_tick = self.clock.run.tick();
        self.clock.summary_edits = self.clock.sim().edits.len();
        let numbers = hud::viewer_numbers(&self.clock, &self.stats);
        let r = self
            .clock
            .export_report(path, numbers, self.ctx.adapter_summary());
        let ok = r.is_ok();
        eprintln!("{}", r.as_ref().unwrap_or_else(|e| e));
        self.display.file_status = Some(match r {
            Ok(m) => (true, m),
            Err(e) => (false, format!("report failed: {e}")),
        });
        ok
    }

    /// Seek to tick `k` of the record (lands on the last recorded boundary at
    /// or before it).
    fn seek(&mut self, k: u64) {
        if self.door.is_leaving() {
            return;
        }
        frame_log::note(What::Seek);
        match self.clock.request_seek(&self.ctx, k) {
            Ok(l) => {
                eprintln!(
                    "seek to tick {} lands at {}{}",
                    l.requested,
                    l.tick,
                    if l.exact() {
                        ""
                    } else {
                        " (inside a recorded batch)"
                    }
                );
                self.shows_another_moment();
            }
            Err(e) => self.clock.error = Some(format!("seek refused: {e}")),
        }
    }

    /// What was timed or drawn for the moment before is of no use any more.
    fn shows_another_moment(&mut self) {
        self.orbit_edits = usize::MAX;
        self.pending_physics = None;
        self.pending_spray = None;
        self.pending_place = None;
    }

    /// One step faster or slower.
    fn change_speed(&mut self, up: bool) {
        let usual = presets::PRESETS[self.clock.preset].speed;
        if let Some(speed) = pace::next(self.clock.speed_to_be(), usual, up) {
            self.clock.speed = speed;
        }
    }

    fn begin_recording(&mut self, args: &Args) -> std::io::Result<()> {
        if self.frames == RECORD_FROM
            && let Some(plan) = args.record.clone()
        {
            let size = (self.config.width, self.config.height);
            self.record = Some(record::Recorder::new(plan, size, self.config.format)?);
        }
        Ok(())
    }

    /// After a frame, of which a picture was taken or not. Says whether the recording has
    /// ended, and the program with it.
    fn go_on_recording(&mut self, el: &ActiveEventLoop, recorded: bool) -> bool {
        let Some(r) = self.record.as_mut() else {
            return false;
        };
        if recorded {
            r.after_submit();
        }
        let ended = match r.collect() {
            Ok(()) if r.done() => r.finish(&self.ctx.device).map(Some),
            other => other.map(|()| None),
        };
        match ended {
            Ok(None) => return false,
            Ok(Some(done)) => {
                eprintln!("{done}");
                el.exit();
            }
            Err(e) => self.record_failed(el, e),
        }
        true
    }

    fn record_failed(&mut self, el: &ActiveEventLoop, e: std::io::Error) {
        eprintln!("cannot record: {e} (recording needs ffmpeg on the path)");
        self.record = None;
        self.exit_code = 1;
        el.exit();
    }

    /// Report the run's state, save it if asked, and set the exit status.
    fn finish(&mut self, args: &Args) {
        if self.finished {
            return;
        }
        self.finished = true;
        let run = &self.clock.run;
        // EXP-050: reaching the simulation limit is a state, not an error.
        let at_limit = self
            .clock
            .limit_reached
            .map(|limit| sim::limit_message(limit, run.mode()));
        if let Some(e) = &self.clock.error {
            if at_limit.as_ref() == Some(e) {
                eprintln!("limit: {e}");
            } else {
                eprintln!("run error: {e}");
                self.exit_code = 1;
            }
        }
        match run.player().filter(|_| self.clock.is_playback()) {
            Some(p) if p.is_finished() => {
                eprintln!("replay finished at tick {}", run.tick());
            }
            Some(p) if args.expect_tick.is_some() => {
                eprintln!(
                    "replay at tick {} of {}",
                    run.tick(),
                    p.replay().final_tick()
                );
            }
            Some(p) => {
                eprintln!(
                    "replay incomplete: tick {} of {}",
                    run.tick(),
                    p.replay().final_tick()
                );
                self.exit_code = 1;
            }
            None => eprintln!(
                "run ended at tick {} with {} moon edits",
                run.tick(),
                self.clock.sim().edits.len()
            ),
        }
        if let Some(t) = args.expect_tick
            && run.tick() != t
        {
            eprintln!("expected to end at tick {t}, ended at {}", run.tick());
            self.exit_code = 1;
        }
        if self.clock.seeking() {
            eprintln!("a seek was still running at exit");
            self.exit_code = 1;
        }
        if args.frames.is_some() {
            // One validation readback at exit (never per frame): lets
            // scripted runs at different speeds be compared bit for bit.
            let sim = self.clock.sim();
            eprintln!(
                "final state digest {:#018x} at tick {} (raw tracer state bits and moons)",
                state_digest(&self.ctx.client, sim),
                self.clock.run.tick()
            );
            if let Some(moons) = sim.moons() {
                let each = moons.list.iter().map(|m| (m.id, m.gm));
                eprintln!(
                    "moons (number, mass): {:?}; last to end: {:?}",
                    each.collect::<Vec<_>>(),
                    self.clock.run.backend().last_ended
                );
            }
            let sum = sim.summary(&self.ctx.client);
            match sum.close_rule {
                None => {}
                Some(CloseRule::Remove) => eprintln!(
                    "[exploratory] removed near the moved moon: {} of {} tracers",
                    sum.removed_tracers, sim.n
                ),
                Some(CloseRule::Mark) => eprintln!(
                    "[exploratory] passed close to a moon: {} of {} tracers, {} of them lost",
                    sum.marked_tracers, sim.n, sum.lost_tracers
                ),
            }
            // EXP-050: the limit state and the session's health at exit.
            eprintln!(
                "limit reached: {:?}; halted: {:?}; message: {:?}",
                self.clock.limit_reached,
                self.clock.run.halted(),
                self.clock.error
            );
            eprintln!(
                "between steps: {}\nframe time mean {:.2} ms, p95 {:.2}, p99 {:.2} over the last {} frames",
                self.clock.way.text(),
                self.stats.frame_ms_mean,
                self.stats.frame_ms_p95,
                self.stats.frame_ms_p99,
                self.frame_times.len()
            );
            let (ms, steps) = self.longest_steps;
            eprintln!("longest steps of one frame: {ms:.1} ms for {steps}, by the card's clock");
            let mut v = std::mem::take(&mut self.all_frame_times);
            v.sort_by(f64::total_cmp);
            if let Some(worst) = v.last() {
                let q = |p: f64| v[(v.len() as f64 * p) as usize];
                eprintln!(
                    "after the first {SETTLE} frames: median {:.2} ms, p95 {:.2}, p99 {:.2}, longest {worst:.2} over {} frames, {:.2} periods/s",
                    q(0.5),
                    q(0.95),
                    q(0.99),
                    v.len(),
                    self.stats.actual_speed
                );
            }
            if let Some(c) = &self.clock.compare {
                if let Some(e) = &c.error {
                    eprintln!("comparison error: {e}");
                    self.exit_code = 1;
                }
                let runs = std::iter::once(("control", &c.control))
                    .chain(c.unedited.as_ref().map(|u| ("unedited", u)));
                for (name, s) in runs {
                    eprintln!(
                        "{name} digest {:#018x} at tick {}",
                        state_digest(&self.ctx.client, &s.backend().sim),
                        s.tick()
                    );
                }
                if let Some(sm) = &c.samples {
                    let (d, z) = cosmos_reference::lanes::deficit(
                        &sm.primary.hist.bins,
                        &sm.control.hist.bins,
                    );
                    let g = cosmos_reference::lanes::EDGE_GUARD;
                    let (zmin, i) = (g..d.len() - g)
                        .map(|i| (z[i], i))
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .unwrap_or((0.0, 0));
                    eprintln!(
                        "[exploratory] profile at tick {}: deepest D {:+.3} at r {:.4} (z {:.2}); primary counted {}, control {}",
                        sm.tick,
                        d[i],
                        cosmos_reference::lanes::bin_center(i),
                        zmin,
                        sm.primary.hist.total(),
                        sm.control.hist.total()
                    );
                }
            }
        }
        if let Some(path) = &args.export_report
            && !self.export_report(path)
        {
            self.exit_code = 1;
        }
        if let (Some(path), Some(c)) = (&args.save_control, &self.clock.compare)
            && let Err(e) = std::fs::write(path, c.pair.control.encode())
        {
            eprintln!("cannot write {}: {e}", path.display());
            self.exit_code = 1;
        }
        if let Some(path) = &args.save_on_exit {
            match self.clock.save(path) {
                Ok(msg) => eprintln!("{msg}"),
                Err(e) => {
                    eprintln!("save failed: {e}");
                    self.exit_code = 1;
                }
            }
        }
    }

    /// Do `job` beside the run on screen, which stays until the other one is ready
    /// ([`Gfx::take_loaded`]). Also a small ring: the window would stand still for it.
    fn queue(&mut self, job: Job) {
        // On the way out of Saturn's ring it stays as it is.
        if self.door.is_leaving() {
            return;
        }
        // Another run cannot stand in for that ring, not even while it is read.
        if self.door.is_inside() && matches!(job, Job::Open(_) | Job::RestartReplay) {
            let text = "Leave Saturn's ring first. Then another run can be opened.";
            self.display.file_status = Some((false, text.into()));
            return;
        }
        if self.loader.is_loading() {
            self.loader.cancel();
            self.stays_away();
        }
        self.display.start_error = None;
        match job {
            Job::Start(n, preset) if self.enc.is_some() => {
                frame_log::note(What::Started);
                self.start_run(n, preset);
            }
            job => {
                let solid = self.display.wants_solid;
                let opening = self.opening.filter(|_| matches!(job, Job::Start(..)));
                let opens = opening.map(|o| (o, self.clock.spray.again()));
                self.loader.opens(opens);
                return self.loader.start(&self.ctx, &self.clock, job, solid);
            }
        }
        // The wait is not a slow frame.
        self.last_frame = Instant::now();
    }

    /// Show what has been loaded, or say why it was not.
    fn take_loaded(&mut self) {
        let Some((job, news)) = self.loader.news() else {
            return;
        };
        let done = matches!(news, News::Done(_));
        frame_log::note(What::Loaded);
        // The one on the screen may stand in for the player's own, which is kept already.
        let own = !std::mem::replace(&mut self.stands_in, self.loader.stands_in());
        let starts = matches!((&news, &job), (News::Done(Ok(_)), Job::Start(..)));
        match (news, job) {
            (News::Done(Ok(run)), job @ Job::Return { .. }) => {
                if own {
                    self.keep_run(&job);
                }
                self.replace_clock(*run);
                self.is_back();
            }
            (News::StandIn(run), job) | (News::Done(Ok(run)), job @ Job::Start(..)) => {
                if own {
                    self.keep_run(&job);
                }
                let (slow, spray) = (self.clock.slow.on, self.clock.spray.again());
                self.put_clock(*run);
                self.clock.slow.on = slow;
                if self.clock.opened.is_none() {
                    self.clock.spray = spray;
                }
                // Another size may draw in another way.
                (self.ready[1], self.others[1]) = Default::default();
                self.show_new_run();
            }
            // One of the two rings cannot stand where the other does.
            (News::Done(Ok(run)), _) if run.kind() != self.clock.kind() => {
                let text = match run.kind() {
                    RingKind::Saturn => "This run is in Saturn's ring. Open it there.",
                    RingKind::Standard => "This run is not in Saturn's ring. Open it at the start.",
                };
                self.display.file_status = Some((false, text.into()));
            }
            (News::Done(Ok(run)), job) => {
                if let Job::Open(path) = &job {
                    let text = format!("replaying {}", path.display());
                    self.display.file_status = Some((true, text));
                }
                if own {
                    self.keep_run(&job);
                }
                self.replace_clock(*run);
            }
            // The run on screen is untouched.
            (News::Done(Err(e)), Job::Start(..) | Job::Return { .. }) => {
                self.display.start_error = Some(e);
                self.stays_away();
            }
            (News::Done(Err(e)), _) => self.display.file_status = Some((false, e)),
        }
        if done {
            self.stands_in = false;
        }
        self.loader.dropped(done);
        // While something loads there is no way back, and nothing would be said.
        if starts {
            self.says_new();
        }
    }

    /// What Escape stops: loading, or else a seek.
    fn stop(&mut self) {
        match self.loader.is_loading() {
            true => self.stop_loading(),
            false if self.clock.cancel_seek().is_some() => {}
            // At Saturn it leads back out of the ring.
            false if self.door.is_inside() => self.leave_ring(),
            false if self.camera.is_away() => self.reset_view(),
            false => {}
        }
    }

    /// The run before goes with all that is held of it: the loader may count on its memory.
    fn put_clock(&mut self, c: Clock) {
        self.last_ring = None;
        self.clock = c;
    }

    fn stop_loading(&mut self) {
        if let Some(left) = self.loader.cancel() {
            self.display.start_error = Some(left);
        }
        self.stands_in = false;
        self.stays_away();
    }

    /// A new live run of the same fixture (a new record) with `n` tracers.
    fn start_run(&mut self, n: usize, preset: usize) {
        let unrecorded = self.enc.is_some().then_some(UNRECORDED_ENCOUNTER_BENCH);
        let (slow, spray) = (self.clock.slow.on, self.clock.spray.again());
        match Clock::new(
            &self.ctx,
            n,
            self.clock.seed,
            self.clock.kernel,
            unrecorded,
            preset,
        ) {
            Ok(new) => {
                self.keep_run(&Job::Start(n, preset));
                self.put_clock(new);
            }
            Err(e) => {
                self.display.start_error = Some(e);
                return;
            }
        }
        (self.clock.slow.on, self.clock.spray) = (slow, spray);
        self.show_new_run();
        self.says_new();
    }

    /// Whoever pressed a key by mistake has to know what it did, and the way back.
    fn says_new(&mut self) {
        self.look_at_past();
        if let Some(words) = self.display.front.before {
            let text = format!("{words}.");
            self.display.front.say(text, Some(frame::Then::Undo));
        }
    }

    /// Set the window up for a run that has just started.
    fn show_new_run(&mut self) {
        self.clips.forget();
        self.begin_visit_again();
        // Before an opening moves its moons: after that it is too late.
        let ctx = &self.ctx;
        self.display
            .begin_run(&mut self.clock, |c, on| c.want_solid(ctx, on));
        if self.clock.opened.is_none() || self.opening.is_none() {
            let wanted = self.clock.spray.clone();
            self.clock.begin_spray(&self.ctx, &wanted);
        }
        if let Some(o) = self.opening {
            let guided = self.display.guide.is_some();
            self.display.guide = o.begin_again(&self.ctx, &mut self.clock, guided);
        }
        self.display.follow =
            presets::PRESETS[self.clock.preset].follow || self.display.guide.is_some();
        self.display.ratio_of = None;
        self.aim = None;
        self.camera.turn = 0.0;
        self.forget_moons();
        self.orbit_edits = usize::MAX;
        self.pending_physics = None;
        self.pending_spray = None;
        self.pending_place = None;
        self.speed_window = (Instant::now(), 0.0);
        // A "replaying …" or "saved …" line would now describe the old run.
        self.display.file_status = None;
    }

    /// Another run has other moons.
    fn forget_moons(&mut self) {
        (self.drag, self.goes_with, self.followed) = (None, None, None);
        self.last_click = None;
        // What ended in this run before it came to the screen is no news.
        self.ended = self.clock.run.backend().last_ended;
        self.display.front.card = None;
        self.hold_time();
    }

    /// Swap in a new run, keeping the user's speed and pause state and the
    /// comparison (rebuilt for the new record).
    fn replace_clock(&mut self, mut c: Clock) {
        self.end_aim(false);
        c.speed = self.clock.speed_to_be();
        c.paused = self.clock.paused;
        c.slow.on = self.clock.slow.on;
        let played = c.spray.played;
        c.spray = self.clock.spray.again();
        c.spray.played = played;
        if let Some(old) = &self.clock.compare
            && c.is_playback()
            && let Err(e) = c.open_compare(&self.ctx, old.unedited.is_some())
        {
            c.error = Some(format!("comparison refused: {e}"));
        }
        self.put_clock(c);
        self.clips.forget();
        self.begin_visit_again();
        self.opening = None;
        self.forget_moons();
        self.orbit_edits = usize::MAX;
        self.pending_physics = None;
        self.pending_spray = None;
        self.pending_place = None;
        self.speed_window = (Instant::now(), 0.0);
    }

    fn view(&self) -> (glam::Mat4, (f32, f32)) {
        let size = (self.config.width as f32, self.config.height as f32);
        (self.camera.matrices(size.0 / size.1).0, size)
    }

    fn input(&mut self, event: &WindowEvent) {
        // Half a second in which the ring stands still. What is held down is let go after.
        if self.door.is_leaving() {
            return;
        }
        let over_ui =
            self.egui_ctx.egui_wants_pointer_input() || self.egui_ctx.is_pointer_over_egui();
        if let Some(g) = self.display.guide.as_mut()
            && matches!(
                event,
                WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. }
            )
        {
            g.leave_camera();
        }
        if self.aim_input(event, over_ui) {
            return;
        }
        match event {
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = *state == ElementState::Pressed;
                let (down, up) = (pressed && !over_ui, !pressed);
                match button {
                    MouseButton::Left if up && self.buttons.0 => {
                        self.buttons.0 = false;
                        if self.press.take().is_some() && !over_ui {
                            self.clicked();
                        }
                    }
                    MouseButton::Left => {
                        // A press that takes nothing turns the view, or is a click.
                        let takes = self.hand_button(pressed, over_ui);
                        self.buttons.0 = down && !takes;
                        self.press = self.buttons.0.then_some(self.mouse);
                    }
                    _ if pressed && self.drag.is_some() => self.end_drag(false),
                    MouseButton::Right | MouseButton::Middle if down || up => self.buttons.1 = down,
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (dx, dy) = (position.x - self.mouse.0, position.y - self.mouse.1);
                self.mouse = (position.x, position.y);
                if self.drag.is_some() {
                    self.drag_to_pointer();
                } else if let Some(from) = self.press.filter(|_| self.buttons.0) {
                    let far = (self.mouse.0 - from.0).hypot(self.mouse.1 - from.1);
                    let near = CLICK_POINTS * f64::from(self.egui_ctx.pixels_per_point());
                    self.press = self.press.filter(|_| far <= near);
                } else if self.buttons.0 {
                    self.camera.orbit(dx as f32, dy as f32);
                } else if self.buttons.1 {
                    self.camera.pan(dx as f32, dy as f32);
                }
            }
            WindowEvent::Focused(false) if self.drag.as_ref().is_some_and(|d| !d.sticky) => {
                self.end_drag(false);
            }
            WindowEvent::MouseWheel { delta, .. } if !over_ui => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                self.camera.zoom(y);
                if self.door.is_inside() && self.camera.goal.distance > door::FAR {
                    self.leave_ring();
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !self.egui_ctx.egui_wants_keyboard_input() =>
            {
                let key = match pressed(&event.logical_key, self.held, event.repeat) {
                    Pressed::Key(key) => key,
                    Pressed::Undo => return self.undo(false),
                    Pressed::DoAgain => return self.undo(true),
                    _ => return,
                };
                match key {
                    Key::Named(NamedKey::Escape) if self.drag.is_some() => self.end_drag(false),
                    // The run stays paused while the moon is held.
                    Key::Named(NamedKey::Space) if self.drag.is_some() => {}
                    Key::Named(NamedKey::Space) => self.clock.toggle_pause(),
                    Key::Named(k @ (NamedKey::ArrowLeft | NamedKey::ArrowRight))
                        if self.drag.is_none() =>
                    {
                        if let Some(k) = self.clock.jump(*k == NamedKey::ArrowRight) {
                            self.seek(k);
                        }
                    }
                    // Holding the key down is one press.
                    Key::Named(NamedKey::Escape) if event.repeat => {}
                    // The window closes that by itself.
                    Key::Named(NamedKey::Escape) if egui::Popup::is_any_open(&self.egui_ctx) => {}
                    Key::Named(NamedKey::Escape) if self.display.front.card.is_some() => {
                        self.display.front.card = None;
                    }
                    Key::Named(NamedKey::Delete) if self.drag.is_none() => {
                        let chosen = self.display.front.chosen;
                        chosen.into_iter().for_each(|c| self.put_away(c.moon.id));
                    }
                    Key::Named(NamedKey::ArrowUp) => self.change_speed(true),
                    Key::Named(NamedKey::ArrowDown) => self.change_speed(false),
                    Key::Named(NamedKey::Escape) => self.stop(),
                    Key::Character(c) => match c.as_str() {
                        "r" | "R" => self.queue(Job::Start(self.clock.n, self.clock.preset)),
                        "c" | "C" => self.reset_view(),
                        "[" => self.change_speed(false),
                        "]" => self.change_speed(true),
                        "m" | "M" => self.display.color_mode ^= 1,
                        "h" | "H" => self.display.show_hud = !self.display.show_hud,
                        "a" | "A" => self.take_by_key(),
                        "v" | "V" => self.save_clip(),
                        "t" | "T" => self.display.tint = !self.display.tint,
                        "f" | "F" => self.display.follow = !self.display.follow,
                        "o" | "O" => self.display.show_orbit = !self.display.show_orbit,
                        _ => {}
                    },
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gfx.is_none() {
            self.init(el);
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(g) = self.gfx.as_mut() else { return };
        let consumed = g.egui_state.on_window_event(&g.window, &event).consumed;
        if let WindowEvent::Focused(front) = event {
            g.in_front = front;
            turns::go_first(self.args.turns.unwrap_or(front));
        }
        let draws = matches!(event, WindowEvent::RedrawRequested);
        if !draws {
            g.touched = Instant::now();
        }
        if draws {
            frame_log::frame(g.place());
        }
        match &event {
            WindowEvent::CloseRequested => {
                g.finish(&self.args);
                el.exit()
            }
            WindowEvent::Resized(s) => g.resize(s.width, s.height),
            WindowEvent::ModifiersChanged(held) => g.held = held.state(),
            WindowEvent::RedrawRequested if g.clips.saving() => g.redraw_clip(),
            WindowEvent::RedrawRequested if g.sun.is_some() => g.redraw_sun(el, &self.args),
            WindowEvent::RedrawRequested if g.hole.is_some() => g.redraw_hole(el, &self.args),
            WindowEvent::RedrawRequested if g.is_among_planets() => g.redraw_belt(el, &self.args),
            WindowEvent::RedrawRequested if g.patch.is_some() => g.redraw_patch(el, &self.args),
            WindowEvent::RedrawRequested => g.redraw(el, &self.args),
            // Pointer moves and releases always reach the camera so drags end
            // cleanly; other input only when egui did not consume it. The
            // benchmark ignores user input.
            _ if g.bench.is_none()
                && (!consumed
                    || matches!(
                        event,
                        WindowEvent::MouseInput { .. } | WindowEvent::CursorMoved { .. }
                    )) =>
            {
                match g.patch {
                    _ if g.clips.saving() => g.clip_input(&event),
                    _ if g.sun.is_some() => g.sun_input(&event),
                    _ if g.hole.is_some() => g.hole_input(&event),
                    _ if g.is_among_planets() => g.belt_input(&event),
                    Some(_) => g.patch_input(&event),
                    None => g.input(&event),
                }
            }
            _ => {}
        }
        if draws {
            frame_log::now(At::Events);
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if window_at::is_over() {
            return el.exit();
        }
        if let Some(g) = &mut self.gfx {
            frame_log::note_if(g.clips.saving(), What::Clip);
            g.work_on_clip();
            // Behind other windows, or not to be seen at all, fewer pictures do: the card
            // and the processor are for whoever is in front. A script plays at full pace.
            let scripted = self.args.frames.is_some() && !self.args.behind;
            let scripted = scripted || g.record.is_some() || self.args.hidden();
            let watched = scripted || g.in_front && !g.stands_still();
            let every = match g.window.is_minimized() {
                _ if watched || g.clips.saving() => None,
                Some(true) => Some(HIDDEN),
                _ => Some(BEHIND),
            };
            if let Some(next) = every.map(|e| g.last_frame + e)
                && Instant::now() < next
            {
                return el.set_control_flow(ControlFlow::WaitUntil(next));
            }
            el.set_control_flow(ControlFlow::Poll);
            g.window.request_redraw();
            // Nobody asks a window that is not shown to draw itself.
            if self.args.hidden() && !el.exiting() {
                let id = g.window.id();
                self.window_event(el, id, WindowEvent::RedrawRequested);
            }
        }
    }

    /// The process may end without dropping anything, but not while a thread
    /// uses the driver.
    fn exiting(&mut self, _el: &ActiveEventLoop) {
        frame_log::end();
        if let Some(g) = &mut self.gfx {
            g.loader = Default::default();
            g.patch_loader = Default::default();
            g.door = Default::default();
            g.clips = Default::default();
            // Or a map would wait for somebody who takes it.
            g.renderer.stop_loading();
            // The asteroids that are still being made hear of it so.
            g.smiths.clear();
            g.crew = None;
            g.belt = None;
        }
        beside::wait();
    }
}

/// FNV-1a over the exact bits of the GPU tracer state and the moon mass, or
/// everything about each moon once there may be several.
fn state_digest(client: &cosmos_gpu::context::Client, sim: &cosmos_gpu::ring::RingSim) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for &b in bytes {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for s in sim.read_state(client) {
        for x in s {
            eat(&x.to_bits().to_le_bytes());
        }
    }
    let Some(moons) = sim.moons() else {
        eat(&sim.moon_gm().to_bits().to_le_bytes());
        return h;
    };
    for m in &moons.list {
        eat(&m.id.to_le_bytes());
        for x in [m.gm, m.r.x, m.r.y, m.v.x, m.v.y] {
            eat(&x.to_bits().to_le_bytes());
        }
    }
    h
}

/// The viewer's seek configuration (ADR-033): `--seek-candidates LIST` when
/// given (`incumbent` or `none` for the Milestone 3 path, kept for regression
/// testing), otherwise A′+A+B+D+F, the configuration qualified for
/// Milestone 4A by EXP-047.
fn seek_candidates(flag: Option<&str>) -> cosmos_gpu::ring_session::SeekCandidates {
    match flag {
        Some(s) => cosmos_gpu::ring_session::SeekCandidates::parse(s)
            .expect("--seek-candidates incumbent|qualified|A',A,B,C,D,F"),
        None => cosmos_gpu::ring_session::SeekCandidates::QUALIFIED,
    }
}

fn main() {
    PROCESS_START.get_or_init(Instant::now);
    fatal::show_panics();
    let args = parse_args();
    if let Some(plan) = &args.film {
        if let Err(e) = sun_mode::film(plan) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let el = EventLoop::new().expect("event loop");
    el.set_control_flow(ControlFlow::Poll);
    let args = Arc::new(args);
    let mut app = App { args, gfx: None };
    el.run_app(&mut app).expect("run");
    let code = app.gfx.as_ref().map_or(0, |g| g.exit_code);
    if code != 0 {
        std::process::exit(code);
    }
}

#[cfg(test)]
mod key_tests {
    use super::{Key, ModifiersState as Held, NamedKey, Pressed, pressed};

    #[test]
    fn with_ctrl_a_letter_does_nothing_and_z_undoes() {
        let key = |c: &str| Key::Character(c.into());
        for c in ["a", "r", "R", "h", "v", "t", "["] {
            let key = key(c);
            for repeats in [false, true] {
                let with = |held| pressed(&key, held, repeats);
                assert_eq!(with(Held::CONTROL), Pressed::Nothing, "{c}");
                for held in [Held::empty(), Held::SHIFT, Held::CONTROL | Held::ALT] {
                    assert_eq!(with(held), Pressed::Key(&key), "{c}, {held:?}");
                }
            }
        }
        for z in ["z", "Z"] {
            assert_eq!(pressed(&key(z), Held::CONTROL, false), Pressed::Undo);
            // Held down, it goes back once and not to the first throw of all.
            assert_eq!(pressed(&key(z), Held::CONTROL, true), Pressed::Nothing);
            assert_eq!(
                pressed(&key(z), Held::empty(), false),
                Pressed::Key(&key(z))
            );
        }
        let space = Key::Named(NamedKey::Space);
        assert_eq!(pressed(&space, Held::CONTROL, false), Pressed::Key(&space));
        for (key, held) in [
            (key("y"), Held::CONTROL),
            (key("Z"), Held::CONTROL | Held::SHIFT),
        ] {
            assert_eq!(pressed(&key, held, false), Pressed::DoAgain);
            assert_eq!(pressed(&key, held, true), Pressed::Nothing);
        }
    }
}

#[cfg(test)]
mod dropped_tests {
    use super::{dropped, is_belt};
    use std::path::Path;

    #[test]
    fn a_file_dropped_on_the_program_is_replayed() {
        let of = |v: &[&str]| dropped(&v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        let path = r"D:\Müll Halde\ring-run.cosmosrp";
        assert_eq!(of(&[path]), Some(path.into()));
        assert_eq!(of(&[]), None);
        assert_eq!(of(&["--bench"]), None);
        assert_eq!(of(&["--replay", path]), None, "that is read as ever");
        // A belt's run opens the belt, also a second one of the same name.
        assert!(!is_belt(Path::new(path)) && !is_belt(Path::new("ring-run")));
        assert!(is_belt(Path::new(r"D:\Müll Halde\belt-run-2.cosmosbelt")));
        assert!(is_belt(Path::new(r"D:\Müll Halde\journey.COSMOSJOURNEY")));
    }
}

#[cfg(test)]
mod switch_tests {
    use super::parse;

    /// Whoever double-clicks the program has all three, and it begins at the ring. The
    /// switches of before are still taken.
    #[test]
    fn nothing_of_the_sandbox_needs_a_switch() {
        let of = |v: &[&str]| parse(v.iter().map(|x| x.to_string()).collect());
        let a = of(&[]);
        assert!(a.breaks && a.gas_star && a.belt.is_none() && a.hole.is_none());
        let a = of(&["--no-break-worlds", "--no-gas-star", "--belt", "1000"]);
        assert!(!a.breaks && !a.gas_star && !a.belt.unwrap().breaks);
        let a = of(&["--break-worlds", "--own-system"]);
        let belt = a.belt.expect("it begins there");
        assert!(a.breaks && belt.own && belt.breaks);
        let a = of(&["--gas-star"]);
        assert!(a.gas_star && a.hole.is_some());
    }
}

#[cfg(test)]
mod seek_default_tests {
    use super::seek_candidates;
    use cosmos_gpu::ring_session::SeekCandidates;

    #[test]
    fn default_invocation_selects_the_qualified_configuration() {
        let c = seek_candidates(None);
        assert_eq!(c, SeekCandidates::parse("A2,A,B,D,F").unwrap());
        assert_eq!(c.label(), "A′+A+B+D+F");
    }

    #[test]
    fn explicit_override_selects_the_incumbent() {
        assert_eq!(
            seek_candidates(Some("incumbent")),
            SeekCandidates::INCUMBENT
        );
        assert_eq!(seek_candidates(Some("none")), SeekCandidates::INCUMBENT);
        assert_eq!(
            seek_candidates(Some("A2,B")).label(),
            "A′+B",
            "any explicit list is taken as given"
        );
    }
}
