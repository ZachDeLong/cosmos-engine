//! Decoration for moons that hit something: a flash, a fast jet, a curtain of dust and
//! molten rock, and the light of all that on what is near by (ADR-040).
//!
//! Everything here is a function of the [`Impact`] and the simulated time since
//! it, so pausing, slow motion, a replay and a seek all show the same picture.
//! It reads the simulation and never changes it: the tracers do not feel it. The
//! pieces follow orbits about the planet, or about the moon if they are too slow to
//! leave it. The card works all of them out anew for each picture
//! (`shaders/cosmos-draw/src/impact.rs`, which also says in which order things are drawn).

use super::{DEPTH_FORMAT, FAR, FrameUniform, HDR_FORMAT};
use cosmos_core::Vec3;
use cosmos_core::scenario::{RING_MOON_A, RING_PLANET_MASS, RING_R_MAX, RING_R_MIN};
use cosmos_reference::kepler::kepler_drift;
use cosmos_reference::moons::{IMPACT_STEPS, Impact, MOON_DISC, Moons, disc_radius};
use wgpu::ShaderStages as At;

/// Most hits drawn at once, the newest; most balls that hide dust and are lit.
const HITS: usize = 4;
const BALLS: usize = 9;
/// Vectors of a hit, of a piece and of all the shader is told.
const HIT: usize = 12;
const PIECE: usize = 3;
const SCENE: usize = 11 + HITS * HIT + 2 * BALLS;
/// Of the pieces of dust only every so many-th casts a shadow.
const SHADOW_STEP: u32 = 4;
/// Pieces of dust of a hit at best. With fewer each is wider.
const MANY: f64 = 159_744.0;
/// Pixels across the map of the clouds' shadows: two by two tiles.
const SHADE: u32 = 256;
/// ½ μ v² of a usual hit: two moons as heavy as the ring's own at 0.28.
const USUAL_ENERGY: f64 = 2e-7;
/// How dense the dust is, and how strong the light of a usual hit.
const DUST: f64 = 26.0;
const FLASH: f64 = 0.16;
const GLOW: f64 = 0.12;
const EMBERS: f64 = 0.012;
/// From when to when after a hit the soft cloud becomes single grains, in the ring's time:
/// about 1.4 to 3.4 seconds at the pace the game opens with.
const CLEARS: [f64; 2] = [0.26, 0.64];
/// How long the moon that ends still sinks into the other, for the eye only: three pictures.
const SINKS: f64 = 0.0095;

/// One hit as the shader reads it: its `Hit`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit([[f32; 4]; HIT]);

fn four(v: Vec3, w: f64) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, w as f32]
}

fn unit(v: Vec3) -> Vec3 {
    let n = v.norm();
    if n > 0.0 { v / n } else { Vec3::ZERO }
}

/// Along an orbit about the planet, or straight on if it is not bound.
fn fly(r: Vec3, v: Vec3, time: f64) -> Vec3 {
    match kepler_drift(RING_PLANET_MASS, r, v, time) {
        Ok((r, ..)) => r,
        Err(_) => r + v * time,
    }
}

