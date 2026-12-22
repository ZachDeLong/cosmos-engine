// Exploratory: a small patch of ring with collisions, and optionally self-gravity. CPU test model for
// docs/RING-PATCH.md, not engine code. One file, no dependencies:
//   rustc -O -C target-cpu=native --edition 2024 research/notes/ring-patch.rs -o DIR/ring-patch
//   (add --cfg single for f32)
//   DIR/ring-patch test                      self-checks
//   DIR/ring-patch run key=value ...         one run, one line of results
//   DIR/ring-patch study DIR                 the collision runs in ring-patch.md, six at a time
//   DIR/ring-patch wakes DIR key=value ...   one run with self-gravity, writes positions and pair counts
//
// Units: particle radius 1, orbital frequency 1, particle mass 1. x points away from the planet, y along
// the orbit. `v` is the y velocity relative to the shear, dy/dt + 1.5 x, so shear images share it.
use std::f64::consts::{PI, TAU};
use std::fmt::Write as _;

#[cfg(not(single))]
type F = f64;
#[cfg(single)]
type F = f32;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Contact {
    /// Every impulse computed from the velocities at the start of the step, then summed. Order-free.
    Together,
    /// One pair at a time in random order, as REBOUND does.
    InTurn,
    /// Linear spring and damper.
    Spring,
}

#[derive(Clone, Debug)]
struct Setup {
    contact: Contact,
    tau: f64,
    size: f64,
    steps: usize, // per orbit
    eps: f64,
    settle: f64, // orbits before measuring
    orbits: f64, // orbits measured
    seed: u64,
    touch: f64, // spring contact time, orbits
    hill: f64,  // Hill radius of a pair over the sum of the radii; 0 is no self-gravity
    push: f64,  // least separation speed per unit overlap
    split: bool, // share each impulse by the number of contacts
    threads: usize,
}

impl Default for Setup {
    fn default() -> Self {
        Setup { contact: Contact::Together, tau: 0.5, size: 25.0, steps: 1000, eps: 0.5, settle: 100.0,
            orbits: 1000.0, seed: 1, touch: 1.0 / 400.0, hill: 0.0, push: 0.0, split: false, threads: 1 }
    }
}

fn parse(args: &[String]) -> Setup {
    let mut s = Setup::default();
    for a in args {
        let (k, v) = a.split_once('=').unwrap_or_else(|| panic!("expected key=value, got {a}"));
        let f = || v.parse::<f64>().unwrap_or_else(|_| panic!("bad number in {a}"));
        match k {
            "contact" => s.contact = match v {
                "together" => Contact::Together,
                "inturn" => Contact::InTurn,
                "spring" => Contact::Spring,
                _ => panic!("bad contact {v}"),
            },
            "tau" => s.tau = f(),
            "size" => s.size = f(),
            "steps" => s.steps = f() as usize,
            "eps" => s.eps = f(),
            "settle" => s.settle = f(),
            "orbits" => s.orbits = f(),
            "seed" => s.seed = f() as u64,
            "touch" => s.touch = f(),
            "hill" => s.hill = f(),
            "push" => s.push = f(),
            "split" => s.split = f() != 0.0,
            "threads" => s.threads = f() as usize,
            _ => panic!("unknown key {k}"),
        }
    }
    s
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        (-2.0 * (1.0 - self.unit()).ln()).sqrt() * (TAU * self.unit()).cos()
    }
}

#[derive(Clone, Default)]
struct Patch {
    x: Vec<F>, y: Vec<F>, z: Vec<F>,
    u: Vec<F>, v: Vec<F>, w: Vec<F>,
    size: F,
    shift: F, // y offset of the next patch outward, in [0, size); kept in f64 by the caller
}

/// Shortest separation i - j, counting shear images, and the relative velocity to go with it.
#[inline(always)]
fn image(mut dx: F, mut dy: F, size: F, shift: F) -> (F, F) {
    let k = (dx / size).round_ties_even();
    dx -= k * size;
    dy += k * shift;
    dy -= size * (dy / size).round_ties_even();
    (dx, dy)
}

impl Patch {
    fn new(n: usize, size: f64, speed: f64, height: f64, rng: &mut Rng) -> Self {
        let mut p = Patch { size: size as F, ..Default::default() };
        for _ in 0..n {
            p.x.push(((rng.unit() - 0.5) * size) as F);
            p.y.push(((rng.unit() - 0.5) * size) as F);
            p.z.push((height * rng.normal()) as F);
            p.u.push((speed * rng.normal()) as F);
            p.v.push((0.5 * speed * rng.normal()) as F);
            p.w.push((speed * rng.normal()) as F);
        }
        p
    }
    fn len(&self) -> usize { self.x.len() }

