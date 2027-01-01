//! The planets with their maps on the graphics card (ADR-056). Shaders:
//! `shaders/cosmos-planet`; the files: `planet_map.rs`.
//!
//! **Small maps first.** The program carries one of 256 pixels a face for each
//! body. They are made ready on another thread as soon as a flight begins, and a
//! body has its plain colour until then.
//!
//! **Sharp ones when a body comes near** ([`NEAR`]): from the folder `maps` beside
//! the program, or the one that `COSMOS_MAPS` names. A thread reads, checks and
//! packs them; the picture's own thread only hands over [`EACH_FRAME`] bytes a
//! frame, large faces in parts, so nothing waits. A body that is far again gives its place back when
//! another needs it, and all do when one leaves the belt ([`Planets::give_back`]). A
//! file that is missing or damaged is said once, and the small map stays.
//!
//! **Worlds without a map** get their ground made here instead (`planet_draw/made.rs`).

use super::beside;
use super::flight::{Thing, View};
use super::planet_map::{self, BODIES, Body, Kind, Layer, MOST_FILE, Map};
use super::ring_draw::{self, Band, Grains, RingDraw, RingNow};
use super::ring_map;
use super::{DEPTH_FORMAT, HDR_FORMAT};
use cosmos_reference::planets::World;
use cosmos_reference::turning::{axes, radii_km, spin};
use glam::{DVec3, Vec3};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SendError, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex, Weak};

#[path = "planet_draw/airless.rs"]
pub mod airless;
#[path = "planet_draw/burnt.rs"]
pub mod burnt;
#[path = "planet_draw/made.rs"]
pub mod made;
use airless::Around;

pub const PLANET_SPV: &[u8] = include_bytes!("../shaders/cosmos_planet.spv");
/// A map of each body with 256 pixels a face (docs/PLANET-MAPS.md).
pub const SMALL: &[u8] = include_bytes!("../assets/planets-small.bin");
/// The same for moons.
pub const SMALL_MOONS: &[u8] = include_bytes!("../assets/moons-small.bin");

/// Radius on the image, in pixels, from which a body gets its sharp map, and how
/// long it is kept without that, in frames.
const NEAR: f64 = 7.0;
const KEPT: u64 = 1200;
/// Bytes of maps that go to the card in one frame at most, and to built-in graphics.
/// More than a row of the largest map, or it would never come.
const EACH_FRAME: usize = 6 << 20;
const EACH_FRAME_SLOW: usize = 2 << 20;
/// Bytes of sharp maps on the card at most. The belt leaves a gigabyte free
/// (`cosmos_gpu::belt_run`), and they live in that.
const MOST: u64 = 420 << 20;
/// Bytes that a sharp map leaves free on the card for everything else, and frames until
/// it is tried again after there was too little.
const LEAVES: u64 = 256 << 20;
const AGAIN: u64 = 600;
/// What is said while there is too little.
const SHORT: &str = "Only a small map here: the graphics card has too little free memory.";
/// Threads that unpack a map.
const HANDS: usize = 4;

/// What a body wears, as told by whoever knows the day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// For a moon with a map of its own: our Moon, whose kind of ground it has.
    pub world: World,
    /// Which one, if it is not one of the planets or our Moon.
    pub moon: Option<Body>,
    /// Its axes along the ecliptic: longitude 0, 90° east, north.
    pub axes: [DVec3; 3],
    /// Radians by which it is smeared, because it turns that much while a picture
    /// is taken: nothing while the eye can follow.
    pub turns: f64,
    /// Radians it turns by in a day, if it is not one that turns as it is known to.
    pub spins: Option<f64>,
    /// Without its clouds: Venus as the radar saw it.
    pub bare: bool,
    /// What stands around a moon.
    pub around: Around,
    /// After an impact that melted it.
    pub burnt: Option<burnt::Burnt>,
}

impl Face {
    /// A moon whose axes are known.
    pub fn moon(body: Body, axes: [DVec3; 3], turns: f64, around: Around) -> Self {
        Self {
            world: World::Moon,
            moon: Some(body),
            axes,
            turns,
            spins: None,
            bare: false,
            around,
            burnt: None,
        }
    }

    pub fn body(&self) -> Body {
        self.moon.unwrap_or(self.world.into())
    }

    /// The one moon with thick air.
    fn is_titan(&self) -> bool {
        self.moon.is_some_and(|m| m.name() == "Titan")
    }

    /// Radii at the equator and at the poles against the mean one.
    fn shape(&self) -> [f64; 2] {
        if airless::is(self.body()) {
            return [1.0; 2];
        }
        if self.is_titan() {
            return [HAZE; 2];
        }
        let (wide, high) = radii_km(self.world);
        [wide, high].map(|r| r / self.world.facts().radius_km)
    }

    /// `pace`: days in a second.
    pub fn new(world: World, date: f64, pace: f64, bare: bool) -> Self {
        let axes = axes(world, date).map(|a| DVec3::new(a.x, a.y, a.z));
        let turns = smears(spin(world), pace);
        Self {
            world,
            moon: None,
            axes,
            turns,
            spins: None,
            bare,
            around: Around::default(),
            burnt: None,
        }
    }
}

/// Radians by which a body is smeared that turns by `spin` in a day, while `pace` of them
/// go by in a second.
pub fn smears(spin: f64, pace: f64) -> f64 {
    let turns = (spin * pace / 60.0).clamp(-3.0, 3.0);
    turns * ((turns.abs() - 0.008) / 0.03).clamp(0.0, 1.0)
}

/// How a body's ground and air are drawn. The rules are said in the shader.
struct Look {
    rule: f32,
    /// How bright a picture is taken: each body as a camera would that is there.
    bright: f32,
    fall: [f32; 3],
    air: [f32; 3],
    /// Height in which the air gets thinner by a factor of e, in kilometres.
    high: f32,
    haze: [f32; 3],
    phase: f32,
}

