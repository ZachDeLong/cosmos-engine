// Exploratory: a boulder thrown into the ring patch, on the CPU. Test model for docs/BOULDER.md, not engine code.
// It adds one large body to ring-patch.rs and uses that model's particles, sliding edges, contacts and gravity as
// they are. No dependencies:
//   rustc -O -C target-cpu=native --edition 2024 research/notes/boulder.rs -o DIR/boulder
//   (add --cfg single for particles in f32)
//   DIR/boulder test                         self-checks
//   DIR/boulder patch FILE key=value ...     settle a patch to throw into, and write it
//   DIR/boulder throw FILE key=value ...     one throw, one line of results
//   DIR/boulder many JOBS THREADS            one throw per line of the file JOBS ("FILE key=value ..."), several at once
//
// Units: particle radius 1, orbital rate 1, particle mass 1. x points away from the planet, y along the orbit. A
// speed of 1 is 0.2 mm/s if a particle is a 1 m ball of ice at 100,000 km from Saturn.
#[allow(warnings)]
mod ring {
    include!("ring-patch.rs");

    pub mod boulder {
        use super::*;

        type P3 = [f64; 3];

        /// One large body, `m` particle masses heavy. `u[1]` is relative to the shear, as `Patch::v` is.
        #[derive(Clone, Copy, Debug)]
        pub struct Boulder { x: P3, u: P3, r: f64, m: f64 }

        /// Hill's equations solved exactly over `dt`, without edges: the same formula as `Patch::drift`.
        fn orbit(x: P3, u: P3, dt: f64) -> (P3, P3) {
            let (s, c1) = (dt.sin(), 2.0 * (0.5 * dt).sin().powi(2));
            let centre = x[0] + 2.0 * u[1];
            ([x[0] + 2.0 * u[1] * c1 + u[0] * s, x[1] - 1.5 * centre * dt + 4.0 * u[1] * s - 2.0 * u[0] * c1, x[2] - x[2] * c1 + u[2] * s],
             [u[0] - u[0] * c1 + 2.0 * u[1] * s, u[1] - u[1] * c1 - 0.5 * u[0] * s, u[2] - u[2] * c1 - x[2] * s])
        }

        #[derive(Clone, Debug)]
        pub struct Throw {
            radius: f64,
            density: f64, // that of a particle is 1
            speed: f64,   // relative to the ring around it
            heading: f64, // degrees from straight outward, towards the direction of the orbit
            dive: f64,    // degrees below the plane; 0 starts inside the ring, in a hole cut for it
            eps: f64,     // bounciness, of all contacts
            push: f64,    // least parting speed per unit of overlap
            hill: f64,    // Hill ratio; 0 is no gravity
            steps: usize, // per orbit: gravity between particles once each
            sub: usize,   // moves and contacts per step
            reach: f64,   // or, if not 0: as many as keep the boulder's move below this
            rest: bool,   // but only while the boulder is in the ring; one move per step while it flies above or below
            sweep: bool,  // test the boulder's whole path in a move, not only its end
            orbits: f64,
            stop: f64,    // or end when the boulder has gone this far
            seed: u64,    // moves the patch under the boulder
            threads: usize,
            lane: f64,    // measure the furrow over this much of the path, from 2 radii after the start
            none: bool,   // no boulder at all, for comparison
            energy: bool,
            shots: Vec<f64>, // times to write all positions, in orbits
            out: String,
        }
        impl Default for Throw {
            fn default() -> Self {
                Throw { radius: 10.0, density: 1.0, speed: 100.0, heading: 0.0, dive: 0.0, eps: 0.5, push: 10.0, hill: 0.0, steps: 500, sub: 1,
                    reach: 0.0, rest: false, sweep: true, orbits: 0.5, stop: f64::INFINITY, seed: 1, threads: 1, lane: 200.0, none: false, energy: false, shots: vec![], out: String::new() }
            }
        }
        fn parse(args: &[&str]) -> Throw {
            let mut t = Throw::default();
            for a in args {
                let (k, v) = a.split_once('=').unwrap_or_else(|| panic!("expected key=value, got {a}"));
                let f = || v.parse::<f64>().unwrap_or_else(|_| panic!("bad number in {a}"));
                match k {
                    "radius" => t.radius = f(), "density" => t.density = f(), "speed" => t.speed = f(), "heading" => t.heading = f(),
                    "dive" => t.dive = f(), "eps" => t.eps = f(), "push" => t.push = f(), "hill" => t.hill = f(),
                    "steps" => t.steps = f() as usize, "sub" => t.sub = f() as usize, "reach" => t.reach = f(), "rest" => t.rest = f() != 0.0, "sweep" => t.sweep = f() != 0.0,
                    "orbits" => t.orbits = f(), "stop" => t.stop = f(), "seed" => t.seed = f() as u64, "threads" => t.threads = f() as usize, "lane" => t.lane = f(),
                    "none" => t.none = f() != 0.0, "energy" => t.energy = f() != 0.0,
                    "shots" => t.shots = v.split(',').map(|q| q.parse().expect("a time")).collect(),
                    "out" => t.out = v.into(),
                    _ => panic!("unknown key {k}"),
                }
            }
            t
        }

