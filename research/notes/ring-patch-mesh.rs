// Exploratory: mesh gravity for the ring patch, on the CPU. Test model for docs/RING-PATCH-MESH.md, not engine
// code. One file, no dependencies:
//   rustc -O -C target-cpu=native --edition 2024 research/notes/ring-patch-mesh.rs -o DIR/mesh
//   (add --cfg single for f32)
//   DIR/mesh test                        self-checks
//   DIR/mesh state FILE key=value ...    run a patch and write its last state
//   DIR/mesh force FILE key=value ...    every particle's force: mesh, direct sum and exact periodic sum
//                                        (tile=8 lays the patch out 8 x 8 times: a test at a million particles)
//   DIR/mesh wakes PREFIX key=value ...  one run with self-gravity, pair counts in the format of ring-patch.py
//
// Units: particle radius 1, orbital frequency 1, particle mass 1. x points away from the planet, y along the
// orbit. `v` is the y velocity relative to the shear.
//
// Copied from ring-patch.rs so that both are the same model: Rng, image, the start, drift, the pair search (as
// Cells::near), the all-at-once contacts, direct-sum gravity, the statistics and the pair counts.
//
// The mesh: 1/r = erfc(a r)/r + erf(a r)/r. The first part is summed over pairs closer than `cut`. The second is
// smooth: particles are spread on a mesh that is sheared with the patch, so that it is periodic, transformed in x
// and y, multiplied by the exact kernel between layers in z, and transformed back.
use std::f64::consts::{PI, TAU};
use std::fmt::Write as _;

#[cfg(not(single))]
type F = f64;
#[cfg(single)]
type F = f32;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn unit(&mut self) -> f64 { (self.next() >> 11) as f64 / (1u64 << 53) as f64 }
    fn normal(&mut self) -> f64 { (-2.0 * (1.0 - self.unit()).ln()).sqrt() * (TAU * self.unit()).cos() }
}

/// Shortest separation i - j, counting shear images.
#[inline(always)]
fn image(mut dx: F, mut dy: F, size: F, shift: F) -> (F, F) {
    let k = (dx / size).round_ties_even();
    dx -= k * size;
    dy += k * shift;
    dy -= size * (dy / size).round_ties_even();
    (dx, dy)
}

type V3 = [Vec<F>; 3];
fn zeros(n: usize) -> V3 { std::array::from_fn(|_| vec![0.0; n]) }

#[derive(Clone, Default)]
struct Patch { x: V3, u: V3, size: F, shift: F }

impl Patch {
    fn new(n: usize, size: f64, speed: f64, height: f64, rng: &mut Rng) -> Self {
        let mut p = Patch { size: size as F, ..Default::default() };
        for _ in 0..n {
            p.x[0].push(((rng.unit() - 0.5) * size) as F);
            p.x[1].push(((rng.unit() - 0.5) * size) as F);
            p.x[2].push((height * rng.normal()) as F);
            p.u[0].push((speed * rng.normal()) as F);
            p.u[1].push((0.5 * speed * rng.normal()) as F);
            p.u[2].push((speed * rng.normal()) as F);
        }
        p
    }
    fn len(&self) -> usize { self.x[0].len() }

    /// The exact orbit between collisions (Hill's equations), then wrap at the patch edges.
    fn drift(&mut self, dt: f64) {
        let (s, c1) = (dt.sin() as F, (2.0 * (0.5 * dt).sin().powi(2)) as F); // sin, 1 - cos
        let (dt, l) = (dt as F, self.size);
        for i in 0..self.len() {
            let (x, u, v) = (self.x[0][i], self.u[0][i], self.u[1][i]);
            let centre = x + 2.0 * v;
            let mut nx = x + 2.0 * v * c1 + u * s;
            let mut ny = self.x[1][i] - 1.5 * centre * dt + 4.0 * v * s - 2.0 * u * c1;
            self.u[0][i] = u - u * c1 + 2.0 * v * s;
            self.u[1][i] = v - v * c1 - 0.5 * u * s;
            let (z, w) = (self.x[2][i], self.u[2][i]);
            self.x[2][i] = z - z * c1 + w * s;
            self.u[2][i] = w - w * c1 - z * s;
            let k = (nx / l).round_ties_even();
            nx -= k * l;
            ny += k * self.shift;
            self.x[0][i] = nx;
            self.x[1][i] = ny - l * (ny / l).round_ties_even();
        }
    }

    /// Direct sum: every particle once, at its nearest image, in a square as wide as the patch.
    fn direct(&self, threads: usize) -> V3 {
        let n = self.len();
        let (l, shift) = (self.size, self.shift);
        let [x, y, z] = &self.x;
        let (x, y, z) = (&x[..], &y[..], &z[..]);
        rows(n, threads, move |i| {
            // Eight at a time, one operation after the other, so that the compiler uses vectors.
            const W: usize = 8;
            type V = [F; W];
            let (mut ax, mut ay, mut az): (V, V, V) = ([0.0; W], [0.0; W], [0.0; W]);
            let (xi, yi, zi) = (x[i], y[i], z[i]);
            for ((x, y), z) in x.chunks_exact(W).zip(y.chunks_exact(W)).zip(z.chunks_exact(W)) {
                let (mut dx, mut dy, mut dz, mut f): (V, V, V, V) = ([0.0; W], [0.0; W], [0.0; W], [0.0; W]);
                for q in 0..W { dx[q] = xi - x[q]; dy[q] = yi - y[q]; dz[q] = zi - z[q]; }
                for q in 0..W { (dx[q], dy[q]) = image(dx[q], dy[q], l, shift); }
                for q in 0..W { f[q] = (dx[q] * dx[q] + dy[q] * dy[q] + dz[q] * dz[q]).max(4.0); } // overlapping pairs pull as if just touching
                for q in 0..W { f[q] = 1.0 / (f[q] * f[q].sqrt()); }
                for q in 0..W { ax[q] -= f[q] * dx[q]; ay[q] -= f[q] * dy[q]; az[q] -= f[q] * dz[q]; }
            }
            for j in n / W * W..n {
                let (dx, dy) = image(xi - x[j], yi - y[j], l, shift);
                let dz = zi - z[j];
                let r2 = (dx * dx + dy * dy + dz * dz).max(4.0);
                let f = 1.0 / (r2 * r2.sqrt());
                ax[0] -= f * dx;
                ay[0] -= f * dy;
                az[0] -= f * dz;
            }
            [ax.iter().sum(), ay.iter().sum(), az.iter().sum()]
        })
    }