const DUST: f32 = 0.0;
const EARTH: f32 = 1.0;
const VENUS: f32 = 2.0;
const EVEN: f32 = 3.0;
const SATURN: f32 = 4.0;
const TITAN: f32 = 5.0;
/// The haze that hides Titan's ground, against the ground's radius: some 200 km up. How
/// far its thin air reaches over that: `titan.rs` of the shader.
const HAZE: f64 = 1.078;
const HAZE_HIGH: f64 = 0.12;

fn look(face: &Face) -> Look {
    let (world, bare) = (face.world, face.bare);
    let plain = Look {
        rule: EVEN,
        bright: 1.5,
        fall: [1.0; 3],
        air: [0.0; 3],
        high: 0.0,
        haze: [1.0; 3],
        phase: 0.0,
    };
    if face.is_titan() {
        return Look {
            rule: TITAN,
            bright: 1.5,
            ..plain
        };
    }
    match world {
        World::Mercury => Look {
            rule: DUST,
            bright: 3.6,
            ..plain
        },
        World::Moon => Look {
            rule: DUST,
            bright: 2.1,
            ..plain
        },
        World::Venus if bare => plain,
        World::Venus => Look {
            rule: VENUS,
            bright: 1.55,
            fall: [0.9, 0.9, 0.92],
            air: [0.05, 0.06, 0.08],
            high: 5.0,
            haze: [1.0, 0.95, 0.82],
            phase: 0.4,
        },
        World::Earth => Look {
            rule: EARTH,
            bright: 3.6,
            // Rayleigh's scattering at 620, 550 and 460 nm.
            air: [0.060, 0.098, 0.205],
            high: 8.4,
            phase: 1.0,
            ..plain
        },
        World::Mars => Look {
            bright: 2.0,
            fall: [0.72, 0.72, 0.75],
            air: [0.022, 0.017, 0.016],
            high: 11.0,
            haze: [1.0, 0.86, 0.74],
            phase: 0.3,
            ..plain
        },
        // The exponents that OPAL's maps were evened out with, by the README files
        // of cycles 32, 33 and 34: the mean of those for red, green and blue. Each
        // for itself would give the edge a colour that no picture shows.
        World::Jupiter => Look {
            bright: 1.7,
            fall: [0.97; 3],
            ..plain
        },
        // Its light, haze and clouds are in `saturn.rs` of the shader.
        World::Saturn => Look {
            rule: SATURN,
            bright: 1.75,
            ..plain
        },
        World::Uranus => Look {
            bright: 1.6,
            fall: [0.74; 3],
            ..plain
        },
        World::Neptune => Look {
            bright: 1.6,
            fall: [0.73; 3],
            ..plain
        },
    }
}

/// How far a body and its air reach, in its mean radii.
pub fn reach(face: &Face) -> f64 {
    if let Some(g) = airless::ground(face.body()) {
        return g.reach;
    }
    if face.is_titan() {
        return HAZE * (1.0 + HAZE_HIGH);
    }
    let world = face.world;
    let (at_equator, _) = radii_km(world);
    let air = look(face).high as f64 * 12.0;
    let own = (at_equator + air) / world.facts().radius_km;
    match face.burnt {
        Some(b) if b.hidden > 0.0 && b.crust < 1.0 => own.max(1.0 + burnt::HALO),
        _ => own,
    }
}

const WORDS: usize = 96;
/// Where those of [`burnt::Burnt`] begin.
const BURNT: usize = 84;
/// And that of the other moon in its Sun.
const OTHER: usize = 92;

/// What the shader reads for a body, without what depends on its map.
pub type Globe = [f32; WORDS];

/// How far a fine map has come, 0 to 1, when it takes the place of a small one with `texels`
/// along a face, on a body with a radius of `pixels`. At 0 it is blurred over eight pixels and has
/// none of the finest ground (`soft` in the shaders). It begins as sharp as what was there before,
/// or the craters of a small moon would go and come back.
fn begins(pixels: f32, texels: u32) -> f32 {
    let one = std::f32::consts::FRAC_PI_2 * pixels / texels.max(1) as f32;
    1.0 - one.clamp(1.0, 8.0).log2() / 3.0
}

/// `quad`, `depth`, `spot` and `small` as in `flight_draw::ball`.
pub fn globe(
    view: &View,
    t: &Thing,
    face: &Face,
    sun: DVec3,
    quad: [f32; 4],
    (depth, spot, small): (f32, [f32; 3], f32),
) -> Globe {
    let [wide, high] = face.shape();
    let own = |v: DVec3| face.axes.map(|a| a.dot(v));
    let long = t.radius * wide;
    let eye = own((view.eye - t.r) / long).map(|x| x as f32);
    // Where nothing shines there is no such direction. Ground without air is then black;
    // others still have their lights at night.
    let dark = sun == DVec3::ZERO;
    let sun_away = sun.length();
    let any = airless::ground(face.body()).map_or(DVec3::ZERO, |_| DVec3::Z);
    let sun = own(sun.normalize_or(any)).map(|x| x as f32);
    let [x, y, z] = face.axes.map(|a| a.as_vec3());
    let mut look = look(face);
    if let Some(b) = face.burnt {
        // Its own air is gone behind the clouds.
        look.air = look.air.map(|a| a * (1.0 - b.hidden) as f32);
    }
    let mut bright = look.bright;
    let mut rest = [0.0; 32];
    if let Some(ground) = airless::ground(face.body()) {
        bright = if dark { 0.0 } else { ground.bright };
        rest = airless::words(&ground, &face.around, t.r, long, own);
    }
    // The last of `heat`, beside whether it has lobes.
    rest[27] += wide_star(sun_away) as f32;
    let mut ring = [0.0; 4];
    if face.world == World::Saturn {
        bright *= ring_draw::exposure(view.eye - t.r, -t.r) as f32;
        // Where the ring's own zero is as seen from the turning planet.
        let [zero, ..] = ring_draw::axes(face);
        let turn = zero.dot(face.axes[1]).atan2(zero.dot(face.axes[0]));
        let reach = [ring_map::FROM, ring_map::TO].map(|km| (km / radii_km(face.world).0) as f32);
        ring = [reach[0], reach[1], 1.0, turn as f32];
    }
    let four = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
    let with = |[a, b, c]: [f32; 3], w: f32| [a, b, c, w];
    let all = [
        quad,
        four(x, (high / wide) as f32),
        four(y, face.turns as f32),
        four(z, 1.0),
        with(eye, depth),
        with(sun, bright),
        with(t.color, small),
        with(spot, 1.0),
        [0.0, 0.0, 0.0, look.rule],
        with(look.fall, 0.0),
        with(look.air, look.high / radii_km(face.world).0 as f32),
        with(look.haze, look.phase),
        ring,
    ];
    let burnt = face.burnt.map_or([0.0; 8], |b| b.words());
    let other = face.around.other.map_or([0.0; 4], |(r, wide)| {
        let to = own((r - t.r) / long).map(|x| x as f32);
        with(to, (wide / long) as f32)
    });
    std::array::from_fn(|k| match k.checked_sub(4 * all.len()) {
        Some(_) if k >= OTHER => other[k - OTHER],
        Some(_) if k >= BURNT => burnt[k - BURNT],
        Some(k) => rest[k],
        None => all[k / 4][k % 4],
    })
}