        /// `Patch::gravity` with sixteen pairs at a time, on processors that can: about thirty times as fast here. The pull of
        /// particles on each other is the one thing summed in f32. It is right to about one part in a million.
        #[cfg(not(target_feature = "avx512f"))]
        fn pull(p: &mut Patch, gm: f64, dt: f64, threads: usize) { p.gravity(gm, dt, threads) }
        #[cfg(target_feature = "avx512f")]
        fn pull(p: &mut Patch, gm: f64, dt: f64, threads: usize) {
            use std::arch::x86_64::*;
            const NEAREST: i32 = _MM_FROUND_TO_NEAREST_INT | _MM_FROUND_NO_EXC;
            const W: usize = 16;
            let (n, kick) = (p.len(), gm * dt);
            // Whole sixteens. The places left over are far above everything and pull with nothing.
            let fill = |q: &[F], far: f32| { let mut q: Vec<f32> = q.iter().map(|a| *a as f32).collect(); q.resize(n.next_multiple_of(W), far); q };
            let (x, y, z) = (fill(&p.x, 0.0), fill(&p.y, 0.0), fill(&p.z, 1e12));
            let (l, shift) = (p.size as f32, p.shift as f32);
            let row = n.div_ceil(threads * 8);
            let work: Vec<_> = p.u.chunks_mut(row).zip(p.v.chunks_mut(row)).zip(p.w.chunks_mut(row)).enumerate().collect();
            let work = std::sync::Mutex::new(work);
            std::thread::scope(|sc| {
                for _ in 0..threads {
                    sc.spawn(|| loop {
                        let Some((t, ((u, v), w))) = work.lock().unwrap().pop() else { break };
                        for k in 0..u.len() {
                            let i = t * row + k;
                            // SAFETY: built only where the processor has these instructions; every load ends inside the
                            // vectors, whose length is a multiple of sixteen.
                            let a = unsafe {
                                let set = |q: f32| _mm512_set1_ps(q);
                                let (xi, yi, zi) = (set(x[i]), set(y[i]), set(z[i]));
                                let (size, per, slid, four) = (set(l), set(1.0 / l), set(shift), set(4.0));
                                let (half, three) = (set(-0.5), set(1.5));
                                let (mut ax, mut ay, mut az) = (set(0.0), set(0.0), set(0.0));
                                for j in (0..x.len()).step_by(W) {
                                    let dx = _mm512_sub_ps(xi, _mm512_loadu_ps(x.as_ptr().add(j)));
                                    let dy = _mm512_sub_ps(yi, _mm512_loadu_ps(y.as_ptr().add(j)));
                                    let dz = _mm512_sub_ps(zi, _mm512_loadu_ps(z.as_ptr().add(j)));
                                    let turn = _mm512_roundscale_ps::<NEAREST>(_mm512_mul_ps(dx, per));
                                    let dx = _mm512_fnmadd_ps(turn, size, dx);
                                    let dy = _mm512_fmadd_ps(turn, slid, dy);
                                    let dy = _mm512_fnmadd_ps(_mm512_roundscale_ps::<NEAREST>(_mm512_mul_ps(dy, per)), size, dy);
                                    let r2 = _mm512_fmadd_ps(dx, dx, _mm512_fmadd_ps(dy, dy, _mm512_mul_ps(dz, dz)));
                                    let r2 = _mm512_max_ps(r2, four); // overlapping pairs pull as if just touching
                                    // 1/r from the processor's estimate and one step of Newton's method.
                                    let q = _mm512_rsqrt14_ps(r2);
                                    let q = _mm512_mul_ps(q, _mm512_fmadd_ps(_mm512_mul_ps(half, r2), _mm512_mul_ps(q, q), three));
                                    let f = _mm512_mul_ps(q, _mm512_mul_ps(q, q));
                                    ax = _mm512_fmadd_ps(f, dx, ax);
                                    ay = _mm512_fmadd_ps(f, dy, ay);
                                    az = _mm512_fmadd_ps(f, dz, az);
                                }
                                [_mm512_reduce_add_ps(ax), _mm512_reduce_add_ps(ay), _mm512_reduce_add_ps(az)]
                            };
                            u[k] -= (kick * a[0] as f64) as F;
                            v[k] -= (kick * a[1] as f64) as F;
                            w[k] -= (kick * a[2] as f64) as F;
                        }
                    });
                }
            });
        }

        /// A patch and where its next copy outward has slid to at time 0.
        #[derive(Clone)]
        pub struct State { p: Patch, slid: f64, tau: f64 }

        fn save(file: &str, p: &Patch, slid: f64, tau: f64, more: &[f64]) {
            let mut b: Vec<u8> = Vec::new();
            for q in [p.len() as f64, p.size as f64, slid, tau] { b.extend(q.to_le_bytes()); }
            for i in 0..p.len() { for q in [p.x[i], p.y[i], p.z[i], p.u[i], p.v[i], p.w[i]] { b.extend((q as f64).to_le_bytes()); } }
            for q in more { b.extend(q.to_le_bytes()); }
            std::fs::write(file, b).unwrap();
        }
        fn load(file: &str) -> State {
            let b = std::fs::read(file).unwrap_or_else(|e| panic!("{file}: {e}"));
            let q: Vec<f64> = b.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect();
            let mut p = Patch { size: q[1] as F, ..Default::default() };
            for r in q[4..4 + 6 * q[0] as usize].chunks_exact(6) {
                p.x.push(r[0] as F); p.y.push(r[1] as F); p.z.push(r[2] as F);
                p.u.push(r[3] as F); p.v.push(r[4] as F); p.w.push(r[5] as F);
            }
            State { p, slid: q[2], tau: q[3] }
        }

        /// The furrow as it is a set time after the boulder has passed, piece by piece.
        struct Cut { lag: f64, next: usize, count: Vec<f64>, length: f64 }
        const HALF: usize = 60; // the cut reaches this far to both sides, in radii

        struct Sim {
            p: Patch, b: Boulder, grid: Grid, count: Vec<u32>, rng: Rng,
            slid: f64, t: f64, step: u64, moves: u64,
            rule: Setup, sweep: bool, gm: f64, none: bool,
            top: Vec<f32>, hit: Vec<bool>, up: Vec<bool>, // by place in memory; `up`: was above the plane when first over 20 radii from it
            free: P3, // the boulder's position without edges
            hits: u64, hit_first: u64, given: P3, heat: [f64; 2], gained: f64, energy: bool,
            path: f64, way: f64, // how far it has gone, and how far through the ring, which slides along
            marks: Vec<[f64; 4]>, // time, x, y, length of path so far
            cuts: Vec<Cut>, lane: [f64; 2], deepest: f64,
        }

