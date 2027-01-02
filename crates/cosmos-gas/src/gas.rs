//! The gas on the card. What each kernel does is said in `shaders/cosmos-gas`.

use crate::card::Card;
use glam::{UVec4, Vec3, Vec4};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

const LEAF: u32 = 16;
const BUNCH: u32 = 64;
const FOUR: u32 = 4;
/// Keys that one group of the sort handles, what a digit can be, and counts that one adds up.
const BLOCK: u32 = 1024;
const DIGITS: u32 = 64;
const SOME: u32 = 256;
pub const TICKS: u32 = 4096;
/// Turns of the sort.
const TURNS: u32 = 8;

/// The laws and numbers of the gas.
#[derive(Clone, Copy, Debug)]
pub struct Law {
    /// The gas's exponent.
    pub gamma: f32,
    /// How wide a piece is over the distance to its neighbours: 1.2 makes 58 of them.
    pub eta: f32,
    /// Viscosity in shocks: for sound, for speed, and how much heat goes along.
    pub alpha: f32,
    pub beta: f32,
    pub conduct: f32,
    /// How much of the time that a sound or a pull takes a step may last.
    pub courant: f32,
    pub force: f32,
    /// A hole of mass 1 at the middle, and how near it a piece is gone.
    pub hole: bool,
    pub eaten: f32,
    /// Its GM/c^2: 1 in these units, or 0 for Newton's pull.
    pub einstein: f32,
    /// How strongly the pieces attract each other (0: not at all), and how large a box
    /// may look from one of them, to count as one.
    pub pull: f32,
    pub theta: f32,
    /// Whether it also counts how the weight in such a box lies around its middle (its
    /// quadrupole). Settled when the gas is made.
    pub fine: bool,
    /// The longest step and the widest piece.
    pub longest: f32,
    pub widest: f32,
    /// Beyond this reach a piece's pull gets no softer. 0: there is no such reach.
    pub softest: f32,
    /// By which share speeds fall in a unit of time.
    pub calm: f32,
    /// Whether the pieces push on each other.
    pub pressure: bool,
    /// A star of mass 1 in place of the hole: how large its core is, on which its gas
    /// rests, and how soft (`law::by_star`). 0: a hole.
    pub core: f32,
    pub soft: f32,
    /// While `calm` works on two worlds at x = -a and x = a: a, and how fast each shall turn
    /// around z. All 0: they come to rest.
    pub turn: Vec3,
    /// Which share of their speed the first `dragged` pieces lose in a unit of time.
    pub drag: f32,
    pub dragged: u32,
    /// How many pieces, from number 0 on, attract each other.
    pub heavy: u32,
    /// Rock and iron in place of the ideal gas (`shaders/cosmos-gas/src/rock.rs`).
    pub rock: Option<Two>,
    /// Whether a piece of gas is spread out as Wendland's function and not as a cubic
    /// spline, over 58 neighbours either way. With 100 (`eta` = 1.44) gas that slides past
    /// gas is truer still, but a round costs a fifth more and thin layers need four times
    /// the pieces. Settled when the gas is made. Rock always has the spline, with which it
    /// was tested.
    pub wide: bool,
    /// Friction only where the gas is squeezed. None: always all of `alpha`.
    pub fade: Option<Fade>,
    /// How the gas shines its heat away, if it does. Not for rock.
    pub shines: Option<Shine>,
    /// The sides of a box that begins again behind its walls, for tests. 0: no walls.
    /// Whether there are any is settled when the gas is made.
    pub side: Vec3,
    /// Friction inside solid rock and ice (`shaders/cosmos-gas/src/solid.rs`). Only with
    /// `rock`. Whether there is any is settled when the gas is made; without it nothing of it
    /// runs.
    pub solid: Option<Solid>,
    /// At a hole friction only acts on what two pieces come closer beyond `ease` times
    /// sqrt(GM/r^3) times their distance. So fast the hole's pull alone brings neighbours
    /// together in a smooth stream, and friction must not take that for a shock (Nixon et al.
    /// 2026, arXiv:2605.20327). Only where the gas is so cold that at this speed the friction
    /// `beta` outweighs that for sound, `alpha`. 0: friction acts on all of it. Only for gas
    /// that is `wide`, not in a box.
    pub ease: f32,
    /// Whether each piece takes the step that it needs, and not the shortest one of the 64 in its
    /// bunch, and tells its neighbours that one, and not the shorter one that it may have to take
    /// for a while because a step begins at a multiple of its length. A step is at most four
    /// times as long as those of the neighbours, so without this short steps spread through gas
    /// that needs none (research/notes/star-speed.md). Only for gas that is `wide`, not in a box.
    pub own_steps: bool,
    /// A large world near by, about which the place 0 falls freely. Only with `pull`.
    pub near: Option<Near>,
    /// The pull leaf by leaf (`shaders/cosmos-gas/src/group.rs`), which is quicker. None: as
    /// [`Self::theta`] and [`Self::fine`] say. Whether it is there is settled when the gas is
    /// made.
    pub quick: Option<Quick>,
}

impl Law {
    /// Whether pulls may be older than a step.
    pub(crate) fn late(&self) -> bool {
        self.pull > 0.0 && self.quick.is_some_and(|q| q.late > 0.0)
    }
}

/// How exact the quick pull is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quick {
    /// Which share of the least pull on the pieces of a leaf may be left out of a box.
    pub off: f32,
    /// Which share of a box's pull may be left out because the leaf is wide. Beyond this each
    /// piece of the leaf sums up the box by itself.
    pub wide: f32,
    /// How large box and leaf may be over their distance, as long as no pull is known.
    pub first: f32,
    /// By which share the pull on a piece may be off because it is older than its step. It is
    /// then taken to change as evenly as it last did, and is worked out anew when that would be
    /// off by more. 0: it is worked out at every step. Not for solid matter.
    pub late: f32,
}

impl Default for Quick {
    /// At least as exact as `theta` 0.5 with quadrupoles.
    fn default() -> Self {
        Self {
            off: 3e-3,
            wide: 5e-3,
            first: 0.4,
            late: 0.0,
        }
    }
}

impl Quick {
    fn on_card(self) -> Vec4 {
        // Where 5 x^4 / (1 - x)^2 is `wide`.
        let root = (self.wide / 5.0).sqrt();
        let x = 0.5 * ((root * root + 4.0 * root).sqrt() - root);
        Vec4::new(self.off, self.late, x, self.first)
    }
}

/// A world that is not among the pieces but whose pull differs from one of them to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    pub place: Vec3,
    pub mass: f32,
    pub radius: f32,
}

/// How much shear a material holds, in the units of the pieces' pressure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    /// Which share of the pressure broken matter holds.
    pub broken: f32,
    /// Whole matter holds that share at first, and never more than `most`.
    pub whole: f32,
    pub most: f32,
    /// How stiff it is against shear.
    pub stiff: f32,
    /// Another limit: so much, and that share of the pressure on top.
    pub base: f32,
    pub slope: f32,
    /// How fast it gets weak on the way to its melting point; 0: never.
    pub softens: f32,
    /// What holds without any pressure. For tests.
    pub glue: f32,
}

