//! The law on a graphics card against the processor, and what a question costs there:
//! `cargo run --release -p cosmos-rock --example card`.

use cosmos_gas::card::Card;
use cosmos_rock::{Kind, Matter};
use std::time::Instant;
use wgpu::util::DeviceExt;

const MANY: u32 = 1 << 20;

fn dice(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (z ^ (z >> 31)) as f64 / u64::MAX as f64
}

struct Bench {
    card: Card,
    shaders: wgpu::ShaderModule,
}

impl Bench {
    #[allow(unsafe_code)]
    fn new() -> Result<Self, String> {
        let card = Card::new()?;
        let own = wgpu::ShaderModuleDescriptor {
            label: Some("rock"),
            source: wgpu::util::make_spirv(include_bytes!("../shaders/cosmos_rock.spv")),
        };
        // SAFETY: every index is held within the buffers, and every loop ends.
        let shaders = unsafe {
            card.device
                .create_shader_module_trusted(own, wgpu::ShaderRuntimeChecks::unchecked())
        };
        Ok(Self { card, shaders })
    }

    /// Runs a kernel `rounds` times; what it wrote, and the seconds of one round.
    fn run(
        &self,
        name: &str,
        points: &[[f32; 4]],
        all: &[[f32; 4]],
        by: [u32; 4],
        rounds: u32,
    ) -> (Vec<[f32; 4]>, f64) {
        let device = &self.card.device;
        let put = |data: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: data,
                usage,
            })
        };
        let storage = wgpu::BufferUsages::STORAGE;
        let out = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 32 * points.len() as u64,
            usage: storage | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let own = [
            put(bytemuck::cast_slice(points), storage),
            put(bytemuck::cast_slice(all), storage),
            out,
            put(bytemuck::cast_slice(&by), wgpu::BufferUsages::UNIFORM),
        ];
        let entries: Vec<_> = (0..4)
            .map(|k| wgpu::BindGroupLayoutEntry {
                binding: k,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: match k {
                        3 => wgpu::BufferBindingType::Uniform,
                        k => wgpu::BufferBindingType::Storage { read_only: k < 2 },
                    },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &entries,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(name),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: None,
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                }),
            ),
            module: &self.shaders,
            entry_point: Some(name),
            compilation_options: Default::default(),
            cache: None,
        });
        let entries: Vec<_> = own
            .iter()
            .enumerate()
            .map(|(k, b)| wgpu::BindGroupEntry {
                binding: k as u32,
                resource: b.as_entire_binding(),
            })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &entries,
        });
        let go = |rounds: u32| {
            let start = Instant::now();
            for _ in 0..rounds {
                let mut e = device.create_command_encoder(&Default::default());
                {
                    let mut pass = e.begin_compute_pass(&Default::default());
                    pass.set_pipeline(&pipeline);
                    pass.set_bind_group(0, &group, &[]);
                    pass.dispatch_workgroups(by[0].div_ceil(64), 1, 1);
                }
                self.card.queue.submit([e.finish()]);
                self.card.wait();
            }
            start.elapsed().as_secs_f64() / f64::from(rounds)
        };
        go(2);
        let time = go(rounds);
        let bytes = self.card.read(&[&own[2]]);
        (bytemuck::cast_slice(&bytes[0]).to_vec(), time)
    }
}