        impl Sim {
            fn new(s: &State, t: &Throw) -> Sim {
                let mut p = s.p.clone();
                let l = p.size as f64;
                let mut rng = Rng(t.seed.wrapping_mul(0x5851F42D4C957F2D) ^ 77);
                // Another place in the same patch for every seed. A shift in x changes no speed relative to the shear.
                let (sx, sy) = if t.seed == 1 { (0.0, 0.0) } else { (rng.unit() * l, rng.unit() * l) };
                let shift = s.slid.rem_euclid(l);
                for i in 0..p.len() {
                    let (x, y) = (p.x[i] as f64 + sx, p.y[i] as f64 + sy);
                    let k = (x / l).round_ties_even();
                    let y = y + k * shift;
                    p.x[i] = (x - k * l) as F;
                    p.y[i] = (y - l * (y / l).round_ties_even()) as F;
                }
                p.shift = shift as F;
                let (h, d) = (t.heading.to_radians(), t.dive.to_radians());
                let r = t.radius;
                let u = [t.speed * d.cos() * h.cos(), t.speed * d.cos() * h.sin(), -t.speed * d.sin()];
                let mut x = [0.0; 3];
                if t.dive > 0.0 {
                    // Just above the ring. A straight line from there meets the plane at x = y = 0.
                    let high = p.z.iter().fold(0.0f64, |a, z| a.max(z.abs() as f64));
                    x[2] = r + 1.0 + high.min(8.0);
                    let back = x[2] / d.tan();
                    (x[0], x[1]) = (-back * h.cos(), -back * h.sin());
                }
                let b = Boulder { x, u, r, m: t.density * r.powi(3) };
                if !t.none {
                    // Nothing may be where the boulder starts. That is a hole in the ring if it starts inside, and with
                    // gravity a stray or two above it.
                    let keep: Vec<bool> = (0..p.len()).map(|i| {
                        let (dx, dy) = image(p.x[i] - x[0] as F, p.y[i] - x[1] as F, p.size, p.shift);
                        (dx * dx + dy * dy + (p.z[i] - x[2] as F).powi(2)) as f64 >= (r + 1.0).powi(2)
                    }).collect();
                    for q in [&mut p.x, &mut p.y, &mut p.z, &mut p.u, &mut p.v, &mut p.w] {
                        let mut k = keep.iter();
                        q.retain(|_| *k.next().unwrap());
                    }
                }
                let n = p.len();
                let lags = [0.01, 0.03, 0.1, 0.25, 0.5, 1.0, 2.0].map(|o| o * TAU);
                Sim { b, grid: Grid::default(), count: vec![], rng, slid: s.slid, t: 0.0, step: 0, moves: 0,
                    rule: Setup { eps: t.eps, push: t.push, ..Default::default() }, sweep: t.sweep, gm: 12.0 * t.hill.powi(3), none: t.none,
                    top: vec![0.0; n], hit: vec![false; n], up: vec![false; n], free: x, hits: 0, hit_first: 0, given: [0.0; 3], heat: [0.0; 2], gained: 0.0, energy: t.energy,
                    path: 0.0, way: 0.0, marks: vec![[0.0, x[0], x[1], 0.0]],
                    cuts: lags.iter().map(|&lag| Cut { lag, next: 1, count: vec![0.0; 2 * HALF], length: 0.0 }).collect(),
                    lane: [2.0 * r, 2.0 * r + t.lane], deepest: 0.0, p }
            }

            fn slide(&self, t: f64) -> f64 { self.slid + 1.5 * self.p.size as f64 * t }

