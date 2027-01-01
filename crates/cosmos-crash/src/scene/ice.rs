//! Moons of ice that break: the same order as [`Scene::picture`], with shaders of their own
//! (research/notes/ice-look.md).

use super::*;

/// The fragments of a loose piece that are drawn.
const CHIPS: f32 = 8.0;
/// Pixels of the picture for one of the fog's (`cloud::ROUGH`).
pub(super) const ROUGH: u32 = 2;
/// Pixels of the picture for a pixel of the one that says where there is fog.
const COARSE: u32 = 16;
/// So thick is the fog of a piece at most. Really it is hundreds of times as thick.
const THICK: f32 = 1.3;
/// Cells of the box along each side, where others have so many: this fog is smooth, and what
/// is finer in it is drawn along the ray. In thirty-twos.
pub(super) fn cells(others: u32) -> u32 {
    (others * 4 / 5).next_multiple_of(32)
}

/// Points for a piece at most.
const POINTS: f32 = 48.0;
/// What sends back all light is shown as this, over the maps' own 1: by the mean of Rhea's
/// map, which is ground of 0.60.
const WHITE: f32 = 0.5;
const SUN_KM: f64 = 695_700.0;
const AU_KM: f64 = 149_597_870.7;
/// Candela for a square metre of sunlit fresh ice at 1 AU.
const SUNLIT: f64 = 33_900.0;

/// How near the first thing is, over 1: coarser than elsewhere, but it can be read between its
/// pixels.
pub(super) const NEAR: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

pub struct Pipes {
    look: wgpu::ComputePipeline,
    fill: wgpu::ComputePipeline,
    light: wgpu::ComputePipeline,
    sum: wgpu::RenderPipeline,
    front: wgpu::RenderPipeline,
    shade: wgpu::RenderPipeline,
    puff: wgpu::RenderPipeline,
    reach: wgpu::RenderPipeline,
    fog: wgpu::RenderPipeline,
    over: wgpu::RenderPipeline,
    chip: wgpu::RenderPipeline,
}

impl Pipes {
    pub fn new(device: &wgpu::Device, module: &wgpu::ShaderModule) -> Self {
        let compute = |name: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        use wgpu::BlendFactor::{One, OneMinusSrcAlpha};
        use wgpu::BlendOperation::{Add, Max};
        let drawn = |vs: &str, fs: &str, format, blend: Option<_>, many: usize, points: bool| {
            let blend = blend.map(|(dst_factor, operation)| {
                let one = wgpu::BlendComponent {
                    src_factor: One,
                    dst_factor,
                    operation,
                };
                wgpu::BlendState {
                    color: one,
                    alpha: one,
                }
            });
            let target = Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: None,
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
                    targets: &vec![target; many],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: match points {
                        true => wgpu::PrimitiveTopology::PointList,
                        false => wgpu::PrimitiveTopology::TriangleList,
                    },
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let add = Some((One, Add));
        let over = Some((OneMinusSrcAlpha, Add));
        let first = |format| {
            let max = Some((One, Max));
            drawn("ice::front_vs", "surface::front_fs", format, max, 1, false)
        };
        Self {
            look: compute("ice::look_cs"),
            fill: compute("cloud::fill_cs"),
            light: compute("cloud::light_cs"),
            sum: drawn("ice::sum_vs", "bodies::sum_fs", FINE, add, 1, true),
            front: first(NEAR),
            shade: first(super::NEAR),
            puff: drawn("ice::puff_vs", "ice::puff_fs", HDR, add, 3, false),
            reach: drawn(
                "cloud::reach_vs",
                "cloud::reach_fs",
                HDR,
                Some((One, Max)),
                1,
                false,
            ),
            fog: drawn("full_vs", "cloud::fog_fs", HDR, None, 1, false),
            over: drawn("full_vs", "ice::over_fs", HDR, over, 1, false),
            chip: drawn("chips::chip_vs", "chips::chip_fs", HDR, over, 1, false),
        }
    }
}

/// What one candela on a square metre is worth in the picture, so far from the Sun: sunlit
/// fresh ice is as bright everywhere in it.
fn candela(from_sun: f64, bright_sun: f64) -> f64 {
    let ice = SUNLIT * (AU_KM / from_sun.max(1.0)).powi(2);
    0.89 * f64::from(WHITE) * bright_sun / ice
}

impl Scene {
    pub(super) fn is_ice(&self) -> bool {
        self.icy && self.ice.is_some() && self.inside.is_some()
    }