    /// The same endless ring as a patch `k` times as wide, copy after copy. Every copy of a particle has the same pull,
    /// so this checks sizes that the exact sum cannot reach.
    fn tiled(&self, k: usize) -> Patch {
        let (l, wide) = (self.size as f64, self.size as f64 * k as f64);
        let lean = self.shift as f64 / l - (self.shift as f64 / l).round();
        let mut p = Patch { size: wide as F, shift: (lean.rem_euclid(1.0) * wide) as F, ..Default::default() };
        let off = |i: usize| (i as f64 - 0.5 * (k - 1) as f64) * l;
        for q in 0..k * k {
            for i in 0..self.len() {
                let (x, y) = (self.x[0][i] as f64, self.x[1][i] as f64);
                let y = y + lean * x; // periodic in these coordinates
                let (x, y) = (x + off(q / k), y - l * (y / l).round() + off(q % k));
                let y = y - lean * x;
                p.x[0].push(x as F);
                p.x[1].push((y - wide * (y / wide).round()) as F);
                p.x[2].push(self.x[2][i]);
                for u in &mut p.u { u.push(0.0); }
            }
        }
        p
    }

    /// Direct sum leaves out the ring beyond its square. An even sheet there pulls every particle back towards the
    /// middle plane, by 8 sqrt(2) n / size^3 times its height. This adds that, `part` times: 1 completes direct sum,
    /// -1 gives a mesh the same gap.
    fn sheet(&self, f: &mut V3, part: f64) {
        let n = self.len() as f64;
        let mean = self.x[2].iter().map(|z| *z as f64).sum::<f64>() / n;
        let c = part * 8.0 * 2f64.sqrt() * n / (self.size as f64).powi(3);
        for (f, z) in f[2].iter_mut().zip(&self.x[2]) { *f -= (c * (*z as f64 - mean)) as F; }
    }

    /// The same patch repeated without end in x and y, exact to about 1e-6 (Ewald's sum for a slab, `e` sets the
    /// split and must not matter), for the `first` particles. Overlapping pairs keep the cap.
    fn periodic(&self, first: usize, threads: usize, e: f64) -> V3 {
        let (n, l, shift) = (self.len(), self.size as f64, self.shift as f64);
        let a = e / l;
        let most = (2.0 * a * 5.5 / (TAU / l)).ceil() as i32 + 1;
        let mut waves = Vec::new();
        for my in 0..=most {
            for mx in -2 * most..=2 * most {
                if my == 0 && mx <= 0 { continue; } // the other half is the mirror image
                let (kx, ky) = (TAU / l * (mx as f64 + my as f64 * shift / l), TAU / l * my as f64);
                let k = kx.hypot(ky);
                if k < 11.0 * a { waves.push((kx, ky, k)); }
            }
        }
        let area = l * l;
        // The waves' heights, tabulated: straight lines between points 0.02 apart are good to 1e-7.
        let high = 2.0 * self.x[2].iter().fold(0.0, |a: f64, z| a.max(z.abs() as f64));
        let far: Vec<Vec<(f64, f64)>> = waves.iter().map(|w| (0..(high * 50.0) as usize + 2).map(|q| far(w.2, q as f64 * 0.02 + 1e-300, a)).collect()).collect();
        rows(first.min(n), threads, |i| {
            let mut f = [0.0f64; 3];
            for j in 0..n {
                if i == j { continue; }
                let (dx, dy) = image(self.x[0][i] - self.x[0][j], self.x[1][i] - self.x[1][j], self.size, self.shift);
                let (dx, dy, dz) = (dx as f64, dy as f64, self.x[2][i] as f64 - self.x[2][j] as f64);
                let r2 = dx * dx + dy * dy + dz * dz;
                let c = 1.0 / r2.max(4.0).powf(1.5) - 1.0 / r2.powf(1.5);
                for (q, d) in f.iter_mut().zip([dx, dy, dz]) { *q -= c * d; }
                for p in -1..=1 {
                    for q in -2..=2 {
                        let (dx, dy) = (dx + p as f64 * l, dy - p as f64 * shift + q as f64 * l);
                        let r2 = dx * dx + dy * dy + dz * dz;
                        let r = r2.sqrt();
                        if a * r > 6.0 { continue; }
                        let c = (erfc(a * r) + 2.0 * a * r / PI.sqrt() * (-a * a * r2).exp()) / (r2 * r);
                        for (q, d) in f.iter_mut().zip([dx, dy, dz]) { *q -= c * d; }
                    }
                }
                f[2] -= TAU / area * (1.0 - erfc(a * dz.abs())) * dz.signum();
                let (at, t) = ((dz.abs() * 50.0) as usize, (dz.abs() * 50.0).fract());
                for (&(kx, ky, _), far) in waves.iter().zip(&far) {
                    let ((g, h), (g1, h1)) = (far[at], far[at + 1]);
                    let (g, h) = (g + t * (g1 - g), (h + t * (h1 - h)) * dz.signum());
                    let (s, c) = (kx * dx + ky * dy).sin_cos();
                    f[0] -= 2.0 / area * g * kx * s;
                    f[1] -= 2.0 / area * g * ky * s;
                    f[2] += 2.0 / area * h * c;
                }
            }
            f.map(|q| q as F)
        })
    }
}

/// Run `f` for every particle on some threads and collect the three components.
fn rows(n: usize, threads: usize, f: impl Fn(usize) -> [F; 3] + Sync) -> V3 {
    let mut out = vec![[0.0 as F; 3]; n];
    let row = n.div_ceil(threads);
    std::thread::scope(|sc| {
        for (t, part) in out.chunks_mut(row).enumerate() {
            let f = &f;
            sc.spawn(move || for (k, q) in part.iter_mut().enumerate() { *q = f(t * row + k); });
        }
    });
    std::array::from_fn(|k| out.iter().map(|q| q[k]).collect())
}

/// exp(x^2) erfc(x) for x >= 0: a series below 2, a continued fraction above.
fn erfcx(x: f64) -> f64 {
    if x < 2.0 {
        let (mut term, mut sum, mut n) = (x, x, 0.0);
        while term > 1e-17 * sum { n += 1.0; term *= 2.0 * x * x / (2.0 * n + 1.0); sum += term; }
        return (x * x).exp() - 2.0 / PI.sqrt() * sum;
    }
    let mut f = x;
    for k in (1..=60).rev() { f = x + 0.5 * k as f64 / f; }
    1.0 / (PI.sqrt() * f)
}
fn erfc(x: f64) -> f64 { if x < 0.0 { 2.0 - erfc(-x) } else { (-x * x).exp() * erfcx(x) } }