impl Grip {
    /// Holds nothing, as a liquid.
    pub const NONE: Self = Self {
        broken: 0.0,
        whole: 0.0,
        most: 0.0,
        stiff: 0.0,
        base: 0.0,
        slope: 0.0,
        softens: 0.0,
        glue: 0.0,
    };

    fn on_card(self) -> [Vec4; 2] {
        [
            Vec4::new(self.broken, self.whole, self.most, self.stiff),
            Vec4::new(self.base, self.slope, self.softens, self.glue),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    /// Of iron, rock and ice.
    pub grips: [Grip; 3],
    /// For tests: a pull that is the same everywhere, and how many pieces, from number 0 on,
    /// stay where they are.
    pub pull: Vec3,
    pub fixed: u32,
    /// Iron, rock and ice with a number below these hold nothing.
    pub from: [u32; 3],
}

/// Morris and Monaghan's switch (1997, J. Comput. Phys. 136, 41) in the form of Price et
/// al. 2018, equation 45: `Law::alpha` times a share that rises as fast as the gas is
/// squeezed and fades away within the time in which a sound crosses a few pieces.
#[derive(Clone, Copy, Debug)]
pub struct Fade {
    /// The share that always stays.
    pub least: f32,
    /// How fast it fades: over the time h / (decay x sound).
    pub decay: f32,
}

impl Fade {
    /// The numbers of Bonnerot et al. 2016 (section 2) and Price et al. 2018.
    pub const PAPER: Self = Self {
        least: 0.01,
        decay: 0.1,
    };
}

/// Pieces of two materials, or of three with ice. `Pieces::speed.w` is then their heat, in
/// units of GM/R of the Earth, and `Pieces::mass` that of one piece of rock.
#[derive(Clone, Copy, Debug)]
pub struct Two {
    /// So many pieces, from number 0 on, are iron. The others are rock.
    pub iron: u32,
    /// How many times as heavy as one of rock each of them is.
    pub ratio: f32,
    /// Whether friction fades where the matter only turns (Balsara 1995).
    pub fades: bool,
    /// The pieces from this number on are ice, and how heavy each is.
    pub ice: u32,
    pub ice_ratio: f32,
    /// Where the tables of iron, rock and ice begin in what [`Gas::with_tables`] got. None:
    /// Tillotson's formula, which knows no ice.
    pub tables: Option<[u32; 3]>,
}

impl Default for Two {
    fn default() -> Self {
        Self {
            iron: 0,
            ratio: 1.0,
            fades: true,
            ice: u32::MAX,
            ice_ratio: 1.0,
            tables: None,
        }
    }
}

/// Gas that shines its heat away: how long it takes for most of it, and how cold it gets, as
/// pressure over density. The light leaves at once and pushes nothing, so this is the one end
/// of what may happen; a gas that keeps all is the other (Bonnerot et al. 2016).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shine {
    pub time: f32,
    pub cold: f32,
}

impl Default for Law {
    fn default() -> Self {
        Self {
            gamma: 5.0 / 3.0,
            eta: 1.2,
            alpha: 1.0,
            beta: 2.0,
            conduct: 1.0,
            courant: 0.3,
            force: 0.25,
            hole: false,
            eaten: 4.0,
            einstein: 1.0,
            pull: 0.0,
            theta: 0.6,
            fine: true,
            longest: 0.01,
            widest: 1e9,
            softest: 0.0,
            calm: 0.0,
            turn: Vec3::ZERO,
            pressure: true,
            core: 0.0,
            soft: 0.005,
            drag: 0.0,
            dragged: 0,
            heavy: u32::MAX,
            rock: None,
            wide: true,
            fade: Some(Fade::PAPER),
            shines: None,
            side: Vec3::ZERO,
            solid: None,
            ease: 0.0,
            own_steps: false,
            near: None,
            quick: None,
        }
    }
}

#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct By {
    count: UVec4,
    level: [UVec4; 8],
    gas: Vec4,
    more: Vec4,
    hole: Vec4,
    time: Vec4,
    flags: UVec4,
    star: Vec4,
    rock: Vec4,
    fade: Vec4,
    side: Vec4,
    over: Vec4,
    ice: Vec4,
    tables: UVec4,
    turn: Vec4,
    near: Vec4,
    near_size: Vec4,
    quick: Vec4,
}

/// `solid::Grips` in the shaders.
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Grips {
    own: [Vec4; 6],
    slope: Vec4,
    from: Vec4,
}

/// What only matter with strength needs.
struct Hard {
    grips: wgpu::Buffer,
    hold: wgpu::Buffer,
    rate: wgpu::Buffer,
    taut: wgpu::Buffer,
    carry_k: Kernel,
    cut_k: Kernel,
    /// The push for as long as nothing holds: [`Gas::holds`].
    loose_k: Kernel,
}

/// What is known about the pieces is copied in the new order, one thing after the other, and then
/// all of it back at once.
struct Sorted {
    to: Kernel,
    back: Kernel,
}

struct Kernel {
    pipe: wgpu::ComputePipeline,
    bind: wgpu::BindGroup,
}

/// Pieces to begin with.
pub struct Pieces {
    /// Place and reach.
    pub place: Vec<Vec4>,
    /// Speed and entropy.
    pub speed: Vec<Vec4>,
    /// The mass of each.
    pub mass: f32,
}

/// What the pieces are at some moment, in the order of their numbers.
pub struct Now {
    /// Place and reach (negative: the hole has it).
    pub place: Vec<Vec4>,
    /// Speed and entropy.
    pub speed: Vec<Vec4>,
    /// Density, a factor near 1, pressure over density, and how often the longest step
    /// is halved, with half of the friction's share after the point. With rock and iron the last one holds more (`Mark` in the shaders), and
    /// both densities are those that rock would have.
    pub dense: Vec<Vec4>,
    /// What pushes and pulls them, but for the hole.
    pub push: Vec<Vec4>,
    /// The heat that shocks have made in each, over its mass.
    pub made: Vec<f32>,
    /// Which share of the friction is on, if it fades (`Law::fade`).
    pub fade: Vec<f32>,
    /// Time since the beginning.
    pub time: f64,
    pub eaten: u32,
    /// How often something did not fit. Must be 0.
    pub full: u32,
}