    /// What the shaders are told besides.
    pub(super) fn of_ice(&self, look: Look, at: &At, style: &Style) -> Look {
        let mut look = look;
        let from_sun = at.from_sun.max(SUN_KM);
        look.lit = Vec4::new(
            0.0,
            (SUN_KM / from_sun) as f32,
            candela(from_sun, style.bright_sun) as f32,
            WHITE,
        );
        // From the touch on the pieces show all that the globes did, and go other ways.
        look.inside.y *= (1.0 - 24.0 * look.home[2].w / 0.03).max(0.0);
        look.hit.w = self.wide[0];
        look.inside.w = 1.0;
        look.more.y = CHIPS;
        look.cells.z = POINTS;
        look.cells.w = THICK;
        for k in 0..2 {
            let map = self.inside.as_ref().and_then(|i| i.maps[k].as_ref());
            look.maps[3 * k + 2].w = map.and_then(|m| m.slopes.as_ref()).map_or(0.0, |s| s.1);
        }
        look
    }

    pub(super) fn picture_of_ice(
        &self,
        card: &Card,
        encoder: &mut wgpu::CommandEncoder,
        gas: &Gas,
        style: &Style,
    ) {
        let device = &card.device;
        let (Some(t), Some(v), Some(i), Some(p)) =
            (&self.targets, &self.volume, &self.inside, &self.ice)
        else {
            return;
        };
        use wgpu::BindingResource::{Sampler, TextureView};
        let bind = |pipe: &wgpu::RenderPipeline, set, with: &[Resource<'_>]| {
            bound(device, &pipe.get_bind_group_layout(set), with)
        };
        let compute = |pipe: &wgpu::ComputePipeline, with: &[&wgpu::Buffer]| {
            let with: Vec<_> = with.iter().map(|b| b.as_entire_binding()).collect();
            bound(device, &pipe.get_bind_group_layout(0), &with)
        };
        {
            let look = compute(
                &p.look,
                &[
                    &self.look,
                    &gas.place,
                    &gas.guess,
                    &gas.clock,
                    &gas.state,
                    &gas.dense,
                    &gas.lean,
                    &gas.tables,
                    &self.seen,
                    &self.skins,
                    &self.lists,
                    &self.args,
                    &self.bodies,
                ],
            );
            let args = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.args_pipe.get_bind_group_layout(0),
                entries: &[(0, &self.look), (11, &self.args)].map(|(binding, b)| {
                    wgpu::BindGroupEntry {
                        binding,
                        resource: b.as_entire_binding(),
                    }
                }),
            });
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&p.look);
            pass.set_bind_group(0, &look, &[]);
            pass.dispatch_workgroups(gas.count.div_ceil(64), 1, 1);
            pass.set_pipeline(&self.args_pipe);
            pass.set_bind_group(0, &args, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        self.mark(encoder, "look");
        {
            let all = buffers(&[&self.look, &self.seen, &self.bodies, &self.dye]);
            let group = bind(&p.sum, 0, &all);
            let mut pass = pass(encoder, &[&self.sums], true);
            pass.set_pipeline(&p.sum);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..gas.count);
        }
        {
            let all = [
                self.look.as_entire_binding(),
                self.bodies.as_entire_binding(),
                TextureView(&self.sums),
            ];
            let layout = self.bodies_pipe.get_bind_group_layout(0);
            let group = bound(device, &layout, &all);
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.bodies_pipe);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        self.mark(encoder, "bodies");
        for (pipe, look, to, on) in [
            (&p.front, &self.look, &t.front, true),
            (&p.shade, &self.lamp, &self.shade, style.shadows),
        ] {
            let group = bind(pipe, 0, &buffers(&[look, &self.seen, &self.lists]));
            let mut pass = pass(encoder, &[to], true);
            if on {
                pass.set_pipeline(pipe);
                pass.set_bind_group(0, &group, &[]);
                pass.draw_indirect(&self.args, 0);
            }
        }
        self.mark(encoder, "front, shade");
        {
            let all = buffers(&[&self.look, &self.seen, &self.lists, &self.dye, &self.bodies]);
            let group = bind(&p.puff, 0, &all);
            let front = bind(&p.puff, 1, &[TextureView(&t.front), Sampler(&self.smooth)]);
            for (to, args) in [(&t.sums, 16), (&t.soft, 32)] {
                let mut pass = pass(encoder, &to.each_ref(), true);
                pass.set_pipeline(&p.puff);
                pass.set_bind_group(0, &group, &[]);
                pass.set_bind_group(1, &front, &[]);
                pass.draw_indirect(&self.args, args);
            }
        }
        self.mark(encoder, "puffs");
        {
            let fill = compute(&p.fill, &[&self.look, &self.seen, &self.bodies, &v.sums]);
            let light = [
                self.look.as_entire_binding(),
                self.lamp.as_entire_binding(),
                v.sums.as_entire_binding(),
                TextureView(&self.shade),
                v.halves.as_entire_binding(),
            ];
            let light = bound(device, &p.light.get_bind_group_layout(0), &light);
            encoder.clear_buffer(&v.sums, 0, None);
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&p.fill);
            pass.set_bind_group(0, &fill, &[]);
            pass.dispatch_workgroups(gas.count.div_ceil(64), 1, 1);
            pass.set_pipeline(&p.light);
            pass.set_bind_group(0, &light, &[]);
            let n = v.cells.div_ceil(4);
            pass.dispatch_workgroups(n, n, n);
        }
        v.copy(encoder);
        self.mark(encoder, "box");
        {
            let all = buffers(&[&self.look, &self.seen, &self.lists, &self.bodies]);
            let group = bind(&p.reach, 0, &all);
            let mut pass = pass(encoder, &[&t.reach], true);
            pass.set_pipeline(&p.reach);
            pass.set_bind_group(0, &group, &[]);
            pass.draw_indirect(&self.args, 48);
        }
        {
            let all = [
                self.look.as_entire_binding(),
                self.bodies.as_entire_binding(),
                TextureView(&v.lit),
                Sampler(&self.smooth),
                TextureView(&v.grain),
                Sampler(&v.again),
                TextureView(&t.front),
                TextureView(&t.reach),
            ];
            let group = bind(&p.fog, 0, &all);
            let mut pass = pass(encoder, &[&t.haze], true);
            pass.set_pipeline(&p.fog);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.mark(encoder, "fog");
        let map = |k: usize| i.maps[k].as_ref();
        let colours = |k| map(k).map_or(&self.no_map, |m| &m.colours);
        let slopes = |k| {
            map(k)
                .and_then(|m| m.slopes.as_ref())
                .map_or(&self.no_map, |s| &s.0)
        };
        let one = [
            self.look.as_entire_binding(),
            self.lamp.as_entire_binding(),
            Sampler(&self.smooth),
            TextureView(&self.shade),
            self.bodies.as_entire_binding(),
            TextureView(&v.lit),
        ];
        let sums: Vec<_> = (t.sums.iter().chain(&t.soft).chain([&t.haze]))
            .map(TextureView)
            .collect();
        let three = [
            TextureView(&i.globes),
            Sampler(&self.round),
            TextureView(colours(0)),
            TextureView(slopes(0)),
            TextureView(colours(1)),
            TextureView(slopes(1)),
        ];
        let chip = [
            self.look.as_entire_binding(),
            self.lamp.as_entire_binding(),
            self.seen.as_entire_binding(),
            self.lists.as_entire_binding(),
            TextureView(&self.shade),
            self.bodies.as_entire_binding(),
            TextureView(&t.front),
            TextureView(&v.lit),
            Sampler(&self.smooth),
        ];
        let chip = bind(&p.chip, 0, &chip);
        let groups = [
            bind(&p.over, 0, &one),
            bind(&p.over, 1, &sums),
            bind(&p.over, 2, &three),
        ];
        {
            let mut pass = pass(encoder, &[&t.hdr], true);
            pass.set_pipeline(&p.over);
            for (k, group) in groups.iter().enumerate() {
                pass.set_bind_group(k as u32, group, &[]);
            }
            pass.draw(0..3, 0..1);
        }
        self.mark(encoder, "over");
        if i.at.shows > 0.99 {
            let mut pass = pass(encoder, &[&t.hdr], false);
            pass.set_pipeline(&p.chip);
            pass.set_bind_group(0, &chip, &[]);
            pass.draw_indirect(&self.args, 64);
        }
        self.mark(encoder, "chips");
    }
}

fn buffers<'a>(all: &[&'a wgpu::Buffer]) -> Vec<Resource<'a>> {
    all.iter().map(|b| b.as_entire_binding()).collect()
}

/// Pixels of the small picture that says where there is fog.
pub(super) fn coarse(size: (u32, u32)) -> (u32, u32) {
    (size.0.div_ceil(COARSE), size.1.div_ceil(COARSE))
}

#[cfg(test)]
mod tests;
