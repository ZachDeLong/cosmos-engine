//! What the graphics card is told to do in the short steps around a moon (ADR-048):
//! nothing of which we know that a driver may round it in more than one way.
//!
//! That is a list of what compilers are known to do, not a proof. Only one driver was
//! watched while it changed its kernels, Nvidia's 621.47 on an RTX 5060 Ti
//! (research/notes/spray-old-rings.md).

use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header};
use cosmos_core::run4::TracerMethod;
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::rehearsal::{Aside, Rehearsal};
use cosmos_gpu::ring_session::GpuRing;
use cosmos_reference::moons::MAX_MOONS;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, Once};
use std::time::Duration;

/// The kernels that decide where a particle goes there.
const SHORT: [&str; 5] = ["load", "fly", "rank", "meet", "settle"];

/// The texts of kernels, as they go to the driver.
static TEXTS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

struct Listen;

impl log::Log for Listen {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target().starts_with("cubecl")
    }

    fn log(&self, r: &log::Record) {
        let said = r.args().to_string();
        let text = said.strip_prefix("[cubecl-wgpu] compiling WGSL module `");
        if let Some((name, text)) = text.and_then(|t| t.split_once("`\n")) {
            let name = name.rsplit_once('_').map_or(name, |n| n.0);
            let mut all = TEXTS.lock().unwrap();
            all.push((name.into(), text.into()));
        }
    }

    fn flush(&self) {}
}

/// What a value in a kernel is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Float,
    /// Four of them.
    Floats,
    /// A whole number, or three.
    Whole,
    /// Yes or no.
    Truth,
}

/// A kernel's text, by its names.
struct Kernel<'a> {
    /// What each name stands for.
    is: HashMap<&'a str, &'a str>,
    /// What each variable is given, by the name of its place.
    given: HashMap<&'a str, Vec<&'a str>>,
    /// The type of each variable and of what a buffer is made of.
    types: HashMap<&'a str, &'a str>,
    /// The lines in which each name stands, but for its own.
    uses: HashMap<&'a str, Vec<&'a str>>,
}

/// The parts of `a + b` and the like, with one of these signs.
fn parts<'a>(value: &'a str, signs: &[&str]) -> Option<(&'a str, &'a str)> {
    let mut words = value.split(' ');
    let (a, sign, b) = (words.next()?, words.next()?, words.next()?);
    (signs.contains(&sign) && words.next().is_none()).then_some((a, b))
}

/// What `f(...)` is given.
fn inside<'a>(value: &'a str, f: &str) -> Option<Vec<&'a str>> {
    let of = value.strip_prefix(f)?.strip_prefix('(')?;
    Some(of.strip_suffix(')')?.split(", ").collect())
}

impl<'a> Kernel<'a> {
    fn new(text: &'a str) -> Self {
        let mut all = Self {
            is: HashMap::new(),
            given: HashMap::new(),
            types: HashMap::new(),
            uses: HashMap::new(),
        };
        let word = |c: char| c.is_alphanumeric() || c == '_';
        for line in text.lines().map(str::trim) {
            let mut own = "";
            if let Some((name, value)) = line.strip_prefix("let ").and_then(|l| l.split_once(" = "))
            {
                own = name;
                all.is.insert(name, value.trim_end_matches(';'));
            } else if let Some((_, declared)) = line.split_once("var<") {
                let named = declared.split_once("> ").and_then(|d| d.1.split_once(": "));
                let (name, of) = named.expect("a variable has a name and a type");
                all.types.insert(name, of.trim_end_matches(';'));
            } else if let Some((place, value)) =
                line.strip_prefix('*').and_then(|l| l.split_once(" = "))
            {
                let value = value.trim_end_matches(';');
                all.given.entry(place).or_default().push(value);
            }
            for name in line.split(|c| !word(c)).filter(|w| *w != own) {
                all.uses.entry(name).or_default().push(line);
            }
        }
        all
    }