pub struct Gas {
    pub count: u32,
    /// Rounds that built-in graphics get in one go.
    at_once: AtomicU32,
    pub mass: f32,
    pub law: Law,
    levels: Vec<UVec4>,
    by: wgpu::Buffer,
    by_all: wgpu::Buffer,
    pub place: wgpu::Buffer,
    pub speed: wgpu::Buffer,
    pub push: wgpu::Buffer,
    pub dense: wgpu::Buffer,
    /// Which way the gas gets denser, and how fast.
    pub lean: wgpu::Buffer,
    pub guess: wgpu::Buffer,
    /// The pull on each piece when its step last ended. Only kept in order for
    /// [`Law::quick`].
    pub weight: wgpu::Buffer,
    /// How that changes, and for how many moments it is good: for [`Quick::late`].
    pub trend: Option<wgpu::Buffer>,
    pub state: wgpu::Buffer,
    /// What `made.rs` reads.
    pub tables: wgpu::Buffer,
    pub clock: wgpu::Buffer,
    groups: wgpu::Buffer,
    /// As many groups as there are bunches, for [`Self::over_all`].
    all: wgpu::Buffer,
    empty: wgpu::Buffer,
    hard: Option<Hard>,
    /// Nothing holds for now, and none of the work for it is done.
    loose: bool,
    clock_k: Kernel,
    drift_k: Kernel,
    leaf_k: Kernel,
    node_k: Kernel,
    level_binds: Vec<wgpu::BindGroup>,
    mark_k: Kernel,
    mark_all: wgpu::BindGroup,
    dense_k: Kernel,
    pull_k: Kernel,
    push_k: Kernel,
    least_k: Kernel,
    key_k: Kernel,
    count_k: [Kernel; 2],
    sum_k: [Kernel; 3],
    move_k: [Kernel; 2],
    turn_binds: Vec<[wgpu::BindGroup; 2]>,
    sorted: Vec<Sorted>,
    /// How much of a round is done now (`tell.rs`): the counts of groups, then
    /// [`Self::PLAN`].
    pub plan: wgpu::Buffer,
    tell_k: Kernel,
    /// Before a sort (and how many things are put in order), before a round, and once it is known
    /// who ends a step.
    tells: [wgpu::Buffer; 3],
    tell_binds: [wgpu::BindGroup; 3],
}

/// Counts of groups in the plan, in bytes: as in `shaders/cosmos-gas/src/tell.rs`.
mod plan {
    pub const CLOCK: u64 = 0;
    pub const ALL: u64 = 12;
    pub const LEAVES: u64 = 24;
    pub const LEVELS: u64 = 36;
    pub const DENSE: u64 = 120;
    pub const PULL: u64 = 132;
    pub const PUSH: u64 = 144;
    pub const LEAST: u64 = 156;
    pub const SORTING: u64 = 168;
    pub const FUEL: u64 = 212;
    pub const COST: u64 = 256;
    /// For step `k` of a sort: what it does, and for a turn also its sums.
    pub const fn step(k: usize) -> u64 {
        288 + 36 * k as u64
    }
}

/// How far a piece reaches in gas of this density.
pub fn reach(eta: f32, mass: f32, rho: f32) -> f32 {
    eta * (mass / rho).cbrt()
}

/// Groups in one direct call, as wgpu counts.
const ONE_WAY: u32 = 65_535;

/// The levels of the tree: where the boxes of each begin, and how many there are.
fn levels(count: u32) -> Vec<UVec4> {
    let mut all = vec![];
    let (mut from, mut many) = (0, count.div_ceil(LEAF));
    loop {
        all.push(UVec4::new(from, many, 0, 0));
        // The card has room for eight levels: beyond 8.4 million pieces the last is wider.
        if many <= 32 || (all.len() == 8 && many <= 64) {
            return all;
        }
        assert!(all.len() < 8, "no tree holds {count} pieces");
        from += many;
        many = many.div_ceil(FOUR);
    }
}

impl Gas {
    pub fn new(card: &Card, pieces: &Pieces, law: Law) -> Self {
        Self::with_tables(card, pieces, law, &[[0.0; 4]])
    }