/// The sine of half the angle that the Sun takes up in the sky of a world `far` away from its
/// middle. Nothing from where Mercury is outwards: the maps' light is measured without it.
fn wide_star(far: f64) -> f64 {
    if far <= 0.0 {
        return 0.0;
    }
    let wide = (super::flight::sun_radius() / far).min(0.98);
    let x = ((wide - 0.02) / 0.03).clamp(0.0, 1.0);
    wide * x * x * (3.0 - 2.0 * x)
}

/// Take `share` of its dot's light away.
pub fn darken_dot(globe: &mut Globe, share: f32) {
    // The fourth of the row with its colour.
    globe[27] *= 1.0 - share;
}

// ------------------------------------------------------------------ on the card

/// A body's maps on the card.
struct Skin {
    bind: wgpu::BindGroup,
    /// Its colours, clouds and slopes, for whoever draws it in pieces.
    own: [Option<wgpu::TextureView>; 3],
    /// Slopes, clouds, lights at night, and the range of the slopes.
    has: [f32; 3],
    range: f32,
    /// Texels along a face of the largest layer, of the colours and of the heights, and
    /// how high the highest ground is, in radii.
    size: u32,
    fine: [u32; 2],
    high: f32,
    bytes: u64,
}

/// One face of one layer in all its sizes.
type Part = (Kind, usize, Vec<Vec<u8>>);

enum News {
    /// What is coming: kind, room on the card and range of each layer. The room is
    /// made on the other thread too: 60 MB of it take a slow card 50 ms.
    Begins(Vec<(Kind, wgpu::Texture, f32)>),
    Part(Part),
    Failed(String),
    /// The card has no room for it now.
    Short,
}

/// Why a map does not come.
#[derive(Debug)]
enum Stop {
    Bad(String),
    Short,
}

/// The other end of a [`Coming`].
struct Tell {
    to: SyncSender<News>,
    heard: Weak<()>,
}

impl Tell {
    fn send(&self, news: News) -> Result<(), SendError<News>> {
        self.to.send(news)
    }

    /// Nobody listens any more: known before anything is made.
    fn is_alone(&self) -> bool {
        self.heard.strong_count() == 0
    }
}

/// A map on its way to the card.
struct Coming {
    _hears: Arc<()>,
    who: usize,
    sharp: bool,
    news: Receiver<News>,
    textures: Vec<(Kind, wgpu::Texture)>,
    range: f32,
    high: f32,
    bytes: u64,
    /// Pieces that are here and not all on the card yet.
    here: std::collections::VecDeque<Slab>,
    left: usize,
}

/// One face of one layer in one size.
struct Slab {
    layer: usize,
    face: u32,
    size: u32,
    data: Vec<u8>,
    /// Bytes of it that are on the card: whole rows.
    done: usize,
}

/// The maps of a body.
#[derive(Default)]
struct Stock {
    small: Option<Skin>,
    sharp: Option<Skin>,
    /// The frame in which it was last near.
    wanted: u64,
    /// Seconds or so since the sharp one is there, up to 1.
    shows: f32,
    /// Its file was tried and is no good or not there.
    failed: bool,
    /// The card had no room for the sharp one: not before this frame again.
    again: u64,
}

pub struct Planets {
    pipe: wgpu::RenderPipeline,
    /// For what has no air.
    bare: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    first_layout: wgpu::BindGroupLayout,
    first: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    ring: RingDraw,
    globes: wgpu::Buffer,
    camera: wgpu::Buffer,
    /// Stands in for a layer that a body does not have.
    nothing: wgpu::TextureView,
    /// The card knows BC textures.
    packed: bool,
    /// Built-in graphics: maps are read with fewer looks.
    slow: bool,
    /// Bytes of maps that may go to the card in one frame, and that went in the last.
    each_frame: usize,
    handed: usize,
    /// Bytes that a sharp map leaves free on the card.
    leaves: u64,
    bodies: [Stock; BODIES],
    coming: Vec<Coming>,
    begun: bool,
    frame: u64,
    folder: Option<PathBuf>,
    /// What is drawn in this frame: the body of each instance and its map.
    drawn: Vec<Option<(usize, bool)>>,
    /// Which of them are burnt: those have clouds, whatever they had before.
    burnt: Vec<bool>,
}

