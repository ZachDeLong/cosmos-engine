//! EXP-043: symmetric D under an absorbing moon surface
//! (docs/validation/encounter-absorbing-protocol.md, sealed at a1fee66;
//! producer notes in research/archive/EXP-043/producer-notes.md).
//!
//! ```text
//! cosmos-bench encounter-proto abs-stage0 --out-dir research/archive/EXP-043/stage0
//! cosmos-bench encounter-proto abs-stage1 --out-dir research/archive/EXP-043/stage1
//! cosmos-bench encounter-proto abs-time   --out-dir research/archive/EXP-043/time
//! cosmos-bench encounter-proto abs-stage2 --out-dir research/archive/EXP-043/stage2
//! ```
//!
//! Stage 0 qualifies the reference (no candidate runs). Stage 1 runs the
//! candidates on the development set: rows A1–A7, RVa, RVm, step facts and
//! seams. `abs-time` is Stage 1's cost (P1/K2, P2/K1) and must run under
//! controlled load. Stage 2 runs the frozen candidates on the blinded
//! confirmation set; it refuses any revision but the frozen one.

use crate::encounter::{median, par_map};
use crate::encounter_options::{FLAG, SPP, ang, sch_d, sch_dref, within};
use crate::encounter_proto::grid;
use crate::encounter_sym::{hybrid_for, sch_dg};
use crate::encounter_v3::{fisher, window_of};
use crate::metadata;
use cosmos_core::Vec3;
use cosmos_core::rng::Rng;
use cosmos_reference::absorbing::{self as ab, RADII};
use cosmos_reference::encounter::{
    self as enc, Fixture, Integrator, Method, RefOpts, Sys, Y, from_rel, hill, to_rel,
};
use cosmos_reference::hybrid::{
    Hybrid, Log, Outcome as StepOutcome, Rule, Scheme, Select, StepClass, Tracer, fact,
    window_workload,
};
use cosmos_reference::lanes::jacobi_planet_centred;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const R1: Rule = Rule::Consistent { prescreen: 0.01 };
const R2: Rule = Rule::Band { u: 1e-3 };
/// Candidates and comparator, in report order.
const CANDS: [&str; 3] = ["D", "DG-R1", "DG-R2"];
const FROZEN: &str = "research/archive/EXP-043/freeze.json";

fn scheme(name: &str) -> Scheme {
    match name {
        "D" => sch_d(),
        "DG-R1" => sch_dg(R1),
        "DG-R2" => sch_dg(R2),
        "D_ref" => sch_dref(),
        "WH" => Scheme::Wh,
        _ => panic!("unknown scheme {name}"),
    }
}

// ------------------------------------------------------------ populations

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Pop {
    HsR,
    HrR,
    R39R,
    HdDev,
    Fx,
    UsR,
    HdConf,
}

impl Pop {
    fn name(self) -> &'static str {
        match self {
            Pop::HsR => "HS-R",
            Pop::HrR => "HR-R",
            Pop::R39R => "R39-R",
            Pop::HdDev => "HD-dev",
            Pop::Fx => "FX",
            Pop::UsR => "US-R",
            Pop::HdConf => "HD-conf",
        }
    }
    fn conf(self) -> bool {
        matches!(self, Pop::UsR | Pop::HdConf)
    }
    /// Populations whose every member has a reference run.
    fn full_reference(self) -> bool {
        !matches!(self, Pop::HsR | Pop::UsR)
    }
}

const DEV: [Pop; 5] = [Pop::HsR, Pop::HrR, Pop::R39R, Pop::HdDev, Pop::Fx];
const CONF: [Pop; 2] = [Pop::UsR, Pop::HdConf];

/// Smoke runs (`COSMOS_EXP043_SMOKE=n`): only the first n fixtures of each
/// population, reference flags kept. Never used for registered stages.
fn smoke() -> Option<usize> {
    std::env::var("COSMOS_EXP043_SMOKE").ok()?.parse().ok()
}

fn fixtures_of(pop: Pop, r: f64, r39: &[String]) -> Vec<Fixture> {
    let mut v = fixtures_full(pop, r, r39);
    if let Some(n) = smoke() {
        let (mut a, b): (Vec<Fixture>, Vec<Fixture>) = v.into_iter().partition(|f| f.reference);
        a.truncate(n);
        a.extend(b.into_iter().take(n));
        v = a;
    }
    v
}

fn fixtures_full(pop: Pop, r: f64, r39: &[String]) -> Vec<Fixture> {
    match pop {
        Pop::HsR => ab::hs_r(r),
        Pop::HrR => ab::hr_r(r),
        Pop::R39R => ab::r39_r(r, r39),
        Pop::HdDev => ab::hd_dev(r),
        Pop::Fx => ab::fx_r(r),
        Pop::UsR => ab::us_r(r),
        Pop::HdConf => ab::hd_conf(r),
    }
}

/// HD class from a fixture id ("HD-dev-R0.5 deep κ=… …").
fn hd_class(id: &str) -> Option<&str> {
    id.starts_with("HD-")
        .then(|| id.split(' ').nth(1))
        .flatten()
}

fn hd_c(class: &str) -> f64 {
    ab::HD_CLASSES
        .iter()
        .find(|c| c.0 == class)
        .map(|c| c.1)
        .expect("HD class")
}

fn state_hash(f: &Fixture) -> u64 {
    let mut h = cosmos_core::hash::StableHasher::default();
    for x in f.y0 {
        h.f64(x);
    }
    h.f64(f.radius);
    h.f64(f.duration);
    h.finish()
}

// ---------------------------------------------------------------- Stage 0

/// One reference run, reduced.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RefRun {
    pub events: Vec<(f64, f64)>,
    pub da: f64,
    pub de: f64,
    pub jacobi_rel: Option<f64>,
    pub pair_err: Option<f64>,
    pub failure: Option<(f64, f64)>,
    /// (t_hit, ψ, v_hit).
    pub hit: Option<(f64, f64, f64)>,
    pub y_end: Vec<f64>,
}

impl RefRun {
    fn from(o: &enc::Outcome) -> Self {
        RefRun {
            events: o.events.iter().map(|e| (e.t, e.d)).collect(),
            da: o.da,
            de: o.de,
            jacobi_rel: o.jacobi_rel,
            pair_err: o.pair_err,
            failure: o.failure,
            hit: o.absorbed.map(|h| (h.t, h.psi, h.v)),
            y_end: o.y_end.to_vec(),
        }
    }
    pub fn d_min(&self) -> Option<f64> {
        self.events.iter().map(|e| e.1).reduce(f64::min)
    }
    pub fn first(&self) -> Option<f64> {
        self.events.first().map(|e| e.1)
    }
}

/// Stage 0 record of one fixture.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RefRec {
    pub id: String,
    pub pop: Pop,
    pub r: f64,
    pub radius: f64,
    pub chaotic: bool,
    pub class: Option<String>,
    pub hash: u64,
    /// BS 10⁻¹⁴ (the reference), BS 10⁻¹², W1 (GL 10⁻¹³).
    pub bs14: RefRun,
    pub bs12: RefRun,
    pub w1: RefRun,
    pub shadow_amplification: Option<f64>,
    pub sensitive: bool,
    /// R5‴: R = 0 design-time error (HD).
    pub design_err: Option<f64>,
    /// Failure categories (no values) and details (values).
    pub fail_cats: Vec<String>,
    pub fail_detail: Vec<String>,
    pub qualified: bool,
}

const SHADOW_EPS: f64 = 1e-10;
const SENSITIVE_A: f64 = 1e3;

fn ang_diff(a: f64, b: f64) -> f64 {
    ang(a, b)
}

/// EXP-036's per-fixture comparison of two reference runs, with categories.
fn compare(rec: &RefRec, a: &RefRun, b: &RefRun, cats: &mut Vec<String>, det: &mut Vec<String>) {
    let mut bad = |c: &str, d: String| {
        if !cats.iter().any(|x| x == c) {
            cats.push(c.into());
        }
        det.push(d);
    };
    if a.failure.is_some() || b.failure.is_some() {
        bad("failure", format!("{:?} / {:?}", a.failure, b.failure));
        return;
    }
    if rec.sensitive || rec.chaotic {
        if rec.chaotic {
            return;
        }
        match (a.first(), b.first()) {
            (Some(x), Some(y)) if !within(x, y, 1e-4, 0.0) => {
                bad("first d_min", format!("{x:.6e} vs {y:.6e}"))
            }
            (Some(_), None) | (None, Some(_)) if a.hit.is_none() && b.hit.is_none() => {
                bad("first event", "missing".into())
            }
            _ => {}
        }
        return;
    }
    if a.hit.is_some() != b.hit.is_some() {
        bad("classification", format!("{:?} vs {:?}", a.hit, b.hit));
    }
    if a.events.len() != b.events.len() {
        bad(
            "event count",
            format!("{} vs {}", a.events.len(), b.events.len()),
        );
    } else {
        for (x, y) in a.events.iter().zip(&b.events) {
            if !within(x.1, y.1, 1e-4, 0.0) {
                bad("d_min", format!("{:.6e} vs {:.6e}", x.1, y.1));
            }
        }
    }
    match (a.hit, b.hit) {
        (Some(x), Some(y)) => {
            if (x.0 - y.0).abs() > 1e-4 * rec.radius / y.2 {
                bad("t_hit", format!("{:.9e} vs {:.9e}", x.0, y.0));
            }
            if ang_diff(x.1, y.1) > 1e-4 {
                bad("ψ", format!("{:.6e} vs {:.6e}", x.1, y.1));
            }
        }
        (None, None) => {
            if !within(a.da, b.da, 1e-3, 1e-9) {
                bad("Δa", format!("{:.6e} vs {:.6e}", a.da, b.da));
            }
            if !within(a.de, b.de, 1e-3, 1e-8) {
                bad("Δe", format!("{:.6e} vs {:.6e}", a.de, b.de));
            }
        }
        _ => {}
    }
}