    /// With the tables of materials that `Two::tables` points into.
    pub fn with_tables(card: &Card, pieces: &Pieces, law: Law, tables: &[[f32; 4]]) -> Self {
        let device = &card.device;
        let module = card.shaders();
        let count = pieces.place.len() as u32;
        let levels = levels(count);
        let boxes = levels.last().map_or(0, |l| l.x + l.y);
        let buffer = |name: &str, size: u64, more: wgpu::BufferUsages| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(name),
                size,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_SRC
                    | wgpu::BufferUsages::COPY_DST
                    | more,
                mapped_at_creation: false,
            })
        };
        let none = wgpu::BufferUsages::empty();
        let n = u64::from(count);
        let [place, speed, push, dense, guess, state, weight, lean] = [
            "place", "speed", "push", "dense", "guess", "state", "weight", "lean",
        ]
        .map(|name| buffer(name, 16 * n, none));
        let [keys, other] = ["keys", "other"].map(|name| buffer(name, 12 * n, none));
        let nodes = buffer("nodes", 48 * u64::from(boxes), none);
        let lies = buffer("lies", 32 * u64::from(boxes), none);
        let made = buffer("tables", 16 * tables.len() as u64, none);
        card.queue
            .write_buffer(&made, 0, bytemuck::cast_slice(tables));
        let clock = buffer("clock", 64, none);
        // Four numbers for the bunches whose step ends, and four for those that need a new pull.
        let groups = buffer("groups", 32, wgpu::BufferUsages::INDIRECT);
        let bunches = count.div_ceil(BUNCH);
        assert!(
            bunches <= ONE_WAY || card.takes_many_groups(),
            "this card takes no more than {} pieces",
            ONE_WAY * BUNCH
        );
        let all = buffer("all", 16, wgpu::BufferUsages::INDIRECT);
        card.queue
            .write_buffer(&all, 0, bytemuck::cast_slice(&[bunches, 1, 1, 0]));
        let empty = buffer("empty", 16, none);
        let list = buffer("list", 4 * u64::from(count.div_ceil(BUNCH)), none);
        let late = law.late();
        assert!(
            !late || law.solid.is_none() && law.rock.is_some() && law.side == Vec3::ZERO,
            "old pulls are only for liquid rock, iron and ice"
        );
        let trend = late.then(|| buffer("trend", 16 * n, none));
        let olds = late.then(|| buffer("olds", list.size(), none));
        let woken = buffer("woken", 4 * n, none);
        let plan = buffer("plan", 1280, wgpu::BufferUsages::INDIRECT);
        let counts = u64::from(count.div_ceil(BLOCK) * DIGITS);
        let counts = buffer("counts", 4 * (counts + counts.div_ceil(SOME.into())), none);
        let uniform = |name: &str, size: u64| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(name),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let by = uniform("by", size_of::<By>() as u64);
        let by_all = uniform("by all", size_of::<By>() as u64);

        let bind = |pipe: &wgpu::ComputePipeline, set: u32, with: &[(u32, &wgpu::Buffer)]| {
            let entries: Vec<_> = with
                .iter()
                .map(|(binding, b)| wgpu::BindGroupEntry {
                    binding: *binding,
                    resource: b.as_entire_binding(),
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipe.get_bind_group_layout(set),
                entries: &entries,
            })
        };
        let kernel = |name: &str, with: &[(u32, &wgpu::Buffer)]| {
            let pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module: &module,
                entry_point: Some(name),
                compilation_options: wgpu::PipelineCompilationOptions {
                    // Every kernel sets what it shares by itself.
                    zero_initialize_workgroup_memory: false,
                    ..Default::default()
                },
                cache: None,
            });
            let bind = bind(&pipe, 0, with);
            Kernel { pipe, bind }
        };
        let clock_k = kernel("gas::clock_cs", &[(8, &clock), (9, &groups)]);
        let drift_k = kernel(
            "gas::drift_cs",
            &[
                (0, &by),
                (1, &place),
                (3, &speed),
                (4, &push),
                (6, &guess),
                (7, &state),
                (8, &clock),
            ],
        );
        let leaf_k = kernel(
            "tree::leaf_cs",
            &[(0, &by), (1, &place), (2, &nodes), (7, &state), (15, &lies)],
        );
        let node_k = kernel("tree::node_cs", &[(0, &by), (2, &nodes), (15, &lies)]);
        let small = |x: u32| {
            let own = uniform("small", 16);
            card.queue
                .write_buffer(&own, 0, bytemuck::bytes_of(&UVec4::new(x, 0, 0, 0)));
            own
        };
        let level_binds = (1..levels.len() as u32)
            .map(|k| bind(&node_k.pipe, 1, &[(0, &small(k))]))
            .collect();
        let more: Vec<_> = (trend.iter().zip(&olds))
            .flat_map(|(t, o)| [(12, &weight), (20, t), (21, o)])
            .collect();
        let mark = |by| {
            let mut all = vec![
                (0, by),
                (1, &place),
                (7, &state),
                (8, &clock),
                (9, &groups),
                (10, &list),
                (11, &woken),
            ];
            all.extend(&more);
            all
        };
        let name = ["gas::mark_cs", "gas::mark_late_cs"][usize::from(late)];
        let mark_k = kernel(name, &mark(&by));
        let mark_all = bind(&mark_k.pipe, 0, &mark(&by_all));
        let round = law.side != Vec3::ZERO;
        let wide = law.wide && law.rock.is_none();
        let dense_k = kernel(
            match (wide, round) {
                (false, false) => "gas::dense_cs",
                (false, true) => "gas::dense_box_cs",
                (true, false) => "gas::dense_wide_cs",
                (true, true) => "gas::dense_wide_box_cs",
            },
            &[
                (0, &by),
                (1, &place),
                (2, &nodes),
                (5, &dense),
                (6, &guess),
                (7, &state),
                (8, &clock),
                (10, &list),
                (13, &lean),
                (14, &made),
            ],
        );
        let mut with = vec![
            (0, &by),
            (1, &place),
            (2, &nodes),
            (7, &state),
            (8, &clock),
            (10, olds.as_ref().unwrap_or(&list)),
            (12, &weight),
        ];
        if law.fine || law.quick.is_some() {
            with.push((15, &lies));
        }
        with.extend(trend.as_ref().map(|t| (20, t)));
        let pull_k = kernel(
            match (law.quick.is_some(), law.fine, wide) {
                _ if late => "group::pull_late_cs",
                (true, _, false) => "group::pull_cs",
                (true, _, true) => "group::pull_wide_cs",
                (false, false, false) => "gas::pull_cs",
                (false, false, true) => "gas::pull_wide_cs",
                (false, true, false) => "gas::pull_fine_cs",
                (false, true, true) => "gas::pull_fine_wide_cs",
            },
            &with,
        );
        let mut with = vec![
            (0, &by),
            (1, &place),
            (2, &nodes),
            (3, &speed),
            (4, &push),
            (5, &dense),
            (6, &guess),
            (7, &state),
            (8, &clock),
            (10, &list),
            (11, &woken),
            (12, &weight),
            (13, &lean),
        ];
        let hard = law.solid.map(|_| {
            let [hold, rate, taut] = [("hold", 6), ("rate", 2), ("taut", 6)]
                .map(|(name, k)| buffer(name, 16 * k * n, none));
            let grips = uniform("grips", size_of::<Grips>() as u64);
            let carry_k = kernel(
                "solid::carry_cs",
                &[
                    (0, &by),
                    (7, &state),
                    (8, &clock),
                    (16, &hold),
                    (17, &rate),
                    (18, &taut),
                ],
            );
            let cut_k = kernel(
                "solid::cut_cs",
                &[
                    (0, &by),
                    (1, &place),
                    (5, &dense),
                    (6, &guess),
                    (7, &state),
                    (8, &clock),
                    (10, &list),
                    (14, &made),
                    (17, &rate),
                    (18, &taut),
                    (19, &grips),
                ],
            );
            let loose_k = kernel(
                match (wide, round) {
                    (false, false) => "gas::push_cs",
                    (false, true) => "gas::push_box_cs",
                    (true, false) => "gas::push_wide_cs",
                    (true, true) => "gas::push_wide_box_cs",
                },
                &with,
            );
            Hard {
                grips,
                hold,
                rate,
                taut,
                carry_k,
                cut_k,
                loose_k,
            }
        });
        if let Some(h) = &hard {
            assert!(law.rock.is_some(), "only rock and ice have strength");
            with.extend([(16, &h.hold), (17, &h.rate), (18, &h.taut), (19, &h.grips)]);
        }
        with.extend(trend.as_ref().map(|t| (20, t)));
        let push_k = kernel(
            match (wide, round, hard.is_some()) {
                _ if late => "gas::push_late_cs",
                (false, false, false) => "gas::push_cs",
                (false, true, false) => "gas::push_box_cs",
                (true, false, false) => "gas::push_wide_cs",
                (true, true, false) => "gas::push_wide_box_cs",
                (_, false, true) => "gas::push_solid_cs",
                (_, true, true) => "gas::push_solid_box_cs",
            },
            &with,
        );
        let least_k = kernel(
            "gas::least_cs",
            &[(0, &by), (1, &place), (7, &state), (8, &clock)],
        );
        let key_k = kernel(
            "sort::key_cs",
            &[(0, &by), (1, &place), (2, &nodes), (3, &keys)],
        );
        let sides = [(&keys, &other), (&other, &keys)];
        let count_k =
            sides.map(|(from, _)| kernel("sort::count_cs", &[(0, &by), (3, from), (5, &counts)]));
        let sum_k = ["sort::some_cs", "sort::sum_cs", "sort::first_cs"]
            .map(|name| kernel(name, &[(0, &by), (5, &counts)]));
        let move_k = sides.map(|(from, to)| {
            let with = [(0, &by), (3, from), (4, to), (5, &counts)];
            kernel("sort::move_cs", &with)
        });
        let turn_binds = (0..TURNS)
            .map(|t| {
                let (own, side) = (small(t), t as usize % 2);
                [
                    bind(&count_k[side].pipe, 1, &[(0, &own)]),
                    bind(&move_k[side].pipe, 1, &[(0, &own)]),
                ]
            })
            .collect();
        let mut ordered = vec![&place, &speed, &push, &dense, &guess, &state, &lean];
        if law.quick.is_some() {
            ordered.push(&weight);
        }
        ordered.extend(&trend);
        let mut sorted: Vec<Sorted> = ordered
            .into_iter()
            .map(|b| {
                let new = buffer("new", 16 * n, none);
                Sorted {
                    to: kernel(
                        "sort::sorted_cs",
                        &[(0, &by), (3, &keys), (6, b), (7, &new)],
                    ),
                    back: kernel("sort::back_cs", &[(0, &by), (6, &new), (7, b)]),
                }
            })
            .collect();
        if let Some(h) = &hard {
            sorted.extend([&h.hold, &h.rate, &h.taut].map(|b| {
                let new = buffer("new more", b.size(), none);
                Sorted {
                    to: kernel(
                        "sort::sorted_more_cs",
                        &[(0, &by), (3, &keys), (6, b), (7, &new)],
                    ),
                    back: kernel("sort::back_more_cs", &[(0, &by), (6, &new), (7, b)]),
                }
            }));
        }
        let tell_k = kernel(
            "tell::tell_cs",
            &[(0, &by), (8, &clock), (9, &groups), (14, &plan)],
        );
        let tells = [0, 1, 2].map(small);
        let tell_binds = [0, 1, 2].map(|k: usize| bind(&tell_k.pipe, 1, &[(0, &tells[k])]));

        let mut own = Self {
            at_once: AtomicU32::new(1),
            count,
            mass: pieces.mass,
            law,
            levels,
            by,
            by_all,
            place,
            speed,
            push,
            dense,
            lean,
            guess,
            weight,
            trend,
            state,
            tables: made,
            clock,
            groups,
            all,
            empty,
            hard,
            loose: false,
            clock_k,
            drift_k,
            leaf_k,
            node_k,
            level_binds,
            mark_k,
            mark_all,
            dense_k,
            pull_k,
            push_k,
            least_k,
            key_k,
            count_k,
            sum_k,
            move_k,
            turn_binds,
            sorted,
            plan,
            tell_k,
            tells,
            tell_binds,
        };
        own.set(&card.queue, law);
        own.fill(card, pieces);
        own
    }

    /// Other laws from now on. The longest step may only change before
    /// [`Self::again`].
    pub fn set(&mut self, queue: &wgpu::Queue, law: Law) {
        assert_eq!(
            self.trend.is_some(),
            law.late(),
            "a choice for the whole run"
        );
        self.law = law;
        let mut level = [UVec4::ZERO; 8];
        level[..self.levels.len()].copy_from_slice(&self.levels);
        let on = |b: bool| if b { 1.0 } else { 0.0 };
        let mut by = By {
            count: UVec4::new(
                self.count,
                self.count.div_ceil(LEAF),
                self.levels.len() as u32,
                self.count.div_ceil(BUNCH),
            ),
            level,
            gas: Vec4::new(self.mass, law.gamma, law.eta, law.alpha),
            more: Vec4::new(law.beta, law.conduct, law.courant, law.force),
            hole: Vec4::new(on(law.hole), law.eaten, law.pull, law.theta),
            time: Vec4::new(law.longest, law.widest, law.calm, law.einstein),
            flags: UVec4::new(
                0,
                u32::from(!law.pressure),
                law.heavy,
                law.softest.to_bits(),
            ),
            star: Vec4::new(law.core, law.soft, law.drag, law.dragged as f32),
            rock: law.rock.map_or(Vec4::new(0.0, 0.0, 1.0, 0.0), |r| {
                let how = 1.0 + on(r.tables.is_some());
                Vec4::new(how, r.iron as f32, r.ratio, on(r.fades))
            }),
            fade: law
                .fade
                .map_or(Vec4::ZERO, |f| Vec4::new(1.0, f.least, f.decay, 0.0))
                .with_w(law.shines.map_or(0.0, |s| 1.0 / s.time)),
            side: law.side.extend(0.0),
            over: law
                .side
                .map(|s| if s > 0.0 { 1.0 / s } else { 0.0 })
                .extend(law.shines.map_or(0.0, |s| s.cold)),
            ice: law.rock.map_or(Vec4::new(1e30, 1.0, 0.0, 0.0), |r| {
                Vec4::new(r.ice as f32, r.ice_ratio, 0.0, 0.0)
            }),
            tables: law
                .rock
                .and_then(|r| r.tables)
                .map_or(UVec4::ZERO, |[a, b, c]| UVec4::new(a, b, c, 0)),
            turn: law.turn.extend(0.0),
            near: law.near.map_or(Vec4::ZERO, |n| n.place.extend(n.mass)),
            near_size: Vec4::new(
                law.near.map_or(0.0, |n| n.radius),
                if law.hole { law.ease } else { 0.0 },
                on(law.own_steps),
                0.0,
            ),
            quick: law.quick.map_or(Vec4::ZERO, Quick::on_card),
        };
        queue.write_buffer(&self.by, 0, bytemuck::bytes_of(&by));
        by.flags.x = 1;
        queue.write_buffer(&self.by_all, 0, bytemuck::bytes_of(&by));
        assert_eq!(self.hard.is_some(), law.solid.is_some());
        if let (Some(h), Some(own)) = (&self.hard, law.solid) {
            let [a, b, c] = own.grips.map(Grip::on_card);
            let grips = Grips {
                own: [a[0], a[1], b[0], b[1], c[0], c[1]],
                slope: own.pull.extend(own.fixed as f32),
                from: Vec3::from(own.from.map(|n| n as f32)).extend(0.0),
            };
            queue.write_buffer(&h.grips, 0, bytemuck::bytes_of(&grips));
        }
    }

    /// Whether solid matter holds shear from now on. If not, all goes as fast as without strength,
    /// and as if there never was any. It may only hold again before [`Self::fill`].
    pub fn holds(&mut self, yes: bool) {
        self.loose = !yes;
    }

    fn holding(&self) -> Option<&Hard> {
        self.hard.as_ref().filter(|_| !self.loose)
    }

    fn pushes(&self) -> &Kernel {
        match &self.hard {
            Some(h) if self.loose => &h.loose_k,
            _ => &self.push_k,
        }
    }

    /// What is put in order with the pieces: the last three are there for the shear alone.
    fn in_order(&self) -> &[Sorted] {
        let more = if self.hard.is_some() && self.loose {
            3
        } else {
            0
        };
        &self.sorted[..self.sorted.len() - more]
    }

    /// New pieces, as many as before, at time 0.
    pub fn fill(&mut self, card: &Card, pieces: &Pieces) {
        assert_eq!(pieces.place.len(), self.count as usize);
        let queue = &card.queue;
        queue.write_buffer(&self.place, 0, bytemuck::cast_slice(&pieces.place));
        queue.write_buffer(&self.speed, 0, bytemuck::cast_slice(&pieces.speed));
        queue.write_buffer(&self.guess, 0, bytemuck::cast_slice(&pieces.speed));
        let state: Vec<UVec4> = (0..self.count).map(|i| UVec4::new(0, 32, i, 0)).collect();
        queue.write_buffer(&self.state, 0, bytemuck::cast_slice(&state));
        queue.write_buffer(&self.empty, 0, bytemuck::cast_slice(&[0u32, 1, 1, 0]));
        self.begin(card);
    }

    /// Every piece begins its first step at time 0.
    fn begin(&mut self, card: &Card) {
        let mut clock = [0u32; 16];
        clock[2] = TICKS;
        card.queue
            .write_buffer(&self.clock, 0, bytemuck::cast_slice(&clock));
        let mut encoder = card.device.create_command_encoder(&Default::default());
        encoder.clear_buffer(&self.push, 0, None);
        encoder.clear_buffer(&self.lean, 0, None);
        encoder.clear_buffer(&self.weight, 0, None);
        if let Some(t) = &self.trend {
            encoder.clear_buffer(t, 0, None);
        }
        encoder.clear_buffer(&self.plan, 0, None);
        for b in self.hard.iter().flat_map(|h| [&h.hold, &h.rate, &h.taut]) {
            encoder.clear_buffer(b, 0, None);
        }
        self.boxes(&mut encoder);
        self.sort(&mut encoder);
        // The reach that is given is a guess.
        for k in 0..4 {
            encoder.copy_buffer_to_buffer(&self.empty, 0, &self.groups, 0, 16);
            encoder.copy_buffer_to_buffer(&self.empty, 0, &self.groups, 16, 16);
            self.boxes(&mut encoder);
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.mark_k.pipe);
            pass.set_bind_group(0, &self.mark_all, &[]);
            self.over_all(&mut pass);
            self.some(&mut pass, &self.dense_k);
            if let Some(h) = self.holding() {
                self.some(&mut pass, &h.cut_k);
            }
            if k == 3 {
                if self.law.pull > 0.0 {
                    self.pull(&mut pass);
                    if self.law.quick.is_some() {
                        // Now it knows how strong the pulls are.
                        self.pull(&mut pass);
                    }
                }
                self.some(&mut pass, self.pushes());
                self.run(&mut pass, &self.least_k, self.count.div_ceil(BUNCH));
            }
        }
        card.queue.submit([encoder.finish()]);
    }

    fn run(&self, pass: &mut wgpu::ComputePass<'_>, kernel: &Kernel, groups: u32) {
        pass.set_pipeline(&kernel.pipe);
        pass.set_bind_group(0, &kernel.bind, &[]);
        if groups > ONE_WAY {
            assert_eq!(groups, self.bunches());
            self.over_all(pass);
        } else {
            pass.dispatch_workgroups(groups, 1, 1);
        }
    }

    /// A group for every 64 pieces. wgpu lets no more than 65,535 through in one direct call,
    /// 4.19 million pieces; counts that lie on the card only have to suit the card.
    pub fn over_all(&self, pass: &mut wgpu::ComputePass<'_>) {
        pass.dispatch_workgroups_indirect(&self.all, 0);
    }

    /// For the bunches in the list.
    fn some(&self, pass: &mut wgpu::ComputePass<'_>, kernel: &Kernel) {
        pass.set_pipeline(&kernel.pipe);
        pass.set_bind_group(0, &kernel.bind, &[]);
        pass.dispatch_workgroups_indirect(&self.groups, 0);
    }

    /// For those of them that need a new pull.
    fn pull(&self, pass: &mut wgpu::ComputePass<'_>) {
        pass.set_pipeline(&self.pull_k.pipe);
        pass.set_bind_group(0, &self.pull_k.bind, &[]);
        pass.dispatch_workgroups_indirect(&self.groups, if self.law.late() { 16 } else { 0 });
    }

    fn tree(&self, pass: &mut wgpu::ComputePass<'_>) {
        self.run(pass, &self.leaf_k, self.count.div_ceil(LEAF * 64));
        for (level, bind) in self.levels[1..].iter().zip(&self.level_binds) {
            pass.set_pipeline(&self.node_k.pipe);
            pass.set_bind_group(0, &self.node_k.bind, &[]);
            pass.set_bind_group(1, bind, &[]);
            pass.dispatch_workgroups(level.y.div_ceil(64), 1, 1);
        }
    }

    pub fn boxes(&self, encoder: &mut wgpu::CommandEncoder) {
        self.tree(&mut encoder.begin_compute_pass(&Default::default()));
    }

    /// So many rounds. How much time that is follows from the gas.
    pub fn rounds(&self, pass: &mut wgpu::ComputePass<'_>, many: u32) {
        let bunches = self.count.div_ceil(BUNCH);
        for _ in 0..many {
            self.run(pass, &self.clock_k, 1);
            self.run(pass, &self.drift_k, bunches);
            if let Some(h) = self.holding() {
                self.run(pass, &h.carry_k, bunches);
            }
            self.tree(pass);
            self.run(pass, &self.mark_k, bunches);
            self.some(pass, &self.dense_k);
            if let Some(h) = self.holding() {
                self.some(pass, &h.cut_k);
            }
            if self.law.pull > 0.0 {
                self.pull(pass);
            }
            self.some(pass, self.pushes());
            self.run(pass, &self.least_k, bunches);
        }
    }

    /// Where in [`Self::plan`] the stage of the round is (0 between two), then the bunch,
    /// the fuel, the moment to get to, rounds since the last sort, all rounds and all fuel.
    pub const PLAN: usize = 51;

    /// Bunches of pieces: as many go through each kernel if every piece ends its step.
    pub fn bunches(&self) -> u32 {
        self.count.div_ceil(BUNCH)
    }

    /// For one picture: sorts and rounds until `fuel` is used up or the clock is at
    /// `until` (in ticks), but at most `most` rounds. A round may stop in the middle and go
    /// on with the next call, and so may a sort. `costs`, in units of the fuel: a round whoever
    /// ends a step, a sort, and a bunch in density, pull and push. The fuel is at least a round
    /// whoever ends a step.
    ///
    /// Not to be mixed with [`Self::rounds`], other than after [`Self::fill`].
    pub fn work(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        fuel: u32,
        costs: [u32; 5],
        until: u32,
        most: u32,
    ) {
        let fuel = fuel.max(costs[0] + 1);
        let things = self.in_order();
        let copies = [0, things.len() as u32, 0, 0];
        queue.write_buffer(&self.tells[0], 0, bytemuck::bytes_of(&copies));
        queue.write_buffer(&self.plan, plan::FUEL, bytemuck::bytes_of(&[fuel, until]));
        queue.write_buffer(&self.plan, plan::COST, bytemuck::bytes_of(&costs));
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let pass = &mut pass;
        let tell = |pass: &mut wgpu::ComputePass<'_>, k: usize| {
            pass.set_pipeline(&self.tell_k.pipe);
            pass.set_bind_group(0, &self.tell_k.bind, &[]);
            pass.set_bind_group(1, &self.tell_binds[k], &[]);
            pass.dispatch_workgroups(1, 1, 1);
        };
        let run = |pass: &mut wgpu::ComputePass<'_>, kernel: &Kernel, groups: u64| {
            pass.set_pipeline(&kernel.pipe);
            pass.set_bind_group(0, &kernel.bind, &[]);
            pass.dispatch_workgroups_indirect(&self.plan, groups);
        };
        tell(pass, 0);
        run(pass, &self.key_k, plan::step(0));
        for (t, binds) in self.turn_binds.iter().enumerate() {
            let at = plan::step(1 + t);
            pass.set_bind_group(1, &binds[0], &[]);
            run(pass, &self.count_k[t % 2], at);
            run(pass, &self.sum_k[0], at + 12);
            run(pass, &self.sum_k[1], at + 24);
            run(pass, &self.sum_k[2], at + 12);
            pass.set_bind_group(1, &binds[1], &[]);
            run(pass, &self.move_k[t % 2], at);
        }
        let first = 1 + TURNS as usize;
        for (k, s) in things.iter().enumerate() {
            run(pass, &s.to, plan::step(first + k));
        }
        for s in things {
            run(pass, &s.back, plan::step(first + things.len()));
        }
        for _ in 0..most {
            tell(pass, 1);
            run(pass, &self.clock_k, plan::CLOCK);
            run(pass, &self.drift_k, plan::ALL);
            if let Some(h) = self.holding() {
                run(pass, &h.carry_k, plan::ALL);
            }
            run(pass, &self.leaf_k, plan::LEAVES);
            for (k, bind) in self.level_binds.iter().enumerate() {
                pass.set_bind_group(1, bind, &[]);
                run(pass, &self.node_k, plan::LEVELS + 12 * k as u64);
            }
            run(pass, &self.mark_k, plan::ALL);
            tell(pass, 2);
            run(pass, &self.dense_k, plan::DENSE);
            if let Some(h) = self.holding() {
                run(pass, &h.cut_k, plan::DENSE);
            }
            if self.law.pull > 0.0 {
                run(pass, &self.pull_k, plan::PULL);
            }
            run(pass, self.pushes(), plan::PUSH);
            run(pass, &self.least_k, plan::LEAST);
        }
    }

    /// How long each kernel of a round takes on the card, in milliseconds: the
    /// mean of `many` rounds. For measurements.
    pub fn timed(&self, card: &Card, many: u32) -> Vec<(&'static str, f64)> {
        const NAMES: [&str; 8] = [
            "clock", "drift", "tree", "mark", "dense", "pull", "push", "least",
        ];
        let set = card.device.create_query_set(&wgpu::QuerySetDescriptor {
            label: None,
            ty: wgpu::QueryType::Timestamp,
            count: 16,
        });
        let to = card.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let bunches = self.count.div_ceil(BUNCH);
        let mut all = vec![vec![]; 8];
        for _ in 0..many {
            let mut encoder = card.device.create_command_encoder(&Default::default());
            for k in 0..8u32 {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: None,
                    timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                        query_set: &set,
                        beginning_of_pass_write_index: Some(2 * k),
                        end_of_pass_write_index: Some(2 * k + 1),
                    }),
                });
                match k {
                    0 => self.run(&mut pass, &self.clock_k, 1),
                    1 => {
                        self.run(&mut pass, &self.drift_k, bunches);
                        if let Some(h) = self.holding() {
                            self.run(&mut pass, &h.carry_k, bunches);
                        }
                    }
                    2 => self.tree(&mut pass),
                    3 => self.run(&mut pass, &self.mark_k, bunches),
                    4 => {
                        self.some(&mut pass, &self.dense_k);
                        if let Some(h) = self.holding() {
                            self.some(&mut pass, &h.cut_k);
                        }
                    }
                    5 if self.law.pull > 0.0 => self.pull(&mut pass),
                    5 => {}
                    6 => self.some(&mut pass, self.pushes()),
                    _ => self.run(&mut pass, &self.least_k, bunches),
                }
            }
            let work = encoder.finish();
            // Not in the same commands: see `pace.rs`.
            let mut encoder = card.device.create_command_encoder(&Default::default());
            encoder.resolve_query_set(&set, 0..16, &to, 0);
            card.queue.submit([work, encoder.finish()]);
            let got: Vec<u64> = bytemuck::pod_collect_to_vec(&card.read(&[&to])[0]);
            for k in 0..8 {
                let ticks = got[2 * k + 1].saturating_sub(got[2 * k]);
                all[k].push(ticks as f64 * f64::from(card.queue.get_timestamp_period()) * 1e-6);
            }
        }
        // And how long it takes to put them in order.
        let mut encoder = card.device.create_command_encoder(&Default::default());
        for k in 0..2 {
            encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                    query_set: &set,
                    beginning_of_pass_write_index: Some(2 * k),
                    end_of_pass_write_index: Some(2 * k + 1),
                }),
            });
            if k == 0 {
                self.boxes(&mut encoder);
                self.sort(&mut encoder);
            }
        }
        let work = encoder.finish();
        // Not in the same commands: see `pace.rs`.
        let mut encoder = card.device.create_command_encoder(&Default::default());
        encoder.resolve_query_set(&set, 0..4, &to, 0);
        card.queue.submit([work, encoder.finish()]);
        let got: Vec<u64> = bytemuck::pod_collect_to_vec(&card.read(&[&to])[0]);
        let ticks = got[2].saturating_sub(got[1]);
        let sort = ticks as f64 * f64::from(card.queue.get_timestamp_period()) * 1e-6;
        NAMES
            .into_iter()
            .zip(&all)
            .map(|(name, t)| (name, t.iter().sum::<f64>() / t.len() as f64))
            .chain([("sort", sort)])
            .collect()
    }

    /// Neighbours in space become neighbours in memory again.
    pub fn sort(&self, encoder: &mut wgpu::CommandEncoder) {
        let blocks = self.count.div_ceil(BLOCK);
        let some = (blocks * DIGITS).div_ceil(SOME);
        // One that was under way for the pictures begins anew.
        encoder.clear_buffer(&self.plan, plan::SORTING, Some(4));
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            self.run(&mut pass, &self.key_k, self.count.div_ceil(64));
            for (t, binds) in self.turn_binds.iter().enumerate() {
                let (count, to) = (&self.count_k[t % 2], &self.move_k[t % 2]);
                pass.set_pipeline(&count.pipe);
                pass.set_bind_group(0, &count.bind, &[]);
                pass.set_bind_group(1, &binds[0], &[]);
                pass.dispatch_workgroups(blocks, 1, 1);
                self.run(&mut pass, &self.sum_k[0], some);
                self.run(&mut pass, &self.sum_k[1], 1);
                self.run(&mut pass, &self.sum_k[2], some);
                pass.set_pipeline(&to.pipe);
                pass.set_bind_group(0, &to.bind, &[]);
                pass.set_bind_group(1, &binds[1], &[]);
                pass.dispatch_workgroups(blocks, 1, 1);
            }
        }
        let mut pass = encoder.begin_compute_pass(&Default::default());
        for kernel in self.in_order().iter().flat_map(|s| [&s.to, &s.back]) {
            self.run(&mut pass, kernel, self.count.div_ceil(64));
        }
    }

    /// On until so much time has gone by since the beginning, without a picture:
    /// `each` rounds between two sorts. Returns the rounds.
    pub fn until(&self, card: &Card, time: f64, each: u32) -> u32 {
        let mut rounds = 0;
        loop {
            self.go(card, each);
            rounds += each;
            let clock = card.read(&[&self.clock]);
            let clock: &[u32] = bytemuck::cast_slice(&clock[0]);
            if self.time(clock[0]) >= time {
                return rounds;
            }
        }
    }

    /// Neighbours are sorted, and then so many rounds, without a picture. Windows takes a card
    /// for dead that works on one thing for over two seconds, and built-in graphics need 0.1 s
    /// for a round of 100,000 pieces, some of them 1 s. They get as much as they did in
    /// `ONCE` the last time. `a_world_alone_stays_at_rest` of the crash lost the card before.
    pub fn go(&self, card: &Card, rounds: u32) {
        let slow = card.is_built_in();
        let mut encoder = card.device.create_command_encoder(&Default::default());
        self.boxes(&mut encoder);
        self.sort(&mut encoder);
        if !slow {
            self.rounds(&mut encoder.begin_compute_pass(&Default::default()), rounds);
            card.queue.submit([encoder.finish()]);
            return;
        }
        card.queue.submit([encoder.finish()]);
        let mut left = rounds;
        while left > 0 {
            let some = left.min(self.at_once.load(Ordering::Relaxed));
            let began = Instant::now();
            let mut encoder = card.device.create_command_encoder(&Default::default());
            self.rounds(&mut encoder.begin_compute_pass(&Default::default()), some);
            card.queue.submit([encoder.finish()]);
            // If the card is gone, the next one who reads from it says so.
            let _ = card.device.poll(wgpu::PollType::wait_indefinitely());
            let one = began.elapsed().as_secs_f64() / f64::from(some);
            let fits = (Self::ONCE / one.max(1e-4)) as u32;
            // They get slower where pieces crowd, so never many more than were tried.
            self.at_once
                .store(fits.clamp(1, 2 * some), Ordering::Relaxed);
            left -= some;
        }
    }

    /// Seconds of work for built-in graphics in one go.
    const ONCE: f64 = 0.4;

    pub fn time(&self, ticks: u32) -> f64 {
        f64::from(ticks) / f64::from(TICKS) * f64::from(self.law.longest)
    }

    fn state(&self) -> Vec<&wgpu::Buffer> {
        let mut all = vec![
            &self.place,
            &self.speed,
            &self.push,
            &self.dense,
            &self.guess,
            &self.state,
            &self.lean,
            &self.clock,
        ];
        all.extend(self.law.quick.map(|_| &self.weight));
        all.extend(&self.trend);
        all.extend(self.hard.iter().flat_map(|h| [&h.hold, &h.rate, &h.taut]));
        all
    }

    /// The shear stress of each piece by its number, xx, yy, xy, xz, yz, and how much friction
    /// holds there. Nothing if there is no strength.
    pub fn taut(&self, card: &Card) -> Vec<[f32; 6]> {
        let Some(h) = &self.hard else {
            return vec![];
        };
        let all = card.read(&[&h.taut, &self.state]);
        let taut: Vec<[f32; 24]> = bytemuck::pod_collect_to_vec(&all[0]);
        let state: Vec<UVec4> = bytemuck::pod_collect_to_vec(&all[1]);
        let mut to = vec![[0.0; 6]; taut.len()];
        for (s, t) in state.iter().zip(taut) {
            to[s.z as usize] = [t[0], t[1], t[2], t[3], t[4], t[5]];
        }
        to
    }

    /// All that the card knows about the pieces, so that a run can go on later to the bit.
    /// The laws are not part of it.
    pub fn keep(&self, card: &Card) -> Vec<u8> {
        card.read(&self.state()).concat()
    }

    /// Goes on from what [`Self::keep`] gave, for as many pieces.
    pub fn go_on(&self, card: &Card, kept: &[u8]) -> Result<(), String> {
        let mut from = 0;
        for b in self.state() {
            let end = from + b.size() as usize;
            let part = kept.get(from..end).ok_or("kept for fewer pieces")?;
            card.queue.write_buffer(b, 0, part);
            from = end;
        }
        // Nobody is woken early yet.
        let mut encoder = card.device.create_command_encoder(&Default::default());
        encoder.clear_buffer(&self.plan, plan::SORTING, Some(4));
        self.boxes(&mut encoder);
        card.queue.submit([encoder.finish()]);
        if from == kept.len() {
            Ok(())
        } else {
            Err("kept for more pieces".into())
        }
    }

    /// Everything about the pieces, by their numbers.
    pub fn now(&self, card: &Card) -> Now {
        let all = card.read(&[
            &self.place,
            &self.guess,
            &self.dense,
            &self.push,
            &self.state,
            &self.clock,
            &self.lean,
        ]);
        let state: Vec<UVec4> = bytemuck::pod_collect_to_vec(&all[4]);
        let clock: Vec<u32> = bytemuck::pod_collect_to_vec(&all[5]);
        let sorted = |k: usize| {
            let from: Vec<Vec4> = bytemuck::pod_collect_to_vec(&all[k]);
            let mut to = vec![Vec4::ZERO; from.len()];
            for (s, x) in state.iter().zip(from) {
                to[s.z as usize] = x;
            }
            to
        };
        let mut made = vec![0.0; state.len()];
        for s in &state {
            made[s.z as usize] = f32::from_bits(s.w);
        }
        Now {
            made,
            place: sorted(0),
            speed: sorted(1),
            dense: sorted(2),
            push: sorted(3),
            fade: match self.law.fade {
                Some(_) => sorted(6).iter().map(|l| l.w).collect(),
                None => vec![1.0; state.len()],
            },
            time: self.time(clock[0]),
            eaten: clock[3],
            full: clock[4] + clock[5] + clock[6] + clock[7],
        }
    }
}

impl Now {
    /// Those that the hole does not have.
    pub fn alive(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.place.len()).filter(|&i| self.place[i].w > 0.0)
    }

    /// The middle of all that is left, and how fast it goes.
    pub fn middle(&self) -> (Vec3, Vec3) {
        let (mut x, mut v, mut n) = (glam::DVec3::ZERO, glam::DVec3::ZERO, 0.0);
        for i in self.alive() {
            x += self.place[i].truncate().as_dvec3();
            v += self.speed[i].truncate().as_dvec3();
            n += 1.0;
        }
        ((x / n).as_vec3(), (v / n).as_vec3())
    }
}