/// What went wrong with each body's maps, for the panel that tells of it.
static TROUBLE: Mutex<[Option<String>; BODIES]> = Mutex::new([const { None }; BODIES]);

pub fn trouble(body: impl Into<Body>) -> Option<String> {
    let all = TROUBLE.lock().unwrap_or_else(|e| e.into_inner());
    all[body.into().number()].clone()
}

/// There was too little memory, and now there is enough.
fn no_longer_short(who: usize) {
    let mut all = TROUBLE.lock().unwrap_or_else(|e| e.into_inner());
    all[who].take_if(|said| said == SHORT);
}

fn say(who: usize, what: String) {
    let mut all = TROUBLE.lock().unwrap_or_else(|e| e.into_inner());
    all[who] = Some(what);
}

fn say_nothing() {
    *TROUBLE.lock().unwrap_or_else(|e| e.into_inner()) = [const { None }; BODIES];
}

/// Where sharp maps are looked for.
fn folder() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("COSMOS_MAPS") {
        return Some(named.into());
    }
    let exe = std::env::current_exe().ok()?;
    // From a checkout: where the tool puts them.
    let made = PathBuf::from("target/data/maps-ready");
    beside(&exe).into_iter().chain([made]).find(|p| p.is_dir())
}

/// Where the maps of the program `exe` may be: `maps-NAME` for `cosmos-NAME`, so that
/// two versions in one folder can have maps of their own, or else `maps`.
fn beside(exe: &Path) -> Vec<PathBuf> {
    let name = exe.file_stem().and_then(|s| s.to_str());
    let own = name.and_then(|s| s.strip_prefix("cosmos-"));
    let own = own.map(|n| exe.with_file_name(format!("maps-{n}")));
    own.into_iter()
        .chain([exe.with_file_name("maps")])
        .collect()
}

/// There are sharp maps to load.
#[cfg(test)]
pub fn has_folder() -> bool {
    folder().is_some()
}

/// Read a body's file. Its size is asked for first.
pub fn read(folder: &Path, body: impl Into<Body>) -> Result<Map, String> {
    let body = body.into();
    let name = body.file();
    let path = folder.join(&name);
    let long = std::fs::metadata(&path).map_err(|e| format!("{name}: {e}"))?;
    if long.len() > MOST_FILE {
        return Err(format!("{name} is too large"));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("{name}: {e}"))?;
    let map = Map::decode(&bytes).map_err(|e| format!("{name}: {e}"))?;
    if map.body != body {
        return Err(format!("{name} is of another body"));
    }
    Ok(map)
}

/// What to say of a file that an earlier version made: it can be used, and shows less.
/// Saturn's had no fine clouds.
fn outdated(map: &Map) -> Option<&'static str> {
    let old = map.body == World::Saturn.into() && map.layer(Kind::Slopes).is_none();
    old.then_some("This saturn.map is an old one, without the fine clouds.")
}

/// Unpack `map` on some threads and tell of it piece by piece.
fn unpack(device: &wgpu::Device, map: &Map, packed: bool, to: &Tell) {
    if to.is_alone() {
        return;
    }
    let head = |l: &Layer| {
        (
            l.kind,
            texture(device, format(l.kind, packed), l.face),
            l.range,
        )
    };
    let Some(heads) = if_it_fits(device, || map.layers.iter().map(head).collect()) else {
        _ = to.send(News::Short);
        return;
    };
    if to.send(News::Begins(heads)).is_err() {
        return;
    }
    let jobs = map.layers.iter().flat_map(|l| (0..6).map(move |k| (l, k)));
    let jobs = std::sync::Mutex::new(jobs);
    std::thread::scope(|s| {
        for _ in 0..HANDS {
            s.spawn(|| {
                loop {
                    let next = jobs.lock().unwrap_or_else(|e| e.into_inner()).next();
                    let Some((l, k)) = next else { return };
                    if to.is_alone() {
                        return;
                    }
                    let news = match planet_map::face(l, k, packed) {
                        Ok(sizes) => News::Part((l.kind, k, sizes)),
                        Err(e) => News::Failed(e),
                    };
                    let bad = matches!(news, News::Failed(_));
                    if to.send(news).is_err() || bad {
                        return;
                    }
                }
            });
        }
    });
}

/// The ground of a world that has no map, made up where nothing is known.
fn make_up(device: &wgpu::Device, body: Body, packed: bool, to: &Tell) {
    let Some(world) = made::World::new(body.name()) else {
        _ = to.send(News::Failed("its ground cannot be made".into()));
        return;
    };
    let head = |(kind, size, range)| {
        let format = match kind {
            // Steeper than eight bits can tell.
            Kind::Slopes => wgpu::TextureFormat::Rg16Float,
            _ => format(kind, packed),
        };
        (kind, texture(device, format, size), range)
    };
    let Some(heads) = if_it_fits(device, || made::layers(world.small).map(head).into()) else {
        _ = to.send(News::Short);
        return;
    };
    if to.send(News::Begins(heads)).is_err() {
        return;
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..HANDS / 2 {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k >= 6 || to.is_alone() {
                        return;
                    }
                    let made::Texels {
                        colour,
                        slopes,
                        heights,
                    } = world.face(k);
                    let of = |kind, data| planet_map::sizes(kind, made::FACE, data, packed);
                    let slopes = planet_map::fine_slopes(slopes, made::FACE as usize);
                    for (kind, sizes) in [
                        (Kind::Colour, of(Kind::Colour, colour)),
                        (Kind::Slopes, slopes),
                        (Kind::Heights, of(Kind::Heights, heights)),
                    ] {
                        if to.send(News::Part((kind, k, sizes))).is_err() {
                            return;
                        }
                    }
                }
            });
        }
    });
}