fn reference_fixture(fx: &Fixture, pop: Pop, r: f64) -> RefRec {
    let rh = hill();
    let opts = RefOpts {
        relative: true,
        sample_at: None,
        perturb: 0.0,
        window: window_of(fx),
    };
    let run = |m: Method| RefRun::from(&enc::run_reference_with(fx, m, 3.0 * rh, opts));
    let bs14 = run(Method::Bs { tol: 1e-14 });
    let bs12 = run(Method::Bs { tol: 1e-12 });
    let w1 = run(Method::Gl { tol: 1e-13 });
    let shadow = RefRun::from(&enc::run_reference_with(
        fx,
        Method::Bs { tol: 1e-14 },
        3.0 * rh,
        RefOpts {
            relative: true,
            sample_at: None,
            perturb: SHADOW_EPS,
            window: None,
        },
    ));
    let r0 = (fx.y0[4] - fx.y0[0]).hypot(fx.y0[5] - fx.y0[1]);
    let (amplification, sensitive) = if bs14.failure.is_some() || shadow.failure.is_some() {
        (None, false)
    } else {
        match (bs14.hit, shadow.hit) {
            (Some(x), Some(y)) => {
                let sep = fx.radius * ang_diff(x.1, y.1) + x.2 * (x.0 - y.0).abs();
                (
                    Some(sep / (SHADOW_EPS * r0)),
                    sep > SENSITIVE_A * SHADOW_EPS * r0,
                )
            }
            (None, None) => {
                let a = (shadow.y_end[4] - bs14.y_end[4]).hypot(shadow.y_end[5] - bs14.y_end[5])
                    / (SHADOW_EPS * r0);
                (Some(a), a > SENSITIVE_A)
            }
            _ => (None, true),
        }
    };
    let class = hd_class(&fx.id).map(String::from);
    let design_err = class.as_ref().map(|_| {
        let mut f0 = fx.clone();
        f0.radius = 0.0;
        let o = enc::run_reference_with(
            &f0,
            Method::Bs { tol: 1e-14 },
            3.0 * rh,
            RefOpts {
                relative: true,
                ..Default::default()
            },
        );
        o.design_err.unwrap_or(f64::INFINITY)
    });
    let mut rec = RefRec {
        id: fx.id.clone(),
        pop,
        r,
        radius: fx.radius,
        chaotic: fx.chaotic,
        class,
        hash: state_hash(fx),
        bs14,
        bs12,
        w1,
        shadow_amplification: amplification,
        sensitive,
        design_err,
        fail_cats: Vec::new(),
        fail_detail: Vec::new(),
        qualified: false,
    };
    let (mut cats, mut det) = (Vec::new(), Vec::new());
    compare(&rec, &rec.bs12, &rec.bs14, &mut cats, &mut det);
    compare(&rec, &rec.w1, &rec.bs14, &mut cats, &mut det);
    if rec.bs14.hit.is_none() && rec.bs14.failure.is_none() {
        if let Some(j) = rec.bs14.jacobi_rel
            && j > 1e-8
        {
            cats.push("R3 Jacobi".into());
            det.push(format!("Jacobi {j:.2e}"));
        }
        if let Some(p) = rec.bs14.pair_err
            && p > 1e-10
        {
            cats.push("R3 pair".into());
            det.push(format!("pair {p:.2e}"));
        }
    }
    if let (Some(cls), Some(de)) = (&rec.class, rec.design_err) {
        if de > 1e-9 {
            cats.push("R5".into());
            det.push(format!("design error {de:.2e}"));
        }
        let c = hd_c(cls);
        let tc = fx.design.map(|d| d.0).unwrap();
        match (c < 1.0, rec.bs14.hit) {
            (true, Some(h)) if h.0 <= tc => {}
            (true, _) => {
                cats.push("analytic absorbed".into());
                det.push(format!("c {c} not absorbed by t_c"));
            }
            (false, None) => {}
            (false, Some(h)) if h.0 > tc => {}
            (false, Some(h)) => {
                cats.push("analytic survives".into());
                det.push(format!("c {c} absorbed at {:.6} before t_c {tc}", h.0));
            }
        }
        if (r - 0.05).abs() < 1e-12
            && let Some(h) = rec.bs14.hit
        {
            let q = fx.designed_d.unwrap();
            let v = fx.designed_v.unwrap();
            let t2 = enc::two_body_time_to_periapse(q, v, fx.radius);
            let dt = tc - h.0;
            if t2.is_finite() && (dt - t2).abs() > 0.01 * t2 {
                cats.push("analytic hit time".into());
                det.push(format!("t_c − t_hit {dt:.6e} vs two-body {t2:.6e}"));
            }
        }
    }
    rec.qualified = cats.is_empty();
    rec.fail_cats = cats;
    rec.fail_detail = det;
    rec
}

/// Stage 0 population verdicts.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PopQual {
    pub pop: String,
    pub r: f64,
    pub n: usize,
    pub failed: usize,
    pub sensitive: usize,
    pub fisher_bs12: Option<f64>,
    pub fisher_w1: Option<f64>,
    /// Population verdict: true unless note 10 fails it.
    pub ok: bool,
    /// HD (R, class) cells excluded (> 10% failed).
    pub excluded_cells: Vec<String>,
}