            /// Everything goes along its orbit for `dt`. With `sweep`, a particle whose path touches the boulder bounces
            /// off it there and then, and goes the rest of the way at its new speed. The boulder gets the opposite push.
            fn travel(&mut self, dt: f64) {
                let l = self.p.size;
                let (s0, s1) = (self.slide(self.t), self.slide(self.t + dt));
                // The same number of whole patches off both, so that the difference stays right.
                let whole = (s0 / l as f64).floor() * l as f64;
                let (from, to) = ((s0 - whole) as F, (s1 - whole) as F);
                let wrap = s1.rem_euclid(l as f64) as F;
                let (b1, ub) = orbit(self.b.x, self.b.u, dt);
                let f = |q: P3| q.map(|a| a as F);
                let (b0, b1f, ubf) = (f(self.b.x), f(b1), f(ub));
                let a = (self.b.r + 1.0) as F;
                let mu = (self.b.m / (self.b.m + 1.0)) as F;
                let (eps, push) = (self.rule.eps as F, self.rule.push as F);
                let (s, c1, dtf) = (dt.sin() as F, (2.0 * (0.5 * dt).sin().powi(2)) as F, dt as F);
                let (mut back, mut moved, mut heat) = ([0.0f64; 3], [0.0f64; 3], 0.0f64);
                let p = &mut self.p;
                for i in 0..p.x.len() {
                    let (x, y, z, u, v, w) = (p.x[i], p.y[i], p.z[i], p.u[i], p.v[i], p.w[i]);
                    let centre = x + 2.0 * v;
                    let mut q = [x + 2.0 * v * c1 + u * s, y - 1.5 * centre * dtf + 4.0 * v * s - 2.0 * u * c1, z - z * c1 + w * s];
                    let mut e = [u - u * c1 + 2.0 * v * s, v - v * c1 - 0.5 * u * s, w - w * c1 - z * s];
                    if !self.none {
                        // The boulder's image nearest to where the particle starts, followed to the end.
                        let k = ((x - b0[0]) / l).round_ties_even();
                        let mut d0 = [x - b0[0] - k * l, y - b0[1] + k * from, z - b0[2]];
                        let m = l * (d0[1] / l).round_ties_even();
                        d0[1] -= m;
                        let d1 = [q[0] - b1f[0] - k * l, q[1] - b1f[1] + k * to - m, q[2] - b1f[2]];
                        let go = [d1[0] - d0[0], d1[1] - d0[1], d1[2] - d0[2]];
                        let dot = |a: [F; 3], b: [F; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                        // When it touches, as a part of the move, and the separation then.
                        let touch = if self.sweep {
                            let (aa, bb, cc) = (dot(go, go), dot(d0, go), dot(d0, d0) - a * a);
                            let disc = bb * bb - aa * cc;
                            if cc <= 0.0 { Some(0.0) }
                            else if bb >= 0.0 || disc <= 0.0 { None }
                            else { let part = cc / (disc.sqrt() - bb); (part <= 1.0).then_some(part) }
                        } else { (dot(d1, d1) < a * a).then_some(1.0) };
                        if let Some(part) = touch {
                            let d = [d0[0] + part * go[0], d0[1] + part * go[1], d0[2] + part * go[2]];
                            let r = dot(d, d).sqrt();
                            let n = d.map(|a| a / r);
                            let open = dot([e[0] - ubf[0], e[1] - ubf[1] - 1.5 * d[0], e[2] - ubf[2]], n);
                            self.deepest = self.deepest.max((a - r) as f64);
                            if open < 0.0 {
                                let apart = (eps * -open).max(push * (a - r).max(0.0));
                                let j = mu * (apart - open);
                                let left = (1.0 - part) * dtf;
                                for c in 0..3 {
                                    e[c] += j * n[c];
                                    q[c] += j * n[c] * left;
                                    back[c] += (j * n[c]) as f64;
                                    moved[c] += (j * n[c] * left) as f64;
                                }
                                heat += (0.5 * mu * (open * open - apart * apart)) as f64;
                                self.hits += 1;
                                self.hit_first += !self.hit[i] as u64;
                                self.hit[i] = true;
                            }
                        }
                    }
                    let k = (q[0] / l).round_ties_even();
                    q[0] -= k * l;
                    q[1] += k * wrap;
                    q[1] -= l * (q[1] / l).round_ties_even();
                    (p.x[i], p.y[i], p.z[i], p.u[i], p.v[i], p.w[i]) = (q[0], q[1], q[2], e[0], e[1], e[2]);
                    if q[2].abs() > 20.0 && self.top[i] <= 20.0 { self.up[i] = q[2] > 0.0; }
                    self.top[i] = self.top[i].max(q[2].abs() as f32);
                }
                p.shift = wrap;
                self.t += dt;
                self.moves += 1;
                self.heat[0] += heat;
                if self.none { return; }
                let (mut far, _) = orbit(self.free, self.b.u, dt);
                for c in 0..3 { far[c] -= moved[c] / self.b.m; }
                self.path += (far[0] - self.free[0]).hypot(far[1] - self.free[1]);
                self.way += self.rel() * dt;
                self.free = far;
                let l = l as f64;
                let mut x = b1;
                for c in 0..3 {
                    x[c] -= moved[c] / self.b.m;
                    self.b.u[c] = ub[c] - back[c] / self.b.m;
                    self.given[c] += back[c];
                }
                let k = (x[0] / l).round_ties_even();
                x[0] -= k * l;
                x[1] += k * s1.rem_euclid(l);
                x[1] -= l * (x[1] / l).round_ties_even();
                self.b.x = x;
                if self.path - self.marks.last().unwrap()[3] >= 1.0 { self.marks.push([self.t, far[0], far[1], self.path]); }
            }

            fn contacts(&mut self, dt: f64) {
                let before = if self.energy { self.kinetic() } else { 0.0 };
                self.p.pairs(&mut self.grid);
                collide(&mut self.p, &mut self.grid, &self.rule, dt, &mut self.count, &mut self.rng);
                if self.energy {
                    let lost = before - self.kinetic();
                    self.heat[1] += lost;
                    self.gained -= lost.min(0.0);
                }
            }

            /// The boulder and every particle pull on each other, at their nearest images.
            fn tug(&mut self, dt: f64) {
                let (l, shift) = (self.p.size, self.p.shift);
                let b = self.b.x.map(|a| a as F);
                let a2 = ((self.b.r + 1.0) * (self.b.r + 1.0)) as F;
                let kick = (self.gm * dt) as F;
                let heavy = kick * self.b.m as F;
                let mut sum = [0.0f64; 3];
                for i in 0..self.p.len() {
                    let (dx, dy) = image(self.p.x[i] - b[0], self.p.y[i] - b[1], l, shift);
                    let dz = self.p.z[i] - b[2];
                    let r2 = (dx * dx + dy * dy + dz * dz).max(a2);
                    let f = 1.0 / (r2 * r2.sqrt());
                    self.p.u[i] -= heavy * f * dx;
                    self.p.v[i] -= heavy * f * dy;
                    self.p.w[i] -= heavy * f * dz;
                    for (s, d) in sum.iter_mut().zip([dx, dy, dz]) { *s += (f * d) as f64; }
                }
                for c in 0..3 { self.b.u[c] += self.gm * dt * sum[c]; }
            }

            /// Speed relative to the ring where it is.
            fn rel(&self) -> f64 { self.b.u.iter().map(|a| a * a).sum::<f64>().sqrt() }

            /// One step: pull, `sub` times move and touch, pull.
            fn advance(&mut self, t: &Throw, threads: usize) {
                let dt = TAU / t.steps as f64;
                if self.gm > 0.0 && self.step == 0 { pull(&mut self.p, self.gm, 0.5 * dt, threads); }
                let far = t.rest && self.b.x[2].abs() - self.b.u[2].abs() * dt > self.b.r + 10.0;
                let sub = if t.reach > 0.0 && !self.none && !far { (self.rel() * dt / t.reach).ceil().max(1.0) as usize } else { t.sub };
                let d = dt / sub as f64;
                for _ in 0..sub {
                    if self.gm > 0.0 && !self.none { self.tug(0.5 * d); }
                    self.travel(d);
                    self.contacts(d);
                    if self.gm > 0.0 && !self.none { self.tug(0.5 * d); }
                }
                self.step += 1;
                self.t = self.step as f64 * dt;
                // A whole kick here is the second half of this step's and the first of the next.
                if self.gm > 0.0 { pull(&mut self.p, self.gm, dt, threads); }
                self.measure();
                if self.moves % 64 < sub as u64 { self.sort(); }
            }

            /// Particles by cell in memory: the pair search is faster then.
            fn sort(&mut self) {
                let (l, m) = (self.p.size, 64);
                let cell = |q: F| (((q / l + 0.5) * m as F) as usize).min(m - 1);
                let mut order: Vec<u32> = (0..self.p.len() as u32).collect();
                order.sort_by_key(|&i| cell(self.p.x[i as usize]) * m + cell(self.p.y[i as usize]));
                let p = &mut self.p;
                for q in [&mut p.x, &mut p.y, &mut p.z, &mut p.u, &mut p.v, &mut p.w] { *q = order.iter().map(|&i| q[i as usize]).collect(); }
                self.top = order.iter().map(|&i| self.top[i as usize]).collect();
                self.hit = order.iter().map(|&i| self.hit[i as usize]).collect();
                self.up = order.iter().map(|&i| self.up[i as usize]).collect();
            }

            /// Count the particles beside every piece of the path that was passed `lag` ago. The furrow is carried along
            /// with the shear: a piece at x slides back by 1.5 x per unit of time.
            fn measure(&mut self) {
                for c in 0..self.cuts.len() {
                    while self.cuts[c].next + 1 < self.marks.len() && self.marks[self.cuts[c].next][0] + self.cuts[c].lag <= self.t {
                        let j = self.cuts[c].next;
                        self.cuts[c].next += 1;
                        let [_, _, _, s] = self.marks[j];
                        if s < self.lane[0] || s > self.lane[1] { continue; }
                        let at = |j: usize| { let [t, x, y, _] = self.marks[j]; (x, y - 1.5 * x * (self.t - t)) };
                        let ((x0, y0), (x, y), (x1, y1)) = (at(j - 1), at(j), at(j + 1));
                        let long = (x1 - x0).hypot(y1 - y0);
                        let (tx, ty, half) = (((x1 - x0) / long) as F, ((y1 - y0) / long) as F, (0.25 * long) as F);
                        let (l, shift) = (self.p.size, self.p.shift);
                        let k = (x / l as f64).round();
                        let (x, y) = ((x - k * l as f64) as F, (y + k * self.slide(self.t)).rem_euclid(l as f64) as F);
                        let cut = &mut self.cuts[c];
                        for i in 0..self.p.x.len() {
                            let (dx, dy) = image(self.p.x[i] - x, self.p.y[i] - y, l, shift);
                            if (dx * tx + dy * ty).abs() >= half { continue; }
                            let q = dy * tx - dx * ty + HALF as F;
                            if q >= 0.0 && q < 2.0 * HALF as F { cut.count[q as usize] += 1.0; }
                        }
                        cut.length += 2.0 * half as f64;
                    }
                }
            }

            fn kinetic(&self) -> f64 {
                (0..self.p.len()).map(|i| { let v = (self.p.v[i] - 1.5 * self.p.x[i]) as f64; 0.5 * ((self.p.u[i] as f64).powi(2) + v * v + (self.p.w[i] as f64).powi(2)) }).sum()
            }
            /// Of everything, in the frame that goes round with the patch. Orbits keep it, unless they cross an edge.
            fn total(&self) -> f64 {
                let pot = |x: f64, z: f64| 0.5 * z * z - 1.5 * x * x;
                let b = &self.b;
                let v = b.u[1] - 1.5 * b.x[0];
                self.kinetic() + (0..self.p.len()).map(|i| pot(self.p.x[i] as f64, self.p.z[i] as f64)).sum::<f64>()
                    + b.m * (0.5 * (b.u[0].powi(2) + v * v + b.u[2].powi(2)) + pot(b.x[0], b.x[2]))
            }
            /// Sums over everything of mass times u, v, w and height.
            fn sums(&self) -> [f64; 4] {
                let add = |q: &[F]| q.iter().map(|a| *a as f64).sum::<f64>();
                let b = &self.b;
                let m = if self.none { 0.0 } else { b.m };
                [add(&self.p.u) + m * b.u[0], add(&self.p.v) + m * b.u[1], add(&self.p.w) + m * b.u[2], add(&self.p.z) + m * b.x[2]]
            }
            /// The particles' motion all together, as the size of its loop, and their random speeds around it: c².
            fn stir(&self) -> (f64, f64) {
                let n = self.p.len();
                let mean = |q: &[F]| q.iter().map(|a| *a as f64).sum::<f64>() / n as f64;
                let (mu, mv, mw) = (mean(&self.p.u), mean(&self.p.v), mean(&self.p.w));
                let sum: f64 = (0..n).map(|i| (self.p.u[i] as f64 - mu).powi(2) + (self.p.v[i] as f64 - mv).powi(2) + (self.p.w[i] as f64 - mw).powi(2)).sum();
                (mu.hypot(2.0 * mv), sum / (3 * n) as f64)
            }
            fn above(&self, h: f32) -> usize { self.top.iter().filter(|q| **q > h).count() }
        }