fn ease(from: f64, to: f64, x: f64) -> f64 {
    let x = ((x - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// How large a hit looks: 1 for a usual one, by the cube root of its energy,
/// within limits.
pub fn size(i: &Impact) -> f64 {
    (i.energy / USUAL_ENERGY).cbrt().clamp(0.35, 2.6)
}

/// How hot what flies off is, 0 to 1. A slow merger only glows dark red.
fn heat(speed: f64) -> f64 {
    (speed / 0.55).powf(0.55).clamp(0.10, 1.0)
}

/// Kilometres a second for the ring's unit of speed, if the planet were Saturn: 60,268 km for its
/// disc, and its mass.
const KMS: f64 = 13.74;

/// How much ice that hits ice at this speed glows, 0 to 1. A shock at 4 km/s heats it to some
/// 690 K and one at 8 to 2,100 (tables of water, research/notes/true-rock.md), and next to ice in
/// the Sun nothing is seen to glow below some 1,250 K. So moons that meet as they do in the
/// opening, at 4.8 km/s, throw up white powder in the Sun and no light
/// (research/notes/ring-contact.md).
pub fn glows(speed: f64) -> f64 {
    let kelvin = 690.0 * (speed * KMS / 4.0).powf(1.6);
    ease(1250.0, 2600.0, kelvin)
}

/// Of two moons that are one of mass `gm` now, which share came with the one that ended.
fn share(i: &Impact, gm: f64) -> f64 {
    let shared = 2.0 * i.energy / i.speed.norm2().max(1e-6);
    let share = 0.5 - 0.5 * (1.0 - 4.0 * shared / gm.max(1e-12)).max(0.0).sqrt();
    share.clamp(0.0, 0.5)
}

/// What is to be drawn of one hit `age` after it. `now`: the moon it went into, if that
/// is still there. `None` before it and once nothing is left.
fn hit(i: &Impact, age: f64, now: Option<(Vec3, f64)>) -> Option<Hit> {
    let period = std::f64::consts::TAU * RING_MOON_A.powf(1.5);
    let t = age / period;
    // The run forgets it after so long; before that it has to be gone.
    let last = IMPACT_STEPS as f64 / 39.2;
    let left = 1.0 - ease(0.45 * last, 0.96 * last, t);
    if t < 0.0 || left <= 0.0 {
        return None;
    }
    let planet = i.into.is_none();
    let speed = i.speed.norm().max(1e-3);
    let way = unit(i.speed);
    let graze = i.graze();
    let (centre, gm) = match now {
        Some(n) if !planet => n,
        _ if planet => (i.r, 0.0),
        _ => (fly(i.r, i.v, age), 1e-5),
    };
    let share = if planet { 0.0 } else { share(i, gm) };
    let small = match planet {
        true => disc_radius(2.0 * i.energy / (speed * speed)),
        false => disc_radius(share * gm),
    };
    // Clouds of the planet burn, ice on ice hardly ever.
    let hot = heat(speed) * if planet { 1.0 } else { glows(speed) };
    let wide = small * (0.55 + 0.45 * size(i).min(2.0)) * if planet { 1.5 } else { 1.0 };
    let normal = if i.normal.norm() > 0.0 {
        i.normal
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let forwards = ease(0.35, 0.90, graze) * if planet { 0.35 } else { 1.0 };
    // The curtain is the wider the more alike the two are: then it is what is squeezed out
    // all round between them.
    let lean = if planet { 0.80 } else { 0.85 + 0.5 * share };
    let body = if planet { 0.0 } else { disc_radius(gm) };
    // Its light: a flash that is over at once, and what is molten glows on.
    let bright = (small / MOON_DISC).powi(2) * hot.powi(3) * (0.35 + 0.65 * (1.0 - graze * graze));
    let flash = FLASH * bright * (-age / 0.030).exp();
    let long = if planet { 2.0 } else { 1.0 };
    let glow = GLOW * (-age / (0.14 * long)).exp() + EMBERS * (-age / (0.40 * long)).exp();
    let glow = bright * glow;
    let color = |c: [f64; 3], by: f64| Vec3::new(c[0], c[1], c[2]) * by;
    let shine = color([1.0, 0.90, 0.76], flash) + color([1.0, 0.46, 0.17], glow);
    let lamp = wide * (0.9 + 1.4 * (1.0 - (-age / 0.12).exp()));
    let from = centre + normal * (body + 0.5 * lamp);
    let middle = match planet {
        true => i.pos + normal * (0.3 * speed * age),
        false => fly(i.r, i.v, age),
    };
    let hull = (4.0 * wide + 0.95 * speed * age).min(0.75);
    // What flies off the planet is far apart sooner.
    let [from_then, to_then] = CLEARS.map(|t| if planet { 0.45 * t } else { t });
    let soft = 1.0 - ease(from_then, to_then, age);
    let there = 0.12 + 0.88 * (1.0 - ease(0.5 * to_then, 0.7 * last * period, age));
    // How far off its light on the ring is a fiftieth of the Sun's, and its shadow falls.
    let lit = (45.0 * (flash + glow)).sqrt().min(2.0);
    let dark = if soft > 0.0 { 2.5 * hull } else { 0.0 };
    let reach = 5.0 * wide + 2.6 * speed * age;
    Some(Hit([
        four(i.pos, age),
        four(i.v, (i.id % 61) as f64 + 1.0),
        four(normal, lean),
        four(way, speed),
        four(i.r, body),
        four(centre, gm),
        [forwards as f32, share as f32, hot as f32, wide as f32],
        [
            (DUST * wide * wide) as f32,
            left as f32,
            if planet { 1.0 } else { 0.0 },
            0.16,
        ],
        four(from, lamp),
        four(shine, 0.0),
        four(middle, hull),
        [
            soft as f32,
            there as f32,
            lit.max(dark) as f32,
            reach as f32,
        ],
    ]))
}

/// All there is to draw `tau` past the step `moons` are at, newest first.
/// `then` is `moons.at(tau)`.
pub fn scene(then: &Moons, tau: f64) -> Vec<Hit> {
    // `at` has gone through the whole steps of `tau` already.
    let rest = (tau / then.dt).fract() * then.dt;
    let one = |i: &Impact| {
        let into = then.list.iter().find(|m| Some(m.id) == i.into);
        hit(i, i.age(then.dt, rest), into.map(|m| (m.r, m.gm)))
    };
    then.impacts
        .iter()
        .rev()
        .filter_map(one)
        .take(HITS)
        .collect()
}

/// Two moons that have just become one, as they are drawn for three more pictures: the one
/// sinks into the other, or it would be gone at once. In the run they are one already.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sinks {
    /// The one that is left, and from where and how large it grows to what it is.
    pub into: u32,
    pub from: Vec3,
    pub radius: f64,
    /// The other.
    pub id: u32,
    pub at: Vec3,
    pub small: f64,
}

/// All that do so `tau` past the step `then` was made from. See [`scene`].
pub fn sinking(then: &Moons, tau: f64) -> Vec<Sinks> {
    let rest = (tau / then.dt).fract() * then.dt;
    let one = |i: &Impact| {
        let age = i.age(then.dt, rest);
        let m = then.list.iter().find(|m| Some(m.id) == i.into)?;
        let x = age / SINKS;
        if !(0.0..1.0).contains(&x) || m.gm <= 0.0 || i.speed.norm() <= 0.0 {
            return None;
        }
        let share = share(i, m.gm);
        let (large, small) = (disc_radius((1.0 - share) * m.gm), disc_radius(share * m.gm));
        let left = 1.0 - ease(0.0, 1.0, x);
        let from = (i.pos - i.r) - i.normal * large;
        let at = (i.pos - i.r) + i.normal * small;
        Some(Sinks {
            into: m.id,
            from: m.r + from * left,
            radius: disc_radius(m.gm) + (large - disc_radius(m.gm)) * left,
            id: i.id,
            at: m.r + at * left,
            small,
        })
    };
    then.impacts.iter().filter_map(one).collect()
}

/// What the hits light up and are hidden by, in the ring's axes and units.
#[derive(Clone, Debug, Default)]
pub struct Around {
    /// Towards the Sun.
    pub sun: glam::Vec3,
    /// Middle, radius and plain colour. The planet is the first.
    pub balls: Vec<([f32; 3], f32, [f32; 3])>,
}

/// How much is drawn of a hit.
#[derive(Clone, Copy, Debug)]
struct Grade {
    dust: u32,
    single: u32,
    /// Pixels of the picture for one of the dust's.
    coarse: u32,
    /// Pixels that all pieces of dust together may fill in it.
    fill: f64,
    /// Whether all dust is drawn before the ring, which saves one picture of it.
    simple: bool,
}

impl Grade {
    fn of(device: &wgpu::Device) -> Self {
        match device.adapter_info().device_type {
            wgpu::DeviceType::DiscreteGpu => Self {
                dust: MANY as u32,
                single: 12_000,
                coarse: 2,
                fill: 12e6,
                simple: false,
            },
            _ => Self {
                dust: 23_552,
                single: 1_600,
                coarse: 4,
                fill: 2.2e6,
                simple: true,
            },
        }
    }
}

struct Clouds {
    behind: wgpu::TextureView,
    front: wgpu::TextureView,
    depth: wgpu::TextureView,
    veils: [wgpu::BindGroup; 2],
    size: (u32, u32),
    of: (u32, u32),
}

/// The part of a picture of 1 by 1 that the dust of all hits can lie in: left, top, right,
/// bottom.
fn part_of(hits: &[Hit], view: &glam::Mat4) -> [f32; 4] {
    let mut out = [1.0f32, 1.0, 0.0, 0.0];
    for h in hits.iter().filter(|h| h.0[11][0] > 0.0) {
        let (at, reach) = (glam::Vec3::from_slice(&h.0[10]), h.0[11][3]);
        for k in 0..8 {
            let side = |bit: u32| if k >> bit & 1 == 0 { -reach } else { reach };
            let p = *view * (at + glam::vec3(side(0), side(1), side(2))).extend(1.0);
            // Beside or behind the camera: anywhere.
            if p.w <= 1e-4 {
                return [0.0, 0.0, 1.0, 1.0];
            }
            let (x, y) = (0.5 + 0.5 * p.x / p.w, 0.5 - 0.5 * p.y / p.w);
            out[0] = out[0].min(x.clamp(0.0, 1.0));
            out[1] = out[1].min(y.clamp(0.0, 1.0));
            out[2] = out[2].max(x.clamp(0.0, 1.0));
            out[3] = out[3].max(y.clamp(0.0, 1.0));
        }
    }
    out
}

/// Draw only in that part of a picture of `size`. `false` if there is none of it.
fn only(pass: &mut wgpu::RenderPass, part: [f32; 4], size: (u32, u32)) -> bool {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let (x, y) = ((part[0] * w) as u32, (part[1] * h) as u32);
    let right = ((part[2] * w).ceil() as u32).min(size.0);
    let bottom = ((part[3] * h).ceil() as u32).min(size.1);
    if right <= x || bottom <= y {
        return false;
    }
    pass.set_scissor_rect(x, y, right - x, bottom - y);
    true
}

/// The passes that draw them: [`ImpactPass::prepare`] before the scene's own, the others
/// within it.
pub struct ImpactPass {
    grade: Grade,
    uniform: wgpu::Buffer,
    shade: wgpu::TextureView,
    clouds: Option<Clouds>,
    veil_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    fly_bind: wgpu::BindGroup,
    piece_bind: wgpu::BindGroup,
    cloud_bind: wgpu::BindGroup,
    lit_bind: wgpu::BindGroup,
    fly: wgpu::ComputePipeline,
    shade_pipe: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    cloud: wgpu::RenderPipeline,
    veil: wgpu::RenderPipeline,
    under: wgpu::RenderPipeline,
    lit: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    drop: wgpu::RenderPipeline,
    grain: wgpu::RenderPipeline,
    flash: wgpu::RenderPipeline,
    hits: Vec<Hit>,
    around: Around,
    /// Pieces of dust of each hit in this picture, how many of them are drawn as a cloud,
    /// and which part of the picture that can lie in.
    dust: u32,
    soft: u32,
    part: [f32; 4],
}

fn entry(binding: u32, visibility: At, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

fn buffer(ty: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

const PICTURE: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: true },
    view_dimension: wgpu::TextureViewDimension::D2,
    multisampled: false,
};
const SAMPLER: wgpu::BindingType = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);

/// The new times one factor of its own, and what is there times the other.
fn mix(new: wgpu::BlendFactor, old: wgpu::BlendFactor) -> wgpu::BlendState {
    let one = wgpu::BlendComponent {
        src_factor: new,
        dst_factor: old,
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::BlendState {
        color: one,
        alpha: one,
    }
}

/// Entry points of a drawing, and what it draws into: so many pictures, and a depth that
/// is written to or not.
struct Way<'a> {
    names: [&'a str; 2],
    blend: wgpu::BlendState,
    pictures: usize,
    depth: Option<(bool, wgpu::CompareFunction)>,
}

fn render(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    way: Way,
) -> wgpu::RenderPipeline {
    let [vs, fs] = way.names;
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(fs),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let target = Some(wgpu::ColorTargetState {
        format: HDR_FORMAT,
        blend: Some(way.blend),
        write_mask: wgpu::ColorWrites::ALL,
    });
    let targets = vec![target; way.pictures];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vs),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        primitive: Default::default(),
        depth_stencil: way.depth.map(|(write, compare)| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn picture(
    device: &wgpu::Device,
    label: &str,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let read = match format {
        DEPTH_FORMAT => wgpu::TextureUsages::empty(),
        _ => wgpu::TextureUsages::TEXTURE_BINDING,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | read,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

fn bind<const N: usize>(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    all: [(u32, wgpu::BindingResource); N],
) -> wgpu::BindGroup {
    let entries = all.map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("impacts"),
        layout,
        entries: &entries,
    })
}

impl ImpactPass {
    pub fn new(device: &wgpu::Device, module: &wgpu::ShaderModule) -> Self {
        let grade = Grade::of(device);
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("impacts"),
                entries,
            })
        };
        let all = At::VERTEX_FRAGMENT;
        let frame = |to| entry(0, to, buffer(wgpu::BufferBindingType::Uniform));
        let pieces = |to, read_only| {
            let ty = wgpu::BufferBindingType::Storage { read_only };
            entry(1, to, buffer(ty))
        };
        let fly_layout = layout(&[frame(At::COMPUTE), pieces(At::COMPUTE, false)]);
        let piece_layout = layout(&[frame(all), pieces(At::VERTEX, true)]);
        let cloud_layout = layout(&[
            frame(all),
            pieces(At::VERTEX, true),
            entry(2, At::VERTEX, PICTURE),
            entry(3, At::VERTEX, SAMPLER),
        ]);
        let veil_layout = layout(&[
            frame(all),
            entry(1, At::FRAGMENT, PICTURE),
            entry(3, At::FRAGMENT, SAMPLER),
        ]);
        let make = |label, size: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage,
                mapped_at_creation: false,
            })
        };
        let uniform = make(
            "impacts",
            SCENE * 16,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        // There from the start, so that the first hit does not wait for it.
        let each = (grade.dust + grade.single) as usize;
        let storage = make(
            "pieces of impacts",
            HITS * each * PIECE * 16,
            wgpu::BufferUsages::STORAGE,
        );
        let shade = picture(device, "shadow of dust", (SHADE, SHADE), HDR_FORMAT);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (scene, all) = (
            || uniform.as_entire_binding(),
            || storage.as_entire_binding(),
        );
        let map = || wgpu::BindingResource::TextureView(&shade);
        let smooth = || wgpu::BindingResource::Sampler(&sampler);
        let fly_bind = bind(device, &fly_layout, [(0, scene()), (1, all())]);
        let piece_bind = bind(device, &piece_layout, [(0, scene()), (1, all())]);
        let cloud_bind = bind(
            device,
            &cloud_layout,
            [(0, scene()), (1, all()), (2, map()), (3, smooth())],
        );
        let lit_bind = bind(
            device,
            &veil_layout,
            [(0, scene()), (1, map()), (3, smooth())],
        );
        let fly = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("fly_cs"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("fly_cs"),
                    bind_group_layouts: &[Some(&fly_layout)],
                    immediate_size: 0,
                }),
            ),
            module,
            entry_point: Some("fly_cs"),
            compilation_options: Default::default(),
            cache: None,
        });
        use wgpu::BlendFactor::{One, OneMinusSrcAlpha, Src, Zero};
        let (always, near) = (
            wgpu::CompareFunction::Always,
            wgpu::CompareFunction::GreaterEqual,
        );
        let add = mix(One, One);
        // Of the scene's own pass: its depth is there, and stays as it is.
        let over = |layout, names, blend, compare| {
            let way = Way {
                names,
                blend,
                pictures: 1,
                depth: Some((false, compare)),
            };
            render(device, module, layout, way)
        };
        let shade_way = Way {
            names: ["shade_vs", "shade_fs"],
            blend: add,
            pictures: 1,
            depth: None,
        };
        let solid_way = Way {
            names: ["solid_vs", "solid_fs"],
            blend: add,
            pictures: 0,
            depth: Some((true, always)),
        };
        let cloud_way = Way {
            names: ["cloud_vs", "cloud_fs"],
            blend: add,
            pictures: 2,
            depth: Some((false, near)),
        };
        Self {
            grade,
            shade_pipe: render(device, module, &piece_layout, shade_way),
            solid: render(device, module, &piece_layout, solid_way),
            cloud: render(device, module, &cloud_layout, cloud_way),
            veil: over(
                &veil_layout,
                ["tone_vs", "veil_fs"],
                mix(One, OneMinusSrcAlpha),
                always,
            ),
            under: over(
                &veil_layout,
                ["tone_vs", "under_fs"],
                mix(One, OneMinusSrcAlpha),
                always,
            ),
            lit: over(&veil_layout, ["lit_vs", "lit_fs"], mix(Zero, Src), always),
            glow: over(&piece_layout, ["glow_vs", "glow_fs"], add, always),
            drop: over(&piece_layout, ["drop_vs", "drop_fs"], add, always),
            grain: over(
                &piece_layout,
                ["grain_vs", "grain_fs"],
                mix(One, OneMinusSrcAlpha),
                always,
            ),
            flash: over(&piece_layout, ["flash_vs", "flash_fs"], add, always),
            uniform,
            shade,
            clouds: None,
            veil_layout,
            sampler,
            fly_bind,
            piece_bind,
            cloud_bind,
            lit_bind,
            fly,
            hits: vec![],
            around: Around::default(),
            dust: grade.dust,
            soft: grade.dust,
            part: [0.0, 0.0, 1.0, 1.0],
        }
    }

    /// What there is to draw from now on.
    pub fn set(&mut self, hits: Vec<Hit>, around: Around) {
        (self.hits, self.around) = (hits, around);
    }

    fn make_room(&mut self, device: &wgpu::Device, of: (u32, u32)) {
        if self.clouds.as_ref().is_some_and(|c| c.of == of) {
            return;
        }
        let part = |x: u32| x.div_ceil(self.grade.coarse).max(1);
        let size = (part(of.0), part(of.1));
        let one = |label| picture(device, label, size, HDR_FORMAT);
        let (behind, front) = (one("dust behind the ring"), one("dust before the ring"));
        let veil = |view| {
            let all = [
                (0, self.uniform.as_entire_binding()),
                (1, wgpu::BindingResource::TextureView(view)),
                (3, wgpu::BindingResource::Sampler(&self.sampler)),
            ];
            bind(device, &self.veil_layout, all)
        };
        self.clouds = Some(Clouds {
            veils: [veil(&behind), veil(&front)],
            depth: picture(device, "solid before dust", size, DEPTH_FORMAT),
            behind,
            front,
            size,
            of,
        });
    }

    /// How many pieces of dust each hit gets. They are larger the closer the camera is
    /// and the farther they are apart: then fewer do, and no picture takes too long.
    fn pieces(&self, eye: glam::Vec3, scale: f32) -> u32 {
        let area = |h: &Hit| {
            let (at, hull) = (&h.0[0], &h.0[10]);
            let away = (glam::Vec3::from_slice(hull) - eye)
                .length()
                .max(0.5 * hull[3]);
            // About where the middle one of them has got to.
            let gone = 0.35 * h.0[3][3] * at[3];
            let wide = 0.022 * h.0[6][3] + 0.042 * gone;
            let long = (wide * wide + (0.08 * gone).powi(2)).sqrt();
            let pixel = (scale / away) as f64;
            let some = if h.0[11][0] > 0.0 { 4.0 } else { 0.0 };
            some * (wide as f64 * pixel).max(0.9) * (long as f64 * pixel).max(0.9)
        };
        let all: f64 = self.hits.iter().map(area).sum();
        // Each is the wider the fewer there are, see `wider`.
        let share = (self.grade.fill / (all * MANY).max(1e-9)).min(1.0);
        let n = (MANY * share * share).min(self.grade.dust as f64) as u32;
        let least = (self.grade.dust / 256 / 48).max(4);
        (n / 256).clamp(least, self.grade.dust / 256) * 256
    }

    /// Fewer pieces are wider, so that no gaps come between them.
    fn wider(&self) -> f32 {
        let share = MANY as f32 / self.soft as f32;
        share.powf(0.25).clamp(1.0, 3.5)
    }

    /// Work out this picture's pieces and add up the dust. Before the scene's pass.
    pub fn prepare(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        frame: &FrameUniform,
        size: (u32, u32),
    ) {
        self.make_room(device, size);
        if self.hits.is_empty() {
            return;
        }
        let eye = frame.eye();
        let tan = [0, 1].map(|k| frame.view_proj.row(k).truncate().length_recip());
        let small = self.clouds.as_ref().expect("just made").size;
        let scale = small.1 as f32 / (2.0 * tan[1]);
        self.soft = self.pieces(eye, scale);
        let grains = self.hits.iter().any(|h| h.0[11][0] < 1.0);
        self.dust = if grains { self.grade.dust } else { self.soft };
        self.part = part_of(&self.hits, &frame.view_proj);
        let (dust, single) = (self.dust, self.grade.single);
        let count = self.hits.len() as u32;
        let words = self.words(frame, eye, tan, (size, small), scale);
        let bytes: Vec<u8> = words
            .iter()
            .flatten()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        queue.write_buffer(&self.uniform, 0, &bytes);

        let clouds = self.clouds.as_ref().expect("just made");
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("pieces of impacts"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.fly);
            pass.set_bind_group(0, &self.fly_bind, &[]);
            pass.dispatch_workgroups(((dust + single) * count).div_ceil(64), 1, 1);
        }
        // The map of the shadows is read as long as anything is drawn: it is cleared once more.
        let soft = self.is_soft();
        let clear = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow of dust"),
                color_attachments: &[clear(&self.shade)],
                ..Default::default()
            });
            pass.set_pipeline(&self.shade_pipe);
            pass.set_bind_group(0, &self.piece_bind, &[]);
            if soft {
                pass.draw(0..6, 0..self.soft / SHADOW_STEP * count);
            }
        }
        if !soft {
            return;
        }
        let depth = |load, store| {
            Some(wgpu::RenderPassDepthStencilAttachment {
                view: &clouds.depth,
                depth_ops: Some(wgpu::Operations { load, store }),
                stencil_ops: None,
            })
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("solid before dust"),
                depth_stencil_attachment: depth(wgpu::LoadOp::Clear(FAR), wgpu::StoreOp::Store),
                ..Default::default()
            });
            pass.set_pipeline(&self.solid);
            pass.set_bind_group(0, &self.piece_bind, &[]);
            if only(&mut pass, self.part, small) {
                pass.draw(0..3, 0..1);
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("dust"),
            color_attachments: &[clear(&clouds.behind), clear(&clouds.front)],
            depth_stencil_attachment: depth(wgpu::LoadOp::Load, wgpu::StoreOp::Discard),
            ..Default::default()
        });
        pass.set_pipeline(&self.cloud);
        pass.set_bind_group(0, &self.cloud_bind, &[]);
        if only(&mut pass, self.part, small) {
            pass.draw(0..6, 0..self.soft * count);
        }
    }

    /// The shader's `Scene`.
    fn words(
        &self,
        frame: &FrameUniform,
        eye: glam::Vec3,
        tan: [f32; 2],
        (size, small): ((u32, u32), (u32, u32)),
        scale: f32,
    ) -> Vec<[f32; 4]> {
        let four = |v: glam::Vec3, w: f32| [v.x, v.y, v.z, w];
        let mut out = frame.view_proj.to_cols_array_2d().to_vec();
        out.extend([
            four(frame.right, tan[0]),
            four(frame.up, tan[1]),
            four(eye, scale),
            four(self.around.sun, self.hits.len() as f32),
            [
                size.0 as f32,
                size.1 as f32,
                self.dust as f32,
                self.grade.single as f32,
            ],
            [
                RING_R_MIN as f32,
                RING_R_MAX as f32,
                small.0 as f32,
                small.1 as f32,
            ],
            [0.70, 0.62, 0.50, self.wider()],
        ]);
        for k in 0..HITS {
            let mut one = self.hits.get(k).map_or([[0.0; 4]; HIT], |h| h.0);
            one[7][0] /= self.dust as f32;
            out.extend(one);
        }
        let balls = &self.around.balls;
        let ball = |k: usize| balls.get(k).copied().unwrap_or_default();
        out.extend((0..BALLS).map(|k| {
            let ([x, y, z], radius, _) = ball(k);
            [x, y, z, radius]
        }));
        out.extend((0..BALLS).map(|k| {
            let (_, _, [r, g, b]) = ball(k);
            let extra = [self.soft as f32, if self.grade.simple { 1.0 } else { 0.0 }];
            [r, g, b, extra.get(k).copied().unwrap_or(0.0)]
        }));
        out
    }

    fn draw_with(
        &self,
        pass: &mut wgpu::RenderPass,
        (pipe, bind): (&wgpu::RenderPipeline, &wgpu::BindGroup),
        vertices: u32,
        count: u32,
    ) {
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..vertices, 0..count);
    }

    /// Whether anything is still a cloud.
    fn is_soft(&self) -> bool {
        self.hits.iter().any(|h| h.0[11][0] > 0.0)
    }

    /// The dust behind or before the ring over what is there, where any can be.
    fn veil(&self, pass: &mut wgpu::RenderPass, pipe: &wgpu::RenderPipeline, which: usize) {
        let Some(clouds) = &self.clouds else { return };
        if self.is_soft() && only(pass, self.part, clouds.of) {
            self.draw_with(pass, (pipe, &clouds.veils[which]), 3, 1);
            pass.set_scissor_rect(0, 0, clouds.of.0, clouds.of.1);
        }
    }

    /// Once the planet and the moons are drawn: the light of the hits on them, and the
    /// dust behind the ring, which may be drawn already.
    pub fn draw_behind(&self, pass: &mut wgpu::RenderPass, ring_is_there: bool) {
        if self.clouds.is_none() || self.hits.is_empty() {
            return;
        }
        let balls = self.around.balls.len().min(BALLS) as u32;
        self.draw_with(pass, (&self.glow, &self.piece_bind), 6, balls);
        if !self.grade.simple {
            let pipe = if ring_is_there {
                &self.under
            } else {
                &self.veil
            };
            self.veil(pass, pipe, 0);
        }
    }

    /// Once the ring is drawn: its light and shadow from the hits, and all that stands
    /// before it.
    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        if self.clouds.is_none() || self.hits.is_empty() {
            return;
        }
        let count = self.hits.len() as u32;
        self.draw_with(pass, (&self.lit, &self.lit_bind), 6, count);
        self.veil(pass, &self.veil, 1);
        if self.hits.iter().any(|h| h.0[11][0] < 1.0) {
            let all = self.dust * count;
            self.draw_with(pass, (&self.grain, &self.piece_bind), 6, all);
        }
        let single = self.grade.single * count;
        self.draw_with(pass, (&self.drop, &self.piece_bind), 6, single);
        self.draw_with(pass, (&self.flash, &self.piece_bind), 6, count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_reference::moons::Moon;

    const DT: f64 = 0.16;

    /// Two moons that touch within the first few steps, `aside` radii off
    /// centre.
    fn crash(aside: f64) -> Moons {
        crash_at(0.3, aside)
    }

    fn crash_at(speed: f64, aside: f64) -> Moons {
        let a = Moon::circular(0, 1e-5, Vec3::new(0.7, 0.0, 0.0), 1.0);
        let r = a.r + Vec3::new(0.08, aside * MOON_DISC, 0.0);
        let v = a.v - Vec3::new(speed, 0.0, 0.0);
        let b = Moon { id: 1, r, v, ..a };
        Moons::new(1.0, DT, vec![a, b])
    }

    fn finite(all: &[Hit]) -> bool {
        all.iter()
            .flat_map(|h| h.0.as_flattened())
            .all(|x| x.is_finite())
    }

    /// The shader's own way along an orbit.
    mod card {
        use glam::{Vec2, Vec3, vec2};
        include!("../../../shaders/cosmos-draw/src/orbit.rs");

        pub fn falls(mu: f32, r: Vec3, v: Vec3, radius: f32) -> f32 {
            falls_after(mu, r, v, radius)
        }

        pub fn fly(mu: f32, r: Vec3, v: Vec3, t: f32) -> (Vec3, Vec3) {
            let mut new = Vec3::ZERO;
            let r = drift(mu, r, v, t, &mut new);
            (r, new)
        }
    }

    /// The pieces fly as the reference says, about the planet and about a moon, and those
    /// that are not bound as energy and spin say.
    #[test]
    fn pieces_are_on_true_orbits() {
        let mut most = 0.0f64;
        for mu in [1.0f64, 1.4e-5] {
            let r0 = if mu == 1.0 { 0.7 } else { 0.025 };
            let around = (mu / r0).sqrt();
            for k in 0..600 {
                let a = k as f64 * 0.7;
                let r = Vec3::new(r0 * a.cos(), r0 * a.sin(), 0.05 * r0 * (a * 3.1).sin());
                let much = 0.1 + 2.4 * (k as f64 * 0.618).fract();
                let way = Vec3::new((a * 1.7).cos(), (a * 1.7).sin(), 0.8 * (a * 2.3).sin());
                let v = way * (much * around);
                let period = std::f64::consts::TAU * r0 / around;
                let t = period * 1.3 * (k as f64 * 0.377).fract();
                let g = |v: Vec3| glam::DVec3::new(v.x, v.y, v.z);
                let (p, w) = card::fly(mu as f32, g(r).as_vec3(), g(v).as_vec3(), t as f32);
                assert!(p.is_finite() && w.is_finite(), "{r:?} {v:?} {t}");
                let (p, w) = (p.as_dvec3(), w.as_dvec3());
                let miss = match kepler_drift(mu, r, v, t) {
                    // One that goes almost through the middle has come down long ago.
                    Ok(_) if g(r).cross(g(v)).length() < 0.25 * r0 * around => continue,
                    Ok((to, ..)) => (p - g(to)).length() / r0,
                    Err(_) => {
                        let energy = |r: glam::DVec3, v: glam::DVec3| {
                            (0.5 * v.length_squared() - mu / r.length()) / (around * around)
                        };
                        let spin = (g(r).cross(g(v)) - p.cross(w)).length() / (r0 * around);
                        (energy(g(r), g(v)) - energy(p, w)).abs() + spin
                    }
                };
                most = most.max(miss);
                assert!(miss < 2e-3, "{mu} {k}: {miss:e}");
            }
        }
        // One that comes down does so when it is said to.
        for k in 0..200 {
            let up = 0.2 + 0.9 * (k as f64 * 0.618).fract();
            let r = Vec3::new(0.3, 0.0, 0.0);
            let v = Vec3::new(up, 0.7 * (k as f64).sin(), 0.4);
            let g = |v: Vec3| glam::Vec3::new(v.x as f32, v.y as f32, v.z as f32);
            let t = card::falls(1.0, g(r), g(v), 0.3) as f64;
            // The reference does not find so long a way at once.
            let (mut at, mut on, mut half) = (r, v, r);
            for k in 0..32 {
                (at, on, _) = kepler_drift(1.0, at, on, t / 32.0).unwrap();
                half = if k == 15 { at } else { half };
            }
            assert!(t > 0.0 && (at.norm() - 0.3).abs() < 1e-3, "{k}: {t} {at:?}");
            assert!(half.norm() > 0.3);
        }
        println!("at most {most:.1e} of the distance off");
    }

    /// Ice that meets ice at 4.8 km/s, as in the opening, is some 920 K hot in the shock and gives
    /// no light that one could see beside ice in the Sun: no flash, no glow, nothing molten.
    #[test]
    fn slow_moons_of_ice_meet_without_a_flash() {
        assert_eq!((glows(0.30), glows(0.35)), (0.0, 0.0));
        assert!(glows(0.45) < 0.25 && glows(1.0) > 0.99);
        let m = crash(0.5);
        for age in [1e-6, 0.01, 0.1, 0.5] {
            let tau = m.at(DT * 0.999).impacts[0].at * DT + age;
            let all = scene(&m.at(tau), tau);
            let Hit(h) = all[0];
            assert_eq!((h[9], h[6][2]), ([0.0; 4], 0.0), "{h:?}");
            // The powder is there all the same.
            assert!(h[7][0] > 0.0);
        }
    }

    /// Nothing is drawn before the discs touch, and the flash of a fast hit is there at once.
    #[test]
    fn the_flash_comes_with_the_merger() {
        let m = crash_at(1.0, 0.5);
        let after = |tau: f64| {
            let then = m.at(tau);
            (then.list.len(), scene(&then, tau))
        };
        let touch = m.at(DT * 0.999).impacts[0].at * DT;
        let (moons, before) = after(touch - 1e-6);
        assert_eq!((moons, before.len()), (2, 0));
        let (moons, flash) = after(touch + 1e-6);
        assert!(moons == 1 && flash.len() == 1 && finite(&flash));
        let light = |h: &Hit| h.0[9][0];
        // It is brightest at once, and soon over.
        for (age, less) in [(0.06, 2.5), (0.3, 10.0)] {
            let (_, later) = after(touch + age);
            assert!(light(&flash[0]) > less * light(&later[0]), "{flash:?}");
        }
    }

    /// The moon that ends sinks into the other for a moment: from where the two touched to
    /// where the one that is left is, and never but right after a hit.
    #[test]
    fn a_moon_that_ends_sinks_in() {
        let m = crash(0.5);
        let after = |tau: f64| sinking(&m.at(tau), tau);
        let touch = m.at(DT * 0.999).impacts[0].at * DT;
        assert!(after(touch - 1e-6).is_empty() && after(touch + 1.01 * SINKS).is_empty());
        let first = after(touch + 1e-6)[0];
        let apart = |s: &Sinks| (s.at - s.from).norm();
        let discs = 2.0 * disc_radius(1e-5);
        assert!((apart(&first) - discs).abs() < 0.02 * discs, "{first:?}");
        let last = after(touch + 0.99 * SINKS)[0];
        assert!(
            apart(&last) < 0.01 * discs && last.into != last.id,
            "{last:?}"
        );
        assert!((last.radius - disc_radius(2e-5)).abs() < 1e-3 * last.radius);
    }

    /// The same simulated time gives the same picture, whichever step it is
    /// seen from, and in the end nothing is left.
    #[test]
    fn a_picture_depends_on_the_simulated_time_alone() {
        let m = crash(1.2);
        let mut stepped = m.clone();
        for k in 0..100 {
            // Quarters of a step from the state then, and from up to 9 before.
            for q in 0..4 {
                let tau = q as f64 * 0.25 * DT;
                let now = scene(&stepped.at(tau), tau);
                assert!(finite(&now));
                if k < 9 {
                    let far = k as f64 * DT + tau;
                    let same = scene(&m.at(far), far);
                    assert_eq!(same.len(), now.len(), "{k} {q}");
                    let words = |all: &[Hit]| -> Vec<f32> {
                        let all = all.iter().flat_map(|h| h.0.as_flattened());
                        all.copied().collect()
                    };
                    for (a, b) in words(&same).iter().zip(&words(&now)) {
                        assert!((a - b).abs() < 1e-4 * (1.0 + b.abs()), "{a} {b}");
                    }
                }
            }
            stepped.step();
        }
        assert!(scene(&stepped, 0.0).is_empty());
    }

    /// Harder hits are larger, faster ones hotter, and more flies on in a graze.
    #[test]
    fn hits_differ_by_speed_angle_and_size() {
        // So fast that ice glows.
        let of = |aside| {
            let mut m = crash_at(1.0, aside);
            while m.impacts.is_empty() {
                assert!(m.step().len() < 2);
            }
            m.impacts[0]
        };
        let (head_on, graze) = (of(0.0), of(1.8));
        let shape = |i: &Impact| hit(i, 0.1, Some((i.r, 2e-5))).unwrap().0[6];
        assert!(shape(&graze)[0] > 0.8 && shape(&head_on)[0] < 0.05);
        // Two alike: half of it all came with the one that ended.
        assert!((shape(&head_on)[1] - 0.5).abs() < 0.02, "{head_on:?}");
        let soft = Impact {
            energy: head_on.energy / 30.0,
            speed: head_on.speed / 30f64.sqrt(),
            ..head_on
        };
        assert!(size(&soft) < 0.6 * size(&head_on));
        assert!(shape(&soft)[2] < 0.5 * shape(&head_on)[2]);
        assert!(shape(&soft)[3] < shape(&head_on)[3]);
    }

    /// At the planet, and for moons without mass or motion, all numbers are finite.
    #[test]
    fn odd_impacts_can_be_drawn() {
        let mut fall = crash(0.0);
        fall.list[1].r = Vec3::new(0.0, 0.33, 0.0);
        fall.list[1].v = Vec3::new(0.4, -1.5, 0.0);
        let on_planet = fall.at(0.9 * DT);
        assert_eq!(on_planet.impacts[0].into, None);
        let mut still = crash(0.0);
        still.list.iter_mut().for_each(|m| m.gm = 0.0);
        still.list[1] = Moon {
            id: 1,
            ..still.list[0]
        };
        for m in [on_planet, still.at(0.5 * DT)] {
            for age in [0.0, 0.1, 2.0, 15.0] {
                let now = m.list.first().map(|m| (m.r, m.gm));
                assert!(finite(
                    &hit(&m.impacts[0], age, now).into_iter().collect::<Vec<_>>()
                ));
                assert!(finite(
                    &hit(&m.impacts[0], age, None)
                        .into_iter()
                        .collect::<Vec<_>>()
                ));
            }
        }
    }
}