fn pop_qual(pop: Pop, r: f64, recs: &[&RefRec]) -> PopQual {
    let n = recs.len();
    let failed = recs.iter().filter(|x| !x.qualified).count();
    let sens: Vec<&&RefRec> = recs.iter().filter(|x| x.sensitive || x.chaotic).collect();
    let fish = |pick: fn(&RefRec) -> &RefRun| -> Option<f64> {
        (sens.len() >= 8).then(|| {
            let a = sens.iter().filter(|x| pick(x).hit.is_some()).count();
            let b = sens.iter().filter(|x| x.bs14.hit.is_some()).count();
            fisher(a, sens.len(), b, sens.len())
        })
    };
    let f12 = fish(|x| &x.bs12);
    let fw = fish(|x| &x.w1);
    let fish_ok = f12.is_none_or(|p| p >= 0.01) && fw.is_none_or(|p| p >= 0.01);
    let mut excluded_cells = Vec::new();
    if matches!(pop, Pop::HdDev | Pop::HdConf) {
        for (cls, _) in ab::HD_CLASSES {
            let cell: Vec<_> = recs
                .iter()
                .filter(|x| x.class.as_deref() == Some(cls))
                .collect();
            let bad = cell.iter().filter(|x| !x.qualified).count();
            if !cell.is_empty() && bad * 10 > cell.len() {
                excluded_cells.push(cls.to_string());
            }
        }
    }
    let ok = match pop {
        Pop::HrR => fish_ok,
        Pop::HsR | Pop::UsR => failed * 10 <= n && fish_ok,
        _ => true,
    };
    PopQual {
        pop: pop.name().into(),
        r,
        n,
        failed,
        sensitive: sens.len(),
        fisher_bs12: f12,
        fisher_w1: fw,
        ok,
        excluded_cells,
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Released {
    pub id: String,
    pub pop: Pop,
    pub r: f64,
    pub hash: u64,
    pub qualified: bool,
    pub sensitive: bool,
    pub fail_cats: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Stage0 {
    pub schema: String,
    pub metadata: metadata::Metadata,
    pub protocol: String,
    pub hill_radius: f64,
    pub dev: Vec<RefRec>,
    pub dev_pops: Vec<PopQual>,
    pub conf_released: Vec<Released>,
    pub conf_pops: Vec<PopQual>,
    /// Radii kept (HS-R and US-R both qualified).
    pub radii: Vec<f64>,
    pub integrity: Vec<(String, bool, String)>,
    pub blinded_hash: u64,
    pub wall_s: f64,
}

fn hash_bytes(b: &[u8]) -> u64 {
    let mut h = cosmos_core::hash::StableHasher::default();
    h.bytes(b);
    h.finish()
}

fn write_json<T: Serialize>(path: &Path, v: &T) {
    std::fs::create_dir_all(path.parent().unwrap()).expect("mkdir");
    std::fs::write(path, serde_json::to_string(v).expect("json") + "\n").expect("write");
}

fn integrity(r39: &[String]) -> Vec<(String, bool, String)> {
    let mut v = Vec::new();
    v.push((
        "US-R seed differs from EXP-042's and the development seed".into(),
        ab::US_SEED != ab::exp042::SEED && ab::US_SEED != 33,
        format!("{} vs {} and 33", ab::US_SEED, ab::exp042::SEED),
    ));
    let heldout = ab::HD_CONF_KAPPA
        .iter()
        .all(|k| !ab::HD_DEV_KAPPA.contains(k) && !ab::exp042::UD_KAPPA.contains(k))
        && ab::HD_CONF_TC
            .iter()
            .all(|t| !ab::HD_DEV_TC.contains(t) && !ab::exp042::UD_TC.contains(t));
    v.push((
        "HD-conf speeds and design times held out from HD-dev and EXP-042 U-D".into(),
        heldout,
        "parameter-level (producer note 4)".into(),
    ));
    let dev: std::collections::BTreeSet<u64> = ab::hs_r(0.5)
        .iter()
        .map(|f| {
            let mut g = f.clone();
            g.radius = 0.0;
            state_hash(&g)
        })
        .collect();
    let clash = ab::us_r(0.5)
        .iter()
        .filter(|f| {
            let mut g = (*f).clone();
            g.radius = 0.0;
            dev.contains(&state_hash(&g))
        })
        .count();
    v.push((
        "No US-R initial state equals an HS-R state".into(),
        clash == 0,
        format!("{clash} equal"),
    ));
    v.push((
        "R39 list has 39 ids".into(),
        r39.len() == 39,
        format!("{}", r39.len()),
    ));
    v
}

pub fn stage0(out: PathBuf) -> ExitCode {
    let started = Instant::now();
    let r39 = crate::encounter_sundman::r39_ids();
    let integ = integrity(&r39);
    let mut jobs: Vec<(Pop, f64, Fixture)> = Vec::new();
    for r in RADII {
        for pop in DEV.into_iter().chain(CONF) {
            for f in fixtures_of(pop, r, &r39) {
                if pop.full_reference() || f.reference {
                    jobs.push((pop, r, f));
                }
            }
        }
    }
    eprintln!("EXP-043 stage 0: {} reference fixtures…", jobs.len());
    let done = std::sync::atomic::AtomicUsize::new(0);
    let total = jobs.len();
    let recs: Vec<RefRec> = par_map(jobs, |(pop, r, f)| {
        let x = reference_fixture(f, *pop, *r);
        let k = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if k.is_multiple_of(100) {
            eprintln!("  {k}/{total} ({:.0} s)", started.elapsed().as_secs_f64());
        }
        x
    });
    let mut dev_pops = Vec::new();
    let mut conf_pops = Vec::new();
    for r in RADII {
        for pop in DEV.into_iter().chain(CONF) {
            let v: Vec<&RefRec> = recs.iter().filter(|x| x.pop == pop && x.r == r).collect();
            let q = pop_qual(pop, r, &v);
            if pop.conf() {
                conf_pops.push(q);
            } else {
                dev_pops.push(q);
            }
        }
    }
    let radii: Vec<f64> = RADII
        .into_iter()
        .filter(|&r| {
            dev_pops
                .iter()
                .chain(&conf_pops)
                .filter(|q| q.r == r && (q.pop == "HS-R" || q.pop == "US-R"))
                .all(|q| q.ok)
        })
        .collect();
    let (conf, dev): (Vec<RefRec>, Vec<RefRec>) = recs.into_iter().partition(|x| x.pop.conf());
    let released: Vec<Released> = conf
        .iter()
        .map(|x| Released {
            id: x.id.clone(),
            pop: x.pop,
            r: x.r,
            hash: x.hash,
            qualified: x.qualified,
            sensitive: x.sensitive,
            fail_cats: x.fail_cats.clone(),
        })
        .collect();
    let blinded = serde_json::to_string(&conf).expect("json") + "\n";
    std::fs::create_dir_all(out.join("blinded")).expect("mkdir");
    std::fs::write(out.join("blinded/conf-reference.json"), &blinded).expect("write");
    let s = Stage0 {
        schema: "cosmos-bench/exp-043-stage0/v1".into(),
        metadata: metadata::collect(),
        protocol: "docs/validation/encounter-absorbing-protocol.md".into(),
        hill_radius: hill(),
        dev,
        dev_pops,
        conf_released: released,
        conf_pops,
        radii,
        integrity: integ,
        blinded_hash: hash_bytes(blinded.as_bytes()),
        wall_s: started.elapsed().as_secs_f64(),
    };
    write_json(&out.join("stage0.json"), &s);
    let md = stage0_md(&s);
    std::fs::write(out.join("stage0.md"), &md).expect("write");
    print!("{md}");
    ExitCode::SUCCESS
}

fn stage0_md(s: &Stage0) -> String {
    let mut m = String::new();
    let _ = writeln!(
        m,
        "# EXP-043 · Stage 0, reference qualification (generated)\n\nRun on {} ({:.0} s). Confirmation values are withheld in `blinded/conf-reference.json` (stable hash {:016x}); only verdicts, categories and counts are shown here.\n",
        s.metadata.git_commit, s.wall_s, s.blinded_hash
    );
    let _ = writeln!(
        m,
        "## Integrity\n\n| Check | Pass | Detail |\n|---|---|---|"
    );
    for (c, p, d) in &s.integrity {
        let _ = writeln!(m, "| {c} | {} | {d} |", if *p { "yes" } else { "**NO**" });
    }
    let _ = writeln!(
        m,
        "\n## Populations\n\n| Set | Population | R (r_H) | n | failed | sensitive or chaotic | Fisher BS12 | Fisher W1 | verdict | excluded HD cells |\n|---|---|---:|---:|---:|---:|---:|---:|---|---|"
    );
    let f = |p: Option<f64>| p.map_or("—".into(), |p| format!("{p:.3}"));
    for (set, v) in [("dev", &s.dev_pops), ("conf", &s.conf_pops)] {
        for q in v.iter() {
            let _ = writeln!(
                m,
                "| {set} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                q.pop,
                q.r,
                q.n,
                q.failed,
                q.sensitive,
                f(q.fisher_bs12),
                f(q.fisher_w1),
                if q.ok { "ok" } else { "**fails**" },
                q.excluded_cells.join(", ")
            );
        }
    }
    let _ = writeln!(m, "\n**Radii kept:** {:?}\n", s.radii);
    let _ = writeln!(m, "## Development fixtures that failed qualification\n");
    for x in s.dev.iter().filter(|x| !x.qualified) {
        let _ = writeln!(m, "- {}: {}", x.id, x.fail_detail.join("; "));
    }
    let _ = writeln!(
        m,
        "\n## Confirmation fixtures that failed qualification (categories only)\n"
    );
    let mut by: BTreeMap<String, usize> = BTreeMap::new();
    for x in s.conf_released.iter().filter(|x| !x.qualified) {
        *by.entry(format!(
            "{} R={} [{}]",
            x.pop.name(),
            x.r,
            x.fail_cats.join(", ")
        ))
        .or_default() += 1;
    }
    for (k, n) in by {
        let _ = writeln!(m, "- {k}: {n}");
    }
    m
}

fn load_stage0(dir: &Path) -> Stage0 {
    let t = std::fs::read_to_string(dir.join("stage0.json"))
        .expect("stage0.json (run abs-stage0 first)");
    serde_json::from_str(&t).expect("stage0 json")
}

// ------------------------------------------------------------- candidates

/// Facts as a label ("CLOSE|INV|REFUSED").
fn facts_label(f: u8) -> String {
    let names = [
        (fact::INV, "INV"),
        (fact::UNB_START, "UNB_START"),
        (fact::UNB_TRIAL, "UNB_TRIAL"),
        (fact::REFUSED, "REFUSED"),
        (fact::CLOSE, "CLOSE"),
        (fact::BAND, "BAND"),
        (fact::SURF, "SURF"),
    ];
    let v: Vec<&str> = names
        .iter()
        .filter(|(b, _)| f & b != 0)
        .map(|x| x.1)
        .collect();
    if v.is_empty() {
        "none".into()
    } else {
        v.join("|")
    }
}

/// A mixed or non-encounter step (protocol or extended class), with its
/// checks.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct OddStep {
    pub k: u64,
    pub facts: String,
    pub d_start_rh: f64,
    pub outcome: String,
    pub class_protocol: Option<String>,
    pub class_extended: String,
    /// Relative end-state difference to D_ref from the same start state.
    pub vs_dref: Option<f64>,
    /// Relative end-state difference to the reference at the step's end.
    pub vs_ref: Option<f64>,
    #[serde(skip)]
    pub post: Option<(Vec3, Vec3)>,
}

/// One candidate run on one fixture.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Run {
    pub id: String,
    pub failed: bool,
    pub d_min_est: Option<f64>,
    pub first: Option<f64>,
    pub da: f64,
    pub de: f64,
    pub jacobi_rel: Option<f64>,
    pub hit: Option<(f64, f64, f64)>,
    pub r_end: [u64; 2],
    pub v_end: [u64; 2],
    pub flagged_steps: u64,
    pub attempted: u64,
    pub accepted: u64,
    pub rejected: u64,
    pub fb_failed: u64,
    /// Contiguous spans whose fallback was taken: (start, end, moon distance
    /// at start).
    pub spans: Vec<(f64, f64, f64)>,
    /// Steps by fact label: [accepted, rejected, failed].
    pub combos: BTreeMap<String, [u64; 3]>,
    pub odd: Vec<OddStep>,
}

fn elements(r: Vec3, v: Vec3) -> (f64, f64) {
    let gm = enc::GM_PLANET;
    let rn = r.norm();
    let v2 = v.norm2();
    let a = 1.0 / (2.0 / rn - v2 / gm);
    let e = ((r * (v2 - gm / rn)) - v * r.dot(v)) / gm;
    (a, e.norm())
}

fn class_name(c: StepClass) -> String {
    match c {
        StepClass::Genuine => "genuine",
        StepClass::Mixed => "mixed",
        StepClass::NonEncounter => "non-encounter",
    }
    .into()
}

fn out_name(o: StepOutcome) -> String {
    match o {
        StepOutcome::Accepted => "accepted",
        StepOutcome::Rejected => "rejected",
        StepOutcome::Failed => "failed",
    }
    .into()
}

fn rel_diff(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> f64 {
    ((a.0 - b.0).norm() / b.0.norm()).max((a.1 - b.1).norm() / b.1.norm())
}

/// Run `name` on `fx` (surface at the fixture's radius) and record facts.
pub fn run_cand(fx: &Fixture, name: &str) -> Run {
    let rh = hill();
    let (n, dt) = grid(fx.duration, SPP);
    let (hy, mut tr) = hybrid_for(fx, scheme(name), fx.radius, dt);
    let (dref, _) = hybrid_for(fx, sch_dref(), fx.radius, dt);
    let tb = hy.moon;
    let (a0, e0) = elements(tr.r, tr.v);
    let c0 = fx
        .circular
        .then(|| jacobi_planet_centred(&tb, 0.0, tr.r, tr.v));
    let mut log = Log::default();
    let mut spans: Vec<(f64, f64, f64)> = Vec::new();
    let mut open = false;
    let mut odd = Vec::new();
    let mut t_last = 0.0;
    for k in 0..n {
        let (ta, tb_) = (k as f64 * dt, (k + 1) as f64 * dt);
        let pre = tr;
        let (rm, _) = hy.moon_state(ta);
        let d0 = (tr.r - rm).norm();
        let (f0, s0) = (log.flagged_steps, log.steps.len());
        hy.step(ta, tb_, dt, &mut tr, &mut log);
        let flagged = log.flagged_steps > f0;
        if flagged {
            if open {
                spans.last_mut().unwrap().1 = tb_;
            } else {
                spans.push((ta, tb_, d0));
            }
        }
        open = flagged;
        for s in &log.steps[s0..] {
            let ext = s.class();
            let prot = s.class_protocol();
            if ext != StepClass::Genuine || prot != Some(StepClass::Genuine) {
                let mut o = OddStep {
                    k,
                    facts: facts_label(s.facts),
                    d_start_rh: s.d_start / rh,
                    outcome: out_name(s.outcome),
                    class_protocol: prot.map(class_name),
                    class_extended: class_name(ext),
                    vs_dref: None,
                    vs_ref: None,
                    post: None,
                };
                if s.outcome == StepOutcome::Accepted && tr.alive {
                    let mut t2 = pre;
                    let mut l2 = Log::default();
                    dref.step(ta, tb_, dt, &mut t2, &mut l2);
                    if t2.alive && !l2.failed {
                        o.vs_dref = Some(rel_diff((tr.r, tr.v), (t2.r, t2.v)));
                    }
                    o.post = Some((tr.r, tr.v));
                }
                odd.push(o);
            }
        }
        t_last = tb_;
        if !tr.alive || log.failed {
            break;
        }
    }
    let failed = log.failed || !(tr.r.is_finite() && tr.v.is_finite());
    let (a1, e1) = elements(tr.r, tr.v);
    let t_fin = log.hit.map(|h| h.t).unwrap_or(t_last);
    let mut combos: BTreeMap<String, [u64; 3]> = BTreeMap::new();
    for s in &log.steps {
        let e = combos.entry(facts_label(s.facts)).or_default();
        e[match s.outcome {
            StepOutcome::Accepted => 0,
            StepOutcome::Rejected => 1,
            StepOutcome::Failed => 2,
        }] += 1;
    }
    Run {
        id: fx.id.clone(),
        failed,
        d_min_est: log.minima.iter().map(|m| m.1).reduce(f64::min),
        first: log.minima.first().map(|m| m.1),
        da: a1 - a0,
        de: e1 - e0,
        jacobi_rel: c0.map(|c| ((jacobi_planet_centred(&tb, t_fin, tr.r, tr.v) - c) / c).abs()),
        hit: log.hit.map(|h| (h.t, h.psi, h.v)),
        r_end: [tr.r.x.to_bits(), tr.r.y.to_bits()],
        v_end: [tr.v.x.to_bits(), tr.v.y.to_bits()],
        flagged_steps: log.flagged_steps,
        attempted: log.fallback_attempted,
        accepted: log.fallback_accepted,
        rejected: log.fallback_rejected,
        fb_failed: log.fallback_failed,
        spans,
        combos,
        odd,
    }
}

/// BS 10⁻¹⁴ planet-centred tracer states at grid times 1..=n (producer
/// note 13), stopping at `t_stop`.
fn dense_reference(fx: &Fixture, n: u64, dt: f64, t_stop: f64) -> Vec<Option<(Vec3, Vec3)>> {
    let mut integ = Integrator::new_relative(Sys::NOMINAL, Method::Bs { tol: 1e-14 });
    let mut y: Y = to_rel(&fx.y0);
    let mut out = Vec::with_capacity(n as usize);
    for k in 0..n {
        let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
        if t1 >= t_stop {
            out.push(None);
            continue;
        }
        y = integ.integrate(t0, &y, t1, &mut |_, _| {});
        let b = from_rel(&y);
        out.push(Some((
            Vec3::new(b[4] - b[0], b[5] - b[1], 0.0),
            Vec3::new(b[10] - b[6], b[11] - b[7], 0.0),
        )));
    }
    out
}

// ---------------------------------------------------------------- scoring

/// One criterion row.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Row {
    pub id: String,
    pub layer: String,
    pub cand: String,
    pub r: f64,
    pub set: String,
    pub n: usize,
    /// Pass, fail or not evaluable (empty population).
    pub status: String,
    pub detail: String,
}

struct Tally {
    n: usize,
    pass: usize,
    bad: Vec<String>,
}

impl Tally {
    fn new() -> Self {
        Tally {
            n: 0,
            pass: 0,
            bad: Vec::new(),
        }
    }
    fn add(&mut self, id: &str, ok: bool) {
        self.n += 1;
        if ok {
            self.pass += 1;
        } else if self.bad.len() < 5 {
            self.bad.push(id.into());
        }
    }
    fn status(&self) -> String {
        if self.n == 0 {
            "not evaluable".into()
        } else if self.pass == self.n {
            "pass".into()
        } else {
            "fail".into()
        }
    }
    fn detail(&self) -> String {
        format!(
            "{}/{}{}",
            self.pass,
            self.n,
            if self.bad.is_empty() {
                String::new()
            } else {
                format!(" (fails: {})", self.bad.join(", "))
            }
        )
    }
}

/// Comparison target: the reference (Layer A) or D_ref (Layer B).
struct Tgt {
    first: Option<f64>,
    d_min: Option<f64>,
    da: f64,
    de: f64,
    jac: Option<f64>,
    hit: Option<(f64, f64, f64)>,
    events: Vec<(f64, f64)>,
}

fn tgt_ref(r: &RefRun) -> Tgt {
    Tgt {
        first: r.first(),
        d_min: r.d_min(),
        da: r.da,
        de: r.de,
        jac: r.jacobi_rel,
        hit: r.hit,
        events: r.events.clone(),
    }
}

fn tgt_run(o: &Run) -> Tgt {
    Tgt {
        first: o.first,
        d_min: o.d_min_est,
        da: o.da,
        de: o.de,
        jac: o.jacobi_rel,
        hit: o.hit,
        events: Vec::new(),
    }
}

/// Everything needed to score one fixture.
struct Scored<'a> {
    fx_id: &'a str,
    pop: Pop,
    radius: f64,
    class: Option<&'a str>,
    sensitive: bool,
    chaotic: bool,
    has_ref: bool,
    run: &'a Run,
    dref: &'a Run,
    reference: Option<&'a RefRec>,
}