        /// Width where the furrow is less than half as dense as the ring, and its density within half a boulder radius
        /// of the middle, as a share of the ring's.
        fn furrow(cut: &Cut, density: f64, radius: f64) -> (f64, f64) {
            if cut.length == 0.0 { return (f64::NAN, f64::NAN); }
            let full = cut.length * density;
            let part: Vec<f64> = cut.count.iter().map(|q| q / full).collect();
            let soft = |i: usize| (part[i - 1] + part[i] + part[i + 1]) / 3.0;
            let (mut lo, mut hi) = (HALF, HALF);
            while lo > 1 && soft(lo - 1) < 0.5 { lo -= 1; }
            while hi < 2 * HALF - 1 && soft(hi) < 0.5 { hi += 1; }
            let r = (0.5 * radius).ceil() as usize;
            ((hi - lo) as f64, part[HALF - r..HALF + r].iter().sum::<f64>() / (2 * r) as f64)
        }

        fn run(s: &State, t: &Throw, mut each: impl FnMut(&Sim)) -> (Sim, String) {
            let clock = std::time::Instant::now();
            let mut a = Sim::new(s, t);
            let (first, speed) = (a.b, a.rel());
            let start = a.sums();
            let n = a.p.len();
            let mut line = String::new();
            let steps = (t.orbits * t.steps as f64).round() as usize;
            let (mut most, mut most_at, mut shot) = (0, 0.0, 0);
            // When the speed relative to the ring has fallen to 1/e of the first. An orbit turns u into v and back, so
            // the size of its loop counts, not the speed.
            let size = |b: &Boulder| (b.u[0].powi(2) + 4.0 * b.u[1].powi(2) + b.u[2].powi(2) + b.x[2].powi(2)).sqrt();
            let whole = size(&first);
            let mut stopped = f64::NAN;
            let mut calm = Vec::new(); // c² after every orbit
            for k in 1..=steps {
                a.advance(t, t.threads);
                if k % t.steps == 0 { calm.push(a.stir().1); }
                if stopped.is_nan() && size(&a.b) < whole / std::f64::consts::E { stopped = a.way; }
                let up = a.p.z.iter().filter(|z| z.abs() > 20.0).count();
                if up > most { (most, most_at) = (up, a.t / TAU); }
                while shot < t.shots.len() && a.t / TAU >= t.shots[shot] - 1e-9 {
                    let b = &a.b;
                    save(&format!("{}-{}.bin", t.out, t.shots[shot]), &a.p, a.slide(a.t).rem_euclid(a.p.size as f64), s.tau, &[b.x[0], b.x[1], b.x[2], b.u[0], b.u[1], b.u[2], b.r, a.free[0], a.free[1]]);
                    shot += 1;
                }
                each(&a);
                if a.path >= t.stop { break; }
            }
            let steps = a.step as f64;
            // All together must have moved as one particle does.
            let mass = n as f64 + if t.none { 0.0 } else { a.b.m };
            let (_, u) = orbit([0.0, 0.0, start[3] / mass], [start[0] / mass, start[1] / mass, start[2] / mass], steps * TAU / t.steps as f64);
            let end = a.sums();
            let off = (0..3).map(|c| (end[c] / mass - u[c]).powi(2)).sum::<f64>().sqrt() * mass;
            write!(line, "radius={} speed={} dive={} heading={} tau={} hill={} eps={} n={n} seed={} steps={} sub={} reach={} rest={} sweep={}", t.radius, t.speed, t.dive, t.heading, s.tau, t.hill, t.eps, t.seed, t.steps, t.sub, t.reach, t.rest as u8, t.sweep as u8).unwrap();
            let given = a.given.iter().map(|q| q * q).sum::<f64>().sqrt() / (first.m * speed);
            write!(line, " | hits={} touched={} given={given:.4} above10={} above20={} above50={} above100={} up20={} highest={:.1} most={most} at={most_at:.3}", a.hits, a.hit_first, a.above(10.0), a.above(20.0), a.above(50.0), a.above(100.0), a.up.iter().filter(|u| **u).count(), a.top.iter().fold(0.0, |a: f32, b| a.max(*b))).unwrap();
            // How high each one would rise from where it is now if nothing more hit it.
            let rise = |h: f64| (0..a.p.len()).filter(|&i| (a.p.z[i] as f64).hypot(a.p.w[i] as f64) > h).count();
            write!(line, " rise10={} rise20={} rise50={} rise100={}", rise(10.0), rise(20.0), rise(50.0), rise(100.0)).unwrap();
            let (sway, c2) = a.stir();
            write!(line, " sway={sway:.2} c2={c2:.2}").unwrap();
            if calm.len() > 1 { write!(line, " each={}", calm.iter().map(|q| format!("{q:.1}")).collect::<Vec<_>>().join(",")).unwrap(); }
            write!(line, " | orbits={:.3} path={:.0} way={:.0} loop={:.3} stopped={stopped:.0} at {:.1} {:.1} {:.1} z={:.1}", a.t / TAU, a.path, a.way, size(&a.b) / whole, a.b.u[0], a.b.u[1], a.b.u[2], a.b.x[2]).unwrap();
            for c in &a.cuts {
                let (width, inside) = furrow(c, s.tau / PI, t.radius);
                if !width.is_nan() { write!(line, " | cut{}={width:.0}/{inside:.2}", (c.lag / TAU * 100.0).round() / 100.0).unwrap(); }
            }
            let took = first.m * speed;
            write!(line, " | momentum off={:.1e} of {took:.1e}, deepest={:.2}", off, a.deepest).unwrap();
            if t.energy { write!(line, " | heat boulder={:.4e} particles={:.4e} gained={:.2e} of {:.4e}", a.heat[0], a.heat[1], a.gained, 0.5 * first.m * speed * speed).unwrap(); }
            write!(line, " | moves={} seconds={:.1}", a.moves, clock.elapsed().as_secs_f64()).unwrap();
            (a, line)
        }

