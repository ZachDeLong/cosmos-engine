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
//! `--frames N` exits after N frames; `--script-edit FRAME:MASS` requests a
//! moon-mass edit at that frame as the HUD's Apply button would;
//! `--script-move FRAME:X,Y` places the moon there as a drag would (ADR-037),
//! and `--script-move FRAME:X,Y,PX,PY` throws it from there with the velocity
//! (PX, PY) added to the circular one (ADR-038);
//! `--preset K` starts from the K-th preset of the Controls panel, and
//! `--follow-moon` turns the view with the first moon;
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
//! `--script-clip FRAME` saves a clip at that frame as its button would,
//! into `--clip-folder PATH` if given; `--compare` (or `--compare-unedited`) opens the comparison view
//! at startup; `--export-report PATH` writes the labelled report at exit; `--paused` starts paused; `--expect-tick T` makes a `--frames` run
//! succeed only if it ends at tick T (an unfinished replay is then not an
//! error);
//! `--save-on-exit PATH` saves the run when the viewer exits; `--speed X`
//! sets the initial speed in moon periods per second. The process exits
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

mod aim;
mod bench;
mod camera;
mod clip;
mod compare;
mod encbench;
mod encbench43;
mod fatal;
mod flick;
mod gpu_time;
mod guides;
mod hud;
mod loading;
mod mp4;
mod opening;
mod patch_draw;
mod patch_load;
mod patch_mode;
mod patch_pace;
mod presets;
mod qualify;
mod record;
mod render;
mod rewind;
mod sim;
mod slow;
#[cfg(test)]
mod test_gpu;
mod way;

use camera::Camera;
use cosmos_core::replay::{CloseRule, MoonMove};
use cosmos_core::run4::MAX_MOONS;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::disc_radius;
use cosmos_gpu::render::SharedAllocation;
use cosmos_gpu::ring_session::LARGE_RING;
use cosmos_reference::moons;
use loading::{Job, News};
use render::{FrameUniform, ORBIT_POINTS, Renderer, RingSource, Theme};
use sim::Clock;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Instant;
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

/// The moon being dragged (ADR-037, ADR-038). The run is paused meanwhile.
#[derive(Clone, Debug)]
struct Drag {
    /// Which moon, and its mass.
    id: u32,
    mass: f64,
    /// Where the moon would be put.
    pos: [f64; 2],
    /// Moon minus pointer in the ring plane, so the moon does not jump.
    offset: [f64; 2],
    /// Pointer position of the press.
    from: (f64, f64),
    /// The pointer has moved enough to be a drag and not a click.
    started: bool,
    was_paused: bool,
    /// The pointer's recent motion: letting go while it moves is a throw.
    flick: flick::Flick,
}

/// What a key means while others are held.
#[derive(Debug, PartialEq)]
enum Pressed<'a> {
    Key(&'a Key),
    /// Go to just before the last throw.
    Undo,
    Nothing,
}

/// With Ctrl no letter does what it does alone: whoever presses Ctrl + R wants no
/// new ring. AltGr, which many keyboards need for [ and ], comes as Ctrl and Alt.
/// A key that is held down `repeats`, and undoes only once.
fn pressed(key: &Key, held: ModifiersState, repeats: bool) -> Pressed<'_> {
    let ctrl = (held.control_key() || held.super_key()) && !held.alt_key();
    let undo = ctrl && !repeats;
    match key {
        Key::Character(c) if undo && matches!(c.as_str(), "z" | "Z") => Pressed::Undo,
        Key::Character(_) if ctrl => Pressed::Nothing,
        key => Pressed::Key(key),
    }
}

/// Seconds on the clock that times a [`Drag`]'s flick.
fn flick_time() -> f64 {
    process_ms() * 1e-3
}

/// The moon that a press at `mouse`, in pixels, takes hold of: its disc is there, or
/// at most `reach` points away, and the planet does not cover it.
fn moon_at<'a>(
    moons: &'a [moons::Moon],
    sight: &aim::Sight,
    mouse: (f64, f64),
    reach: f64,
) -> Option<&'a moons::Moon> {
    let away = |m: &moons::Moon| {
        let (at, ppp) = ([m.r.x, m.r.y], f64::from(sight.ppp));
        let p = sight.see_past_planet(at)?;
        let away = (f64::from(p.x) - mouse.0 / ppp).hypot(f64::from(p.y) - mouse.1 / ppp);
        Some(away - f64::from(sight.large(at, moons::disc_radius(m.gm))))
    };
    let near = moons.iter().filter_map(|m| Some((away(m)?, m)));
    let near = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
    (near.0 <= reach).then_some(near.1)
}

/// Points on a move's orbit, closed.
fn orbit_path(planet: f64, m: &MoonMove, mass: f64) -> Vec<[f64; 2]> {
    const POINTS: usize = 257;
    let [r, v] = [m.pos, m.vel].map(|q| cosmos_core::Vec3::new(q[0], q[1], 0.0));
    let (id, gm) = (0, mass);
    let path = cosmos_reference::moons::Moon { id, gm, r, v }.orbit_path(planet, POINTS);
    path.iter().map(|p| [p.x, p.y]).collect()
}