fn score(
    cand: &str,
    r: f64,
    set: &str,
    items: &[Scored],
    wh: &BTreeMap<String, Run>,
    rv: &[RvOut],
) -> Vec<Row> {
    let rh = hill();
    let mut rows = Vec::new();
    for layer in ["A", "B"] {
        let tgt = |s: &Scored| -> Option<Tgt> {
            if layer == "A" {
                s.reference.map(|x| tgt_ref(&x.bs14))
            } else {
                Some(tgt_run(s.dref))
            }
        };
        let scored = |s: &&Scored| s.has_ref && s.pop != Pop::Fx;
        // A1
        let mut t = Tally::new();
        for s in items.iter().filter(scored) {
            let Some(g) = tgt(s) else { continue };
            let near = matches!(s.class, Some("near-1.5") | Some("near-3"));
            if g.hit.is_some() || s.chaotic {
                continue;
            }
            let (est, truth) = if s.sensitive {
                (s.run.first, g.first)
            } else {
                (s.run.d_min_est, g.d_min)
            };
            let thr = (0.05 * rh).max(1.5 * s.radius);
            let Some(d) = truth.filter(|&d| d >= thr || (near && d > 0.0)) else {
                continue;
            };
            t.add(
                s.fx_id,
                !s.run.failed && est.is_some_and(|x| (x - d).abs() / d <= 1e-3),
            );
        }
        rows.push(row("A1", layer, cand, r, set, &t));
        // A2
        let mut t = Tally::new();
        for s in items.iter().filter(scored) {
            let Some(g) = tgt(s) else { continue };
            if s.sensitive || s.chaotic || g.hit.is_some() {
                continue;
            }
            let ok = !s.run.failed
                && s.run.hit.is_none()
                && within(s.run.da, g.da, 1e-2, 1e-8)
                && within(s.run.de, g.de, 1e-2, 1e-7);
            t.add(s.fx_id, ok);
        }
        rows.push(row("A2", layer, cand, r, set, &t));
        // A3
        let mut v = Vec::new();
        for s in items.iter().filter(scored) {
            let Some(g) = tgt(s) else { continue };
            if s.sensitive || s.chaotic || g.hit.is_some() || s.run.hit.is_some() {
                continue;
            }
            let Some(j) = s.run.jacobi_rel else { continue };
            let x = if layer == "A" {
                j
            } else {
                (j - g.jac.unwrap_or(f64::NAN)).abs()
            };
            v.push((if s.run.failed { f64::INFINITY } else { x }, s.fx_id));
        }
        let (status, detail) =
            if v.is_empty() {
                ("not evaluable".to_string(), "0 tracers".to_string())
            } else {
                let med = median(v.iter().map(|x| x.0).collect());
                let mx = v.iter().cloned().fold((0.0, ""), |m, x| {
                    if x.0.is_nan() || x.0 > m.0 { x } else { m }
                });
                (
                    if med <= 1e-7 && mx.0 <= 1e-6 {
                        "pass"
                    } else {
                        "fail"
                    }
                    .to_string(),
                    format!(
                        "median {med:.2e} (≤ 1e-7), max {:.2e} (≤ 1e-6, {}) over {}",
                        mx.0,
                        mx.1,
                        v.len()
                    ),
                )
            };
        rows.push(Row {
            id: "A3".into(),
            layer: layer.into(),
            cand: cand.into(),
            r,
            set: set.into(),
            n: v.len(),
            status,
            detail,
        });
        // A4 (non-sensitive exact; sensitive + HR-R Fisher)
        let mut t = Tally::new();
        let (mut sa, mut sb, mut sn) = (0, 0, 0);
        for s in items.iter().filter(scored) {
            let Some(g) = tgt(s) else { continue };
            if s.sensitive || s.chaotic {
                sn += 1;
                sa += (s.run.hit.is_some() && !s.run.failed) as usize;
                sb += g.hit.is_some() as usize;
                continue;
            }
            t.add(
                s.fx_id,
                !s.run.failed && s.run.hit.is_some() == g.hit.is_some(),
            );
        }
        let mut r4 = row("A4", layer, cand, r, set, &t);
        if sn > 0 {
            let p = fisher(sa, sn, sb, sn);
            let _ = write!(
                r4.detail,
                "; sensitive/chaotic absorbed {sa} vs {sb} of {sn}: Fisher p = {p:.3} (≥ 0.01)"
            );
            if p < 0.01 {
                r4.status = "fail".into();
            } else if r4.status == "not evaluable" {
                r4.status = "pass".into();
            }
            r4.n += sn;
        }
        rows.push(r4);
        // A4t
        let mut t = Tally::new();
        for s in items.iter().filter(scored) {
            let Some(g) = tgt(s) else { continue };
            if s.sensitive || s.chaotic {
                continue;
            }
            let Some(h) = g.hit else { continue };
            let ok = s.run.hit.is_some_and(|x| {
                (x.0 - h.0).abs() <= 1e-3 * s.radius / h.2 && ang(x.1, h.1) <= 1e-3
            });
            if std::env::var("COSMOS_EXP043_DEBUG").is_ok() && !ok {
                eprintln!(
                    "A4t {layer} {cand} {}: run {:?} target {:?} bound dt {:.3e}",
                    s.fx_id,
                    s.run.hit,
                    h,
                    1e-3 * s.radius / h.2
                );
            }
            t.add(s.fx_id, ok);
        }
        rows.push(row("A4t", layer, cand, r, set, &t));
        // A6: reference events below 3 r_H and crossings in a fallback span
        let mut t = Tally::new();
        for s in items.iter().filter(scored) {
            let Some(g) = tgt(s) else { continue };
            let take = if s.sensitive || s.chaotic {
                1
            } else {
                usize::MAX
            };
            let evs: Vec<(f64, f64)> = if layer == "A" {
                g.events.clone()
            } else {
                Vec::new()
            };
            let mut times: Vec<f64> = evs
                .iter()
                .filter(|e| e.1 < 3.0 * rh)
                .take(take)
                .map(|e| e.0)
                .collect();
            if let Some(h) = g.hit
                && !(s.sensitive || s.chaotic)
            {
                times.push(h.0);
            }
            for te in times {
                let sp = s.run.spans.iter().find(|x| x.0 <= te && te <= x.1);
                t.add(s.fx_id, sp.is_some_and(|x| x.2 >= 2.0 * rh));
            }
        }
        if layer == "A" {
            rows.push(row("A6", layer, cand, r, set, &t));
        }
    }
    // A5 (every tracer; FX excluded)
    let mut t = Tally::new();
    for s in items.iter().filter(|s| s.pop != Pop::Fx) {
        t.add(s.fx_id, !s.run.failed && s.run.fb_failed == 0);
    }
    rows.push(row("A5", "A,B", cand, r, set, &t));
    // A7 (never-flagged shear tracers bitwise WH)
    let mut t = Tally::new();
    for s in items
        .iter()
        .filter(|s| matches!(s.pop, Pop::HsR | Pop::UsR))
    {
        if s.run.flagged_steps == 0 && s.run.hit.is_none() && !s.run.failed {
            let w = &wh[s.fx_id];
            t.add(s.fx_id, w.r_end == s.run.r_end && w.v_end == s.run.v_end);
        }
    }
    rows.push(row("A7", "A,B", cand, r, set, &t));
    // RVa, RVm
    for (id, matched_only) in [("RVa", false), ("RVm", true)] {
        let v: Vec<&RvOut> = rv
            .iter()
            .filter(|x| x.in_rv && (!matched_only || x.mismatches == 0))
            .collect();
        let errs: Vec<f64> = v
            .iter()
            .map(|x| if x.failed { f64::INFINITY } else { x.err })
            .collect();
        let (status, detail) = if errs.is_empty() {
            ("not evaluable".to_string(), "0 tracers".to_string())
        } else {
            let med = median(errs.clone());
            let mx = errs.iter().cloned().fold(0.0, f64::max);
            (
                if med <= 1e-11 && mx <= 1e-9 {
                    "pass"
                } else {
                    "fail"
                }
                .to_string(),
                format!(
                    "median {med:.2e} (≤ 1e-11), max {mx:.2e} (≤ 1e-9) over {}",
                    errs.len()
                ),
            )
        };
        rows.push(Row {
            id: id.into(),
            layer: "A,B".into(),
            cand: cand.into(),
            r,
            set: set.into(),
            n: errs.len(),
            status,
            detail,
        });
    }
    rows
}

fn row(id: &str, layer: &str, cand: &str, r: f64, set: &str, t: &Tally) -> Row {
    Row {
        id: id.into(),
        layer: layer.into(),
        cand: cand.into(),
        r,
        set: set.into(),
        n: t.n,
        status: t.status(),
        detail: t.detail(),
    }
}

// ------------------------------------------------------- round trips, seams

/// One round trip: forward with the surface, backward without (survivors).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RvOut {
    pub id: String,
    /// In RVa's population (non-sensitive reference survivor, ever flagged).
    pub in_rv: bool,
    pub survived: bool,
    pub failed: bool,
    pub err: f64,
    pub crossings: u64,
    pub mismatches: u64,
    /// (step, forward margin, backward margin) in r_H; forward decision.
    pub mism: Vec<(u64, f64, f64, bool)>,
    /// At the first mismatch: relative difference of the two decisions'
    /// end states from the forward pre-state.
    pub magnitude: Option<f64>,
    /// Forced-twin impact at the end of the window (diagnostic).
    pub impact: Option<Impact>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Impact {
    pub da: f64,
    pub de: f64,
    pub dcj: Option<f64>,
    pub next_dmin_rel: Option<f64>,
    pub class_flip: bool,
    pub dt_hit: Option<f64>,
}

fn trial_est(hy: &Hybrid, t0: f64, t1: f64, h: f64, tr: &Tracer) -> f64 {
    hy.wh_step(t0, t1, h, tr.r, tr.v)
        .map(|(r, v)| {
            let (a0, b0) = hy.rel_state(t0, tr.r, tr.v);
            let (a1, b1) = hy.rel_state(t1, r, v);
            cosmos_reference::hybrid::closest_estimate(a0, b0, a1, b1, h)
        })
        .unwrap_or(0.0)
}