        /// Settle a patch: `tau`, `size`, `hill`, `orbits`, `seed`, `threads`, `eps`, `push` as in ring-patch.rs, and the
        /// same start and steps as its `simulate`.
        fn patch(file: &str, args: &[String]) {
            let s = super::parse(args);
            let clock = std::time::Instant::now();
            let n = (s.tau * s.size * s.size / PI).round() as usize;
            let gm = 12.0 * s.hill.powi(3);
            let speed = if s.hill > 0.0 { 2.0 * 3.36 * gm * s.tau / PI } else { 2.0 };
            let mut rng = Rng(s.seed.wrapping_mul(0x5851F42D4C957F2D));
            let mut p = Patch::new(n, s.size, speed, speed.max(1.0), &mut rng);
            let (mut g, mut count, dt) = (Grid::default(), Vec::new(), TAU / s.steps as f64);
            let place = |t: f64| (1.5 * s.size * t).rem_euclid(s.size) as F;
            let steps = (s.orbits * s.steps as f64).round() as usize;
            let mut heat = Vec::new();
            for step in 1..=steps {
                if s.hill > 0.0 {
                    p.shift = place((step as f64 - 0.5) * dt);
                    p.drift(0.5 * dt);
                    pull(&mut p, gm, dt, s.threads);
                }
                p.shift = place(step as f64 * dt);
                p.drift(if s.hill > 0.0 { 0.5 * dt } else { dt });
                p.pairs(&mut g);
                collide(&mut p, &mut g, &s, dt, &mut count, &mut rng);
                if step % s.steps == 0 {
                    let c = |a: &[F]| { let m = a.iter().map(|q| *q as f64).sum::<f64>() / n as f64; a.iter().map(|q| (*q as f64 - m).powi(2)).sum::<f64>() / n as f64 };
                    heat.push((c(&p.u) + c(&p.v) + c(&p.w)) / 3.0);
                }
            }
            save(file, &p, (1.5 * s.size * steps as f64 * dt).rem_euclid(s.size), s.tau, &[]);
            let last: Vec<String> = heat.iter().rev().take(6).rev().map(|q| format!("{q:.2}")).collect();
            println!("{file}: tau={} size={} n={n} hill={} steps={} orbits={} push={} c2 of the last orbits: {} top={:.1} seconds={:.0}", s.tau, s.size, s.hill, s.steps, s.orbits, s.push,
                last.join(" "), p.z.iter().fold(0.0 as F, |a, z| a.max(z.abs())), clock.elapsed().as_secs_f64());
        }

        fn many(jobs: &str, threads: usize) {
            let text = std::fs::read_to_string(jobs).unwrap();
            let jobs: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).collect();
            let next = std::sync::atomic::AtomicUsize::new(0);
            std::thread::scope(|sc| {
                for _ in 0..threads {
                    sc.spawn(|| loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(job) = jobs.get(k) else { break };
                        let q: Vec<&str> = job.split_whitespace().collect();
                        println!("{}", run(&load(q[0]), &parse(&q[1..]), |_| {}).1);
                    });
                }
            });
        }

