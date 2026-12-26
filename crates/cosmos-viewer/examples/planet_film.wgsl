// Puts the pictures of one frame together in light, adds what a lens scatters, and
// develops the sum with the program's own curve (`tone_fs`). For films only.

struct Set {
    size: vec2<u32>,
    count: u32,
    first: u32,
    exposure: f32,
    glare: f32,
    seed: u32,
    sigma: f32,
    weight: f32,
    along: u32,
    most: f32,
    lift: f32,
}

@group(0) @binding(0) var hdr: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> sum: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> p: Set;
@group(0) @binding(3) var<storage, read_write> low: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> half: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read_write> glow: array<vec4<f32>>;
@group(0) @binding(6) var<storage, read_write> shown: array<u32>;

const BY: u32 = 8u;

@compute @workgroup_size(8, 8)
fn add(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= p.size.x || id.y >= p.size.y) { return; }
    var c = max(textureLoad(hdr, vec2<i32>(id.xy), 0).rgb, vec3<f32>(0.0));
    // What is far brighter than white would keep its edges jagged.
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)) * p.exposure;
    c *= min(1.0, p.most / max(l, 1e-6));
    let k = id.y * p.size.x + id.x;
    if (p.first == 1u) {
        sum[k] = vec4<f32>(c, 1.0);
    } else {
        sum[k] += vec4<f32>(c, 1.0);
    }
}

fn small() -> vec2<u32> { return (p.size + vec2<u32>(BY - 1u)) / BY; }

@compute @workgroup_size(8, 8)
fn shrink(@builtin(global_invocation_id) id: vec3<u32>) {
    let s = small();
    if (id.x >= s.x || id.y >= s.y) { return; }
    var c = vec4<f32>(0.0);
    for (var y = 0u; y < BY; y++) {
        for (var x = 0u; x < BY; x++) {
            let at = min(id.xy * BY + vec2<u32>(x, y), p.size - vec2<u32>(1u));
            c += sum[at.y * p.size.x + at.x];
        }
    }
    let k = id.y * s.x + id.x;
    low[k] = vec4<f32>(c.rgb / c.w, 1.0);
    glow[k] = vec4<f32>(0.0);
}

@compute @workgroup_size(8, 8)
fn blur(@builtin(global_invocation_id) id: vec3<u32>) {
    let s = small();
    if (id.x >= s.x || id.y >= s.y) { return; }
    let reach = i32(ceil(3.0 * p.sigma));
    var c = vec3<f32>(0.0);
    var all = 0.0;
    for (var i = -reach; i <= reach; i++) {
        let w = exp(-0.5 * f32(i * i) / (p.sigma * p.sigma));
        all += w;
        var at = vec2<i32>(id.xy);
        if (p.along == 0u) { at.x += i; } else { at.y += i; }
        if (at.x < 0 || at.y < 0 || at.x >= i32(s.x) || at.y >= i32(s.y)) { continue; }
        let k = u32(at.y) * s.x + u32(at.x);
        if (p.along == 0u) { c += low[k].rgb * w; } else { c += half[k].rgb * w; }
    }
    let k = id.y * s.x + id.x;
    if (p.along == 0u) {
        half[k] = vec4<f32>(c / all, 0.0);
    } else {
        glow[k] += vec4<f32>(c / all * p.weight, 0.0);
    }
}

fn hash(x: u32, y: u32, k: u32) -> f32 {
    var h = x * 0x9E3779B1u + y * 0x85EBCA77u + k * 0xC2B2AE3Du;
    h ^= h >> 15u; h *= 0x2C1B3C6Du; h ^= h >> 12u; h *= 0x297A2D39u; h ^= h >> 15u;
    return f32(h & 0xFFFFFFu) / 16777216.0;
}

fn curve(x: f32) -> f32 {
    let k = 1.0 + 0.5 * x;
    return 1.0 - 1.0 / (k * k);
}

fn screen(x: f32) -> f32 {
    if (x <= 0.0031308) { return 12.92 * x; }
    return 1.055 * pow(x, 1.0 / 2.4) - 0.055;
}

@compute @workgroup_size(8, 8)
fn develop(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= p.size.x || id.y >= p.size.y) { return; }
    let k = id.y * p.size.x + id.x;
    var c = sum[k].rgb / sum[k].w;
    if (p.glare > 0.0) {
        let s = small();
        let at = (vec2<f32>(id.xy) + 0.5) / f32(BY) - 0.5;
        let lo = floor(at);
        let f = at - lo;
        var g = vec3<f32>(0.0);
        for (var j = 0; j < 4; j++) {
            let o = vec2<i32>(j & 1, j >> 1);
            let q = vec2<u32>(clamp(vec2<i32>(lo) + o, vec2<i32>(0), vec2<i32>(s) - 1));
            let w = mix(1.0 - f, f, vec2<f32>(o));
            g += glow[q.y * s.x + q.x].rgb * w.x * w.y;
        }
        c = c * (1.0 - p.glare) + g * p.glare;
    }
    c *= p.exposure;
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let kept = c * (curve(l) / max(l, 1e-6));
    let each = vec3<f32>(curve(c.x), curve(c.y), curve(c.z));
    let m = clamp(mix(each, kept, 0.6), vec3<f32>(0.0), vec3<f32>(1.0));
    var out = vec3<f32>(screen(m.x), screen(m.y), screen(m.z));
    // Two dice hide the steps of ten bits.
    for (var i = 0u; i < 3u; i++) {
        let n = hash(id.x, id.y, p.seed * 6u + i) + hash(id.x, id.y, p.seed * 6u + i + 3u) - 1.0;
        out[i] = clamp(out[i] * 1023.0 + 0.5 + n * 0.5, 0.0, 1023.0);
    }
    shown[k] = (u32(out.x) << 20u) | (u32(out.y) << 10u) | u32(out.z);
}