    /// The type of what a place holds: a variable, or a number in a buffer.
    fn held(&self, place: &str) -> &'a str {
        let to = self.is[place].trim_start_matches('&');
        let of = match to.strip_prefix("(*").and_then(|t| t.split_once(')')) {
            Some((buffer, _)) => self.types[self.is[buffer].trim_start_matches('&')],
            None => return self.types[to],
        };
        of.trim_start_matches("array<")
            .trim_start_matches("atomic<")
    }

    fn kind(&self, name: &str) -> Kind {
        let Some(&value) = self.is.get(name) else {
            // What the card numbers its invocations with.
            return Kind::Whole;
        };
        let begins = |all: &[&str]| all.iter().any(|b| value.starts_with(b));
        if begins(&["f32(", "bitcast<f32>(", "info_var.scalars_f32"]) {
            return Kind::Float;
        }
        if begins(&["vec4<f32>("]) {
            return Kind::Floats;
        }
        if begins(&[
            "u32(",
            "u64(",
            "i32(",
            "bitcast<u32>(",
            "atomic",
            "info_var.",
        ]) {
            return Kind::Whole;
        }
        let compares = ["<", ">", "<=", ">=", "==", "!=", "&&", "||"];
        if ["true", "false"].contains(&value)
            || value.starts_with('!')
            || parts(value, &compares).is_some()
        {
            return Kind::Truth;
        }
        if let Some(place) = value.strip_prefix('*') {
            return match self.held(place) {
                t if t.starts_with("vec4<f32>") => Kind::Floats,
                t if t.starts_with("f32") => Kind::Float,
                t if t.starts_with("bool") => Kind::Truth,
                t if t.starts_with("u32") => Kind::Whole,
                t => panic!("{name} is a {t}"),
            };
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        // `max(a, b)`, `a[2]`, `-a`, `a + b`: as `a` is.
        let of = value.split_once('(').map_or(value, |(_, of)| of);
        let first = of.trim_start_matches('-').split(|c| !word(c)).next();
        match self.kind(first.expect("a name")) {
            Kind::Floats if value.ends_with(']') => Kind::Float,
            kind => kind,
        }
    }

    /// A power of two, by which a product is exact.
    fn is_exact(&self, name: &str) -> bool {
        let number = self.is.get(name).and_then(|v| inside(v, "f32"));
        let number = number.and_then(|v| v[0].trim_end_matches('f').parse::<f32>().ok());
        number.is_some_and(|x| x != 0.0 && x.to_bits() << 9 == 0)
    }

    /// Whether this is a sum as it comes out of the adder: also by way of a variable or a
    /// vector, with another sign, as the larger or smaller of two, or times a power of
    /// two. A compiler that may move terms about can see through all of these.
    fn is_sum(&self, name: &'a str, seen: &mut Vec<&'a str>) -> bool {
        self.is.get(name).is_some_and(|v| self.makes_sum(v, seen))
    }

    fn makes_sum(&self, value: &'a str, seen: &mut Vec<&'a str>) -> bool {
        if let Some(place) = value.strip_prefix('*') {
            if seen.contains(&place) {
                return false;
            }
            seen.push(place);
            let given = self.given.get(place);
            return given.is_some_and(|g| g.iter().any(|v| self.is_or_makes_sum(v, seen)));
        }
        if let Some((a, b)) = parts(value, &["*"]) {
            return (self.is_exact(a) && self.is_sum(b, seen))
                || (self.is_exact(b) && self.is_sum(a, seen));
        }
        if value.starts_with("fma(") || parts(value, &["+", "-"]).is_some() {
            return true;
        }
        const THROUGH: [&str; 6] = ["abs", "max", "min", "clamp", "select", "vec4<f32>"];
        if let Some(of) = THROUGH.iter().find_map(|f| inside(value, f)) {
            return of.iter().any(|v| self.is_or_makes_sum(v, seen));
        }
        // `-a`, `a[2]`, and another name for `a`.
        let of = value.trim_start_matches('-').split('[').next();
        of.is_some_and(|of| of != value && self.is_sum(of, seen))
            || self.is.contains_key(value) && self.is_sum(value, seen)
    }

    /// The same for what stands in a line, a name or more than that.
    fn is_or_makes_sum(&self, what: &'a str, seen: &mut Vec<&'a str>) -> bool {
        self.is_sum(what, seen) || self.makes_sum(what, seen)
    }

    /// Whether nothing is done with it but to look at its bits, which fixes them.
    fn is_kept(&self, name: &str) -> bool {
        let bits = format!("bitcast<u32>({name})");
        let mut uses = self.uses.get(name).into_iter().flatten();
        uses.all(|l| l.contains(&bits))
    }

    /// What a driver may round in more than one way: sines and roots, quotients,
    /// products and inverse roots that are not kept as they are before anything else
    /// is done with them, products merged with a sum, sums of sums, and products of
    /// sums. Of those some compilers make another sum: `(1 + x) y` is `x y + y`.
    fn loose(&self) -> Vec<String> {
        const NEVER: [&str; 12] = [
            "sin",
            "cos",
            "tan",
            "atan",
            "atan2",
            "sqrt",
            "pow",
            "exp",
            "log",
            "dot",
            "length",
            "normalize",
        ];
        let sum = |x| self.is_sum(x, &mut Vec::new());
        let bad = |(name, value): (&&'a str, &&'a str)| {
            if self.kind(name) != Kind::Float {
                return false;
            }
            if let Some(of) = inside(value, "fma") {
                return !of[..2].iter().any(|x| self.is_exact(x)) || of.into_iter().any(sum);
            }
            if let Some((a, b)) = parts(value, &["*"]) {
                let inexact = !self.is_exact(a) && !self.is_exact(b);
                return inexact && (!self.is_kept(name) || sum(a) || sum(b));
            }
            if let Some((a, b)) = parts(value, &["+", "-"]) {
                return sum(a) || sum(b);
            }
            let never = NEVER.iter().any(|f| inside(value, f).is_some());
            let root = inside(value, "inverseSqrt").is_some() && !self.is_kept(name);
            never || root || parts(value, &["/"]).is_some()
        };
        let all = self.is.iter().filter(|(n, v)| bad((n, v)));
        all.map(|(n, v)| format!("{n} = {v}{}", self.whence(v, 3)))
            .collect()
    }

    /// Where the names in a value come from, some steps back, to find the line.
    fn whence(&self, value: &str, steps: u32) -> String {
        if steps == 0 {
            return String::new();
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let mut out = String::new();
        for name in value.split(|c| !word(c)) {
            let from: Vec<&str> = match (self.given.get(name), self.is.get(name)) {
                (Some(given), _) => given.clone(),
                (None, Some(is)) => vec![is],
                _ => continue,
            };
            for v in from {
                out += &format!("; {name} = {v}{}", self.whence(v, steps - 1));
            }
        }
        out
    }
}

/// The checker finds each kind of loose line, and lets the kept ones be.
#[test]
fn loose_lines_are_seen() {
    let begins = "@group(0) @binding(0) var<storage, read_write> v1: array<f32>;\n\
        let v2 = &v1;\nlet v3 = u32(4);\nlet v4 = &(*v2)[v3];\nlet a = *v4;\n\
        let half = f32(0.5);\nlet b = f32(1.25);\nvar<function> v5_store: f32;\n\
        let v5 = &v5_store;\n";
    let good = "let c = a * b;\nlet d = bitcast<u32>(c);\nlet e = d | v3;\n\
        let f = bitcast<f32>(e);\nlet g = f + a;\nlet h = a * half;\nlet i = h + b;\n\
        let j = v3 * v3;\nlet k = j + v3;\nlet l = k + v3;\nlet m = fma(half, a, b);\n\
        let n = max(a, b);\nlet o = abs(f);\nlet p = -o;\nlet q = p + n;\nlet r = a < b;\n\
        let t = r;\nlet s = floor(g);\nlet u = s + a;";
    let all = [begins, good].concat();
    assert_eq!(Kernel::new(&all).loose(), [""; 0]);
    for bad in [
        "let x = sin(a);",
        "let x = a / b;",
        "let x = fma(a, b, a);",
        "let x = inverseSqrt(a);\nlet y = x + a;",
        "let x = a * b;\nlet y = x + a;",
        "let x = g + a;",
        "let x = m - a;",
        "*v5 = g;\nlet x = *v5;\nlet y = x + a;",
        // `(1 + a) b`, though the product is kept.
        "let one = f32(1.0);\nlet x = one + a;\nlet y = x * b;\nlet z = bitcast<u32>(y);",
        "let x = -g;\nlet y = x + a;",
        "let x = abs(g);\nlet y = x + a;",
        "let x = max(a, g);\nlet y = x - a;",
        "let x = min(g, a);\nlet y = a - x;",
        "let x = select(a, g, t);\nlet y = x + a;",
        "let x = g * half;\nlet y = x + a;",
        "let x = fma(half, g, a);",
        "let w = vec4<f32>(a, g, a, a);\nlet x = w[1];\nlet y = x + a;",
        "var<function> v6_store: vec4<f32>;\nlet v6 = &v6_store;\n\
            *v6 = vec4<f32>(a, a, g, a);\nlet w = *v6;\nlet x = w[2];\nlet y = x + a;",
    ] {
        let all = [begins, good, "\n", bad].concat();
        assert_eq!(Kernel::new(&all).loose().len(), 1, "{bad}");
    }
}

/// A graphics card whose kernels are listened to. One test at a time.
fn listen() -> Option<(GpuContext, MutexGuard<'static, ()>)> {
    static TURN: Mutex<()> = Mutex::new(());
    static ONCE: Once = Once::new();
    let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let ctx = match GpuContext::new() {
        Ok(ctx) => ctx,
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => panic!("no GPU: {e:?}"),
        Err(_) => return None,
    };
    ONCE.call_once(|| log::set_logger(&Listen).unwrap());
    log::set_max_level(log::LevelFilter::Trace);
    TEXTS.lock().unwrap().clear();
    Some((ctx, turn))
}

/// What has been compiled since the last call, names and texts.
fn heard() -> Vec<(String, String)> {
    std::mem::take(&mut TEXTS.lock().unwrap())
}

/// Nobody has to pay for a switch that is off: what a ring needs to stop the spray is not
/// compiled with the rest. Once it is wanted, whoever stands beside the window can compile
/// all that it will need, and then the window compiles nothing.
#[test]
fn the_kernels_for_the_spray_are_compiled_only_when_wanted() {
    let Some((ctx, _turn)) = listen() else { return };
    let beside = ctx.beside().expect("a second thread");
    let of_spray = |all: &[(String, String)]| {
        let own = |name: &str| SHORT.contains(&name) || name == "show";
        // The ring's own kernels read the zone then, and have 15 buffers instead of 11 or 13.
        let zoned = |text: &str| text.contains("binding(14) var<storage, read_write>");
        let solid = |name: &str| name == "wh_solid" || name == "show_solid";
        let some = |(n, t): &&(String, String)| own(n) || solid(n) && zoned(t);
        all.iter().filter(some).count()
    };
    let rehearsal = Rehearsal::start(&ctx, &Aside::default());
    while !rehearsal.is_over() {
        std::thread::sleep(Duration::from_millis(5));
    }
    let known = heard();
    println!("{} kernels for every ring", known.len());
    assert!(known.len() > 100, "{}", known.len());
    assert_eq!(of_spray(&known), 0);
    let (h, sc) = Header::ring_scenario(5, 4096).unwrap();
    for large in [false, true] {
        // The same ring twice: what each of them needs, the one beside the window first.
        let needs = |ctx: &GpuContext| {
            let mut ring = match large {
                true => GpuRing::compact(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, 2048).unwrap(),
                false => GpuRing::plain(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).unwrap(),
            };
            ring.set_method(TracerMethod::Solid).unwrap();
            cubecl::future::block_on(ctx.client.sync()).unwrap();
            heard();
            for moons in 0..=MAX_MOONS {
                let more = |&form: &usize| !ring.sim.prepare_solid(&ctx.client, moons, form, true);
                (0..).find(more).unwrap();
            }
            cubecl::future::block_on(ctx.client.sync()).unwrap();
            heard()
        };
        let more = needs(&beside);
        println!("{} more for the spray, large: {large}", more.len());
        assert!(of_spray(&more) > 20, "{}", of_spray(&more));
        let late: Vec<_> = needs(&ctx).into_iter().map(|k| k.0).collect();
        assert!(late.is_empty(), "the window compiled {late:?}");
    }
    log::set_max_level(log::LevelFilter::Off);
}

/// wgpu gives the first device of every instance the same number. A kernel compiled for one
/// device must not go to another.
#[test]
fn another_device_compiles_its_own_kernels() {
    let Some((one, _turn)) = listen() else { return };
    log::set_max_level(log::LevelFilter::Off);
    let two = GpuContext::new().expect("a second device");
    let (h, sc) = Header::ring_scenario(5, 4096).unwrap();
    let play = |ctx: &GpuContext| {
        let mut ring = GpuRing::plain(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).unwrap();
        ring.advance(3).unwrap();
        cubecl::future::block_on(ctx.client.sync()).unwrap();
        let made = ctx.kernels_made();
        assert!(!made.is_empty() && made.iter().all(|m| m.server == 0 && m.size > 0));
        made.len()
    };
    assert_eq!(play(&one), play(&two));
    // One more on the same device compiles nothing.
    let beside = one.beside().expect("a second thread");
    let known = one.kernels_made().len();
    let mut ring = GpuRing::plain(&beside, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).unwrap();
    ring.advance(3).unwrap();
    cubecl::future::block_on(beside.client.sync()).unwrap();
    assert_eq!(one.kernels_made().len(), known);
}

/// Nvidia's driver changes how it rounds while a program runs, where the text leaves
/// it the choice, and then a run does not repeat (research/notes/spray-repeats.md).
#[test]
fn no_line_of_the_short_steps_is_loose() {
    let Some((ctx, _turn)) = listen() else { return };
    let (h, sc) = Header::ring_scenario(5, 4096).unwrap();
    for large in [false, true] {
        let mut ring = match large {
            true => GpuRing::compact(&ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, 2048).unwrap(),
            false => GpuRing::plain(&ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).unwrap(),
        };
        ring.set_method(TracerMethod::Solid).unwrap();
        assert!(ring.sim.prepare_solid(&ctx.client, 1, 0, true));
        cubecl::future::block_on(ctx.client.sync()).unwrap();
    }
    log::set_max_level(log::LevelFilter::Off);
    let texts = TEXTS.lock().unwrap();
    let mut loose = Vec::new();
    for kernel in SHORT {
        let own: Vec<_> = texts.iter().filter(|t| t.0 == kernel).collect();
        assert!(!own.is_empty(), "no text of {kernel}");
        for (_, text) in own {
            let pinned = text.matches("bitcast<u32>(").count();
            assert!(pinned > 5, "{kernel} rounds nothing on purpose");
            let lines = Kernel::new(text).loose();
            loose.extend(lines.iter().map(|l| format!("{kernel}: {l}")));
        }
    }
    assert!(loose.is_empty(), "{}", loose.join("\n"));
}