    /// The exact orbit between collisions (Hill's equations), then wrap at the patch edges.
    fn drift(&mut self, dt: f64) {
        let (s, c1) = (dt.sin() as F, (2.0 * (0.5 * dt).sin().powi(2)) as F); // sin, 1 - cos
        let (dt, l) = (dt as F, self.size);
        for i in 0..self.len() {
            let (x, u, v) = (self.x[i], self.u[i], self.v[i]);
            let centre = x + 2.0 * v;
            let mut nx = x + 2.0 * v * c1 + u * s;
            let mut ny = self.y[i] - 1.5 * centre * dt + 4.0 * v * s - 2.0 * u * c1;
            self.u[i] = u - u * c1 + 2.0 * v * s;
            self.v[i] = v - v * c1 - 0.5 * u * s;
            let (z, w) = (self.z[i], self.w[i]);
            self.z[i] = z - z * c1 + w * s;
            self.w[i] = w - w * c1 - z * s;
            let k = (nx / l).round_ties_even();
            nx -= k * l;
            ny += k * self.shift;
            self.x[i] = nx;
            self.y[i] = ny - l * (ny / l).round_ties_even();
        }
    }

    /// All overlapping pairs i < j, by a grid sorted on (x, y) cells, with neighbours found across the shear.
    fn pairs(&self, g: &mut Grid) {
        let l = self.size;
        let m = ((l / 2.0).floor() as usize).max(1);
        let cell = |q: F| (((q / l + 0.5) * m as F).floor() as isize).rem_euclid(m as isize) as usize;
        g.found.clear();
        if m < 3 {
            for i in 0..self.len() {
                for j in i + 1..self.len() { self.check(i, j, &mut g.found); }
            }
            return;
        }
        g.start.clear();
        g.start.resize(m * m + 1, 0);
        g.key.clear();
        for i in 0..self.len() {
            let k = cell(self.x[i]) * m + cell(self.y[i]);
            g.key.push(k);
            g.start[k + 1] += 1;
        }
        for k in 0..m * m { g.start[k + 1] += g.start[k]; }
        g.fill.clone_from(&g.start);
        g.order.resize(self.len(), 0);
        for i in 0..self.len() {
            g.order[g.fill[g.key[i]]] = i;
            g.fill[g.key[i]] += 1;
        }
        for i in 0..self.len() {
            let cx = (g.key[i] / m) as isize;
            for d in -1..=1isize {
                let (c, y) = match cx + d {
                    -1 => (m - 1, self.y[i] - self.shift), // past the inner edge: the same place seen from the outer side
                    q if q == m as isize => (0, self.y[i] + self.shift),
                    q => (q as usize, self.y[i]),
                };
                let cy = cell(y - l * (y / l).round_ties_even()) as isize;
                for e in -1..=1isize {
                    let k = c * m + (cy + e).rem_euclid(m as isize) as usize;
                    for &j in &g.order[g.start[k]..g.start[k + 1]] {
                        if j > i { self.check(i, j, &mut g.found); }
                    }
                }
            }
        }
    }
    #[inline(always)]
    fn check(&self, i: usize, j: usize, out: &mut Vec<Hit>) {
        let (dx, dy) = image(self.x[i] - self.x[j], self.y[i] - self.y[j], self.size, self.shift);
        let dz = self.z[i] - self.z[j];
        let r2 = dx * dx + dy * dy + dz * dz;
        if r2 < 4.0 { out.push(Hit { i, j, dx, dy, dz, r: r2.sqrt() }); }
    }
    /// Speed at which a pair separates (negative when approaching).
    fn opening(&self, h: &Hit) -> F {
        let (i, j) = (h.i, h.j);
        ((self.u[i] - self.u[j]) * h.dx + (self.v[i] - self.v[j] - 1.5 * h.dx) * h.dy + (self.w[i] - self.w[j]) * h.dz) / h.r
    }
    /// Give the pair an equal and opposite push of `p` along the line of centres.
    fn kick(&mut self, h: &Hit, p: F) {
        let p = p / h.r;
        for (q, s) in [(h.i, p), (h.j, -p)] {
            self.u[q] += s * h.dx;
            self.v[q] += s * h.dy;
            self.w[q] += s * h.dz;
        }
    }
    fn gravity(&mut self, gm: f64, dt: f64, threads: usize) {
        let n = self.len();
        let kick = (gm * dt) as F;
        let (l, shift) = (self.size, self.shift);
        let (x, y, z) = (&self.x[..], &self.y[..], &self.z[..]);
        let row = n.div_ceil(threads);
        std::thread::scope(|sc| {
            for (t, ((us, vs), ws)) in self.u.chunks_mut(row).zip(self.v.chunks_mut(row)).zip(self.w.chunks_mut(row)).enumerate() {
                sc.spawn(move || {
                    for (k, ((u, v), w)) in us.iter_mut().zip(vs).zip(ws).enumerate() {
                        let i = t * row + k;
                        const W: usize = 8;
                        let (mut ax, mut ay, mut az) = ([0.0 as F; W], [0.0 as F; W], [0.0 as F; W]);
                        let mut one = |j: usize, q: usize| {
                            let (dx, dy) = image(x[i] - x[j], y[i] - y[j], l, shift);
                            let dz = z[i] - z[j];
                            let r2 = dx * dx + dy * dy + dz * dz;
                            let r2 = r2.max(4.0); // overlapping pairs pull as if just touching
                            let f = 1.0 / (r2 * r2.sqrt());
                            ax[q] -= f * dx;
                            ay[q] -= f * dy;
                            az[q] -= f * dz;
                        };
                        for c in 0..n / W { for q in 0..W { one(c * W + q, q); } }
                        for j in n / W * W..n { one(j, 0); }
                        *u += kick * ax.iter().sum::<F>();
                        *v += kick * ay.iter().sum::<F>();
                        *w += kick * az.iter().sum::<F>();
                    }
                });
            }
        });
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Hit { i: usize, j: usize, dx: F, dy: F, dz: F, r: F }

#[derive(Default)]
struct Grid { start: Vec<usize>, fill: Vec<usize>, order: Vec<usize>, key: Vec<usize>, found: Vec<Hit> }

/// Spring stiffness and damping (per unit mass of one particle) for a contact time and restitution.
fn spring(eps: f64, touch: f64) -> (f64, f64) {
    let t = touch * TAU;
    let damp = -eps.ln() / t;
    (0.5 * (damp * damp + (PI / t).powi(2)), damp)
}

/// Resolve the contacts in `g.found`. Returns the outward flow of y momentum and the number of impulses.
fn collide(p: &mut Patch, g: &mut Grid, s: &Setup, dt: f64, count: &mut Vec<u32>, rng: &mut Rng) -> (f64, u64, u64) {
    let (eps, mut flow, mut hits, mut shared) = (s.eps as F, 0.0f64, 0u64, 0u64);
    let rebound = |open: F, r: F| (eps * -open).max(s.push as F * (2.0 - r));
    match s.contact {
        Contact::Spring => {
            let (k, c) = spring(s.eps, s.touch);
            let push: Vec<F> = g.found.iter().map(|h| (k as F * (2.0 - h.r) - c as F * p.opening(h)) * dt as F).collect();
            for (h, q) in g.found.iter().zip(push) {
                p.kick(h, q);
                flow += (q * h.dy / h.r * h.dx) as f64;
                hits += 1;
            }
        }
        Contact::Together => {
            count.clear();
            count.resize(p.len(), 0);
            let open: Vec<F> = g.found.iter().map(|h| p.opening(h)).collect();
            for (h, o) in g.found.iter().zip(&open) {
                if *o < 0.0 { count[h.i] += 1; count[h.j] += 1; }
            }
            for (h, o) in g.found.iter().zip(&open) {
                if *o >= 0.0 { continue; }
                let many = count[h.i].max(count[h.j]);
                shared += (many > 1) as u64;
                let q = 0.5 * (rebound(*o, h.r) - o) / if s.split { many as F } else { 1.0 };
                p.kick(h, q);
                flow += (q * h.dy / h.r * h.dx) as f64;
                hits += 1;
            }
        }
        Contact::InTurn => {
            for k in (1..g.found.len()).rev() { g.found.swap(k, (rng.next() % (k as u64 + 1)) as usize); }
            for h in &g.found {
                let o = p.opening(h);
                if o >= 0.0 { continue; }
                let q = 0.5 * (rebound(o, h.r) - o);
                p.kick(h, q);
                flow += (q * h.dy / h.r * h.dx) as f64;
                hits += 1;
            }
        }
    }
    (flow, hits, shared)
}

const NAMES: [&str; 8] = ["c2", "Wxx", "Wyy", "Wzz", "Wxy", "nu", "FF0", "overlap"];

struct Outcome {
    n: usize,
    mean: [f64; 8],
    error: [f64; 8], // standard error from 20 blocks
    halves: [f64; 2], // c2 in the first and second half
    rate: f64,        // impulses per particle per orbit
    shared: f64,      // fraction of impulses where a particle has more than one
    deepest: f64,
    seconds: f64,
}

fn simulate(s: &Setup, mut each: impl FnMut(f64, &Patch)) -> Outcome {
    let clock = std::time::Instant::now();
    let n = (s.tau * s.size * s.size / PI).round() as usize;
    let mut rng = Rng(s.seed.wrapping_mul(0x5851F42D4C957F2D));
    // With gravity, start near Toomre Q = 2 (3.36 G Sigma = 3.36 * 12 hill^3 tau / pi); otherwise at 2.
    let gm = 12.0 * s.hill.powi(3);
    let speed = if s.hill > 0.0 { 2.0 * 3.36 * gm * s.tau / PI } else { 2.0 };
    let mut p = Patch::new(n, s.size, speed, speed.max(1.0), &mut rng);
    let (mut g, mut count) = (Grid::default(), Vec::new());
    let dt = TAU / s.steps as f64;
    let (settle, total) = ((s.settle * s.steps as f64) as usize, ((s.settle + s.orbits) * s.steps as f64) as usize);
    let every = (s.steps / 50).max(1);
    let blocks = 20usize;
    let mut sums = vec![[0.0f64; 9]; blocks];
    let (mut hits, mut shared, mut deepest) = (0u64, 0u64, 0.0f64);
    for step in 1..=total {
        let place = |t: f64| (1.5 * s.size * t).rem_euclid(s.size) as F;
        if s.hill > 0.0 || s.contact == Contact::Spring {
            // Half drift, forces, half drift. Hard contacts come after, at the end of the step.
            p.shift = place((step as f64 - 0.5) * dt);
            p.drift(0.5 * dt);
            if s.hill > 0.0 { p.gravity(gm, dt, s.threads); }
        }
        let mut flow = 0.0;
        if s.contact == Contact::Spring {
            p.pairs(&mut g);
            if step > settle { for h in &g.found { deepest = deepest.max(2.0 - h.r as f64); } }
            let r = collide(&mut p, &mut g, s, dt, &mut count, &mut rng);
            flow = r.0;
            if step > settle { hits += r.1; }
        }
        p.shift = place(step as f64 * dt);
        p.drift(if s.hill > 0.0 || s.contact == Contact::Spring { 0.5 * dt } else { dt });
        if s.contact != Contact::Spring {
            p.pairs(&mut g);
            let r = collide(&mut p, &mut g, s, dt, &mut count, &mut rng);
            flow = r.0;
            if step > settle {
                hits += r.1;
                shared += r.2;
                for h in &g.found { deepest = deepest.max(2.0 - h.r as f64); }
            }
        }
        each(step as f64 / s.steps as f64, &p);
        if step <= settle { continue; }
        let b = &mut sums[(step - settle - 1) * blocks / (total - settle)];
        b[5] += flow; // from every step; the rest is sampled
        if step % every != 0 { continue; }
        let m = n as f64;
        let mean = |a: &[F]| a.iter().map(|q| *q as f64).sum::<f64>() / m;
        let (mu, mv, mw) = (mean(&p.u), mean(&p.v), mean(&p.w));
        let (mut xx, mut yy, mut zz, mut xy, mut cut) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for i in 0..n {
            let (u, v, w) = (p.u[i] as f64 - mu, p.v[i] as f64 - mv, p.w[i] as f64 - mw);
            xx += u * u; yy += v * v; zz += w * w; xy += u * v;
            cut += (1.0 - (p.z[i] as f64).powi(2)).max(0.0);
        }
        let c = m - 1.0; // the patch's own mean motion is removed
        b[0] += (xx + yy + zz) / (3.0 * c);
        b[1] += xx / c; b[2] += yy / c; b[3] += zz / c; b[4] += xy / c;
        b[6] += PI * cut / (s.size * s.size);
        b[7] += g.found.iter().map(|h| 2.0 - h.r as f64).sum::<f64>() / m;
        b[8] += 1.0;
    }
    let mut o = Outcome { n, mean: [0.0; 8], error: [0.0; 8], halves: [0.0; 2], rate: hits as f64 / (n as f64 * s.orbits),
        shared: shared as f64 / hits.max(1) as f64, deepest, seconds: 0.0 };
    for b in &mut sums {
        let d = b[8];
        for q in b.iter_mut() { *q /= d; }
        // Transport: random motion plus momentum passed across the gap in contacts.
        b[5] = (2.0 / 3.0) * (b[4] + b[5] / (every as f64 * n as f64 * dt));
    }
    for k in 0..8 {
        let m = sums.iter().map(|b| b[k]).sum::<f64>() / blocks as f64;
        o.mean[k] = m;
        o.error[k] = (sums.iter().map(|b| (b[k] - m).powi(2)).sum::<f64>() / (blocks * (blocks - 1)) as f64).sqrt();
    }
    for (k, h) in o.halves.iter_mut().enumerate() {
        *h = sums[k * blocks / 2..(k + 1) * blocks / 2].iter().map(|b| b[0]).sum::<f64>() / (blocks / 2) as f64;
    }
    o.seconds = clock.elapsed().as_secs_f64();
    o
}

fn report(s: &Setup, o: &Outcome) -> String {
    let mut t = format!("contact={:?} tau={} size={} n={} steps={} eps={} seed={} real={}", s.contact, s.tau, s.size, o.n, s.steps, s.eps, s.seed, size_of::<F>() * 8);
    if s.contact == Contact::Spring { write!(t, " touch={:.5}", s.touch).unwrap(); }
    if s.split { t += " split=1"; }
    if s.hill > 0.0 { write!(t, " hill={} push={}", s.hill, s.push).unwrap(); }
    for k in 0..8 { write!(t, " {}={:.4}~{:.4}", NAMES[k], o.mean[k], o.error[k]).unwrap(); }
    write!(t, " halves={:.3}/{:.3} rate={:.2} shared={:.4} deepest={:.3} seconds={:.1}", o.halves[0], o.halves[1], o.rate, o.shared, o.deepest, o.seconds).unwrap();
    t
}

fn study(dir: &str) {
    use Contact::*;
    let base = Setup::default();
    let mut jobs = Vec::new();
    // A. The published setup: 25 by 25 radii, restitution 0.5.
    for tau in [0.3, 0.5, 1.0, 1.5, 2.0] {
        for contact in [Together, InTurn] {
            for seed in [1, 2] { jobs.push(Setup { contact, tau, seed, ..base.clone() }); }
        }
    }
    // B. Fewer steps per orbit, which sets the GPU cost.
    for tau in [0.5, 1.5] {
        for steps in [100, 200, 500] {
            for contact in [Together, InTurn] { jobs.push(Setup { contact, tau, steps, ..base.clone() }); }
        }
    }
    // C. Sharing the impulse among contacts, where contacts are crowded.
    for tau in [1.5, 2.0] {
        for steps in [200, 1000] { jobs.push(Setup { tau, steps, split: true, ..base.clone() }); }
    }
    // D. Spring contacts, 20 steps per contact.
    for tau in [0.5, 1.5] {
        for touch in [1.0 / 400.0, 1.0 / 100.0] {
            jobs.push(Setup { contact: Spring, tau, touch, steps: (20.0 / touch).round() as usize, orbits: 300.0, ..base.clone() });
        }
    }
    // E. A larger patch, about 2,000 particles.
    jobs.push(Setup { tau: 0.5, size: 112.0, orbits: 200.0, ..base.clone() });
    // F. Bouncier particles: steady below a critical restitution, heating without limit above it.
    for eps in [0.6, 0.75] { jobs.push(Setup { tau: 0.3, eps, size: 50.0, orbits: 400.0, ..base.clone() }); }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(vec![String::new(); jobs.len()]);
    std::thread::scope(|sc| {
        for _ in 0..6 {
            sc.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(s) = jobs.get(k) else { break };
                let line = report(s, &simulate(s, |_, _| {}));
                eprintln!("{line}");
                out.lock().unwrap()[k] = line;
            });
        }
    });
    let name = format!("{dir}/study-f{}.txt", size_of::<F>() * 8);
    std::fs::write(name, out.into_inner().unwrap().join("\n") + "\n").unwrap();
}