fn round_trip(fx: &Fixture, name: &str, in_rv: bool) -> RvOut {
    let rh = hill();
    let rf = FLAG * rh;
    let (n, dt) = grid(fx.duration, SPP);
    let sch = scheme(name);
    let (hy, start) = hybrid_for(fx, sch, fx.radius, dt);
    let (back, _) = hybrid_for(fx, sch, 0.0, dt);
    let tb = hy.moon;
    let mut tr = start;
    let mut log = Log::default();
    let mut fwd = Vec::with_capacity(n as usize);
    let mut pres = Vec::with_capacity(n as usize);
    for k in 0..n {
        let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
        let d = trial_est(&hy, t0, t1, dt, &tr);
        pres.push(tr);
        let b = log.flagged_steps;
        hy.step(t0, t1, dt, &mut tr, &mut log);
        fwd.push((log.flagged_steps > b, d));
        if !tr.alive || log.failed {
            break;
        }
    }
    let mut o = RvOut {
        id: fx.id.clone(),
        in_rv,
        survived: tr.alive && !log.failed,
        failed: log.failed,
        err: f64::NAN,
        crossings: 0,
        mismatches: 0,
        mism: Vec::new(),
        magnitude: None,
        impact: None,
    };
    if !o.survived {
        return o;
    }
    let fwd_end = tr;
    o.crossings = fwd.windows(2).filter(|w| w[0].0 != w[1].0).count() as u64;
    let mut blog = Log::default();
    for k in (0..n).rev() {
        let (t1, t0) = ((k + 1) as f64 * dt, k as f64 * dt);
        let d = trial_est(&back, t1, t0, -dt, &tr);
        let b = blog.flagged_steps;
        back.step(t1, t0, -dt, &mut tr, &mut blog);
        let fl = blog.flagged_steps > b;
        let (ff, fd) = fwd[k as usize];
        if fl != ff {
            o.mism.push((k, (fd - rf) / rh, (d - rf) / rh, ff));
        }
        if blog.failed {
            o.failed = true;
            return o;
        }
    }
    o.mismatches = o.mism.len() as u64;
    o.err = (tr.r - start.r).norm() / start.r.norm();
    if let Some(&(k, _, _, ff)) = o.mism.iter().min_by_key(|m| m.0) {
        let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
        let pre = pres[k as usize];
        let (mut a, mut b) = (pre, pre);
        let ok_a = hy.step_forced(t0, t1, dt, &mut a, &mut Log::default(), ff);
        let ok_b = hy.step_forced(t0, t1, dt, &mut b, &mut Log::default(), !ff);
        if ok_a && ok_b {
            o.magnitude = Some(rel_diff((b.r, b.v), (a.r, a.v)));
        }
        // Forced twin: the other decision at step k, normal steps after.
        let mut tw = start;
        let mut tl = Log::default();
        let mut ok = true;
        for j in 0..n {
            let (s0, s1) = (j as f64 * dt, (j + 1) as f64 * dt);
            if j == k {
                ok &= hy.step_forced(s0, s1, dt, &mut tw, &mut tl, !ff);
            } else {
                hy.step(s0, s1, dt, &mut tw, &mut tl);
            }
            if !tw.alive || tl.failed || !ok {
                break;
            }
        }
        if ok && !tl.failed {
            let (a0, e0) = elements(fwd_end.r, fwd_end.v);
            let (a1, e1) = elements(tw.r, tw.v);
            let tend = n as f64 * dt;
            let cj = |x: &Tracer, t: f64| jacobi_planet_centred(&tb, t, x.r, x.v);
            let dcj = (fx.circular && tw.alive).then(|| {
                let c = cj(&fwd_end, tend);
                ((cj(&tw, tend) - c) / c).abs()
            });
            let tk = t1;
            let next = |l: &Log| l.minima.iter().find(|m| m.0 > tk).map(|m| m.1);
            let nf = next(&log);
            let nt = next(&tl);
            o.impact = Some(Impact {
                da: if tw.alive { (a1 - a0).abs() } else { f64::NAN },
                de: if tw.alive { (e1 - e0).abs() } else { f64::NAN },
                dcj,
                next_dmin_rel: match (nf, nt) {
                    (Some(x), Some(y)) => Some((y - x).abs() / x),
                    _ => None,
                },
                class_flip: !tw.alive,
                dt_hit: tl.hit.map(|h| h.t),
            });
        }
    }
    o
}

/// Seam statistics with exact and tracer-clustered intervals.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SeamStats {
    pub cand: String,
    pub r: f64,
    pub set: String,
    pub tracers: usize,
    pub crossings: u64,
    pub mismatches: u64,
    pub rate: f64,
    pub exact_95: (f64, f64),
    pub clustered_95: (f64, f64),
    pub design_effect: Option<f64>,
    pub tracers_with_mismatch: usize,
    pub per_tracer_crossings: (f64, f64, u64),
    pub max_err_matched: f64,
    pub max_err_mismatched: f64,
    pub magnitude_median: Option<f64>,
    pub magnitude_max: Option<f64>,
    pub impact_da_median: Option<(f64, f64, f64)>,
    pub impact_da_max: Option<(f64, f64, f64)>,
    pub class_flips: usize,
    /// Modelled scenario: mismatches and flips for 10⁶ tracers over the
    /// window, from the clustered interval.
    pub modelled_mismatches_1m: (f64, f64),
    pub modelled_flips_1m: (f64, f64),
    pub failures: usize,
}

fn ln_gamma(x: f64) -> f64 {
    // Lanczos (g = 7, n = 9).
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = C[0];
    let t = x + 7.5;
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// P(X ≤ k) for X ~ Binomial(n, p).
fn binom_cdf(k: u64, n: u64, p: f64) -> f64 {
    if p <= 0.0 {
        return 1.0;
    }
    if p >= 1.0 {
        return if k >= n { 1.0 } else { 0.0 };
    }
    let lf = |m: u64| ln_gamma(m as f64 + 1.0);
    let (lp, lq) = (p.ln(), (1.0 - p).ln());
    let mut s = 0.0;
    for i in 0..=k.min(n) {
        s += (lf(n) - lf(i) - lf(n - i) + i as f64 * lp + (n - i) as f64 * lq).exp();
    }
    s.min(1.0)
}

/// Clopper–Pearson 95% interval for x successes in n trials.
pub fn clopper_pearson(x: u64, n: u64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let solve = |f: &dyn Fn(f64) -> f64| {
        let (mut lo, mut hi) = (0.0f64, 1.0f64);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if f(mid) > 0.0 { lo = mid } else { hi = mid }
        }
        0.5 * (lo + hi)
    };
    let lower = if x == 0 {
        0.0
    } else {
        // P(X ≥ x | p) = 0.025
        solve(&|p| 0.025 - (1.0 - binom_cdf(x - 1, n, p)))
    };
    let upper = if x == n {
        1.0
    } else {
        // P(X ≤ x | p) = 0.025
        solve(&|p| binom_cdf(x, n, p) - 0.025)
    };
    (lower, upper)
}

/// Tracer-clustered percentile bootstrap of Σm/Σc (10,000 replicates,
/// seed 43); also the design effect.
pub fn cluster_bootstrap(pairs: &[(u64, u64)]) -> ((f64, f64), Option<f64>) {
    let n = pairs.len();
    if n == 0 {
        return ((0.0, 1.0), None);
    }
    let mut rng = Rng::new(43);
    let mut reps = Vec::with_capacity(10_000);
    for _ in 0..10_000 {
        let (mut c, mut m) = (0u64, 0u64);
        for _ in 0..n {
            let i = ((rng.range(0.0, 1.0) * n as f64) as usize).min(n - 1);
            c += pairs[i].0;
            m += pairs[i].1;
        }
        reps.push(if c == 0 { 0.0 } else { m as f64 / c as f64 });
    }
    reps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let lo = reps[(0.025 * 10_000.0) as usize];
    let hi = reps[(0.975 * 10_000.0) as usize - 1];
    let ct: u64 = pairs.iter().map(|x| x.0).sum();
    let mt: u64 = pairs.iter().map(|x| x.1).sum();
    let p = if ct == 0 { 0.0 } else { mt as f64 / ct as f64 };
    let mean = reps.iter().sum::<f64>() / reps.len() as f64;
    let var_c = reps.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (reps.len() - 1) as f64;
    let var_b = p * (1.0 - p) / ct.max(1) as f64;
    // With zero observed mismatches the clustered upper bound is 0 too:
    // report the exact bound alongside (a zero count is not zero risk).
    ((lo, hi), (var_b > 0.0).then(|| var_c / var_b))
}

fn bootstrap_stat(v: &[f64], stat: fn(&[f64]) -> f64) -> Option<(f64, f64, f64)> {
    if v.is_empty() {
        return None;
    }
    let mut rng = Rng::new(43);
    let n = v.len();
    let mut reps = Vec::with_capacity(10_000);
    let mut buf = vec![0.0; n];
    for _ in 0..10_000 {
        for b in buf.iter_mut() {
            *b = v[((rng.range(0.0, 1.0) * n as f64) as usize).min(n - 1)];
        }
        reps.push(stat(&buf));
    }
    reps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some((stat(v), reps[250], reps[9_749]))
}

fn med_of(v: &[f64]) -> f64 {
    median(v.to_vec())
}

fn max_of(v: &[f64]) -> f64 {
    v.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
}

fn seam_stats(cand: &str, r: f64, set: &str, rv: &[RvOut], window_tracers: usize) -> SeamStats {
    let surv: Vec<&RvOut> = rv.iter().filter(|x| x.survived).collect();
    let pairs: Vec<(u64, u64)> = surv.iter().map(|x| (x.crossings, x.mismatches)).collect();
    let crossings: u64 = pairs.iter().map(|x| x.0).sum();
    let mismatches: u64 = pairs.iter().map(|x| x.1).sum();
    let (clustered, deff) = cluster_bootstrap(&pairs);
    let mut pc: Vec<f64> = pairs.iter().map(|x| x.0 as f64).collect();
    pc.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mags: Vec<f64> = surv.iter().filter_map(|x| x.magnitude).collect();
    let das: Vec<f64> = surv
        .iter()
        .filter_map(|x| x.impact.as_ref())
        .map(|i| i.da)
        .filter(|x| x.is_finite())
        .collect();
    let flips = surv
        .iter()
        .filter(|x| x.impact.as_ref().is_some_and(|i| i.class_flip))
        .count();
    let exact = clopper_pearson(mismatches, crossings);
    let cross_per = crossings as f64 / surv.len().max(1) as f64;
    let scale = 1e6 * cross_per;
    let with = surv.iter().filter(|x| x.mismatches > 0).count();
    let flip_lo = if with == 0 {
        0.0
    } else {
        flips as f64 / with as f64
    };
    SeamStats {
        cand: cand.into(),
        r,
        set: set.into(),
        tracers: surv.len(),
        crossings,
        mismatches,
        rate: if crossings == 0 {
            0.0
        } else {
            mismatches as f64 / crossings as f64
        },
        exact_95: exact,
        clustered_95: clustered,
        design_effect: deff,
        tracers_with_mismatch: with,
        per_tracer_crossings: (
            pc.get(pc.len() / 2).copied().unwrap_or(0.0),
            pc.last().copied().unwrap_or(0.0),
            pairs.iter().filter(|x| x.0 > 0).count() as u64,
        ),
        max_err_matched: surv
            .iter()
            .filter(|x| x.mismatches == 0)
            .map(|x| x.err)
            .fold(0.0, f64::max),
        max_err_mismatched: surv
            .iter()
            .filter(|x| x.mismatches > 0)
            .map(|x| x.err)
            .fold(0.0, f64::max),
        magnitude_median: (!mags.is_empty()).then(|| med_of(&mags)),
        magnitude_max: (!mags.is_empty()).then(|| max_of(&mags)),
        impact_da_median: bootstrap_stat(&das, med_of),
        impact_da_max: bootstrap_stat(&das, max_of),
        class_flips: flips,
        modelled_mismatches_1m: (scale * clustered.0, scale * clustered.1.max(exact.1)),
        modelled_flips_1m: (
            scale * clustered.0 * flip_lo,
            scale * clustered.1.max(exact.1) * flip_lo.max(1.0 / (with.max(1) as f64)),
        ),
        failures: rv.iter().filter(|x| x.failed).count() + (window_tracers - rv.len()),
    }
}