/// What `make` makes on the card, or nothing if the card refuses it the memory. Without
/// this the program would end.
fn if_it_fits<T>(device: &wgpu::Device, make: impl FnOnce() -> T) -> Option<T> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let made = make();
    cubecl::future::block_on(scope.pop())
        .is_none()
        .then_some(made)
}

/// Bytes on the card for all of `map`.
fn needs(map: &Map, packed: bool) -> u64 {
    let one = |l: &Layer| planet_map::room(l.kind, l.face, packed);
    map.layers.iter().map(one).sum()
}

/// Whether the card has room for so many bytes more, and something left. Yes if the
/// driver does not say.
fn has_room(device: &wgpu::Device, bytes: u64, leaves: u64) -> bool {
    let want = bytes + leaves;
    cosmos_gpu::context::free_memory_of(device, want).is_none_or(|free| free >= want)
}

fn format(kind: Kind, packed: bool) -> wgpu::TextureFormat {
    use wgpu::TextureFormat::*;
    match (kind, packed) {
        (Kind::Colour, true) => Bc7RgbaUnormSrgb,
        (Kind::Colour, false) => Rgba8UnormSrgb,
        (Kind::Heights, _) => R16Float,
        (Kind::Clouds, true) => Bc4RUnorm,
        (Kind::Clouds, false) => R8Unorm,
        (_, true) => Bc5RgUnorm,
        (_, false) => Rg8Unorm,
    }
}

fn texture(device: &wgpu::Device, format: wgpu::TextureFormat, size: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("a planet's map"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        mip_level_count: planet_map::levels(size),
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn cube(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    })
}