/// Self-gravity: the last positions, and how often each separation occurs over the measured orbits.
fn wakes(dir: &str, s: &Setup) {
    const M: usize = 256;
    let mut tally = vec![0u64; M * M];
    let mut last = Patch::default();
    let (mut next, mut shots) = (s.settle, 0u32);
    let o = simulate(s, |t, p| {
        if t < next - 1e-9 { return; }
        next += 0.1;
        shots += 1;
        let bin = M as F / p.size;
        for i in 0..p.len() {
            for j in 0..i {
                let (dx, dy) = image(p.x[i] - p.x[j], p.y[i] - p.y[j], p.size, p.shift);
                let (a, b) = ((dx * bin).floor() as isize + 128, (dy * bin).floor() as isize + 128);
                tally[(a.rem_euclid(256) * 256 + b.rem_euclid(256)) as usize] += 1;
                let (a, b) = ((-dx * bin).floor() as isize + 128, (-dy * bin).floor() as isize + 128);
                tally[(a.rem_euclid(256) * 256 + b.rem_euclid(256)) as usize] += 1;
            }
        }
        last = p.clone();
    });
    let line = report(s, &o);
    println!("{line} shots={shots}");
    let mut text = format!("# {line} shots={shots}\n# rows: x separation, columns: y separation, 256 bins over the patch\n");
    for row in tally.chunks(M) {
        text += &row.iter().map(|q| q.to_string()).collect::<Vec<_>>().join(" ");
        text.push('\n');
    }
    std::fs::write(format!("{dir}/pairs-{}-{}.txt", s.tau, s.hill), text).unwrap();
    let mut text = format!("# {line}\n");
    for i in 0..last.len() { writeln!(text, "{:.3} {:.3} {:.3}", last.x[i], last.y[i], last.z[i]).unwrap(); }
    std::fs::write(format!("{dir}/positions-{}-{}.txt", s.tau, s.hill), text).unwrap();
}