/// `p` moved radially into the range of orbits a move accepts.
fn clamp_to_orbits(p: [f64; 2]) -> [f64; 2] {
    use cosmos_core::replay::{MOVE_R_MAX, MOVE_R_MIN};
    let r = p[0].hypot(p[1]);
    if r <= 1e-9 {
        return [MOVE_R_MIN, 0.0];
    }
    let k = r.clamp(MOVE_R_MIN, MOVE_R_MAX) / r;
    [p[0] * k, p[1] * k]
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
    /// No slow motion for that.
    pub no_slow: bool,
    /// Candidate stepping kernel (EXP-032), e.g. `X-I+X-D`.
    pub kernel: Option<cosmos_gpu::wh_x::XCfg>,
    /// Run file to replay at startup.
    pub replay: Option<PathBuf>,
    /// Initial path in the HUD's run-file box.
    pub run_file: Option<PathBuf>,
    /// Exit after this many frames.
    pub frames: Option<u64>,
    /// Scripted moon-mass edits: (frame, G·m).
    pub script_edits: Vec<(u64, f64)>,
    /// Scripted moon moves: (frame, planet-centred position, push).
    pub script_moves: Vec<(u64, [f64; 2], [f64; 2])>,
    /// Scripted changes of the moons: (frame, change).
    pub script_moons: Vec<(u64, sim::MoonChange)>,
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
    /// Open the ring patch at startup.
    pub patch: Option<patch_mode::Plan>,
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

fn parse_args() -> Args {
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
        no_slow: false,
        kernel: None,
        replay: None,
        run_file: None,
        frames: None,
        script_edits: Vec::new(),
        script_moves: Vec::new(),
        script_moons: Vec::new(),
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
        patch: None,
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
    };
    let mut v: Vec<String> = std::env::args().skip(1).collect();
    a.opening = opening::unasked(&v);
    a.replay = dropped(&v);
    // Who starts the program without a choice gets moons that the ring splashes
    // off. Anything from the command line stays as it always was.
    a.solid = a.opening.is_some() || a.replay.is_some();
    if a.replay.is_some() {
        v.clear();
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
            "--no-slow" => a.no_slow = true,
            "--patch" => drop(a.patch.get_or_insert_default()),
            "--patch-unpaced" => a.patch_unpaced = true,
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
                let usage = "--record-view SECOND:YAW,PITCH,DISTANCE,FOLLOW";
                let v = next(i);
                let (t, p) = v.split_once(':').expect(usage);
                let p: Vec<f32> = p.split(',').map(|x| x.parse().expect(usage)).collect();
                rec.views
                    .push((t.parse().expect(usage), p.try_into().expect(usage)));
                i += 1;
            }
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
    pending_physics: Option<(PhysicsTiming, u64)>,
    /// The same for placing the particles, in the exact way or the quick one.
    pending_place: Option<(PhysicsTiming, bool)>,
    last_summary: Instant,
    speed_window: (Instant, f64),
    orbit_edits: usize,
    /// The moon the view turns with, and where it was in the last frame.
    followed: Option<(u32, f64)>,
    /// How many moons the kernels are ready for: plain rings, large rings.
    prepared: [usize; 2],
    /// The same with solid moons, and how many kernels for the next number.
    prepared_solid: [(usize, usize); 2],
    mouse: (f64, f64),
    buttons: (bool, bool),
    /// Ctrl and the like, while they are down.
    held: ModifiersState,
    /// A moon that waits for a push.
    aim: Option<aim::Aim>,
    drag: Option<Drag>,
    /// The ring patch, while it is open.
    patch: Option<patch_mode::PatchMode>,
    /// Makes another one beside it.
    patch_loader: patch_load::Loader,
    /// Makes large rings and opens files beside the run on screen.
    loader: loading::Loader,
    bench: Option<bench::Recorder>,
    enc: Option<encbench::Enc>,
    qualify: Option<qualify::Driver>,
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

struct App {
    args: Args,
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
    fn init(&mut self, el: &ActiveEventLoop) {
        let fixed = self.args.bench || self.args.encounter_bench || self.args.qualify.is_some();
        let size = if fixed {
            PhysicalSize::new(1920, 1080)
        } else {
            let (w, h) = self.args.window.unwrap_or((1600, 960));
            PhysicalSize::new(w, h)
        };
        let window = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title("Cosmos Engine · ring")
                    .with_inner_size(size)
                    // At 150% display scaling the panels hide most of the ring
                    // in a window of the default size.
                    .with_maximized(cfg!(feature = "package") && self.args.window.is_none())
                    // A run from a script leaves the keyboard to whoever is
                    // using the computer.
                    .with_active(self.args.frames.is_none())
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
        surface.configure(&ctx.device, &config);
        let renderer = Renderer::new(&ctx.device, &ctx.queue, format);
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
        let egui_renderer = egui_wgpu::Renderer::new(&ctx.device, format, Default::default());
        let built = Instant::now();
        let clock = match &self.args.replay {
            Some(path) => {
                eprintln!("opening run file {}…", path.display());
                match Clock::open(&ctx, path) {
                    Ok(c) => c,
                    Err(e) => fatal::exit(&format!("cannot replay: {e}")),
                }
            }
            None => {
                eprintln!("building {} tracers…", self.args.tracers);
                let run = Clock::new(
                    &ctx,
                    self.args.tracers,
                    SEED,
                    self.args.kernel,
                    self.args
                        .encounter_bench
                        .then_some(UNRECORDED_ENCOUNTER_BENCH),
                    self.args.preset,
                );
                match run {
                    Ok(c) => c,
                    Err(e) => fatal::exit(&format!("cannot start: {e}")),
                }
            }
        };
        let mut clock = clock;
        let clock_preset = clock.preset;
        let opening = self.args.opening.map(|k| &opening::OPENINGS[k]);
        let opening = opening.filter(|_| self.args.replay.is_none());
        // Before an opening moves its moons: after that it is too late.
        if self.args.solid && !clock.is_playback() {
            clock.want_solid(&ctx, true);
        }
        if let Some(o) = opening {
            o.begin(&ctx, &mut clock);
        }
        let clock_build_ms = built.elapsed().as_secs_f64() * 1e3;
        if let Some(v) = self.args.speed {
            clock.speed = v;
        }
        clock.paused = self.args.paused;
        clock.slow.on = !self.args.no_slow;
        if let Some(u) = self.args.compare
            && let Err(e) = clock.open_compare(&ctx, u)
        {
            eprintln!("cannot compare: {e}");
            std::process::exit(2);
        }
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
        clock.sim().prepare_move(&ctx.client);
        self.gfx = Some(Gfx {
            window,
            surface,
            config,
            ctx,
            renderer,
            egui_ctx,
            egui_state,
            egui_renderer,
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
            pending_physics: None,
            pending_place: None,
            last_summary: Instant::now(),
            speed_window: (Instant::now(), 0.0),
            orbit_edits: usize::MAX,
            followed: None,
            prepared: [0; 2],
            prepared_solid: [(0, 0); 2],
            mouse: (0.0, 0.0),
            buttons: (false, false),
            held: ModifiersState::empty(),
            aim: None,
            drag: None,
            patch: None,
            patch_loader: Default::default(),
            loader: Default::default(),
            bench,
            enc,
            qualify: self.args.qualify.clone().map(qualify::Driver::new),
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
        if let (Some(g), Some(plan)) = (self.gfx.as_mut(), &self.args.patch) {
            g.open_patch(plan).unwrap_or_else(|e| fatal::exit(&e));
        }
    }
}

impl Gfx {
    fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.ctx.device, &self.config);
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

    /// Compile the kernels for several moons in the first frames of a ring, so
    /// that adding a moon later does not stall one. Writes nothing.
    fn prepare_moons(&mut self) {
        let sim = self.clock.sim();
        let measured = self.bench.is_some() || self.enc.is_some() || self.qualify.is_some();
        // A small ring may only stand in for one that is loading.
        if measured || self.loader.is_loading() {
            return;
        }
        let rehearsed = sim.is_compact() && self.loader.rehearses();
        if sim.is_solid() {
            // One kernel a frame for one moon, before the first throw. Then as
            // far as one moon more than there are, now and then, but not in slow
            // motion. After a rehearsal another moon costs only two slower frames
            // when it is added, and this would cost more of them.
            let (done, form) = &mut self.prepared_solid[sim.is_compact() as usize];
            let most = match rehearsed {
                true => 1,
                false => (self.clock.moon_count() + 1).min(MAX_MOONS + 1),
            };
            let calm = self.clock.slow.active().is_none() && self.frames.is_multiple_of(20);
            if *done == 0 || *done < most && calm {
                let moons = (*done + 1) % (MAX_MOONS + 1);
                match sim.prepare_solid(&self.ctx.client, moons, *form) {
                    true => *form += 1,
                    false => (*done, *form) = (*done + 1, 0),
                }
            }
            return;
        }
        let done = &mut self.prepared[sim.is_compact() as usize];
        if *done <= MAX_MOONS && !rehearsed {
            sim.prepare_moons(&self.ctx.client, *done);
            *done += 1;
        }
    }

    /// Turn the view as far as the selected moon has gone round since the last
    /// frame. The user can still turn it further. This frame's `budget` is
    /// still to be stepped, and a large ring needs its view before that.
    fn follow_moon(&mut self, budget: u64) {
        let id = self.clock.selected().map(|m| m.id);
        let angle = |ahead: f64| {
            let all = self.clock.sim().shown_moons(ahead);
            let moon = all.iter().find(|m| Some(m.id) == id);
            moon.map(|m| (m.id, m.r.y.atan2(m.r.x)))
        };
        let steps = self.clock.due(budget) as f64;
        let now = angle(steps * self.clock.dt() + self.clock.tau_after(budget));
        // In a new run nothing has been drawn yet.
        if let (Some((a, from)), Some((b, to))) = (self.followed.or_else(|| angle(0.0)), now)
            && a == b
            && self.display.follow
        {
            let turn = self.camera.turn as f64 + to - from;
            self.camera.turn = turn.rem_euclid(std::f64::consts::TAU) as f32;
        }
        self.followed = now;
    }

    /// This frame's view of a large ring, for the pass that draws it.
    fn light_view(&self, size: (u32, u32), tau: f64) -> cosmos_gpu::compact::View {
        let (vp, _, _) = self.camera.matrices(size.0 as f32 / size.1 as f32);
        cosmos_gpu::compact::View {
            view_proj: vp.to_cols_array(),
            eye: self.camera.eye().to_array(),
            planet_radius: PLANET_DISC,
            moon_radius: MOON_DISC,
            tau,
            size,
            radial: self.display.color_mode == 1,
            gain: self.display.color_gain,
        }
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
        let now = Instant::now();
        let dispatches0 = self.clock.dispatches();
        let real_dt = (now - self.last_frame).as_secs_f64();
        self.last_frame = now;
        self.frames += 1;
        if self.frames > 2 {
            self.frame_stats(real_dt);
            if args.frames.is_some() && self.frames > SETTLE {
                self.all_frame_times.push(real_dt * 1e3);
            }
        }
        if self.frames == RECORD_FROM
            && let Some(plan) = args.record.clone()
        {
            let size = (self.config.width, self.config.height);
            match record::Recorder::new(plan, size, self.config.format) {
                Ok(r) => self.record = Some(r),
                Err(e) => return self.record_failed(el, e),
            }
        } else if let Some(r) = self.record.as_mut() {
            let throw = r.tick(real_dt);
            // It follows and throws the first moon.
            let moons = self.clock.sim().shown_moons(self.clock.tau());
            let (id, gm, at) = moons
                .first()
                .map_or((0, 0.0, cosmos_core::Vec3::ZERO), |m| (m.id, m.gm, m.r));
            if let Some([yaw, pitch, distance, follow]) = r.view() {
                self.camera.goal = camera::Pose {
                    target: glam::Vec3::new(at.x as f32, at.y as f32, 0.0) * follow,
                    yaw,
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
            if f == self.frames {
                self.clock.pending_gm = Some(gm);
            }
        }
        for &(f, pos, push) in &args.script_moves {
            if f == self.frames {
                let throw = sim::MoonChange::Throw { id: 0, pos, push };
                self.clock.pending_moons.push(throw);
            }
        }
        for &(f, change) in &args.script_moons {
            if f == self.frames {
                self.clock.pending_moons.push(change);
            }
        }

        // Scripted seeks enter exactly like the timeline's seek.
        for &(f, k) in &args.script_seeks {
            if f == self.frames {
                self.seek(k);
            }
        }
        for &(f, pull) in &args.script_aim {
            if f == self.frames {
                self.script_aim(pull);
            }
        }
        if args.script_cancels.contains(&self.frames) {
            self.stop();
        }
        if args.script_pauses.contains(&self.frames) {
            self.clock.toggle_pause();
        }
        for &(f, n) in &args.script_counts {
            if f == self.frames {
                self.queue(Job::Start(n, self.clock.preset));
            }
        }
        self.loader.frame(real_dt);
        self.take_loaded();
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
        // A recording of the opening starts with it.
        if let Some(g) = self.display.guide.as_mut()
            && (args.record.is_none() || self.record.is_some())
        {
            let thrown = g.tick(real_dt, &mut self.clock, &mut self.camera);
            self.display.follow &= !thrown;
        }
        self.prepare_moons();

        // Physics: whole steps only, fixed dt; timing sampled without blocking.
        // Every step and edit goes through the clock's run, which records it
        // (or replays a saved run in whole recorded batches).
        let seeking_before = self.clock.seeking();
        let steps = if let Some(e) = self.enc.as_mut() {
            self.camera.goal.yaw += (0.15 * real_dt) as f32;
            let ring = self
                .clock
                .run
                .unrecorded_backend_mut()
                .expect("the encounter benchmark runs unrecorded");
            e.physics(&self.ctx, &mut ring.sim)
        } else {
            let budget = self.clock.plan(real_dt);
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
            if due > 0 && self.pending_physics.is_none() {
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
        if self.enc.is_none() {
            self.place_particles();
        }
        self.clock.steps_last_frame = steps;
        self.clips.saw(real_dt, &self.clock, &self.camera);
        self.clock.sample_profiles(&self.ctx);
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
                self.clock.timed = (ms > 0.0).then_some((*n, ms));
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
        }
        // Diagnostics refresh once a second, and at once when a paused run or
        // a finished seek shows a tick they do not describe yet.
        let stale = (self.clock.summary_tick != self.clock.run.tick()
            && (self.clock.paused || self.clock.landed_this_frame())
            || self.clock.summary_outdated())
            && !self.clock.seeking();
        if stale || self.last_summary.elapsed().as_secs_f64() > 1.0 {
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
        self.update_orbit();

        let acquire = Instant::now();
        let Some(tex) = picture(&self.surface, &self.ctx, &self.config) else {
            return;
        };
        let acquire_ms = acquire.elapsed().as_secs_f64() * 1e3;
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
        let drag = self.drag.as_ref().filter(|d| d.started).map(|d| {
            let push = d.flick.push(flick_time(), d.pos, d.mass);
            let m = MoonMove::thrown(0, d.pos, push, d.mass);
            let planet = self.clock.sim().two_body.gm_central;
            let (a, e) = m.shape(d.mass).unwrap_or((m.radius(), 0.0));
            let far = m.close.hill_distance(m.radius(), a, e);
            let factor = cosmos_core::replay::ENCOUNTER_HILL_FACTOR;
            let limit = factor * sim::hill_radius(d.mass, far);
            let text = hud::drag_text(&m, d.mass, limit);
            (d.pos, orbit_path(planet, &m, d.mass), limit, text)
        });
        self.display.loading = self.loader.shown();
        // Numbers help once there is more than one, unless the planet is in
        // front.
        let eye = self.camera.eye();
        let selected = self.clock.selected().map(|m| m.id);
        let named = |m: &&cosmos_reference::moons::Moon| {
            let at = glam::Vec3::new(m.r.x as f32, m.r.y as f32, 0.0);
            let near = (-eye.dot(at - eye) / (at - eye).length_squared()).clamp(0.0, 1.0);
            eye.lerp(at, near).length() > PLANET_DISC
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
        let mut out = self.egui_ctx.run_ui(raw, |ui| {
            let px = (size.0 as f32, size.1 as f32);
            let screen = ui.ctx().content_rect();
            let clip =
                self.display.layout.timeline.map(|t| {
                    egui::Rect::from_min_max(screen.min, egui::pos2(screen.max.x, t.top()))
                });
            if self.display.show_guides && self.aim.is_none() {
                let aliases = self.display.show_aliases;
                self.guides
                    .paint(ui.ctx(), dt, moon_mass, edits, moved, aliases, vp, px, clip);
            }
            if let Some(a) = &self.aim {
                a.paint(ui.ctx(), &sight, clip);
            }
            guides::paint_names(ui.ctx(), &names, vp, px, clip);
            if let Some(g) = &self.display.guide
                && seen
            {
                g.paint(ui.ctx(), &moons, vp, px, clip);
            }
            if let Some((pos, orbit, limit, text)) = &drag {
                guides::paint_drag(ui.ctx(), *pos, orbit, *limit, text, vp, px);
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if grabbable && !ui.ctx().is_pointer_over_egui() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            actions = hud::ui(ui.ctx(), &mut self.clock, &mut self.display, &self.stats);
            self.clips.show_note(ui.ctx());
        });
        self.egui_state
            .handle_platform_output(&self.window, out.platform_output);
        let jobs = self.egui_ctx.tessellate(out.shapes, out.pixels_per_point);
        // Drained, not just read: egui's debug builds panic if a texture
        // update is still listed when the output is dropped.
        for (id, deltas) in out.textures_delta.set.drain() {
            for delta in &deltas {
                self.egui_renderer
                    .update_texture(&self.ctx.device, &self.ctx.queue, id, delta);
            }
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: out.pixels_per_point,
        };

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
        let submitted = self.ctx.queue.submit([enc.finish()]);
        self.in_flight = self.clock.sim().is_compact().then_some(submitted);
        self.renderer.after_submit();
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
        self.window.pre_present_notify();
        self.ctx.queue.present(tex);
        let _ = self.ctx.device.poll(wgpu::PollType::Poll);
        if let Some(r) = self.record.as_mut() {
            if recorded {
                r.after_submit();
            }
            let ended = match r.collect() {
                Ok(()) if r.done() => r.finish(&self.ctx.device).map(Some),
                other => other.map(|()| None),
            };
            match ended {
                Ok(None) => {}
                Ok(Some(done)) => {
                    eprintln!("{done}");
                    el.exit();
                    return;
                }
                Err(e) => return self.record_failed(el, e),
            }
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
        if actions.cancel_loading || actions.open_patch {
            self.display.start_error = None;
            self.stop_loading();
        }
        if actions.open_patch
            && let Err(e) = self.open_patch(&patch_mode::Plan::default())
        {
            self.display.start_error = Some(format!("The ring patch did not open. {e}"));
        }
        if actions.start.is_some() || actions.preset.is_some() {
            let n = actions.start.unwrap_or(self.clock.n);
            let preset = actions.preset.unwrap_or(self.clock.preset);
            self.opening = self.opening.filter(|_| actions.preset.is_none());
            self.queue(Job::Start(n, preset));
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
        if actions.save_run {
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
            self.camera.reset();
        }
        if actions.cancel_seek {
            self.clock.cancel_seek();
        }
        if actions.save_clip || args.script_clips.contains(&self.frames) {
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
        let wanted = way.is_new(exact) || tries || self.frames.is_multiple_of(8);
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
    ) -> Vec<SharedAllocation> {
        let moons = self.clock.sim().shown_moons(tau);
        let (vp, right, up) = self.camera.matrices(size.0 as f32 / size.1 as f32);
        let sprites = self.clock.sim().sprites(&self.ctx.client, tau);
        let d = &self.display;
        let frame = FrameUniform {
            view_proj: vp,
            right,
            up,
            viewport: [size.0 as f32, size.1 as f32],
            sprite_px: d.sprite_px * points,
            // They may still have to go round as far as that.
            tau: sprites.as_ref().map_or(tau, |s| s.tau) as f32,
            intensity: d.intensity,
            color_mode: d.color_mode as f32,
            color_gain: d.color_gain,
            exposure: d.exposure,
            line: [0.45, 0.55, 0.75, 0.35],
            light: d.intensity * SPRITE_LIGHT * points.powi(2)
                / (self.clock.n as f32 * 1e-6)
                / cosmos_gpu::compact::UNITS as f32,
        };
        self.renderer.theme = d.theme;
        self.renderer.tint = d.tint;
        self.renderer.turn = self.camera.turn;
        let mut discs = vec![([0.0; 3], PLANET_DISC, [0.50, 0.46, 0.41])];
        discs.extend(moons.iter().map(|m| {
            let at = [m.r.x as f32, m.r.y as f32, m.r.z as f32];
            (at, disc_radius(MOON_DISC, m.gm), [0.78, 0.78, 0.80])
        }));
        self.renderer.set_discs(&self.ctx.queue, &discs);
        let impacts = self.clock.sim().shown_impacts(tau);
        let impacts = impacts.map(|m| {
            let all = render::impact::scene(&m, tau);
            render::impact::wanted(all, self.display.shock_ring, self.display.flash)
        });
        self.renderer
            .impacts
            .set(&self.ctx.queue, &impacts.unwrap_or_default());

        // Bind the simulation's own buffers; this also submits pending compute.
        let sim = self.clock.sim();
        let bytes = sim.n as u64 * 16;
        let handles = match sim.image(&self.ctx.client, self.light_view(size, tau)) {
            Some(image) => vec![image],
            None => match sprites {
                Some(s) => vec![s.pos, s.vel],
                None => vec![sim.out_pos.clone(), sim.out_vel.clone()],
            },
        };
        let shared: Vec<_> = handles
            .iter()
            .map(|h| SharedAllocation::of_handle(&self.ctx, h))
            .collect();
        let ring = match &shared[..] {
            [pos, vel] => {
                RingSource::Sprites([pos.binding(bytes), vel.binding(bytes)], sim.n as u32)
            }
            // Two planes of u32.
            rest => RingSource::Light(rest[0].binding(size.0 as u64 * size.1 as u64 * 8)),
        };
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
                self.orbit_edits = usize::MAX;
                self.pending_physics = None;
                self.pending_place = None;
            }
            Err(e) => self.clock.error = Some(format!("seek refused: {e}")),
        }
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

    /// Do `job` at once if it is quick, or beside the run on screen, which then
    /// stays until the other one is ready ([`Gfx::take_loaded`]).
    fn queue(&mut self, job: Job) {
        self.loader.cancel();
        self.display.start_error = None;
        match job {
            Job::Start(n, preset) if n <= LARGE_RING || self.enc.is_some() => {
                self.start_run(n, preset);
            }
            Job::RestartReplay if self.clock.n <= LARGE_RING => {
                match self.clock.restart_replay(&self.ctx) {
                    Some(Ok(c)) => self.replace_clock(c),
                    Some(Err(e)) => self.display.file_status = Some((false, e)),
                    None => {}
                }
            }
            job => {
                let solid = self.display.wants_solid;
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
        match (news, job) {
            (News::StandIn(run), _) | (News::Done(Ok(run)), Job::Start(..)) => {
                let slow = self.clock.slow.on;
                self.clock = *run;
                self.clock.slow.on = slow;
                // Another size may draw in another way.
                self.prepared_solid[1] = (0, 0);
                self.show_new_run();
            }
            (News::Done(Ok(run)), job) => {
                if let Job::Open(path) = job {
                    let text = format!("replaying {}", path.display());
                    self.display.file_status = Some((true, text));
                }
                self.replace_clock(*run);
            }
            // The run on screen is untouched.
            (News::Done(Err(e)), Job::Start(..)) => self.display.start_error = Some(e),
            (News::Done(Err(e)), _) => self.display.file_status = Some((false, e)),
        }
        self.loader.dropped(done);
    }

    /// What Escape stops: loading, or else a seek.
    fn stop(&mut self) {
        match self.loader.is_loading() {
            true => self.stop_loading(),
            false => drop(self.clock.cancel_seek()),
        }
    }

    fn stop_loading(&mut self) {
        if let Some(left) = self.loader.cancel() {
            self.display.start_error = Some(left);
        }
    }

    /// A new live run of the same fixture (a new record) with `n` tracers.
    fn start_run(&mut self, n: usize, preset: usize) {
        let unrecorded = self.enc.is_some().then_some(UNRECORDED_ENCOUNTER_BENCH);
        let slow = self.clock.slow.on;
        self.display.start_error = self.clock.restart(&self.ctx, n, preset, unrecorded).err();
        self.clock.slow.on = slow;
        self.show_new_run();
    }

    /// Set the window up for a run that has just started.
    fn show_new_run(&mut self) {
        self.clips.forget();
        // Before an opening moves its moons: after that it is too late.
        let ctx = &self.ctx;
        self.display
            .begin_run(&mut self.clock, |c, on| c.want_solid(ctx, on));
        if let Some(o) = self.opening {
            let guided = self.display.guide.is_some();
            self.display.guide = o.begin_again(&self.ctx, &mut self.clock, guided);
        }
        self.display.follow =
            presets::PRESETS[self.clock.preset].follow || self.display.guide.is_some();
        self.display.ratio_of = None;
        self.aim = None;
        self.camera.turn = 0.0;
        self.followed = None;
        self.drag = None;
        self.orbit_edits = usize::MAX;
        self.pending_physics = None;
        self.pending_place = None;
        self.speed_window = (Instant::now(), 0.0);
        // A "replaying …" or "saved …" line would now describe the old run.
        self.display.file_status = None;
    }

    /// Swap in a new run, keeping the user's speed and pause state and the
    /// comparison (rebuilt for the new record).
    fn replace_clock(&mut self, mut c: Clock) {
        self.end_aim(false);
        c.speed = self.clock.speed_to_be();
        c.paused = self.clock.paused;
        c.slow.on = self.clock.slow.on;
        if let Some(old) = &self.clock.compare
            && c.is_playback()
            && let Err(e) = c.open_compare(&self.ctx, old.unedited.is_some())
        {
            c.error = Some(format!("comparison refused: {e}"));
        }
        self.clock = c;
        self.clips.forget();
        self.opening = None;
        self.drag = None;
        self.orbit_edits = usize::MAX;
        self.pending_physics = None;
        self.pending_place = None;
        self.speed_window = (Instant::now(), 0.0);
    }

    /// The drag a press at the pointer would start, if the pointer is on the
    /// moon marker and the moon may be moved.
    fn drag_from_pointer(&self) -> Option<Drag> {
        if !self.clock.can_move_moon() || self.enc.is_some() || self.qualify.is_some() {
            return None;
        }
        let (vp, size) = self.view();
        let moons = self.clock.sim().shown_moons(self.clock.tau());
        // Easier to catch while the screen asks for it.
        let asked = self.display.guide.as_ref();
        let asked = asked.is_some_and(|g| g.asks_for_the_moon());
        let reach = GRAB_POINTS * if asked { 2.5 } else { 1.0 };
        let sight = aim::Sight {
            ppp: self.window.scale_factor() as f32,
            ..self.sight()
        };
        let moon = moon_at(&moons, &sight, self.mouse, reach)?;
        let p = camera::ring_plane(vp, self.mouse, size)?;
        let (id, mass, moon) = (moon.id, moon.gm, moon.r);
        Some(Drag {
            id,
            mass,
            pos: [moon.x, moon.y],
            offset: [moon.x - p[0], moon.y - p[1]],
            from: self.mouse,
            started: false,
            was_paused: self.clock.paused,
            flick: flick::Flick::default(),
        })
    }

    fn view(&self) -> (glam::Mat4, (f32, f32)) {
        let size = (self.config.width as f32, self.config.height as f32);
        (self.camera.matrices(size.0 / size.1).0, size)
    }

    fn drag_to_pointer(&mut self) {
        let (vp, size) = self.view();
        let Some(d) = self.drag.as_mut() else { return };
        let (dx, dy) = (self.mouse.0 - d.from.0, self.mouse.1 - d.from.1);
        d.started |= dx.hypot(dy) > CLICK_POINTS * self.window.scale_factor();
        // Off the plane (above the horizon) the moon stays where it was.
        if let Some(p) = camera::ring_plane(vp, self.mouse, size) {
            // The flick follows the pointer, also past the allowed range.
            let p = [p[0] + d.offset[0], p[1] + d.offset[1]];
            d.flick.add(flick_time(), p);
            d.pos = clamp_to_orbits(p);
        }
    }

    /// End a drag: put the moon down or throw it, or leave it where it was.
    fn end_drag(&mut self, put: bool) {
        if let Some(d) = self.drag.take() {
            self.clock.paused = d.was_paused;
            if put && d.started {
                let push = d.flick.push(flick_time(), d.pos, d.mass);
                let (id, pos) = (d.id, d.pos);
                let throw = sim::MoonChange::Throw { id, pos, push };
                self.clock.pending_moons.push(throw);
                // Whoever went back to throw it another way wants to see it.
                self.clock.paused &= !self.clock.looking_back();
            }
        }
    }

    fn input(&mut self, event: &WindowEvent) {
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
                let down = *state == ElementState::Pressed && !over_ui;
                let up = *state == ElementState::Released;
                match button {
                    MouseButton::Left if self.drag.is_some() => self.end_drag(up),
                    MouseButton::Left if down => {
                        self.drag = self.drag_from_pointer();
                        if let Some(d) = &self.drag {
                            self.clock.selected = d.id;
                            self.clock.paused = true;
                        } else {
                            self.buttons.0 = true;
                        }
                    }
                    MouseButton::Left if up => self.buttons.0 = false,
                    MouseButton::Right | MouseButton::Middle if down || up => self.buttons.1 = down,
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (dx, dy) = (position.x - self.mouse.0, position.y - self.mouse.1);
                self.mouse = (position.x, position.y);
                if self.drag.is_some() {
                    self.drag_to_pointer();
                } else if self.buttons.0 {
                    self.camera.orbit(dx as f32, dy as f32);
                } else if self.buttons.1 {
                    self.camera.pan(dx as f32, dy as f32);
                }
            }
            WindowEvent::Focused(false) => self.end_drag(false),
            WindowEvent::MouseWheel { delta, .. } if !over_ui => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                self.camera.zoom(y);
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !self.egui_ctx.egui_wants_keyboard_input() =>
            {
                let key = match pressed(&event.logical_key, self.held, event.repeat) {
                    Pressed::Key(key) => key,
                    // Not while a moon is in the hand.
                    Pressed::Undo if self.drag.is_none() => {
                        if let Some(k) = self.clock.before_the_last_throw() {
                            self.seek(k);
                        }
                        return;
                    }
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
                    Key::Named(NamedKey::Escape) => self.stop(),
                    Key::Character(c) => match c.as_str() {
                        "r" | "R" => self.queue(Job::Start(self.clock.n, self.clock.preset)),
                        "c" | "C" => self.camera.reset(),
                        "[" => self.clock.speed = (self.clock.speed / 2.0).max(0.01),
                        "]" => self.clock.speed = (self.clock.speed * 2.0).min(300.0),
                        "m" | "M" => self.display.color_mode ^= 1,
                        "h" | "H" => self.display.show_hud = !self.display.show_hud,
                        "a" | "A" if self.clock.can_add_moon() => {
                            let mass = self.display.moon_ratio;
                            self.clock
                                .add_moon(mass * cosmos_core::scenario::RING_PLANET_MASS);
                        }
                        "v" | "V" => self.save_clip(),
                        "t" | "T" => self.display.tint = !self.display.tint,
                        "e" | "E" => self.display.shock_ring = !self.display.shock_ring,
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
        match &event {
            WindowEvent::CloseRequested => {
                g.finish(&self.args);
                el.exit()
            }
            WindowEvent::Resized(s) => g.resize(s.width, s.height),
            WindowEvent::ModifiersChanged(held) => g.held = held.state(),
            WindowEvent::RedrawRequested if g.clips.saving() => g.redraw_clip(),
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
                    Some(_) => g.patch_input(&event),
                    None => g.input(&event),
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(g) = &mut self.gfx {
            g.work_on_clip();
            g.window.request_redraw();
        }
    }

    /// The process may end without dropping anything, but not while a thread
    /// uses the driver.
    fn exiting(&mut self, _el: &ActiveEventLoop) {
        if let Some(g) = &mut self.gfx {
            g.loader = Default::default();
            g.patch_loader = Default::default();
            g.clips = Default::default();
        }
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
    let el = EventLoop::new().expect("event loop");
    el.set_control_flow(ControlFlow::Poll);
    let mut app = App { args, gfx: None };
    el.run_app(&mut app).expect("run");
    let code = app.gfx.as_ref().map_or(0, |g| g.exit_code);
    if code != 0 {
        std::process::exit(code);
    }
}

#[cfg(test)]
mod drag_tests {
    use super::{GRAB_POINTS, aim::Sight, clamp_to_orbits, moon_at, moons};
    use cosmos_core::replay::{Header, Receipt, Recorder};

    /// All of a moon's disc can be grabbed, however large it looks, and a bit around
    /// it. A press farther away turns the view.
    #[test]
    fn a_near_miss_still_grabs_the_moon() {
        let moon = |id, x: f64| {
            let r = cosmos_core::Vec3::new(x, 0.0, 0.0);
            moons::Moon::circular(id, 1e-5, r, 1.0)
        };
        let all = [moon(0, 0.8), moon(1, 0.65)];
        for (distance, ppp) in [(2.6, 1.0), (0.5, 1.0), (0.5, 1.5)] {
            let mut camera = super::Camera::new();
            camera.now.target = glam::Vec3::new(0.8, 0.0, 0.0);
            camera.now.distance = distance;
            let size = (1366.0, 768.0);
            let sight = Sight {
                view: camera.matrices(size.0 / size.1).0,
                eye: camera.eye(),
                size,
                ppp,
            };
            let at = sight.see([0.8, 0.0]).unwrap();
            let disc = sight.large([0.8, 0.0], moons::disc_radius(1e-5));
            assert!((disc * ppp > 30.0) == (distance < 1.0), "{disc}");
            let press = |away: f32| {
                let px = ((at.x * ppp).into(), ((at.y + away) * ppp).into());
                moon_at(&all, &sight, px, GRAB_POINTS).map(|m| m.id)
            };
            assert_eq!([0.0, disc, disc + 17.0].map(press), [Some(0); 3]);
            assert_eq!(press(disc + 19.0), None);
            // Of two, the one whose disc is nearer.
            let other = sight.see([0.65, 0.0]).unwrap();
            let between = |part: f32| {
                let p = at + (other - at) * part;
                let px = ((p.x * ppp).into(), (p.y * ppp).into());
                moon_at(&all, &sight, px, 1e9).map(|m| m.id)
            };
            assert_eq!([0.0, 0.4, 0.6, 1.0].map(between), [0, 0, 1, 1].map(Some));
        }
    }

    /// One behind the planet cannot be seen, so a press there turns the view.
    #[test]
    fn a_moon_behind_the_planet_is_left_alone() {
        let r = cosmos_core::Vec3::new(-0.6, 0.0, 0.0);
        let all = [moons::Moon::circular(0, 1e-5, r, 1.0)];
        let press = |pitch: f32| {
            let mut camera = super::Camera::new();
            camera.now = super::camera::Pose {
                target: glam::Vec3::ZERO,
                yaw: 0.0,
                pitch,
                distance: 2.6,
            };
            // On the side of the planet where the moon is not.
            if camera.eye().x < 0.0 {
                camera.now.yaw = std::f32::consts::PI;
            }
            let size = (1366.0, 768.0);
            let sight = Sight {
                view: camera.matrices(size.0 / size.1).0,
                eye: camera.eye(),
                size,
                ppp: 1.0,
            };
            assert!(sight.eye.y.abs() < 1e-3, "{}", sight.eye);
            let at = sight.see([-0.6, 0.0]).unwrap();
            moon_at(&all, &sight, (at.x.into(), at.y.into()), GRAB_POINTS).is_some()
        };
        assert_eq!([0.1, 1.2].map(press), [false, true]);
    }

    #[test]
    fn every_dragged_position_is_an_accepted_move() {
        let h = Header::ring(12, 512).unwrap();
        for i in 0..200 {
            let a = i as f64 * 0.7;
            for r in [0.0, 1e-12, 0.1, 0.45, 0.7, 1.0, 3.0, 1e6] {
                let p = clamp_to_orbits([r * a.cos(), r * a.sin()]);
                let mut rec = Recorder::new(h, Receipt::default()).unwrap();
                rec.move_moon(p).unwrap();
                if (0.45..=1.0).contains(&r) {
                    assert!((p[0] - r * a.cos()).abs() < 1e-12);
                }
            }
        }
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
    }
}

#[cfg(test)]
mod dropped_tests {
    use super::dropped;

    #[test]
    fn a_file_dropped_on_the_program_is_replayed() {
        let of = |v: &[&str]| dropped(&v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        let path = r"D:\Müll Halde\ring-run.cosmosrp";
        assert_eq!(of(&[path]), Some(path.into()));
        assert_eq!(of(&[]), None);
        assert_eq!(of(&["--bench"]), None);
        assert_eq!(of(&["--replay", path]), None, "that is read as ever");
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