        fn test() {
            let tiny = if size_of::<F>() == 8 { 1e-10 } else { 3e-4 };
            let mut rng = Rng(5);
            let alone = |x: P3, u: P3| Patch { x: vec![x[0] as F], y: vec![x[1] as F], z: vec![x[2] as F], u: vec![u[0] as F], v: vec![u[1] as F], w: vec![u[2] as F], size: 1000.0, shift: 0.0 };
            // One particle at a time against a boulder so fast that orbits do not matter: does it bounce as a ball off a
            // ball, however long the steps are?
            for (sweep, steps) in [(true, [0.1, 1.0, 7.0, 30.0]), (false, [0.01, 0.1, 1.0, 7.0])] {
                for long in steps {
                    let (mut worst, mut missed, tries) = (0.0f64, 0, 4000);
                    for _ in 0..tries {
                        let speed = 1e9;
                        let r = 2.0 + 18.0 * rng.unit();
                        // A random direction, and a random line in it that meets the boulder.
                        let turn = |a: P3| { let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt(); a.map(|q| q / n) };
                        let g = turn([rng.normal(), rng.normal(), rng.normal()]);
                        let side = turn([rng.normal(), rng.normal(), rng.normal()]);
                        let along = side[0] * g[0] + side[1] * g[1] + side[2] * g[2];
                        let side = turn(std::array::from_fn(|c| side[c] - along * g[c]));
                        let b = (r + 1.0) * rng.unit().sqrt() * 0.99;
                        let ahead = 40.0 + 40.0 * rng.unit();
                        let state = State { p: alone(std::array::from_fn(|c| b * side[c] - ahead * g[c]), std::array::from_fn(|c| 0.25 * speed * g[c])), slid: 0.0, tau: 0.1 };
                        let mut a = Sim::new(&State { p: alone([400.0, 400.0, 0.0], [0.0; 3]), slid: 0.0, tau: 0.1 }, &Throw { radius: r, sweep, ..Default::default() });
                        a.p = state.p;
                        a.b.u = std::array::from_fn(|c| -0.75 * speed * g[c]);
                        for _ in 0..(200.0 / long) as usize { a.travel(long / speed); }
                        if a.hits == 0 { missed += 1; continue; }
                        // Where they touch, the part of the speed along the line of centres turns round and halves.
                        let deep = ((r + 1.0).powi(2) - b * b).sqrt();
                        let n: P3 = std::array::from_fn(|c| (b * side[c] - deep * g[c]) / (r + 1.0));
                        let gn = -speed * deep / (r + 1.0);
                        let j = a.b.m / (a.b.m + 1.0) * 1.5 * -gn;
                        let got = [a.p.u[0], a.p.v[0], a.p.w[0]];
                        for c in 0..3 { worst = worst.max(((got[c] as f64) - 0.25 * speed * g[c] - j * n[c]).abs() / speed); }
                    }
                    println!("{} {long} radii a move: {missed} of {tries} missed, largest error in a speed {:.1e} of the hit's", if sweep { "whole path," } else { "end only,  " }, worst);
                    if sweep { assert!(missed == 0 && worst < if size_of::<F>() == 8 { 1e-3 } else { 2e-2 }); }
                }
            }
            // The faster sum of all pulls is that of ring-patch.rs.
            let mut p = Patch::new(1003, 90.0, 0.0, 2.0, &mut rng);
            p.shift = 31.0;
            let mut q = p.clone();
            p.gravity(3.0, 1.0, 2);
            pull(&mut q, 3.0, 1.0, 3);
            let gap = (0..p.len()).map(|i| (p.u[i] - q.u[i]).abs().max((p.v[i] - q.v[i]).abs()).max((p.w[i] - q.w[i]).abs()) as f64).fold(0.0, f64::max);
            let own = p.u.iter().fold(0.0 as F, |a, u| a.max(u.abs())) as f64;
            println!("gravity against ring-patch.rs: largest difference {gap:.1e}, the largest pull is {own:.2}");
            assert!(gap < 1e-5 * own);
            // A small patch: momentum, and the same throw anywhere in the patch, across the sliding edges too.
            let size = 80.0;
            let setup = Setup { tau: 0.5, size, steps: 500, settle: 4.0, orbits: 1.0, push: 10.0, ..Default::default() };
            let mut last = Patch::default();
            simulate(&setup, |_, p| last = p.clone());
            let s = State { p: last, slid: (1.5 * size * 5.0 * TAU).rem_euclid(size), tau: 0.5 };
            for hill in [0.0, 0.81] {
                let t = Throw { radius: 5.0, speed: 60.0, orbits: 0.1, hill, dive: 30.0, sub: 4, ..Default::default() };
                let (a, line) = run(&s, &t, |_| {});
                let start = a.b.m * 60.0;
                let mass = a.p.len() as f64 + a.b.m;
                println!("a throw with Hill ratio {hill}: {} hits, given {:.0} of {start:.0}\n  {line}", a.hits, a.given.iter().map(|q| q * q).sum::<f64>().sqrt());
                assert!(a.hits > 20 && line.contains("momentum off"));
                let off: f64 = line.split("off=").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
                assert!(off < tiny * mass * 60.0, "momentum {off}");
            }
            let mut ends = Vec::new();
            for (dx, dy) in [(0.0, 0.0), (37.0, 11.0), (-23.0, 39.0)] {
                let t = Throw { radius: 5.0, speed: 60.0, orbits: 0.06, dive: 30.0, sub: 4, ..Default::default() };
                let mut a = Sim::new(&s, &t);
                let shift = a.p.shift as f64;
                let put = |x: f64, y: f64| { let k = (x / size).round(); let y = y + k * shift; (x - k * size, y - size * (y / size).round()) };
                for i in 0..a.p.len() { let (x, y) = put(a.p.x[i] as f64 + dx, a.p.y[i] as f64 + dy); (a.p.x[i], a.p.y[i]) = (x as F, y as F); }
                (a.b.x[0], a.b.x[1]) = put(a.b.x[0] + dx, a.b.x[1] + dy);
                for _ in 0..30 { a.advance(&t, 1); }
                ends.push((a.hits, a.b.u, a.above(5.0)));
            }
            println!("the same throw in three places: {:?}", ends);
            for e in &ends[1..] {
                if size_of::<F>() == 8 { assert!(e.0 == ends[0].0 && (0..3).all(|c| (e.1[c] - ends[0].1[c]).abs() < 1e-6)); }
            }
            // Energy, far from any edge: with fully elastic balls it stays, and nothing but contacts takes it.
            for (eps, push) in [(1.0, 0.0), (0.5, 0.0), (0.5, 10.0)] {
                for sub in [1, 4, 16, 64] {
                    let t = Throw { radius: 5.0, speed: 60.0, orbits: 0.06, dive: 30.0, sub, eps, push, energy: true, ..Default::default() };
                    let mut a = Sim::new(&s, &t);
                    (a.p.size, a.p.shift, a.slid) = (600.0, 0.0, 0.0);
                    let e = a.total();
                    let own = 0.5 * a.b.m * 3600.0;
                    for _ in 0..30 { a.advance(&t, 1); }
                    println!("bounciness {eps}, push {push}, {sub} moves a step: {} hits, energy {:+.3}% of the boulder's, contacts took {:.3}%, particle contacts added {:.3}%",
                        a.hits, 100.0 * (a.total() - e) / own, 100.0 * (a.heat[0] + a.heat[1]) / own, 100.0 * a.gained / own);
                }
            }
        }

        // For the version on the graphics card (crates/cosmos-gpu/src/boulder.rs): its tests include this file.