// ------------------------------------------------------------ accuracy stage

#[derive(Serialize, Deserialize)]
pub struct Accuracy {
    pub schema: String,
    pub metadata: metadata::Metadata,
    pub set: String,
    pub pairs: Vec<(String, f64)>,
    pub rows: Vec<Row>,
    pub seams: Vec<SeamStats>,
    /// Steps by (cand, R, population, fact label): [accepted, rejected,
    /// failed].
    pub combos: Vec<(String, f64, String, String, [u64; 3])>,
    /// Mixed and non-encounter steps: (cand, R, fixture, step).
    pub odd: Vec<(String, f64, String, OddStep)>,
    pub counts: Vec<(String, f64, String, [u64; 5])>,
    pub fx: Vec<(String, f64, Run)>,
    pub termination: Vec<(String, bool, String)>,
    pub wall_s: f64,
}

struct RefIndex {
    by_id: BTreeMap<String, RefRec>,
}

/// Run every candidate in `cands` at every radius in `pairs` on `pops`,
/// with references from `refs`.
fn accuracy(
    pops: &[Pop],
    pairs: &[(String, f64)],
    refs: &RefIndex,
    set: &str,
    excluded: &BTreeMap<(String, String), bool>,
    cells: &BTreeMap<(u64, String), bool>,
) -> Accuracy {
    let started = Instant::now();
    let r39 = crate::encounter_sundman::r39_ids();
    let mut rows = Vec::new();
    let mut seams = Vec::new();
    let mut combos = Vec::new();
    let mut odd_all = Vec::new();
    let mut counts = Vec::new();
    let mut fx_runs = Vec::new();
    let radii: Vec<f64> = {
        let mut v: Vec<f64> = pairs.iter().map(|p| p.1).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v.dedup();
        v
    };
    for r in radii {
        let mut fixtures: Vec<(Pop, Fixture)> = Vec::new();
        for &pop in pops {
            for f in fixtures_of(pop, r, &r39) {
                if let Some(cls) = hd_class(&f.id)
                    && cells
                        .get(&(r.to_bits(), cls.to_string()))
                        .copied()
                        .unwrap_or(false)
                {
                    continue;
                }
                if excluded
                    .get(&(f.id.clone(), pop.name().to_string()))
                    .copied()
                    .unwrap_or(false)
                {
                    continue;
                }
                fixtures.push((pop, f));
            }
        }
        let cands: Vec<String> = pairs
            .iter()
            .filter(|p| p.1 == r)
            .map(|p| p.0.clone())
            .collect();
        eprintln!(
            "  R = {r} r_H: {} fixtures, candidates {:?} ({:.0} s)",
            fixtures.len(),
            cands,
            started.elapsed().as_secs_f64()
        );
        let mut names: Vec<String> = vec!["D_ref".into(), "WH".into()];
        names.extend(cands.iter().cloned());
        let mut runs: BTreeMap<String, BTreeMap<String, Run>> = BTreeMap::new();
        for nm in &names {
            let list: Vec<Run> = par_map(fixtures.clone(), |(pop, f)| {
                if nm == "WH" && !matches!(pop, Pop::HsR | Pop::UsR) {
                    return Run {
                        id: f.id.clone(),
                        ..run_cand(&ab::fx_r(r)[0], "WH")
                    };
                }
                run_cand(f, nm)
            });
            runs.insert(
                nm.clone(),
                list.into_iter().map(|x| (x.id.clone(), x)).collect(),
            );
            eprintln!("    {nm} done ({:.0} s)", started.elapsed().as_secs_f64());
        }
        // Reference states for accepted odd steps (producer note 13).
        let need: Vec<(Pop, Fixture)> = fixtures
            .iter()
            .filter(|(_, f)| {
                refs.by_id.contains_key(&f.id)
                    && cands
                        .iter()
                        .any(|c| runs[c][&f.id].odd.iter().any(|o| o.post.is_some()))
            })
            .cloned()
            .collect();
        let dense: BTreeMap<String, Vec<Option<(Vec3, Vec3)>>> = par_map(need, |(_, f)| {
            let (n, dt) = grid(f.duration, SPP);
            let stop = refs.by_id[&f.id]
                .bs14
                .hit
                .map(|h| h.0)
                .unwrap_or(f64::INFINITY);
            (f.id.clone(), dense_reference(f, n, dt, stop))
        })
        .into_iter()
        .collect();
        for c in &cands {
            let set_runs = runs.get_mut(c).unwrap();
            for (id, run) in set_runs.iter_mut() {
                if let Some(d) = dense.get(id) {
                    for o in run.odd.iter_mut() {
                        if let (Some(p), Some(Some(rs))) = (o.post, d.get(o.k as usize)) {
                            o.vs_ref = Some(rel_diff(p, *rs));
                        }
                    }
                }
            }
        }
        // Round trips: shear survivors (all) and HD survivors.
        for c in &cands {
            let rv_fix: Vec<(Fixture, bool)> = fixtures
                .iter()
                .filter(|(p, _)| matches!(p, Pop::HsR | Pop::UsR | Pop::HdDev | Pop::HdConf))
                .map(|(_, f)| {
                    let rr = refs.by_id.get(&f.id);
                    let in_rv = rr
                        .is_some_and(|x| x.qualified && !x.sensitive && x.bs14.hit.is_none())
                        && runs[c][&f.id].flagged_steps > 0;
                    (f.clone(), in_rv)
                })
                .collect();
            let rv: Vec<RvOut> = par_map(rv_fix, |(f, in_rv)| round_trip(f, c, *in_rv));
            eprintln!(
                "    {c} round trips done ({:.0} s)",
                started.elapsed().as_secs_f64()
            );
            let shear: Vec<RvOut> = rv
                .iter()
                .filter(|x| x.id.starts_with("HS-R") || x.id.starts_with("US-R"))
                .cloned()
                .collect();
            let nshear = fixtures
                .iter()
                .filter(|(p, _)| matches!(p, Pop::HsR | Pop::UsR))
                .count();
            seams.push(seam_stats(c, r, set, &shear, nshear));
            let items: Vec<Scored> = fixtures
                .iter()
                .map(|(pop, f)| {
                    let rr = refs.by_id.get(&f.id);
                    Scored {
                        fx_id: &f.id,
                        pop: *pop,
                        radius: f.radius,
                        class: hd_class(&f.id),
                        sensitive: rr.is_some_and(|x| x.sensitive),
                        chaotic: f.chaotic,
                        has_ref: rr.is_some_and(|x| x.qualified),
                        run: &runs[c][&f.id],
                        dref: &runs["D_ref"][&f.id],
                        reference: rr,
                    }
                })
                .collect();
            rows.extend(score(c, r, set, &items, &runs["WH"], &rv));
            for &pop in pops {
                let mut agg: BTreeMap<String, [u64; 3]> = BTreeMap::new();
                let mut cnt = [0u64; 5];
                for (p, f) in &fixtures {
                    if *p != pop {
                        continue;
                    }
                    let x = &runs[c][&f.id];
                    for (k, v) in &x.combos {
                        let e = agg.entry(k.clone()).or_default();
                        for i in 0..3 {
                            e[i] += v[i];
                        }
                    }
                    cnt[0] += x.attempted;
                    cnt[1] += x.accepted;
                    cnt[2] += x.rejected;
                    cnt[3] += x.fb_failed;
                    cnt[4] += x.flagged_steps;
                    if pop == Pop::Fx {
                        fx_runs.push((c.clone(), r, x.clone()));
                    }
                    for o in &x.odd {
                        odd_all.push((c.clone(), r, f.id.clone(), o.clone()));
                    }
                }
                for (k, v) in agg {
                    combos.push((c.clone(), r, pop.name().to_string(), k, v));
                }
                counts.push((c.clone(), r, pop.name().to_string(), cnt));
            }
        }
    }
    Accuracy {
        schema: format!("cosmos-bench/exp-043-{set}/v1"),
        metadata: metadata::collect(),
        set: set.into(),
        pairs: pairs.to_vec(),
        rows,
        seams,
        combos,
        odd: odd_all,
        counts,
        fx: fx_runs,
        termination: Vec::new(),
        wall_s: started.elapsed().as_secs_f64(),
    }
}

fn ref_index(s0: &Stage0, conf: Option<Vec<RefRec>>) -> RefIndex {
    let mut by_id = BTreeMap::new();
    for x in s0.dev.iter().cloned().chain(conf.unwrap_or_default()) {
        by_id.insert(x.id.clone(), x);
    }
    RefIndex { by_id }
}

/// Excluded fixtures by (id, population) and HD cells by (R bits, class).
type Exclusions = (
    BTreeMap<(String, String), bool>,
    BTreeMap<(u64, String), bool>,
);

fn exclusions(s0: &Stage0) -> Exclusions {
    let mut cells = BTreeMap::new();
    for q in s0.dev_pops.iter().chain(&s0.conf_pops) {
        for c in &q.excluded_cells {
            cells.insert((q.r.to_bits(), c.clone()), true);
        }
    }
    let mut ex = BTreeMap::new();
    // HR-R excluded at a radius when its distribution check failed.
    for q in s0.dev_pops.iter().filter(|q| q.pop == "HR-R" && !q.ok) {
        for f in ab::hr_r(q.r) {
            ex.insert((f.id, "HR-R".to_string()), true);
        }
    }
    (ex, cells)
}

pub fn stage1(out: PathBuf) -> ExitCode {
    let s0 = load_stage0(&out.parent().unwrap().join("stage0"));
    let refs = ref_index(&s0, None);
    let (ex, cells) = exclusions(&s0);
    let pairs: Vec<(String, f64)> = s0
        .radii
        .iter()
        .flat_map(|&r| CANDS.iter().map(move |c| (c.to_string(), r)))
        .collect();
    eprintln!("EXP-043 stage 1 (development): {pairs:?}");
    let mut acc = accuracy(&DEV, &pairs, &refs, "dev", &ex, &cells);
    // Termination T1 (RVm) and T3 here; T2 needs abs-time.
    let dg_ok = |id: &str| {
        s0.radii.iter().any(|&r| {
            ["DG-R1", "DG-R2"].iter().any(|c| {
                acc.rows
                    .iter()
                    .any(|x| x.id == id && x.cand == *c && x.r == r && x.status == "pass")
            })
        })
    };
    acc.termination.push((
        "T1 · not symmetric (both DG variants fail RVm at every surviving R)".into(),
        !dg_ok("RVm"),
        String::new(),
    ));
    acc.termination.push((
        "T3 · no reference (Stage 0 dropped every radius)".into(),
        s0.radii.is_empty(),
        format!("radii kept {:?}", s0.radii),
    ));
    write_json(&out.join("stage1.json"), &acc);
    let md = accuracy_md(&acc, "Stage 1 (development)");
    std::fs::write(out.join("stage1.md"), &md).expect("write");
    print!("{md}");
    ExitCode::SUCCESS
}