impl Planets {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let slow = device.adapter_info().device_type != wgpu::DeviceType::DiscreteGpu;
        let module =
            cosmos_gpu::render::rust_shader(device, "cosmos-planet (rust-gpu)", PLANET_SPV);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let buffer = |ty| wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let smooth = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let first_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("planets"),
            entries: &[
                entry(
                    0,
                    buffer(wgpu::BufferBindingType::Storage { read_only: true }),
                ),
                entry(1, buffer(wgpu::BufferBindingType::Uniform)),
                entry(2, smooth),
                // The ring, whose shadow falls on Saturn.
                entry(3, RingDraw::map()),
                entry(4, RingDraw::sampling()),
            ],
        });
        let map = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::Cube,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("a planet's maps"),
            entries: &[entry(0, map), entry(1, map), entry(2, map), entry(3, map)],
        });
        let both = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("planets"),
            bind_group_layouts: &[Some(&first_layout), Some(&layout)],
            immediate_size: 0,
        });
        let pipe = |fs| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("planets"),
                layout: Some(&both),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("globe_vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: HDR_FORMAT,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let buf = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let most = (super::flight_draw::MOST * WORDS * 4) as u64;
        let globes = buf("planets", most, wgpu::BufferUsages::STORAGE);
        let camera = buf("planets' camera", 64, wgpu::BufferUsages::UNIFORM);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("maps"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: if slow { 4 } else { 16 },
            ..Default::default()
        });
        let ring = RingDraw::new(device, queue, &module, &camera);
        let first = first(device, &first_layout, (&globes, &camera), &sampler, &ring);
        let bc = wgpu::Features::TEXTURE_COMPRESSION_BC;
        Self {
            slow,
            each_frame: if slow { EACH_FRAME_SLOW } else { EACH_FRAME },
            handed: 0,
            pipe: pipe("globe_fs"),
            bare: pipe("moon_fs"),
            first_layout,
            first,
            sampler,
            ring,
            globes,
            camera,
            nothing: cube(&texture(device, format(Kind::Clouds, false), 8)),
            layout,
            packed: device.features().contains(bc),
            leaves: LEAVES,
            bodies: std::array::from_fn(|_| Default::default()),
            coming: vec![],
            begun: false,
            frame: 0,
            folder: folder(),
            drawn: vec![],
            burnt: vec![],
        }
    }

    /// The small maps, once a flight begins.
    fn begin(&mut self, device: &wgpu::Device) {
        if std::mem::replace(&mut self.begun, true) {
            return;
        }
        let (packed, device) = (self.packed, device.clone());
        let mut to = vec![];
        for who in 0..BODIES {
            let (tell, coming) = Coming::new(who, false, 4);
            to.push(tell);
            self.coming.push(coming);
        }
        let all = || Ok([planet_map::split(SMALL)?, planet_map::split(SMALL_MOONS)?].concat());
        beside::spawn(move || match all() {
            Ok(maps) => {
                for m in &maps {
                    unpack(&device, m, packed, &to[m.body.number()]);
                }
                for (k, to) in to.iter().enumerate() {
                    if !maps.iter().any(|m| m.body.number() == k) {
                        _ = to.send(News::Failed("it has none".into()));
                    }
                }
            }
            Err::<_, String>(e) => to.iter().for_each(|to| {
                _ = to.send(News::Failed(format!("the small maps: {e}")));
            }),
        });
    }

    /// Nobody waits for maps any more: the threads that make them end.
    pub fn stop_loading(&mut self) {
        self.coming.clear();
    }

    /// Give all maps back, for whatever comes after the flight. The next one begins
    /// anew, with files that failed too.
    pub fn give_back(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.bodies = std::array::from_fn(|_| Default::default());
        // A thread that nobody listens to ends.
        self.coming.clear();
        self.drawn.clear();
        self.begun = false;
        self.take_ring(device, queue, &RingNow::default());
        say_nothing();
    }

    /// Bytes of sharp maps on the card or on their way.
    pub fn bytes(&self) -> u64 {
        let there = self.bodies.iter().filter_map(|b| b.sharp.as_ref());
        let coming = self.coming.iter().filter(|c| c.sharp).map(|c| c.bytes);
        there.map(|s| s.bytes).sum::<u64>() + coming.sum::<u64>()
    }

    /// Is the sharp map of `body` on the card?
    #[allow(dead_code)]
    pub fn is_sharp(&self, body: impl Into<Body>) -> bool {
        self.bodies[body.into().number()].sharp.is_some()
    }

    /// The colours of `face` and its clouds, if it has some, the texels along a side of them,
    /// and how brightly it is lit: the sharpest there is now.
    pub fn maps(
        &self,
        face: &Face,
    ) -> Option<(wgpu::TextureView, Option<wgpu::TextureView>, u32, f32)> {
        let stock = &self.bodies[face.body().number()];
        let skin = stock.sharp.as_ref().or(stock.small.as_ref())?;
        let [colours, clouds, _] = &skin.own;
        let bright = airless::ground(face.body()).map_or(look(face).bright, |g| g.bright);
        Some((colours.clone()?, clouds.clone(), skin.fine[0], bright))
    }

    /// The slopes of the ground of `face`, east and north, and how steep the steepest is.
    pub fn slopes(&self, face: &Face) -> Option<(wgpu::TextureView, f32)> {
        let stock = &self.bodies[face.body().number()];
        let skin = stock.sharp.as_ref().or(stock.small.as_ref())?;
        let steeper = airless::ground(face.body()).map_or(1.0, |g| g.steeper);
        Some((skin.own[2].clone()?, skin.range * steeper))
    }

    /// At most so many bytes a frame, and as a card does it that knows no BC textures.
    #[cfg(test)]
    fn hand_over(&mut self, each_frame: usize, packed: bool) {
        self.each_frame = each_frame;
        self.packed &= packed;
    }

    #[cfg(test)]
    pub fn look_in(&mut self, folder: Option<PathBuf>) {
        let none = folder.is_none();
        self.folder = folder;
        for b in &mut self.bodies {
            (b.failed, b.sharp) = (none, None);
        }
        say_nothing();
    }

    /// Ask for the sharp maps of what is near, one after the other.
    fn want(&mut self, device: &wgpu::Device, who: usize) {
        self.bodies[who].wanted = self.frame;
        let b = &self.bodies[who];
        let waits = b.failed || self.frame < b.again;
        if b.sharp.is_some() || waits || self.coming.iter().any(|c| c.sharp) {
            return;
        }
        let body = Body::of(who).expect("a body");
        if let Some(small) = made::makes(body.name()) {
            let (tell, coming) = Coming::new(who, true, 3);
            self.coming.push(coming);
            let (packed, device, leaves) = (self.packed, device.clone(), self.leaves);
            let one = |(kind, size, _)| planet_map::room(kind, size, packed);
            let bytes = made::layers(small).map(one).iter().sum();
            beside::spawn(move || match has_room(&device, bytes, leaves) {
                true => make_up(&device, body, packed, &tell),
                false => _ = tell.send(News::Short),
            });
            return;
        }
        let Some(folder) = self.folder.clone() else {
            self.bodies[who].failed = true;
            let text = "Only a small map here: the folder \"maps\" is missing.";
            say(who, text.into());
            return;
        };
        let (tell, coming) = Coming::new(who, true, 3);
        self.coming.push(coming);
        let (packed, device, leaves) = (self.packed, device.clone(), self.leaves);
        beside::spawn(move || match read(&folder, body) {
            Ok(map) => {
                if let Some(old) = outdated(&map) {
                    say(who, old.into());
                }
                match has_room(&device, needs(&map, packed), leaves) {
                    true => unpack(&device, &map, packed, &tell),
                    false => _ = tell.send(News::Short),
                }
            }
            Err(e) => _ = tell.send(News::Failed(e)),
        });
    }

    /// Hand over what has come, a little in each frame.
    fn take(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let mut room = self.each_frame;
        let mut k = 0;
        while k < self.coming.len() {
            match self.coming[k].go_on(queue, self.packed, &mut room) {
                Ok(false) => k += 1,
                Ok(true) => {
                    let done = self.coming.remove(k);
                    let skin = self.skin(device, &done);
                    let body = &mut self.bodies[done.who];
                    if done.sharp {
                        (body.sharp, body.shows) = (Some(skin), 0.0);
                        no_longer_short(done.who);
                    } else {
                        body.small = Some(skin);
                    }
                }
                Err(Stop::Short) if self.coming[k].sharp => {
                    let who = self.coming.remove(k).who;
                    // The one that nobody has looked at for longest makes room.
                    let gave = self.oldest().filter(|o| o.1 < self.frame);
                    if let Some((old, _)) = gave {
                        self.bodies[old].sharp = None;
                    }
                    let soon = if gave.is_some() { AGAIN / 10 } else { AGAIN };
                    self.bodies[who].again = self.frame + soon;
                    say(who, SHORT.into());
                }
                Err(e) => {
                    let e = match e {
                        Stop::Bad(e) => e,
                        Stop::Short => "The graphics card has too little free memory.".into(),
                    };
                    let bad = self.coming.remove(k);
                    self.bodies[bad.who].failed |= bad.sharp;
                    let left = if bad.sharp {
                        "a small map"
                    } else {
                        "a plain colour"
                    };
                    // Nobody expects a small map of what is made here.
                    let made = Body::of(bad.who).is_some_and(|b| made::makes(b.name()).is_some());
                    if bad.sharp || !made {
                        say(bad.who, format!("Only {left} here. {e}"));
                    }
                }
            }
        }
        self.handed = self.each_frame - room;
        // Those not near for a while go first when there is too much, and all
        // that were not for long.
        while let Some((k, last)) = self.oldest() {
            let away = self.frame - last;
            if away > KEPT || self.bytes() > MOST && away > 0 {
                self.bodies[k].sharp = None;
            } else {
                break;
            }
        }
    }

    /// The body with a sharp map that nobody has looked at for longest, and since when.
    fn oldest(&self) -> Option<(usize, u64)> {
        let all = self.bodies.iter().enumerate();
        all.filter(|b| b.1.sharp.is_some())
            .map(|(k, b)| (k, b.wanted))
            .min_by_key(|b| b.1)
    }

    fn skin(&self, device: &wgpu::Device, c: &Coming) -> Skin {
        let find = |kind| c.textures.iter().find(|t| t.0 == kind).map(|t| cube(&t.1));
        let size = |kind| {
            c.textures
                .iter()
                .find(|t| t.0 == kind)
                .map_or(1, |t| t.1.width())
        };
        let [colour, slopes, clouds, night, heights] = Kind::ALL.map(find);
        let own = [colour.clone(), clouds.clone(), slopes.clone()];
        // What has heights has no clouds, and the other way round.
        let views = [colour, slopes, heights.or(clouds), night];
        let has = |k: usize| if views[k].is_some() { 1.0 } else { 0.0 };
        let entry = |k: usize| wgpu::BindGroupEntry {
            binding: k as u32,
            resource: wgpu::BindingResource::TextureView(
                views[k].as_ref().unwrap_or(&self.nothing),
            ),
        };
        Skin {
            bind: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("a planet's maps"),
                layout: &self.layout,
                entries: &[entry(0), entry(1), entry(2), entry(3)],
            }),
            own,
            has: [has(1), has(2), has(3)],
            range: c.range,
            size: c.textures.iter().map(|t| t.1.width()).max().unwrap_or(1),
            fine: [size(Kind::Colour), size(Kind::Heights)],
            high: c.high,
            bytes: c.bytes,
        }
    }

    /// The ring as it is `now`, also for its shadow.
    fn take_ring(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, now: &RingNow) {
        let mut room = self.each_frame;
        let camera = &self.camera;
        if !self.ring.become_now(device, queue, camera, now, &mut room) {
            return;
        }
        self.first = first(
            device,
            &self.first_layout,
            (&self.globes, &self.camera),
            &self.sampler,
            &self.ring,
        );
    }

    /// Everything for a picture: `globes` are those of the balls that are drawn, in
    /// their order. `right` and `up`: the camera's axes, w the tangents of half the
    /// field of view. `ring`: what it is, where it is in the picture if it is, and its
    /// own particles if it is drawn from them.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: ([f32; 4], [f32; 4], (u32, u32)),
        globes: &[Option<(Body, Globe)>],
        (now, ring, grains): (
            &RingNow,
            Option<&Band>,
            Option<(Grains, wgpu::BufferBinding<'_>)>,
        ),
    ) {
        self.begin(device);
        self.take_ring(device, queue, now);
        self.ring.set(device, queue, &self.camera, ring, grains);
        self.prepare_globes(device, queue, camera, globes);
    }

    /// The same for bodies alone, where Saturn's ring is not in the picture.
    pub fn prepare_globes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        (right, up, size): ([f32; 4], [f32; 4], (u32, u32)),
        globes: &[Option<(Body, Globe)>],
    ) {
        self.begin(device);
        self.frame += 1;
        for (body, g) in globes.iter().flatten() {
            if g[30] as f64 > NEAR {
                self.want(device, body.number());
            }
        }
        self.take(device, queue);
        let mut words = vec![];
        self.drawn.clear();
        self.burnt.clear();
        for g in globes.iter().take(super::flight_draw::MOST) {
            let mut one = g.as_ref().map_or([0.0; WORDS], |g| g.1);
            let who = g.as_ref().map(|g| g.0.number());
            let mut what = None;
            if let Some(k) = who {
                let is = Body::of(k).expect("a body");
                if is == World::Saturn.into() {
                    one[49] = (self.ring.map_to() / radii_km(World::Saturn).0) as f32;
                }
                let body = &mut self.bodies[k];
                let skin = body.sharp.as_ref().or(body.small.as_ref());
                if let Some(s) = skin {
                    if body.sharp.is_some() {
                        body.shows = (body.shows + 0.03).min(1.0);
                    }
                    let ground = airless::ground(is);
                    one[15] = s.range * ground.map_or(1.0, |g| g.steeper);
                    one[31] = if body.sharp.is_some() {
                        let before = body.small.as_ref().map_or(0, |s| s.size);
                        body.shows.max(begins(one[30], before))
                    } else {
                        1.0
                    };
                    one[32..35].copy_from_slice(&s.has);
                    // Without a size the shader takes the plain look close by too.
                    one[39] = if self.slow { 0.0 } else { s.size as f32 };
                    if airless::is(is) {
                        let [colours, heights] = s.fine.map(|n| n as f32);
                        one[44..48].copy_from_slice(&[
                            colours,
                            heights,
                            0.0,
                            self.slow as u32 as f32,
                        ]);
                        one[39] = s.size as f32;
                        one[71] = s.high;
                    }
                    what = Some((k, body.sharp.is_some()));
                }
            }
            self.drawn.push(what);
            self.burnt.push(one[BURNT + 1] > 0.0);
            words.extend(one);
        }
        let bytes = |w: &[f32]| w.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        if !words.is_empty() {
            queue.write_buffer(&self.globes, 0, &bytes(&words));
        }
        let tall = size.1 as f32;
        let camera = [
            right,
            up,
            [
                size.0 as f32,
                tall,
                2.0 * up[3] / tall,
                (tall / 1080.0).max(0.75),
            ],
            [0.0; 4],
        ];
        queue.write_buffer(&self.camera, 0, &bytes(camera.as_flattened()));
    }

    /// Whether the picture has this ring already: a large map takes some frames.
    pub fn has_ring(&self, now: &RingNow) -> bool {
        self.ring.is(now)
    }

    /// Saturn's ring, after everything that is seen through it.
    pub fn draw_ring(&self, pass: &mut wgpu::RenderPass) {
        self.ring.draw(pass);
    }

    /// What a drawing of its own needs that uses these bodies: how all of them and how the maps
    /// of one are bound, as groups 0 and 1.
    pub fn layouts(&self) -> [&wgpu::BindGroupLayout; 2] {
        [&self.first_layout, &self.layout]
    }

    /// Bind both for body `k`, if its map is there.
    pub fn bind(&self, pass: &mut wgpu::RenderPass, k: u32) -> bool {
        let Some(Some((who, sharp))) = self.drawn.get(k as usize) else {
            return false;
        };
        let body = &self.bodies[*who];
        let skin = if *sharp { &body.sharp } else { &body.small };
        let Some(skin) = skin else { return false };
        pass.set_bind_group(0, &self.first, &[]);
        pass.set_bind_group(1, &skin.bind, &[]);
        true
    }

    /// Draw ball `k` if its map is there.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, k: u32) -> bool {
        let Some(Some((who, sharp))) = self.drawn.get(k as usize) else {
            return false;
        };
        let body = &self.bodies[*who];
        let skin = if *sharp { &body.sharp } else { &body.small };
        let Some(skin) = skin else { return false };
        let bare = Body::of(*who).is_some_and(airless::is) && !self.burnt[k as usize];
        pass.set_pipeline(if bare { &self.bare } else { &self.pipe });
        pass.set_bind_group(0, &self.first, &[]);
        pass.set_bind_group(1, &skin.bind, &[]);
        pass.draw(0..6, k..k + 1);
        true
    }
}