        /// Places and speeds of particles.
        pub type All = (Vec<[f64; 3]>, Vec<[f64; 3]>);
        /// The boulder's place, speed and radius.
        pub type Ball = (P3, P3, f64);

        fn read(p: &Patch) -> All {
            let f = |a: F| a as f64;
            ((0..p.len()).map(|i| [f(p.x[i]), f(p.y[i]), f(p.z[i])]).collect(), (0..p.len()).map(|i| [f(p.u[i]), f(p.v[i]), f(p.w[i])]).collect())
        }
        fn fill(p: &mut Patch, pos: &[[f32; 3]], vel: &[[f32; 3]]) {
            let f = |all: &[[f32; 3]], k: usize| all.iter().map(|a| a[k] as F).collect::<Vec<F>>();
            (p.x, p.y, p.z) = (f(pos, 0), f(pos, 1), f(pos, 2));
            (p.u, p.v, p.w) = (f(vel, 0), f(vel, 1), f(vel, 2));
        }

        /// One move of `dt` without contacts between particles: half of the boulder's pull, the motion with its hits, the
        /// other half. Also returns who was hit, and the momentum they got.
        pub fn one_move(pos: &[[f32; 3]], vel: &[[f32; 3]], size: f64, slid: f64, b: Ball, rule: [f64; 3], dt: f64) -> (All, Ball, Vec<bool>, P3) {
            let [eps, push, hill] = rule;
            let mut p = Patch { size: size as F, ..Default::default() };
            fill(&mut p, pos, vel);
            let state = State { p, slid, tau: 0.0 };
            // Without a boulder at first, so that no hole is cut for it.
            let mut a = Sim::new(&state, &Throw { eps, push, hill, none: true, ..Default::default() });
            a.none = false;
            a.b = Boulder { x: b.0, u: b.1, r: b.2, m: b.2.powi(3) };
            a.tug(0.5 * dt);
            a.travel(dt);
            a.tug(0.5 * dt);
            (read(&a.p), (a.b.x, a.b.u, a.b.r), a.hit, a.given)
        }

        /// A throw whose steps are done elsewhere, measured as `run` does.
        pub struct Judge { a: Sim, first: f64, tau: f64, radius: f64 }

        impl Judge {
            /// The patch in `file` and the throw in `args`, as `boulder throw` takes them.
            pub fn new(file: &str, args: &str) -> Judge {
                let known = |a: &&str| !["mesh=", "made=", "more="].iter().any(|k| a.starts_with(k));
                let (s, t) = (load(file), parse(&args.split_whitespace().filter(known).collect::<Vec<_>>()));
                let a = Sim::new(&s, &t);
                let first = Self::size(&a.b);
                Judge { a, first, tau: s.tau, radius: t.radius }
            }
            fn size(b: &Boulder) -> f64 { (b.u[0].powi(2) + 4.0 * b.u[1].powi(2) + b.u[2].powi(2) + b.x[2].powi(2)).sqrt() }
            pub fn particles(&self) -> All { read(&self.a.p) }
            pub fn ball(&self) -> Ball { (self.a.b.x, self.a.b.u, self.a.b.r) }
            pub fn side(&self) -> f64 { self.a.p.size as f64 }
            pub fn path(&self) -> f64 { self.a.path }

            /// The particles in the order of `particles`, and the boulder, `dt` later. `slid` is the slide of the edges then.
            pub fn stepped(&mut self, pos: &[[f32; 3]], vel: &[[f32; 3]], ball: Ball, slid: f64, dt: f64) {
                let a = &mut self.a;
                let l = a.p.size as f64;
                fill(&mut a.p, pos, vel);
                a.p.shift = slid as F;
                // The way it went, edges taken out.
                let k = ((ball.0[0] - a.b.x[0]) / l).round();
                let x = ball.0[0] - k * l;
                let y = ball.0[1] + k * slid;
                let guess = a.b.x[1] + dt * (0.5 * (a.b.u[1] + ball.1[1]) - 0.75 * (a.b.x[0] + x));
                let y = y - l * ((y - guess) / l).round();
                let (dx, dy) = (x - a.b.x[0], y - a.b.x[1]);
                a.path += dx.hypot(dy);
                a.way += a.rel() * dt;
                // `free` slides with the first patch, so a step across an edge must not add the slide of the new one.
                let across = ((a.free[0] - a.b.x[0]) / l).round() * l;
                a.free[0] += dx;
                a.free[1] += dy - 1.5 * across * dt;
                (a.b.x, a.b.u) = (ball.0, ball.1);
                a.t += dt;
                for i in 0..a.p.len() { a.top[i] = a.top[i].max(a.p.z[i].abs() as f32); }
                if a.path - a.marks.last().unwrap()[3] >= 1.0 { a.marks.push([a.t, a.free[0], a.free[1], a.path]); }
                a.measure();
            }

            /// Names and numbers: what is left of the loop, how many rise above 20 and 50 radii from where they are, how many
            /// were ever above 20, and the lane's width after 0.03, 0.1, 0.25 and 0.5 orbits.
            pub fn results(&self) -> Vec<(&'static str, f64)> {
                let a = &self.a;
                let rise = |h: f64| (0..a.p.len()).filter(|&i| (a.p.z[i] as f64).hypot(a.p.w[i] as f64) > h).count() as f64;
                let mut all = vec![("loop", Self::size(&a.b) / self.first), ("rise20", rise(20.0)), ("rise50", rise(50.0)), ("above20", a.above(20.0) as f64), ("way", a.way)];
                for (name, k) in [("lane0.03", 1), ("lane0.1", 2), ("lane0.25", 3), ("lane0.5", 4)] {
                    let width = furrow(&a.cuts[k], self.tau / PI, self.radius).0;
                    if !width.is_nan() { all.push((name, width)); }
                }
                all
            }
        }

        pub fn main() {
            let args: Vec<String> = std::env::args().skip(1).collect();
            match args.first().map(String::as_str) {
                Some("test") => test(),
                Some("patch") => patch(&args[1], &args[2..]),
                Some("throw") => { let q: Vec<&str> = args[2..].iter().map(String::as_str).collect(); println!("{}", run(&load(&args[1]), &parse(&q), |_| {}).1); }
                Some("many") => many(&args[1], args[2].parse().unwrap()),
                _ => eprintln!("test | patch FILE key=value ... | throw FILE key=value ... | many JOBS THREADS"),
            }
        }
    }
}

fn main() {
    ring::boulder::main();
}