fn main() -> Result<(), String> {
    let all: Vec<&'static Matter> = Kind::ALL.iter().map(|k| Matter::of(*k)).collect();
    let mut table = vec![];
    let mut from = vec![];
    for m in &all {
        from.push(table.len() as f32);
        table.extend_from_slice(&m.table);
    }
    println!("{} materials, {} kB", all.len(), table.len() * 16 / 1000);
    let bench = Bench::new()?;
    let own = bench.card.adapter.get_info();
    println!("{}", own.name);
    // With WGPU_POWER_PREF=low: leaves a card alone that others are using.
    let small = std::env::args().any(|a| a == "small");
    if small && own.device_type != wgpu::DeviceType::IntegratedGpu {
        return Err("these are not the graphics in the processor".into());
    }
    let mut state = 5;
    for (m, at) in all.iter().zip(&from) {
        let points: Vec<[f32; 4]> = (0..MANY)
            .map(|_| {
                let rho = 1e-6 * (6e10f64).powf(dice(&mut state));
                let u = 1e2 * (2e7f64).powf(dice(&mut state)) - 1e5;
                [rho as f32, u as f32, *at, 0.0]
            })
            .collect();
        let (got, _) = bench.run("look_cs", &points, &table, [MANY, 0, 0, 0], 1);
        let mut worst = [(0.0f64, [0.0f32; 4]); 5];
        let mut nonsense = 0;
        for (p, g) in points.iter().zip(got.chunks(2)) {
            let want = m.look(p[0].into(), p[1].into());
            let g: Vec<f64> = [g[0][0], g[0][1], g[0][2], g[0][3], g[1][0]]
                .map(f64::from)
                .to_vec();
            if g.iter().any(|x| !x.is_finite()) || g[0] < 0.0 || g[1] <= 0.0 || g[2] <= 0.0 {
                nonsense += 1;
            }
            let off = [
                (g[0] - want.pressure).abs() / (want.pressure + 1e7),
                (g[1] - want.sound).abs() / (want.sound + 10.0),
                (g[2] - want.kelvin).abs() / (want.kelvin + 100.0),
                (g[3] - want.melt).abs(),
                (g[4] - want.vapour).abs(),
            ];
            for (w, o) in worst.iter_mut().zip(off) {
                if o > w.0 {
                    *w = (o, *p);
                }
            }
        }
        println!(
            "{}: card in f32 against f64, {MANY} points, {nonsense} without sense; worst:",
            m.kind.name()
        );
        for (n, (w, p)) in [
            "pressure, of p + 0.01 GPa",
            "sound",
            "temperature",
            "melt",
            "vapour",
        ]
        .iter()
        .zip(worst)
        {
            println!("  {n}: {w:.1e} at {:.5e} kg/m3, {:.5e} J/kg", p[0], p[1]);
        }
    }
    // As in a world: rock and iron, neighbours nearly alike; and the worst, all mixed up.
    for (name, alike) in [("neighbours alike", true), ("all mixed up", false)] {
        let points: Vec<[f32; 4]> = (0..MANY)
            .map(|i| {
                let near = f64::from(i / 64) / f64::from(MANY / 64);
                let a = if alike {
                    near + 0.01 * dice(&mut state)
                } else {
                    dice(&mut state)
                };
                let b = if alike {
                    near * 17.0 % 1.0 + 0.01 * dice(&mut state)
                } else {
                    dice(&mut state)
                };
                let iron = if alike {
                    i / 64 % 4 == 0
                } else {
                    dice(&mut state) < 0.25
                };
                let rho = 100.0 * (100f64).powf(a) * if iron { 2.0 } else { 1.0 };
                let u = 1e5 * (300f64).powf(b);
                [
                    rho as f32,
                    u as f32,
                    from[usize::from(iron)],
                    f32::from(u8::from(iron)),
                ]
            })
            .collect();
        let by = [MANY, 64 * 7919, 64, 0];
        let time = |kernel| {
            let mut own: Vec<f64> = (0..5)
                .map(|_| bench.run(kernel, &points, &table, by, 20).1)
                .collect();
            own.sort_by(f64::total_cmp);
            own[2]
        };
        let [none, ours, old] = ["read_cs", "table_cs", "tillotson_cs"].map(time);
        let each = |t: f64| (t - none) * 1e9 / f64::from(MANY) / 64.0;
        println!(
            "{name}: {MANY} pieces, 64 questions each: only reading {:.2} ms, table {:.2} ms, Tillotson {:.2} ms; a question {:.3} ns and {:.3} ns; for a million pieces once {:.1} and {:.1} microseconds",
            none * 1e3,
            ours * 1e3,
            old * 1e3,
            each(ours),
            each(old),
            each(ours) * 1e3,
            each(old) * 1e3
        );
    }
    Ok(())
}