/// Fourier transform in x and y of erf(a r)/r at height z, and its slope in z, for k > 0.
fn far(k: f64, z: f64, a: f64) -> (f64, f64) {
    let (h, t) = (0.5 * k / a, z.abs());
    let up = (-h * h - a * a * t * t).exp() * erfcx(h + a * t); // e^(kz) erfc(k/2a + az), without overflow
    let down = (-k * t).exp() * erfc(h - a * t);
    (PI / k * (up + down), PI * (up - down) * z.signum())
}
/// The same for k = 0, leaving out the constant that has no force.
fn far0(z: f64, a: f64) -> f64 { -TAU * (z * (1.0 - erfc(a * z.abs())) * z.signum() + (-a * a * z * z).exp() / (a * PI.sqrt())) }

/// B-spline of `order` points: weights and slopes at the nodes base, base+1, ... for grid position g.
fn spline(g: F, order: usize) -> (isize, [F; 8], [F; 8]) {
    let g = if order % 2 == 0 { g } else { g + 0.5 };
    let (base, t) = (g.floor(), g - g.floor());
    let (mut w, mut d) = ([0.0 as F; 8], [0.0 as F; 8]);
    w[0] = 1.0;
    for n in 2..=order {
        if n == order { for q in 0..n { d[q] = (if q > 0 { w[q - 1] } else { 0.0 }) - w[q]; } }
        for q in (0..n).rev() {
            let low = if q > 0 { w[q - 1] } else { 0.0 };
            w[q] = ((t + (n - 1 - q) as F) * low + (1.0 - t + q as F) * w[q]) / (n - 1) as F;
        }
    }
    (base as isize - (order as isize - 1) / 2, w, d)
}

