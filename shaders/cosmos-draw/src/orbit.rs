// Included by the shader and by the host's tests (`cosmos-viewer/src/impact.rs`), which
// hold it against the reference. Both have `vec2`, `Vec2` and `Vec3` in scope.

/// Stumpff's c2 and c3.
fn stumpff(x: f32) -> Vec2 {
    if x.abs() < 1.0 {
        let c2 = 0.5 - x * (1.0 / 24.0 - x * (1.0 / 720.0 - x * (1.0 / 40320.0 - x / 3628800.0)));
        let c3 = 1.0 / 6.0
            - x * (1.0 / 120.0 - x * (1.0 / 5040.0 - x * (1.0 / 362880.0 - x / 39916800.0)));
        vec2(c2, c3)
    } else if x > 0.0 {
        let q = x.sqrt();
        vec2((1.0 - q.cos()) / x, (q - q.sin()) / (x * q))
    } else {
        let q = (-x).sqrt().min(40.0);
        let (e, d) = (q.exp(), (-q).exp());
        vec2(
            (0.5 * (e + d) - 1.0) / (q * q),
            (0.5 * (e - d) - q) / (q * q * q),
        )
    }
}

/// Where a body on an orbit about `mu` is after `t`, and how fast (Laguerre and Conway).
fn drift(mu: f32, r: Vec3, v: Vec3, t: f32, out_v: &mut Vec3) -> Vec3 {
    let far = r.length().max(1e-6);
    let along = r.dot(v);
    let beta = 2.0 * mu / far - v.dot(v);
    let mut t = t;
    if beta > 0.0 {
        // Whole turns change nothing.
        let turn = core::f32::consts::TAU * mu / (beta * beta.sqrt());
        t -= turn * (t / turn).floor();
    }
    let mut s = t / far;
    if beta > 0.0 {
        s = s.min(core::f32::consts::TAU / beta.sqrt());
    }
    let mut k = 0;
    // Most are there after four; the longest of these ways take 14.
    while k < 14 {
        let c = stumpff(beta * s * s);
        let g1 = s * (1.0 - beta * s * s * c.y);
        let g2 = s * s * c.x;
        let g3 = s * s * s * c.y;
        let g0 = 1.0 - beta * g2;
        let f = far * g1 + along * g2 + mu * g3 - t;
        let f1 = far * g0 + along * g1 + mu * g2;
        let f2 = (mu - beta * far) * g1 + along * g0;
        let root = (16.0 * f1 * f1 - 20.0 * f * f2).abs().sqrt();
        let below = if f1 < 0.0 { f1 - root } else { f1 + root };
        let by = if below.abs() > 1e-20 { 5.0 * f / below } else { 0.0 };
        s -= by;
        k += if by.abs() > 1e-6 * s.abs() { 1 } else { 14 };
    }
    let c = stumpff(beta * s * s);
    let g1 = s * (1.0 - beta * s * s * c.y);
    let g2 = s * s * c.x;
    let g3 = s * s * s * c.y;
    let new = (far * (1.0 - beta * g2) + along * g1 + mu * g2).max(1e-6);
    let to = r * (1.0 - mu * g2 / far) + v * (t - mu * g3);
    *out_v = r * (-mu * g1 / (far * new)) + v * (1.0 - mu * g2 / new);
    to
}

/// How long it takes a body that is outside `radius` or just there, on an orbit about `mu`,
/// to come down through it. Very long if it never does.
fn falls_after(mu: f32, r: Vec3, v: Vec3, radius: f32) -> f32 {
    let far = r.length().max(1e-6);
    let beta = 2.0 * mu / far - v.dot(v);
    if beta <= 1e-6 * mu / far {
        return 1e9;
    }
    // e cos E and e sin E at the start, and e.
    let (ec, es) = (1.0 - far * beta / mu, r.dot(v) * beta.sqrt() / mu);
    let e = (ec * ec + es * es).sqrt().max(1e-6);
    let c = (1.0 - radius * beta / mu) / e;
    if c >= 1.0 {
        return 1e9;
    }
    // On the way in, and not before the start.
    let down = core::f32::consts::TAU - c.max(-1.0).acos();
    let start = es.atan2(ec);
    let start = if start < 0.0 { start + core::f32::consts::TAU } else { start };
    ((down - e * down.sin()) - (start - es)).max(0.0) * mu / (beta * beta.sqrt())
}