/// What all planets are drawn with.
fn first(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    (globes, camera): (&wgpu::Buffer, &wgpu::Buffer),
    sampler: &wgpu::Sampler,
    ring: &RingDraw,
) -> wgpu::BindGroup {
    let ice = ring.ice();
    let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("planets"),
        layout,
        entries: &[
            entry(0, globes.as_entire_binding()),
            entry(1, camera.as_entire_binding()),
            entry(2, wgpu::BindingResource::Sampler(sampler)),
            entry(3, wgpu::BindingResource::TextureView(&ice)),
            entry(4, wgpu::BindingResource::Sampler(&ring.sampler)),
        ],
    })
}

impl Coming {
    /// `most`: how many pieces wait at most.
    fn new(who: usize, sharp: bool, most: usize) -> (Tell, Self) {
        let (to, news) = sync_channel(most);
        let hears = Arc::new(());
        let heard = Arc::downgrade(&hears);
        let coming = Self {
            _hears: hears,
            who,
            sharp,
            news,
            textures: vec![],
            range: 1.0,
            high: 0.0,
            bytes: 0,
            here: Default::default(),
            left: usize::MAX,
        };
        (Tell { to, heard }, coming)
    }

    /// Up to `room` bytes further. True: all of it is on the card.
    fn go_on(&mut self, queue: &wgpu::Queue, packed: bool, room: &mut usize) -> Result<bool, Stop> {
        while *room > 0 {
            if let Some(piece) = self.here.front_mut() {
                let sent = piece.put(queue, &self.textures[piece.layer], *room);
                *room -= sent;
                if piece.is_done() {
                    self.here.pop_front();
                    self.left -= 1;
                } else if sent == 0 {
                    // Not even a row fits any more.
                    break;
                }
                continue;
            }
            if self.left == 0 {
                return Ok(true);
            }
            match self.news.try_recv() {
                Ok(News::Begins(layers)) => {
                    self.left = 0;
                    for (kind, texture, range) in layers {
                        let face = texture.width();
                        self.left += 6 * planet_map::levels(face) as usize;
                        self.bytes += match texture.format() {
                            wgpu::TextureFormat::Rg16Float => {
                                2 * planet_map::room(kind, face, false)
                            }
                            _ => planet_map::room(kind, face, packed),
                        };
                        match kind {
                            Kind::Slopes => self.range = range,
                            Kind::Heights => self.high = range,
                            _ => (),
                        }
                        self.textures.push((kind, texture));
                    }
                }
                Ok(News::Part((kind, face, sizes))) => {
                    let l = self.textures.iter().position(|t| t.0 == kind);
                    let l = l.ok_or_else(|| Stop::Bad("a layer that was not announced".into()))?;
                    for (k, data) in sizes.into_iter().enumerate() {
                        self.here.push_back(Slab {
                            layer: l,
                            face: face as u32,
                            size: k as u32,
                            data,
                            done: 0,
                        });
                    }
                }
                Ok(News::Failed(e)) => return Err(Stop::Bad(e)),
                Ok(News::Short) => return Err(Stop::Short),
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => {
                    return Err(Stop::Bad("a map ended too early".into()));
                }
            }
        }
        Ok(false)
    }
}