/// In-place transform, no scaling. `tw` holds exp(-2 pi i k / n).
fn fft(re: &mut [F], im: &mut [F], tw: &[(F, F)], back: bool) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i { re.swap(i, j); im.swap(i, j); }
    }
    let mut half = 1;
    while half < n {
        for s in (0..n).step_by(2 * half) {
            for k in 0..half {
                let (c, mut d) = tw[k * (n / (2 * half))];
                if back { d = -d; }
                let (a, b) = (s + k, s + k + half);
                let (r, i) = (re[b] * c - im[b] * d, re[b] * d + im[b] * c);
                (re[b], im[b]) = (re[a] - r, im[a] - i);
                re[a] += r;
                im[a] += i;
            }
        }
        half *= 2;
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Layers {
    /// Spaced evenly by this much, B-splines in z: a full 3D mesh with an open top and bottom.
    Even(f64),
    /// At Chebyshev points between plus and minus this height, polynomials in z. One layer is a flat mesh.
    Few(f64),
}

struct Mesh {
    m: usize,
    order: usize,
    layers: usize,
    kind: Layers,
    a: f64,
    cut: f64,
    ik: bool,         // slopes in x and y taken in Fourier space, three transforms back instead of one
    fixed: bool,      // spread in whole units of 2^-24, as u32 atomics would
    nodes: Vec<f64>,  // layer heights
    table: Vec<F>,    // k times the kernel, [layer pair][k]
    zero: Vec<F>,     // kernel at k = 0
    dk: f64,
    sharpen: Vec<F>,  // undoes the smoothing by the splines, per axis
    tw: Vec<(F, F)>,
}
const NK: usize = 4096;

impl Mesh {
    fn new(m: usize, order: usize, layers: usize, kind: Layers, a: f64, cut: f64) -> Self {
        assert!(m.is_power_of_two() && (2..=8).contains(&order));
        let dk = 9.0 * a / NK as f64; // exp(-k^2/4a^2) is 2e-9 at the end
        let b = |o: usize| { let (base, w, _) = spline(0.0, o); (0..o).map(move |q| ((base + q as isize) as f64, w[q] as f64)).collect::<Vec<_>>() };
        let smooth = |th: f64, o: usize| b(o).iter().map(|(q, w)| w * (th * q).cos()).sum::<f64>();
        let kernel = |k: f64, z: f64| if k == 0.0 { far0(z, a) } else { k * far(k, z, a).0 };
        let mut nodes = Vec::new();
        let ks: Vec<f64> = std::iter::once(0.0).chain((0..=NK).map(|i| (i as f64 * dk).max(1e-6 * a))).collect();
        let mut cols = Vec::new();
        for &k in &ks {
            match kind {
                Layers::Few(top) => {
                    nodes = (0..layers).map(|i| if layers == 1 { 0.0 } else { top * (PI * (i as f64 + 0.5) / layers as f64).cos() }).collect();
                    cols.push((0..layers * layers).map(|q| kernel(k, nodes[q / layers] - nodes[q % layers])).collect::<Vec<_>>());
                }
                Layers::Even(h) => {
                    // Undo the spline in z on a long run of layers, so its ends are far away.
                    nodes = (0..layers).map(|i| (i as f64 - 0.5 * (layers - 1) as f64) * h).collect();
                    const R: usize = 128;
                    let g: Vec<f64> = (0..R).map(|q| kernel(k, q.min(R - q) as f64 * h)).collect();
                    let hat: Vec<f64> = (0..=R / 2).map(|j| {
                        let th = TAU * j as f64 / R as f64;
                        (0..R).map(|q| g[q] * (th * q as f64).cos()).sum::<f64>() / smooth(th, order).powi(2)
                    }).collect();
                    cols.push((0..layers).map(|q| (0..R).map(|j| hat[j.min(R - j)] * (TAU * (j * q) as f64 / R as f64).cos()).sum::<f64>() / R as f64).collect());
                }
            }
        }
        let zero = cols[0].iter().map(|q| *q as F).collect();
        let table = (0..cols[0].len()).flat_map(|q| cols[1..].iter().map(move |c| c[q] as F).collect::<Vec<_>>()).collect();
        let sharpen = (0..m).map(|i| (1.0 / smooth(TAU * i as f64 / m as f64, order).powi(2)) as F).collect();
        let tw = (0..m / 2).map(|k| { let (s, c) = (-TAU * k as f64 / m as f64).sin_cos(); (c as F, s as F) }).collect();
        Mesh { m, order, layers, kind, a, cut, ik: false, fixed: false, nodes, table, zero, dk, sharpen, tw }
    }

    /// Layers a particle touches, with weights and slopes. Too high or low counts as at the end layer.
    fn vertical(&self, z: F) -> (usize, usize, [F; 24], [F; 24]) {
        let (mut w, mut d) = ([0.0 as F; 24], [0.0 as F; 24]);
        match self.kind {
            Layers::Few(top) => {
                let z = z.clamp(-top as F, top as F);
                for i in 0..self.layers {
                    let zi = self.nodes[i] as F;
                    w[i] = 1.0;
                    for j in 0..self.layers {
                        if j == i { continue; }
                        let c = 1.0 / (zi - self.nodes[j] as F);
                        d[i] = d[i] * (z - self.nodes[j] as F) * c + w[i] * c;
                        w[i] *= (z - self.nodes[j] as F) * c;
                    }
                }
                (0, self.layers, w, d)
            }
            Layers::Even(h) => {
                let end = 0.5 * (self.layers - self.order) as F;
                let g = (z / h as F).clamp(-end, end) + 0.5 * (self.layers - 1) as F;
                let (base, a, b) = spline(g, self.order);
                let base = base.clamp(0, (self.layers - self.order) as isize) as usize;
                w[..8].copy_from_slice(&a);
                for q in 0..8 { d[q] = b[q] / h as F; }
                (base, self.order, w, d)
            }
        }
    }

    /// Both transforms of one complex layer, x along rows.
    fn plane(&self, re: &mut [F], im: &mut [F], back: bool) {
        let m = self.m;
        for _ in 0..2 {
            for (r, i) in re.chunks_mut(m).zip(im.chunks_mut(m)) { fft(r, i, &self.tw, back); }
            for i in 0..m { for j in 0..i { re.swap(i * m + j, j * m + i); im.swap(i * m + j, j * m + i); } }
        }
    }

    /// The smooth part of the pull on every particle.
    fn long(&self, p: &Patch) -> V3 {
        let (m, l, n) = (self.m, p.size, p.len());
        let mm = m * m;
        // Shear the mesh by the smaller of the two offsets that make it periodic.
        let lean = { let s = p.shift / l; s - s.round_ties_even() };
        let place = |i: usize| {
            let y = p.x[1][i] + lean * p.x[0][i];
            let y = y - l * (y / l).round_ties_even();
            let g = m as F / l;
            (spline((p.x[0][i] + 0.5 * l) * g, self.order), spline((y + 0.5 * l) * g, self.order), self.vertical(p.x[2][i]))
        };
        let wrap = |q: isize| q.rem_euclid(m as isize) as usize;
        let mut re = vec![vec![0.0 as F; mm]; self.layers];
        let unit = (1u32 << 24) as F;
        for i in 0..n {
            let ((bx, wx, _), (by, wy, _), (bz, nz, wz, _)) = place(i);
            for c in 0..nz { for a in 0..self.order { for b in 0..self.order {
                let mut w = wz[c] * wx[a] * wy[b];
                if self.fixed { w = (w * unit).round() / unit; }
                re[bz + c][wrap(bx + a as isize) * m + wrap(by + b as isize)] += w;
            } } }
        }
        let mut im = vec![vec![0.0 as F; mm]; self.layers];
        for (r, i) in re.iter_mut().zip(&mut im) { self.plane(r, i, false); }
        let (mut fields, step) = (Vec::new(), TAU / l as f64);
        for _ in 0..if self.ik { 2 } else { 0 } { fields.push((vec![vec![0.0 as F; mm]; self.layers], vec![vec![0.0 as F; mm]; self.layers])); }
        let signed = |i: usize| if 2 * i < m { i as f64 } else { i as f64 - m as f64 };
        let scale = 1.0 / (l * l);
        let (mut a, mut b) = (vec![0.0 as F; self.layers], vec![0.0 as F; self.layers]);
        for i in 0..m { for j in 0..m {
            let at = i * m + j;
            let (kx, ky) = (step * (signed(i) + signed(j) * lean as f64), step * signed(j));
            let k = (kx * kx + ky * ky).sqrt();
            for c in 0..self.layers { a[c] = re[c][at]; b[c] = im[c][at]; re[c][at] = 0.0; im[c][at] = 0.0; }
            let q = k / self.dk;
            if q >= NK as f64 { continue; }
            let (q0, t) = (q as usize, (q - q.floor()) as F);
            let s = scale * self.sharpen[i] * self.sharpen[j] / if at == 0 { 1.0 } else { k as F };
            for c in 0..self.layers { for d in 0..self.layers {
                let pair = match self.kind { Layers::Few(_) => c * self.layers + d, _ => c.abs_diff(d) };
                let g = if at == 0 { self.zero[pair] } else {
                    let row = &self.table[pair * (NK + 1)..];
                    row[q0] + t * (row[q0 + 1] - row[q0])
                };
                re[c][at] += s * g * a[d];
                im[c][at] += s * g * b[d];
            } }
            for (f, k) in fields.iter_mut().zip([kx as F, ky as F]) {
                if 2 * i == m || 2 * j == m { continue; }
                for c in 0..self.layers { f.0[c][at] = -k * im[c][at]; f.1[c][at] = k * re[c][at]; }
            }
        } }
        for (r, i) in re.iter_mut().zip(&mut im) { self.plane(r, i, true); }
        for f in &mut fields { for (r, i) in f.0.iter_mut().zip(&mut f.1) { self.plane(r, i, true); } }
        let mut out = zeros(n);
        let g = m as F / l;
        for i in 0..n {
            let ((bx, wx, dx), (by, wy, dy), (bz, nz, wz, dz)) = place(i);
            let mut f = [0.0 as F; 3];
            for c in 0..nz { for a in 0..self.order { for b in 0..self.order {
                let at = wrap(bx + a as isize) * m + wrap(by + b as isize);
                let v = re[bz + c][at];
                if self.ik {
                    let w = wx[a] * wy[b] * wz[c];
                    f[0] += w * fields[0].0[bz + c][at];
                    f[1] += w * fields[1].0[bz + c][at];
                } else {
                    f[0] += g * dx[a] * wy[b] * wz[c] * v;
                    f[1] += g * wx[a] * dy[b] * wz[c] * v;
                }
                f[2] += wx[a] * wy[b] * dz[c] * v;
            } } }
            if !self.ik { f[0] += lean * f[1]; }
            if self.layers == 1 {
                // A flat mesh has no vertical pull: use that of an even sheet of the same mean density.
                let z = p.x[2][i] as f64;
                f[2] = (-TAU * n as f64 / (l * l) as f64 * (1.0 - erfc(self.a * z.abs())) * z.signum()) as F;
            }
            for k in 0..3 { out[k][i] = f[k]; }
        }
        out
    }

    /// 1/r^3 with the cap, less the part the mesh carries. The error function is Abramowitz and Stegun 7.1.26.
    #[inline(always)]
    fn short(&self, r2: F) -> F {
        let capped = r2.max(4.0);
        let r2 = r2.max(0.25); // the mesh's part is level this close
        let r = r2.sqrt();
        let x = self.a as F * r;
        let t = 1.0 / (1.0 + 0.3275911 * x);
        let e = (-x * x).exp();
        let c = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429)))) * e;
        1.0 / (capped * capped.sqrt()) - (1.0 - c - x * e * std::f64::consts::FRAC_2_SQRT_PI as F) / (r2 * r)
    }

    /// Near pairs plus the mesh, and how many near pairs and candidates there were per particle.
    fn pull(&self, p: &Patch, cells: &mut Cells) -> (V3, [f64; 2]) {
        let mut out = self.long(p);
        cells.fill(p, self.cut);
        let (mut near, mut seen) = (0u64, 0u64);
        let c2 = (self.cut * self.cut) as F;
        for i in 0..p.len() {
            let mut f = [0.0 as F; 3];
            cells.near(p, i, |_, dx, dy, dz, r2| {
                seen += 1;
                if r2 >= c2 { return; }
                near += 1;
                let s = self.short(r2);
                f[0] -= s * dx;
                f[1] -= s * dy;
                f[2] -= s * dz;
            });
            for k in 0..3 { out[k][i] += f[k]; }
        }
        let n = p.len() as f64;
        (out, [near as f64 / n, seen as f64 / n])
    }
}