fn test() {
    let tiny = if size_of::<F>() == 8 { 1e-12 } else { 2e-5 };
    let mut rng = Rng(7);
    // The drift against a fine Runge-Kutta solution of Hill's equations.
    let mut p = Patch::new(1, 1e4, 2.0, 1.0, &mut rng);
    (p.x[0], p.y[0]) = (3.0, 1.0);
    let mut q = [p.x[0], p.y[0], p.z[0], p.u[0], p.v[0] - 1.5 * p.x[0], p.w[0]].map(|a| a as f64);
    let f = |q: [f64; 6]| [q[3], q[4], q[5], 2.0 * q[4] + 3.0 * q[0], -2.0 * q[3], -q[2]];
    let add = |q: [f64; 6], k: [f64; 6], h: f64| std::array::from_fn(|i| q[i] + h * k[i]);
    let h = TAU / 20000.0;
    for _ in 0..20000 {
        let a = f(q);
        let b = f(add(q, a, h / 2.0));
        let c = f(add(q, b, h / 2.0));
        let d = f(add(q, c, h));
        q = std::array::from_fn(|i| q[i] + h / 6.0 * (a[i] + 2.0 * b[i] + 2.0 * c[i] + d[i]));
    }
    for _ in 0..1000 { p.drift(TAU / 1000.0); }
    let e = [p.x[0], p.y[0], p.z[0], p.u[0], p.v[0] - 1.5 * p.x[0], p.w[0]].map(|a| a as f64).iter().zip(q).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    println!("drift against Runge-Kutta after one orbit: {e:.1e}");
    assert!(e < tiny * 1e3);
    // The grid finds the same pairs as checking every pair, at several shear offsets.
    let mut g = Grid::default();
    for k in 0..200 {
        let mut p = Patch::new(150, 13.0 + 0.1 * k as f64, 1.0, 1.0, &mut rng);
        p.shift = (rng.unit() * p.size as f64) as F;
        p.pairs(&mut g);
        let mut a = std::mem::take(&mut g.found);
        a.sort_by_key(|h| (h.i, h.j));
        let mut b = Vec::new();
        for i in 0..p.len() { for j in i + 1..p.len() { p.check(i, j, &mut b); } }
        assert!(a == b, "pair search, case {k}");
    }
    println!("grid pair search equals the full check in 200 patches");
    // One collision: the measured restitution, and momentum, for each contact rule.
    for contact in [Contact::Together, Contact::InTurn, Contact::Spring] {
        let s = Setup { contact, touch: 1e-4, ..Default::default() };
        let mut p = Patch::new(2, 100.0, 0.0, 0.0, &mut rng);
        (p.x, p.y, p.z) = (vec![0.0, 0.3], vec![0.0, 1.9], vec![0.0, 0.5]);
        (p.u, p.v, p.w) = (vec![0.0, 0.1], vec![0.0, -3.0], vec![0.0, 0.2]);
        let start: f64 = p.v.iter().map(|a| *a as f64).sum();
        let r = |p: &Patch| (p.x[1] - p.x[0], p.y[1] - p.y[0], p.z[1] - p.z[0]);
        let shrink = 2.0 * 0.999999 / { let (a, b, c) = r(&p); (a * a + b * b + c * c).sqrt() };
        (p.x[1], p.y[1], p.z[1]) = (0.3 * shrink, 1.9 * shrink, 0.5 * shrink);
        let one = |p: &Patch| { let (dx, dy, dz) = r(p); p.opening(&Hit { i: 1, j: 0, dx, dy, dz, r: (dx * dx + dy * dy + dz * dz).sqrt() }) };
        let before = one(&p);
        let dt = 1e-4 * TAU / 200.0;
        for _ in 0..if contact == Contact::Spring { 400 } else { 1 } {
            p.pairs(&mut g);
            collide(&mut p, &mut g, &s, dt, &mut Vec::new(), &mut rng);
            if contact == Contact::Spring { for i in 0..2 { p.x[i] += p.u[i] * dt as F; p.y[i] += (p.v[i] - 1.5 * p.x[i]) * dt as F; p.z[i] += p.w[i] * dt as F; } }
        }
        let end: f64 = p.v.iter().map(|a| *a as f64).sum();
        println!("{contact:?}: restitution {:.4} (asked 0.5), momentum change {:.1e}", -one(&p) / before, (end - start).abs());
        assert!((-one(&p) / before - 0.5).abs() < if contact == Contact::Spring { 0.02 } else { 1e-4 });
    }
    // Perfectly elastic particles far from any edge keep their energy, and gravity keeps momentum.
    for contact in [Contact::Together, Contact::InTurn] {
        let s = Setup { contact, eps: 1.0, ..Default::default() };
        let mut p = Patch::new(60, 9.0, 1.0, 1.0, &mut rng);
        p.size = 500.0;
        let energy = |p: &Patch| (0..p.len()).map(|i| {
            let (x, z, u, v, w) = (p.x[i] as f64, p.z[i] as f64, p.u[i] as f64, p.v[i] as f64 - 1.5 * p.x[i] as f64, p.w[i] as f64);
            0.5 * (u * u + v * v + w * w + z * z) - 1.5 * x * x
        }).sum::<f64>();
        let (e, mut hits, mut shared) = (energy(&p), 0, 0);
        for _ in 0..300 {
            p.drift(TAU / 1000.0);
            p.pairs(&mut g);
            let r = collide(&mut p, &mut g, &s, TAU / 1000.0, &mut Vec::new(), &mut rng);
            hits += r.1;
            shared += r.2;
        }
        println!("{contact:?}: elastic energy change {:.1e} of {e:.1} after {hits} collisions, {shared} shared", energy(&p) - e);
        if contact == Contact::InTurn { assert!((energy(&p) - e).abs() < tiny * 1e3 * e.abs().max(1.0)); }
    }
    let mut p = Patch::new(500, 60.0, 0.0, 1.0, &mut rng);
    p.shift = 17.0;
    p.gravity(1.0, 1.0, 3);
    let sum = |a: &[F]| a.iter().map(|q| *q as f64).sum::<f64>();
    println!("gravity: net push {:.1e} {:.1e} {:.1e}, largest single {:.2}", sum(&p.u), sum(&p.v), sum(&p.w), p.u.iter().fold(0.0 as F, |a, b| a.max(b.abs())));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("test") => test(),
        Some("run") => { let s = parse(&args[1..]); println!("{}", report(&s, &simulate(&s, |_, _| {}))); }
        Some("study") => study(&args[1]),
        Some("wakes") => wakes(&args[1], &parse(&args[2..])),
        _ => eprintln!("test | run key=value ... | study DIR | wakes DIR key=value ..."),
    }
}