impl Slab {
    /// Hand over as many of its rows as fit into `most` bytes, and say how many bytes
    /// that were. A face of 2,048 pixels has 4 MB, and 16 on a card without BC
    /// textures: more than built-in graphics get in a frame.
    fn put(&mut self, queue: &wgpu::Queue, of: &(Kind, wgpu::Texture), most: usize) -> usize {
        let (kind, texture) = of;
        let wide = texture.width() >> self.size;
        // Packed, a row is of squares of four by four.
        let (row, high) = match texture.format().is_compressed() {
            true => (wide / 4 * kind.block() as u32, 4),
            false => (
                wide * texture.format().block_copy_size(None).unwrap_or(4),
                1,
            ),
        };
        let left = &self.data[self.done..];
        let rows = left.len().min(most) / row as usize;
        let bytes = rows * row as usize;
        if rows == 0 {
            return 0;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: self.size,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: self.done as u32 / row * high,
                    z: self.face,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &left[..bytes],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: wide,
                height: rows as u32 * high,
                depth_or_array_layers: 1,
            },
        );
        self.done += bytes;
        bytes
    }

    fn is_done(&self) -> bool {
        self.done == self.data.len()
    }
}

#[cfg(test)]
#[path = "planet_draw/tests.rs"]
pub(crate) mod tests;