/// Particles sorted into cells on (x, y), at least a third of `reach` wide.
#[derive(Default)]
struct Cells { m: usize, span: isize, start: Vec<usize>, order: Vec<usize>, key: Vec<usize> }
impl Cells {
    fn of(&self, q: F, l: F) -> usize { (((q / l + 0.5) * self.m as F).floor() as isize).clamp(0, self.m as isize - 1) as usize }
    fn fill(&mut self, p: &Patch, reach: f64) {
        let l = p.size;
        let parts = if reach > 4.0 { 3 } else { 1 };
        self.m = (l as f64 / (reach * 1.0001) * parts as f64).floor() as usize;
        self.span = parts;
        assert!(self.m > 2 * parts as usize, "the patch is too small for this reach");
        let m = self.m;
        self.key = (0..p.len()).map(|i| self.of(p.x[0][i], l) * m + self.of(p.x[1][i], l)).collect();
        self.start = vec![0; m * m + 1];
        for k in &self.key { self.start[k + 1] += 1; }
        for k in 0..m * m { self.start[k + 1] += self.start[k]; }
        let mut fill = self.start.clone();
        self.order.resize(p.len(), 0);
        for i in 0..p.len() { self.order[fill[self.key[i]]] = i; fill[self.key[i]] += 1; }
    }
    /// Call `f` with every particle in the cells around i, except i, with the separation i - j.
    fn near(&self, p: &Patch, i: usize, mut f: impl FnMut(usize, F, F, F, F)) {
        let (m, l) = (self.m as isize, p.size);
        let cx = self.key[i] as isize / m;
        for d in -self.span..=self.span {
            let turn = (cx + d).div_euclid(m); // patches outward
            let y = p.x[1][i] + turn as F * p.shift;
            let cy = self.of(y - l * (y / l).round_ties_even(), l) as isize;
            let col = (cx + d - turn * m) * m;
            for e in -self.span..=self.span {
                let k = (col + (cy + e).rem_euclid(m)) as usize;
                for &j in &self.order[self.start[k]..self.start[k + 1]] {
                    if i == j { continue; }
                    let (dx, dy) = image(p.x[0][i] - p.x[0][j], p.x[1][i] - p.x[1][j], l, p.shift);
                    let dz = p.x[2][i] - p.x[2][j];
                    f(j, dx, dy, dz, dx * dx + dy * dy + dz * dz);
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Setup {
    tau: f64, size: f64, steps: usize, eps: f64, settle: f64, orbits: f64, seed: u64, hill: f64, push: f64, threads: usize,
    mesh: usize, // cells along a side; 0 is direct sum
    order: usize, layers: usize, kind: Layers, a: f64, cut: f64, ik: bool, fixed: bool, exact: bool, noise: f64, sample: usize,
    sheet: f64, // how much of the pull of the ring beyond the square to add
    tile: usize, // `force` lays the patch out this many times each way
}

fn parse(args: &[String]) -> Setup {
    let mut s = Setup { tau: 0.5, size: 160.0, steps: 500, eps: 0.5, settle: 5.0, orbits: 10.0, seed: 1, hill: 0.0, push: 10.0,
        threads: 1, mesh: 0, order: 4, layers: 16, kind: Layers::Even(0.0), a: 0.0, cut: 0.0, ik: false, fixed: false, exact: true, noise: 0.0, sample: usize::MAX, sheet: 0.0, tile: 1 };
    // Lengths in radii: h is the mesh spacing asked for in z, ah = a * spacing in x and y, cut in units of 1/a.
    let (mut ah, mut acut, mut hz, mut top) = (0.65, 2.6, 0.0, 0.0);
    for q in args {
        let (k, v) = q.split_once('=').unwrap_or_else(|| panic!("expected key=value, got {q}"));
        let f = v.parse::<f64>().unwrap_or_else(|_| panic!("bad number in {q}"));
        match k {
            "tau" => s.tau = f, "size" => s.size = f, "steps" => s.steps = f as usize, "eps" => s.eps = f,
            "settle" => s.settle = f, "orbits" => s.orbits = f, "seed" => s.seed = f as u64, "hill" => s.hill = f,
            "push" => s.push = f, "threads" => s.threads = f as usize, "mesh" => s.mesh = f as usize,
            "order" => s.order = f as usize, "layers" => s.layers = f as usize, "ah" => ah = f, "acut" => acut = f,
            "hz" => hz = f, "top" => top = f, "ik" => s.ik = f != 0.0, "fixed" => s.fixed = f != 0.0, "exact" => s.exact = f != 0.0,
            "sample" => s.sample = f as usize, // particles given the exact sum, the first ones: their order is random
            "sheet" => s.sheet = f, "tile" => s.tile = f as usize,
            "noise" => s.noise = f, // error put into every sine and cosine of the transform
            _ => panic!("unknown key {k}"),
        }
    }
    if s.mesh > 0 {
        let h = s.size / s.mesh as f64;
        s.a = ah / h;
        s.cut = acut / s.a;
        s.kind = if top > 0.0 { Layers::Few(top) } else { Layers::Even(if hz > 0.0 { hz } else { h }) };
    }
    s
}

impl Setup {
    fn mesh(&self) -> Option<Mesh> {
        (self.mesh > 0).then(|| {
            let mut mesh = Mesh { ik: self.ik, fixed: self.fixed, ..Mesh::new(self.mesh, self.order, self.layers, self.kind, self.a, self.cut) };
            let mut rng = Rng(9);
            for t in &mut mesh.tw { t.0 += (self.noise * (2.0 * rng.unit() - 1.0)) as F; t.1 += (self.noise * (2.0 * rng.unit() - 1.0)) as F; }
            mesh
        })
    }
    fn name(&self) -> String {
        if self.mesh == 0 { return format!("gravity=direct sheet={}", self.sheet); }
        format!("gravity=mesh sheet={} mesh={} order={} layers={} kind={:?} a={:.4} cut={:.2} ik={} fixed={}", self.sheet, self.mesh, self.order, self.layers, self.kind, self.a, self.cut, self.ik as u8, self.fixed as u8)
    }
}

const NAMES: [&str; 8] = ["c2", "Wxx", "Wyy", "Wzz", "Wxy", "nu", "net", "top"];

/// One run. Returns a line of results; `each` sees every step.
fn simulate(s: &Setup, mut each: impl FnMut(f64, &Patch)) -> String {
    let clock = std::time::Instant::now();
    let n = (s.tau * s.size * s.size / PI).round() as usize;
    let mut rng = Rng(s.seed.wrapping_mul(0x5851F42D4C957F2D));
    let gm = 12.0 * s.hill.powi(3);
    let speed = if s.hill > 0.0 { 2.0 * 3.36 * gm * s.tau / PI } else { 2.0 };
    let mut p = Patch::new(n, s.size, speed, speed.max(1.0), &mut rng);
    let (mesh, mut cells, dt) = (s.mesh(), Cells::default(), TAU / s.steps as f64);
    let (settle, total) = ((s.settle * s.steps as f64) as usize, ((s.settle + s.orbits) * s.steps as f64) as usize);
    let every = (s.steps / 50).max(1);
    let blocks = 20usize;
    let mut sums = vec![[0.0f64; 9]; blocks];
    let (mut hits, mut deepest, mut net, mut top, mut near) = (0u64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for step in 1..=total {
        let place = |t: f64| (1.5 * s.size * t).rem_euclid(s.size) as F;
        if s.hill > 0.0 {
            p.shift = place((step as f64 - 0.5) * dt);
            p.drift(0.5 * dt);
            let mut f = match &mesh { Some(m) => { let r = m.pull(&p, &mut cells); near += r.1[0]; r.0 } None => p.direct(s.threads) };
            if s.sheet != 0.0 { p.sheet(&mut f, s.sheet); }
            let mean: Vec<f64> = f.iter().map(|a| a.iter().map(|q| *q as f64).sum::<f64>() / n as f64).collect();
            net = net.max(mean[0].hypot(mean[1]) * gm);
            for k in 0..3 { for i in 0..n { p.u[k][i] += (gm * dt) as F * f[k][i]; } }
        }
        p.shift = place(step as f64 * dt);
        p.drift(if s.hill > 0.0 { 0.5 * dt } else { dt });
        // All contacts at once, from the velocities at the start.
        cells.fill(&p, 2.0);
        let (mut flow, mut kick) = (0.0f64, Vec::new());
        for i in 0..n {
            cells.near(&p, i, |j, dx, dy, dz, r2| {
                if j < i || r2 >= 4.0 { return; }
                let r = r2.sqrt();
                deepest = deepest.max(if step > settle { 2.0 - r as f64 } else { 0.0 });
                let open = ((p.u[0][i] - p.u[0][j]) * dx + (p.u[1][i] - p.u[1][j] - 1.5 * dx) * dy + (p.u[2][i] - p.u[2][j]) * dz) / r;
                if open >= 0.0 { return; }
                let q = 0.5 * ((s.eps as F * -open).max(s.push as F * (2.0 - r)) - open) / r;
                kick.push((i, j, [q * dx, q * dy, q * dz]));
                flow += (q * dy * dx) as f64;
            });
        }
        for (i, j, q) in &kick { for k in 0..3 { p.u[k][*i] += q[k]; p.u[k][*j] -= q[k]; } }
        each(step as f64 / s.steps as f64, &p);
        if step <= settle { continue; }
        hits += kick.len() as u64;
        let b = &mut sums[(step - settle - 1) * blocks / (total - settle)];
        b[5] += flow;
        if step % every != 0 { continue; }
        top = top.max(p.x[2].iter().fold(0.0, |a, q| a.max(q.abs() as f64)));
        let c = n as f64;
        let mean: [f64; 3] = std::array::from_fn(|k| p.u[k].iter().map(|q| *q as f64).sum::<f64>() / c);
        let (mut w, mut xy) = ([0.0f64; 3], 0.0);
        for i in 0..n {
            let d: [f64; 3] = std::array::from_fn(|k| p.u[k][i] as f64 - mean[k]);
            for k in 0..3 { w[k] += d[k] * d[k] / (c - 1.0); }
            xy += d[0] * d[1] / (c - 1.0);
        }
        for (k, q) in [(0, w.iter().sum::<f64>() / 3.0), (1, w[0]), (2, w[1]), (3, w[2]), (4, xy), (8, 1.0)] { b[k] += q; }
    }
    for b in &mut sums {
        let d = b[8].max(1.0);
        for q in b.iter_mut() { *q /= d; }
        b[5] = (2.0 / 3.0) * (b[4] + b[5] / (every as f64 * n as f64 * dt));
    }
    let mut t = format!("tau={} size={} n={n} steps={} eps={} seed={} real={} hill={} push={} {}", s.tau, s.size, s.steps, s.eps, s.seed, size_of::<F>() * 8, s.hill, s.push, s.name());
    for k in 0..6 {
        let m = sums.iter().map(|b| b[k]).sum::<f64>() / blocks as f64;
        let e = (sums.iter().map(|b| (b[k] - m).powi(2)).sum::<f64>() / (blocks * (blocks - 1)) as f64).sqrt();
        write!(t, " {}={m:.4}~{e:.4}", NAMES[k]).unwrap();
    }
    write!(t, " net={net:.1e} top={top:.1} near={:.1} rate={:.2} deepest={deepest:.3} seconds={:.0}", near / total as f64, hits as f64 / (n as f64 * s.orbits), clock.elapsed().as_secs_f64()).unwrap();
    t
}

fn save(file: &str, line: &str, p: &Patch) {
    let mut t = format!("# {line}\n{} {}\n", p.size, p.shift);
    for i in 0..p.len() { writeln!(t, "{} {} {}", p.x[0][i], p.x[1][i], p.x[2][i]).unwrap(); }
    std::fs::write(file, t).unwrap();
}
fn load(file: &str) -> Patch {
    let text = std::fs::read_to_string(file).unwrap();
    let mut rows = text.lines().filter(|l| !l.starts_with('#')).map(|l| l.split(' ').map(|q| q.parse::<F>().unwrap()).collect::<Vec<_>>());
    let head = rows.next().unwrap();
    let mut p = Patch { size: head[0], shift: head[1], ..Default::default() };
    for r in rows { for k in 0..3 { p.x[k].push(r[k]); p.u[k].push(0.0); } }
    p
}

/// Difference of two force fields over the root mean square of `b`, in %: all, in the plane, vertical, then the
/// median and the worst 1% of particles.
fn gap(a: &V3, b: &V3) -> String {
    let n = a[0].len().min(b[0].len());
    let sq = |k: usize, i: usize| (a[k][i] as f64 - b[k][i] as f64).powi(2);
    let size = (b.iter().flat_map(|q| &q[..n]).map(|q| (*q as f64).powi(2)).sum::<f64>() / n as f64).sqrt();
    let rms = |ks: &[usize]| 100.0 * (ks.iter().map(|&k| (0..n).map(|i| sq(k, i)).sum::<f64>()).sum::<f64>() / n as f64).sqrt() / size;
    let mut each: Vec<f64> = (0..n).map(|i| 100.0 * (sq(0, i) + sq(1, i) + sq(2, i)).sqrt() / size).collect();
    each.sort_by(f64::total_cmp);
    format!("all {:7.4} plane {:7.4} z {:7.4} median {:7.4} worst1% {:7.4} max {:8.4}", rms(&[0, 1, 2]), rms(&[0, 1]), rms(&[2]), each[n / 2], each[n * 99 / 100], each[n - 1])
}

fn force(file: &str, args: &[String]) {
    let p = load(file);
    let mut args = args.to_vec();
    args.push(format!("size={}", p.size as f64 * parse(&args).tile as f64));
    let s = parse(&args);
    let kept = |name: &str, make: &dyn Fn() -> V3| -> V3 {
        // The slow sums are kept beside the state.
        let path = format!("{file}.{name}{}", size_of::<F>() * 8);
        if let Ok(t) = std::fs::read_to_string(&path) {
            let mut v = zeros(0);
            for l in t.lines() { for (a, q) in v.iter_mut().zip(l.split(' ')) { a.push(q.parse().unwrap()); } }
            return v;
        }
        let v = make();
        std::fs::write(path, (0..v[0].len()).map(|i| format!("{} {} {}\n", v[0][i], v[1][i], v[2][i])).collect::<String>()).unwrap();
        v
    };
    let direct = kept("direct", &|| p.direct(s.threads));
    let exact = s.exact.then(|| kept("exact", &|| p.periodic(s.sample, s.threads, 5.0)));
    let Some(mesh) = s.mesh() else {
        println!("n={} shift={:.3}", p.len(), p.shift / p.size);
        if let Some(e) = &exact {
            println!("  direct against periodic: {}", gap(&direct, e));
            let mut f = direct.clone();
            p.sheet(&mut f, 1.0);
            println!("  direct with the sheet:   {}", gap(&f, e));
        }
        return;
    };
    let small = p.len();
    let p = p.tiled(s.tile);
    let clock = std::time::Instant::now();
    let (f, [near, seen]) = mesh.pull(&p, &mut Cells::default());
    let ms = clock.elapsed().as_secs_f64() * 1e3;
    let net: Vec<f64> = f.iter().map(|a| a.iter().map(|q| *q as f64).sum::<f64>() / p.len() as f64).collect();
    println!("n={} real={} {} near={near:.1} seen={seen:.1} ms={ms:.0} net={:.1e},{:.1e},{:.1e}", p.len(), size_of::<F>() * 8, s.name(), net[0], net[1], net[2]);
    if let Some(e) = &exact { println!("  mesh against periodic:   {}", gap(&f, e)); }
    println!("  mesh against direct:     {}", gap(&f, &direct));
    let mut less = f.clone();
    p.sheet(&mut less, -(s.tile as f64)); // what a square as wide as the small patch leaves out
    println!("  mesh without the sheet:  {} (against direct)", gap(&less, &direct));
    if s.tile > 1 {
        // The copies among themselves: the last one against the first.
        let part = |from: usize| -> V3 { std::array::from_fn(|k| f[k][from..from + small].to_vec()) };
        println!("  last copy against first: {}", gap(&part(p.len() - small), &part(0)));
    }
}

fn wakes(prefix: &str, s: &Setup) {
    const M: usize = 256;
    let mut tally = vec![0u64; M * M];
    let (mut last, mut next, mut shots) = (Patch::default(), s.settle, 0u32);
    let line = simulate(s, |t, p| {
        if t < next - 1e-9 { return; }
        next += 0.1;
        shots += 1;
        let bin = M as F / p.size;
        for i in 0..p.len() { for j in 0..i {
            let (dx, dy) = image(p.x[0][i] - p.x[0][j], p.x[1][i] - p.x[1][j], p.size, p.shift);
            for (dx, dy) in [(dx, dy), (-dx, -dy)] {
                let (a, b) = ((dx * bin).floor() as isize + 128, (dy * bin).floor() as isize + 128);
                tally[(a.rem_euclid(256) * 256 + b.rem_euclid(256)) as usize] += 1;
            }
        } }
        last = p.clone();
    });
    println!("{line} shots={shots}");
    let mut text = format!("# {line} shots={shots}\n# rows: x separation, columns: y separation, 256 bins over the patch\n");
    for row in tally.chunks(M) { text += &(row.iter().map(|q| q.to_string()).collect::<Vec<_>>().join(" ") + "\n"); }
    std::fs::write(format!("{prefix}-pairs.txt"), text).unwrap();
    save(&format!("{prefix}-state.txt"), &line, &last);
}

/// Checks of the parts. None compares the mesh with the direct or the periodic sum.
fn test() {
    let tiny = if size_of::<F>() == 8 { 1e-12 } else { 1e-5 };
    for (x, want) in [(0.1, 0.8875370839817152), (1.0, 0.15729920705028513), (1.99, 0.004889), (3.0, 2.209049699858544e-5), (5.0, 1.5374597944280347e-12)] {
        let e = (erfc(x) / want - 1.0f64).abs();
        assert!(e < if x == 1.99 { 1e-2 } else { 1e-11 }, "erfc({x}) off by {e:e}");
    }
    // The kernel at height z against a numerical Hankel transform of erf(a r)/r - 1/r, plus the exact one of 1/r.
    let mut worst = 0.0f64;
    for (k, z, a) in [(0.3, 0.0, 0.25), (0.3, 4.0, 0.25), (1.0, -2.0, 0.4), (0.05, 10.0, 0.25)] {
        let bessel = |x: f64| (0..200).map(|i| (x * (PI * (i as f64 + 0.5) / 200.0).sin()).cos()).sum::<f64>() / 200.0;
        let top = 30.0;
        let steps = 40000;
        let sum: f64 = (0..steps).map(|i| { let q = (i as f64 + 0.5) / steps as f64 * top; let r = (q * q + z * z).sqrt(); -erfc(a * r) / r * bessel(k * q) * q * top / steps as f64 }).sum();
        worst = worst.max(((TAU * sum + TAU / k * (-k * f64::abs(z)).exp()) / far(k, z, a).0 - 1.0).abs());
        let slope = (far(k, z + 1e-5, a).0 - far(k, z - 1e-5, a).0) / 2e-5;
        assert!((slope - far(k, z, a).1).abs() < 1e-6, "slope of the kernel");
    }
    println!("kernel against a numerical transform: {worst:.1e}");
    assert!(worst < 1e-4);
    // The transform against its definition, and there and back.
    let mut rng = Rng(3);
    let mesh = Mesh::new(16, 4, 5, Layers::Few(6.0), 0.3, 8.0);
    let (a, b): (Vec<F>, Vec<F>) = (0..16).map(|_| (rng.normal() as F, rng.normal() as F)).unzip();
    let (mut r, mut i) = (a.clone(), b.clone());
    fft(&mut r, &mut i, &mesh.tw, false);
    let mut worst = 0.0f64;
    for k in 0..16 {
        let (mut x, mut y) = (0.0, 0.0);
        for j in 0..16 { let (s, c) = (-TAU * (j * k) as f64 / 16.0).sin_cos(); x += a[j] as f64 * c - b[j] as f64 * s; y += a[j] as f64 * s + b[j] as f64 * c; }
        worst = worst.max((x - r[k] as f64).abs()).max((y - i[k] as f64).abs());
    }
    fft(&mut r, &mut i, &mesh.tw, true);
    for k in 0..16 { worst = worst.max((r[k] / 16.0 - a[k]).abs() as f64).max((i[k] / 16.0 - b[k]).abs() as f64); }
    println!("transform: {worst:.1e}");
    assert!(worst < tiny * 10.0);
    // Splines: weights add to one, reproduce position, and slopes match differences.
    for order in 2..=6 {
        for g in [3.0, 3.2, 3.5, 3.9] {
            let (base, w, d) = spline(g as F, order);
            let at = |v: &[F; 8]| (0..order).map(|q| v[q] as f64 * (base + q as isize) as f64).sum::<f64>();
            assert!((w.iter().sum::<F>() as f64 - 1.0).abs() < tiny && (at(&w) - g).abs() < 10.0 * tiny && (d.iter().sum::<F>() as f64).abs() < tiny, "spline {order} {g}");
            assert!(order == 2 || (at(&d) - 1.0).abs() < 10.0 * tiny, "spline slope {order} {g}");
        }
    }
    for kind in [Layers::Few(6.0), Layers::Even(1.5)] {
        let mesh = Mesh::new(16, 4, 12, kind, 0.3, 8.0);
        for z in [-3.3, 0.0, 1.7, 4.4] {
            let (base, n, w, d) = mesh.vertical(z as F);
            let at = |v: &[F; 24]| (0..n).map(|q| v[q] as f64 * mesh.nodes[base + q]).sum::<f64>();
            assert!((at(&w) - z).abs() < 1e3 * tiny && (at(&d) - 1.0).abs() < 1e3 * tiny, "layers {kind:?} {z}: {} {}", at(&w), at(&d));
        }
    }
    println!("splines and layers: fine");
    // The near part alone: with the mesh's part added back it is the capped pull.
    for r in [0.6, 1.5, 2.0, 3.0, 7.0] {
        let (r2, a) = ((r * r) as F, mesh.a);
        let x = a * r;
        let far = (1.0 - erfc(x) - 2.0 * x / PI.sqrt() * (-x * x).exp()) / (r * r * r);
        let e = (mesh.short(r2) as f64 + far) * (r * r).max(4.0f64).powf(1.5) - 1.0;
        assert!(e.abs() < 1e-5, "near part at {r}: {e:e}");
    }
    // The periodic sum must not depend on its own split.
    let mut p = Patch::new(60, 30.0, 0.0, 2.0, &mut rng);
    p.shift = 11.0;
    println!("periodic sum, two splits: {}", gap(&p.periodic(60, 4, 5.0), &p.periodic(60, 4, 7.0)));
    // The pair search finds every particle within reach, across the edges, at several offsets.
    for k in 0..50 {
        let mut p = Patch::new(200, 40.0 + 0.3 * k as f64, 1.0, 1.0, &mut rng);
        p.shift = (rng.unit() * p.size as f64) as F;
        for reach in [2.0, 6.0] {
            let mut c = Cells::default();
            c.fill(&p, reach);
            for i in 0..p.len() {
                let mut found = Vec::new();
                c.near(&p, i, |j, _, _, _, r2| if (r2 as f64) < reach * reach { found.push(j) });
                found.sort();
                let want: Vec<usize> = (0..p.len()).filter(|&j| j != i && {
                    let (dx, dy) = image(p.x[0][i] - p.x[0][j], p.x[1][i] - p.x[1][j], p.size, p.shift);
                    ((dx * dx + dy * dy + (p.x[2][i] - p.x[2][j]).powi(2)) as f64) < reach * reach
                }).collect();
                assert!(found == want, "pair search, case {k}");
            }
        }
    }
    println!("pair search equals the full check in 100 cases");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("test") => test(),
        Some("state") => {
            let mut last = Patch::default();
            let line = simulate(&parse(&args[2..]), |_, p| if p.len() > 0 { last.clone_from(p) });
            println!("{line}");
            save(&args[1], &line, &last);
        }
        Some("force") => force(&args[1], &args[2..]),
        Some("wakes") => wakes(&args[1], &parse(&args[2..])),
        _ => eprintln!("test | state FILE key=value ... | force FILE key=value ... | wakes PREFIX key=value ..."),
    }
}