fn accuracy_md(a: &Accuracy, title: &str) -> String {
    let mut m = String::new();
    let _ = writeln!(
        m,
        "# EXP-043 · {title} (generated)\n\nRun on {} ({:.0} s).\n",
        a.metadata.git_commit, a.wall_s
    );
    if !a.termination.is_empty() {
        let _ = writeln!(
            m,
            "## Termination\n\n| Condition | Triggered | Detail |\n|---|---|---|"
        );
        for (c, t, d) in &a.termination {
            let _ = writeln!(m, "| {c} | {} | {d} |", if *t { "**yes**" } else { "no" });
        }
    }
    let _ = writeln!(
        m,
        "\n## Criteria\n\n| R (r_H) | Candidate | Row | Layer | n | Status | Detail |\n|---:|---|---|---|---:|---|---|"
    );
    for x in &a.rows {
        let st = if x.status == "pass" {
            "pass".to_string()
        } else {
            format!("**{}**", x.status)
        };
        let _ = writeln!(
            m,
            "| {} | {} | {} | {} | {} | {st} | {} |",
            x.r, x.cand, x.id, x.layer, x.n, x.detail
        );
    }
    let _ = writeln!(
        m,
        "\n## Fallback attempts\n\n| R | Candidate | Population | attempted | accepted | rejected | failed | flagged |\n|---:|---|---|---:|---:|---:|---:|---:|"
    );
    for (c, r, p, v) in &a.counts {
        let _ = writeln!(
            m,
            "| {r} | {c} | {p} | {} | {} | {} | {} | {} |",
            v[0], v[1], v[2], v[3], v[4]
        );
    }
    let _ = writeln!(
        m,
        "\n## Steps by fact combination\n\nCLOSE is the protocol's F-close; BAND is the extended closeness (producer notes 3 and 7). REFUSED marks a drift refusal (note 8).\n\n| R | Candidate | Population | Facts | accepted | rejected | failed |\n|---:|---|---|---|---:|---:|---:|"
    );
    for (c, r, p, k, v) in &a.combos {
        let _ = writeln!(
            m,
            "| {r} | {c} | {p} | {k} | {} | {} | {} |",
            v[0], v[1], v[2]
        );
    }
    let _ = writeln!(
        m,
        "\n## Mixed and non-encounter steps\n\n| R | Candidate | Fixture | Step | Facts | Protocol class | Extended class | d at start (r_H) | Outcome | vs D_ref | vs reference |\n|---:|---|---|---:|---|---|---|---:|---|---:|---:|"
    );
    let f = |x: Option<f64>| x.map_or("—".into(), |x| format!("{x:.2e}"));
    let mut shown = 0;
    let total = a.odd.len();
    for (c, r, id, o) in &a.odd {
        if shown >= 400 {
            break;
        }
        shown += 1;
        let _ = writeln!(
            m,
            "| {r} | {c} | {id} | {} | {} | {} | {} | {:.1} | {} | {} | {} |",
            o.k,
            o.facts,
            o.class_protocol.as_deref().unwrap_or("none (BAND only)"),
            o.class_extended,
            o.d_start_rh,
            o.outcome,
            f(o.vs_dref),
            f(o.vs_ref)
        );
    }
    if total > shown {
        let _ = writeln!(m, "\n{} more in the JSON.", total - shown);
    }
    let _ = writeln!(
        m,
        "\n## Seams\n\nExact (Clopper–Pearson) intervals are descriptive; tracer-clustered bootstrap intervals are primary. A zero count is not zero risk. Million-tracer counts are a **modelled scenario**, not a measurement.\n\n| R | Candidate | tracers | crossings | mismatches | rate | exact 95% | clustered 95% | design effect | with mismatch | magnitude median / max | impact Δa median [95%] | class flips | modelled scenario: mismatches per 10⁶ tracers | failures |\n|---:|---|---:|---:|---:|---:|---|---|---:|---:|---|---|---:|---|---:|"
    );
    for s in &a.seams {
        let _ = writeln!(
            m,
            "| {} | {} | {} | {} | {} | {:.2e} | [{:.1e}, {:.1e}] | [{:.1e}, {:.1e}] | {} | {} | {} / {} | {} | {} | {:.0}–{:.0} | {} |",
            s.r,
            s.cand,
            s.tracers,
            s.crossings,
            s.mismatches,
            s.rate,
            s.exact_95.0,
            s.exact_95.1,
            s.clustered_95.0,
            s.clustered_95.1,
            s.design_effect.map_or("—".into(), |x| format!("{x:.2}")),
            s.tracers_with_mismatch,
            f(s.magnitude_median),
            f(s.magnitude_max),
            s.impact_da_median.map_or("—".into(), |x| format!(
                "{:.2e} [{:.1e}, {:.1e}]",
                x.0, x.1, x.2
            )),
            s.class_flips,
            s.modelled_mismatches_1m.0,
            s.modelled_mismatches_1m.1,
            s.failures
        );
    }
    let _ = writeln!(m, "\n## FX (diagnostic only, outside every gate)\n");
    for (c, r, x) in &a.fx {
        let _ = writeln!(
            m,
            "- R = {r}, {c}: failed {}, attempted {}, accepted {}, rejected {}, fallback failures {}, combos {:?}",
            x.failed, x.attempted, x.accepted, x.rejected, x.fb_failed, x.combos
        );
    }
    m
}

// --------------------------------------------------------------- timing

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Timing {
    pub cand: String,
    pub r: f64,
    /// P1 by class: (class, steps, median µs, max µs).
    pub p1: Vec<(String, usize, f64, f64)>,
    /// K2: slowest attempted step (median of 5), µs, and the ten slowest:
    /// (fixture, step, µs, facts, outcome).
    pub k2_us: f64,
    pub k2_slowest: Vec<(String, u64, f64, String, String)>,
    /// P2: (k, threads, statistic ms, label).
    pub p2: Vec<(usize, usize, f64, String)>,
    /// K1: p95 of 200 (ms), median, p99.
    pub k1: (f64, f64, f64),
    pub busiest: (usize, usize),
    pub attempted_steps: usize,
}

struct Item {
    fx: usize,
    k: u64,
    dt: f64,
    pre: Tracer,
    facts: u8,
    outcome: StepOutcome,
    class: String,
}

fn nearest_rank(mut v: Vec<f64>, q: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let i = ((q * v.len() as f64).ceil() as usize).clamp(1, v.len()) - 1;
    v[i]
}

/// A fixed pool: `threads` workers built before timing; one call runs all
/// items once and returns the wall time from dispatch to the last join.
struct Pool {
    threads: usize,
}

impl Pool {
    fn time_reps(
        &self,
        hy: &Hybrid,
        dt: f64,
        k: usize,
        items: &[(usize, Tracer)],
        warm: usize,
        reps: usize,
    ) -> Vec<f64> {
        use std::sync::{Arc, Barrier};
        let n = self.threads;
        let chunk = items.len().div_ceil(n).max(1);
        let start = Arc::new(Barrier::new(n + 1));
        let end = Arc::new(Barrier::new(n + 1));
        let total = warm + reps;
        let mut out = Vec::with_capacity(reps);
        std::thread::scope(|s| {
            for c in 0..n {
                let (start, end) = (start.clone(), end.clone());
                let mine: &[(usize, Tracer)] = items.chunks(chunk).nth(c).unwrap_or(&[]);
                s.spawn(move || {
                    for _ in 0..total {
                        start.wait();
                        for (_, tr) in mine {
                            let mut t = *tr;
                            let mut log = Log::default();
                            hy.step(k as f64 * dt, (k + 1) as f64 * dt, dt, &mut t, &mut log);
                            std::hint::black_box(&t);
                        }
                        end.wait();
                    }
                });
            }
            for i in 0..total {
                let t0 = Instant::now();
                start.wait();
                end.wait();
                if i >= warm {
                    out.push(t0.elapsed().as_secs_f64() * 1e3);
                }
            }
        });
        out
    }
}

fn timing_one(cand: &str, r: f64, fixtures: &[(Pop, Fixture)]) -> Timing {
    let rh = hill();
    let sch = scheme(cand);
    // Collect every attempted step's pre-state (all development fixtures).
    let per: Vec<Vec<Item>> = par_map(
        fixtures.iter().cloned().enumerate().collect(),
        |(i, (_, f))| {
            let (n, dt) = grid(f.duration, SPP);
            let (hy, mut tr) = hybrid_for(f, sch, f.radius, dt);
            let mut log = Log::default();
            let mut v = Vec::new();
            let mut pres = Vec::new();
            for k in 0..n {
                let pre = tr;
                let s0 = log.steps.len();
                hy.step(k as f64 * dt, (k + 1) as f64 * dt, dt, &mut tr, &mut log);
                for s in &log.steps[s0..] {
                    pres.push((k, pre, s.facts, s.outcome));
                }
                if !tr.alive || log.failed {
                    break;
                }
            }
            let dmin = log.minima.iter().map(|m| m.1).reduce(f64::min);
            let deep = hd_class(&f.id) == Some("deep");
            let class = if deep {
                "HD deep".to_string()
            } else {
                match dmin {
                    Some(d) if d < 0.2 * rh => "< 0.2 r_H",
                    Some(d) if d < 1.0 * rh => "0.2–1 r_H",
                    Some(_) => "1–5 r_H",
                    None => "no event",
                }
                .to_string()
            };
            for (k, pre, facts, outcome) in pres {
                v.push(Item {
                    fx: *i,
                    k,
                    dt,
                    pre,
                    facts,
                    outcome,
                    class: class.clone(),
                });
            }
            v
        },
    );
    let items: Vec<Item> = per.into_iter().flatten().collect();
    // K2 / P1: single thread, one warm-up, median of 5.
    let mut times: Vec<f64> = Vec::with_capacity(items.len());
    let hys: Vec<Hybrid> = fixtures
        .iter()
        .map(|(_, f)| {
            let (_, dt) = grid(f.duration, SPP);
            hybrid_for(f, sch, f.radius, dt).0
        })
        .collect();
    for it in &items {
        let hy = &hys[it.fx];
        let (t0, t1) = (it.k as f64 * it.dt, (it.k + 1) as f64 * it.dt);
        let mut s = Vec::with_capacity(5);
        for rep in 0..6 {
            let mut t = it.pre;
            let mut log = Log::default();
            let c0 = Instant::now();
            hy.step(t0, t1, it.dt, &mut t, &mut log);
            let e = c0.elapsed().as_secs_f64() * 1e6;
            std::hint::black_box(&t);
            if rep > 0 {
                s.push(e);
            }
        }
        times.push(median(s));
    }
    let mut by: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for (it, &t) in items.iter().zip(&times) {
        by.entry(it.class.clone()).or_default().push(t);
        if it.outcome == StepOutcome::Rejected {
            by.entry("rejected attempts".into()).or_default().push(t);
        }
    }
    let p1 = by
        .into_iter()
        .map(|(c, v)| {
            (
                c,
                v.len(),
                median(v.clone()),
                v.iter().cloned().fold(0.0, f64::max),
            )
        })
        .collect();
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| times[b].partial_cmp(&times[a]).unwrap());
    let k2_slowest = order
        .iter()
        .take(10)
        .map(|&i| {
            let it = &items[i];
            (
                fixtures[it.fx].1.id.clone(),
                it.k,
                times[i],
                facts_label(it.facts),
                out_name(it.outcome),
            )
        })
        .collect();
    let k2_us = times.iter().cloned().fold(0.0, f64::max);
    // P2 / K1: busiest step of HS-R's attempted set.
    let hs: Vec<Fixture> = fixtures
        .iter()
        .filter(|(p, _)| *p == Pop::HsR)
        .map(|x| x.1.clone())
        .collect();
    let w = window_workload(&hs, sch, FLAG * rh, r * rh, Select::Attempted);
    let (kmax, busiest) = w
        .steps
        .iter()
        .enumerate()
        .map(|(k, v)| (k, v.len()))
        .max_by_key(|x| x.1)
        .unwrap_or((0, 0));
    let mut p2 = Vec::new();
    let mut k1 = (f64::NAN, f64::NAN, f64::NAN);
    if busiest > 0 {
        let base = &w.steps[kmax];
        for k in [1usize, 16, 256, 4096, 16384] {
            let items: Vec<(usize, Tracer)> = (0..k).map(|i| base[i % base.len()]).collect();
            for threads in [1usize, 16] {
                let pool = Pool { threads };
                if k == 4096 && threads == 16 {
                    let v = pool.time_reps(&w.hy, w.dt, kmax, &items, 20, 200);
                    k1 = (
                        nearest_rank(v.clone(), 0.95),
                        median(v.clone()),
                        nearest_rank(v, 0.99),
                    );
                    p2.push((k, threads, k1.0, "p95 of 200 (K1)".into()));
                } else {
                    let v = pool.time_reps(&w.hy, w.dt, kmax, &items, 5, 30);
                    p2.push((k, threads, median(v), "median of 30".into()));
                }
            }
        }
    }
    Timing {
        cand: cand.into(),
        r,
        p1,
        k2_us,
        k2_slowest,
        p2,
        k1,
        busiest: (kmax, busiest),
        attempted_steps: items.len(),
    }
}

#[derive(Serialize, Deserialize)]
pub struct TimingOut {
    pub schema: String,
    pub metadata: metadata::Metadata,
    pub timings: Vec<Timing>,
    pub termination_t2: (bool, String),
    pub wall_s: f64,
}

pub fn time(out: PathBuf) -> ExitCode {
    let started = Instant::now();
    let s0 = load_stage0(&out.parent().unwrap().join("stage0"));
    let r39 = crate::encounter_sundman::r39_ids();
    let (ex, cells) = exclusions(&s0);
    let mut timings = Vec::new();
    for &r in &s0.radii {
        let mut fixtures = Vec::new();
        for pop in [Pop::HsR, Pop::HrR, Pop::R39R, Pop::HdDev] {
            for f in fixtures_of(pop, r, &r39) {
                if let Some(cls) = hd_class(&f.id)
                    && cells
                        .get(&(r.to_bits(), cls.to_string()))
                        .copied()
                        .unwrap_or(false)
                {
                    continue;
                }
                if ex.contains_key(&(f.id.clone(), pop.name().to_string())) {
                    continue;
                }
                fixtures.push((pop, f));
            }
        }
        for c in CANDS {
            eprintln!(
                "timing {c} at R = {r} r_H ({:.0} s)…",
                started.elapsed().as_secs_f64()
            );
            timings.push(timing_one(c, r, &fixtures));
        }
    }
    let t2 = s0.radii.iter().all(|&r| {
        ["DG-R1", "DG-R2"].iter().all(|c| {
            timings
                .iter()
                .find(|t| t.cand == *c && t.r == r)
                .is_none_or(|t| t.k1.0.is_nan() || t.k1.0 > 16.7 || t.k2_us > 16_700.0)
        })
    });
    let o = TimingOut {
        schema: "cosmos-bench/exp-043-timing/v1".into(),
        metadata: metadata::collect(),
        timings,
        termination_t2: (
            t2,
            "T2 · too expensive: for both DG variants, K1 or K2 fails at every surviving R".into(),
        ),
        wall_s: started.elapsed().as_secs_f64(),
    };
    write_json(&out.join("timing.json"), &o);
    let md = timing_md(&o);
    std::fs::write(out.join("timing.md"), &md).expect("write");
    print!("{md}");
    ExitCode::SUCCESS
}

fn timing_md(o: &TimingOut) -> String {
    let mut m = String::new();
    let _ = writeln!(
        m,
        "# EXP-043 · Stage 1 cost (generated)\n\nRun on {} ({:.0} s). Workloads select **attempted** steps (rejected DG-R1 work included).\n\n**{}: {}**\n",
        o.metadata.git_commit,
        o.wall_s,
        o.termination_t2.1,
        if o.termination_t2.0 {
            "triggered"
        } else {
            "not triggered"
        }
    );
    let _ = writeln!(
        m,
        "| R | Candidate | attempted steps | K1 p95 (ms, ≤ 16.7) | K1 median / p99 | K2 (µs, ≤ 16,700) | busiest step (k, n) |\n|---:|---|---:|---:|---|---:|---|"
    );
    for t in &o.timings {
        let _ = writeln!(
            m,
            "| {} | {} | {} | {:.2} | {:.2} / {:.2} | {:.0} | {:?} |",
            t.r, t.cand, t.attempted_steps, t.k1.0, t.k1.1, t.k1.2, t.k2_us, t.busiest
        );
    }
    let _ = writeln!(
        m,
        "\n## P1 (single thread, median of 5 per step)\n\n| R | Candidate | Class | steps | median µs | max µs |\n|---:|---|---|---:|---:|---:|"
    );
    for t in &o.timings {
        for (c, n, md, mx) in &t.p1 {
            let _ = writeln!(
                m,
                "| {} | {} | {c} | {n} | {md:.1} | {mx:.0} |",
                t.r, t.cand
            );
        }
    }
    let _ = writeln!(
        m,
        "\n## P2\n\n| R | Candidate | k | threads | ms | statistic |\n|---:|---|---:|---:|---:|---|"
    );
    for t in &o.timings {
        for (k, th, ms, l) in &t.p2 {
            let _ = writeln!(m, "| {} | {} | {k} | {th} | {ms:.3} | {l} |", t.r, t.cand);
        }
    }
    let _ = writeln!(m, "\n## K2: ten slowest attempted steps\n");
    for t in &o.timings {
        for (id, k, us, f, oc) in &t.k2_slowest {
            let _ = writeln!(
                m,
                "- R = {}, {}: {id} step {k}: {us:.0} µs ({f}, {oc})",
                t.r, t.cand
            );
        }
    }
    m
}

// ---------------------------------------------------------------- Stage 2

#[derive(Serialize, Deserialize)]
struct Freeze {
    commit: String,
    pairs: Vec<(String, f64)>,
}

fn git(args: &[&str]) -> String {
    std::process::Command::new("git")
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

pub fn stage2(out: PathBuf) -> ExitCode {
    let Ok(text) = std::fs::read_to_string(FROZEN) else {
        eprintln!("no {FROZEN}: Stage 2 needs the committed freeze");
        return ExitCode::FAILURE;
    };
    let fz: Freeze = serde_json::from_str(&text).expect("freeze json");
    let head = git(&["rev-parse", "HEAD"]);
    // The freeze file names the frozen commit; HEAD may be that commit or the
    // commit that adds the freeze file on top of it, with no crate changes.
    let crate_diff = git(&[
        "diff",
        "--name-only",
        &fz.commit,
        "HEAD",
        "--",
        "crates",
        "Cargo.toml",
        "Cargo.lock",
    ]);
    let dirty = git(&[
        "status",
        "--porcelain",
        "--",
        "crates",
        "Cargo.toml",
        "Cargo.lock",
    ]);
    if !crate_diff.is_empty() || !dirty.is_empty() {
        eprintln!(
            "refusing Stage 2: crates differ from the frozen revision {} (HEAD {head}):\n{crate_diff}\n{dirty}",
            fz.commit
        );
        return ExitCode::FAILURE;
    }
    let s0 = load_stage0(&out.parent().unwrap().join("stage0"));
    let blinded: Vec<RefRec> = serde_json::from_str(
        &std::fs::read_to_string(
            out.parent()
                .unwrap()
                .join("stage0/blinded/conf-reference.json"),
        )
        .expect("blinded reference"),
    )
    .expect("json");
    let refs = ref_index(&s0, Some(blinded));
    let (ex, cells) = exclusions(&s0);
    let mut pairs = fz.pairs.clone();
    // D runs on the same radii as the comparator.
    let radii: Vec<f64> = {
        let mut v: Vec<f64> = pairs.iter().map(|p| p.1).collect();
        v.dedup();
        v
    };
    for r in radii {
        if !pairs.iter().any(|p| p.0 == "D" && p.1 == r) {
            pairs.push(("D".into(), r));
        }
    }
    eprintln!("EXP-043 stage 2 (confirmation, blinded until complete): {pairs:?}");
    let acc = accuracy(&CONF, &pairs, &refs, "conf", &ex, &cells);
    // Raw outputs first to the blinded directory; scoring released together
    // once every run has finished (here, at the end of the process).
    write_json(&out.join("blinded/stage2-raw.json"), &acc);
    eprintln!(
        "stage 2 complete: {} rows, {} seam sets; releasing",
        acc.rows.len(),
        acc.seams.len()
    );
    write_json(&out.join("stage2.json"), &acc);
    let md = accuracy_md(&acc, "Stage 2 (confirmation)");
    std::fs::write(out.join("stage2.md"), &md).expect("write");
    print!("{md}");
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clopper_pearson_matches_known_values() {
        // x = 0, n = 10: upper = 1 − 0.025^(1/10) = 0.3085.
        let (lo, hi) = clopper_pearson(0, 10);
        assert_eq!(lo, 0.0);
        assert!((hi - 0.308_5).abs() < 1e-4, "{hi}");
        // x = 5, n = 10: (0.1871, 0.8129).
        let (lo, hi) = clopper_pearson(5, 10);
        assert!((lo - 0.187_1).abs() < 1e-4 && (hi - 0.812_9).abs() < 1e-4);
    }

    #[test]
    fn cluster_bootstrap_widens_for_clustered_mismatches() {
        // 100 tracers, 10 crossings each; all mismatches on 5 tracers.
        let mut v = vec![(10u64, 0u64); 100];
        for x in v.iter_mut().take(5) {
            x.1 = 10;
        }
        let ((lo, hi), de) = cluster_bootstrap(&v);
        assert!(lo < 0.05 && hi > 0.05);
        assert!(de.unwrap() > 5.0, "design effect {de:?}");
        let ((lo, hi), _) = cluster_bootstrap(&vec![(10, 0); 50]);
        assert_eq!((lo, hi), (0.0, 0.0));
    }

    #[test]
    fn nearest_rank_percentiles() {
        let v: Vec<f64> = (1..=200).map(|x| x as f64).collect();
        assert_eq!(nearest_rank(v.clone(), 0.95), 190.0);
        assert_eq!(nearest_rank(v, 0.99), 198.0);
    }

    #[test]
    fn facts_labels() {
        assert_eq!(facts_label(fact::CLOSE | fact::INV), "INV|CLOSE");
        assert_eq!(
            facts_label(fact::UNB_TRIAL | fact::REFUSED),
            "UNB_TRIAL|REFUSED"
        );
        assert_eq!(facts_label(0), "none");
    }
}
