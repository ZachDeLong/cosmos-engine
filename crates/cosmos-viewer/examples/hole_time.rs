//! What a black hole costs the graphics card, by the card's own clock, at fixed
//! places and sizes, and pictures of them to compare two builds with.
//!
//! ```text
//! cargo run --release -p cosmos-viewer --example hole_time -- FOLDER [key=value ...]
//!   sizes=1600x960,2560x1440,3840x2160   n=120 (frames a place)
//!   only=edge,close (places whose name has one of these)   looks=true,movie
//!   save=1: FOLDER/PLACE-LOOK-NNN.png, at the first size, every `every`th frame
//!   still=1: time stands still           bare=1: no camera (glow and tone)
//!   step=0: every pixel follows its own ray, or one for so many each way
//!   more=0: no more rays for pixels at the edge of the shadow
//!   exact=1: the disc's texture is painted for each picture
//! ```

#[allow(dead_code)]
#[path = "../src/gpu_time.rs"]
mod gpu_time;
#[allow(dead_code)]
#[path = "../src/hole.rs"]
mod hole;
#[allow(dead_code)]
#[path = "../src/stars.rs"]
mod stars;

use glam::DQuat;
use hole::fall::{Fall, Thrown};
use hole::{Hole, Seen};

/// Where the eye is at the start and at the end of a run: distance, degrees above the
/// disc, around, up, aside, roll, and the field of view.
type Pose = [f64; 7];

struct Place {
    name: &'static str,
    known: usize,
    spin: f64,
    from: Pose,
    to: Pose,
    star: bool,
}

const PLACES: [Place; 9] = [
    // As the window opens.
    Place {
        name: "start",
        known: 0,
        spin: 0.7,
        from: [36.0, 7.0, 200.0, 0.0, 0.0, -7.0, 38.0],
        to: [36.0, 7.0, 206.0, 0.0, 0.0, -7.0, 38.0],
        star: false,
    },
    Place {
        name: "edge",
        known: 0,
        spin: 0.7,
        from: [30.0, 0.4, 200.0, 0.0, 0.0, 0.0, 38.0],
        to: [30.0, 1.2, 206.0, 0.0, 0.0, 0.0, 38.0],
        star: false,
    },
    Place {
        name: "close",
        known: 0,
        spin: 0.7,
        from: [15.5, 15.0, 238.0, 1.0, 0.0, -4.0, 48.0],
        to: [12.0, 20.0, 252.0, 4.0, 0.0, -2.0, 52.0],
        star: false,
    },
    // The ring of light goes all across the picture.
    Place {
        name: "ring",
        known: 0,
        spin: 0.7,
        from: [9.0, 8.0, 238.0, 0.0, 0.0, 0.0, 74.0],
        to: [7.5, 10.0, 250.0, 0.0, 0.0, 0.0, 74.0],
        star: false,
    },
    Place {
        name: "low",
        known: 2,
        spin: 0.0,
        from: [4.6, 30.0, 297.0, 44.0, 0.0, 3.0, 69.0],
        to: [3.2, 32.0, 318.0, 74.0, 0.0, 6.0, 74.0],
        star: false,
    },
    // A fast hole, whose disc comes far in and changes quickly.
    Place {
        name: "fast",
        known: 1,
        spin: 0.998,
        from: [12.0, 12.0, 238.0, 0.0, 0.0, 0.0, 60.0],
        to: [9.0, 16.0, 250.0, 0.0, 0.0, 0.0, 60.0],
        star: false,
    },
    // Only sky and hole.
    Place {
        name: "above",
        known: 0,
        spin: 0.7,
        from: [60.0, 70.0, 200.0, 0.0, 0.0, 0.0, 60.0],
        to: [50.0, 74.0, 210.0, 0.0, 0.0, 0.0, 60.0],
        star: false,
    },
    Place {
        name: "far",
        known: 0,
        spin: 0.7,
        from: [700.0, 11.0, 178.0, 0.0, 0.0, -9.0, 38.0],
        to: [300.0, 11.0, 180.0, 0.0, 0.0, -9.0, 38.0],
        star: false,
    },
    Place {
        name: "star",
        known: 0,
        spin: 0.7,
        from: [60.0, 7.0, 200.0, 0.0, 0.0, -7.0, 42.0],
        to: [60.0, 7.0, 206.0, 0.0, 0.0, -7.0, 42.0],
        star: true,
    },
];

fn seen(place: &Place, t: f64) -> Seen {
    let n: [f64; 7] = std::array::from_fn(|k| place.from[k] + (place.to[k] - place.from[k]) * t);
    let [far, above, round, up, aside, roll, wide] = n;
    let mut s = Seen::at(far, above, round);
    let ahead = s.up.cross(s.right);
    let turn = DQuat::from_axis_angle(ahead, roll.to_radians())
        * DQuat::from_axis_angle(s.up, -aside.to_radians())
        * DQuat::from_axis_angle(s.right, up.to_radians());
    (s.right, s.up) = (turn * s.right, turn * s.up);
    s.tan = (0.5 * wide).to_radians().tan();
    s
}

fn part(all: &mut [f64], share: f64) -> f64 {
    if all.is_empty() {
        return f64::NAN;
    }
    all.sort_by(f64::total_cmp);
    all[((all.len() as f64 * share).ceil() as usize).clamp(1, all.len()) - 1]
}

fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let folder = std::path::PathBuf::from(&v[0]);
    std::fs::create_dir_all(&folder).expect("a folder");
    let word = |key: &str| {
        let mut all = v[1..].iter();
        all.find_map(|s| s.strip_prefix(key)?.strip_prefix('='))
    };
    let number = |key: &str, or: f64| word(key).map_or(or, |t| t.parse().expect("a number"));
    let sizes: Vec<(u32, u32)> = word("sizes")
        .unwrap_or("1600x960,2560x1440,3840x2160")
        .split(',')
        .map(|s| {
            let (w, h) = s.split_once('x').expect("WIDTHxHEIGHT");
            (w.parse().unwrap(), h.parse().unwrap())
        })
        .collect();
    let (n, every) = (number("n", 120.0) as u32, number("every", 30.0) as u32);
    let save = number("save", 0.0) > 0.0;
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    desc.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(desc);
    let adapter =
        cubecl::future::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .expect("a Vulkan card");
    println!("{}", adapter.get_info().name);
    let clock = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    let (device, queue) =
        cubecl::future::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: clock & adapter.features(),
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .expect("a device");
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut hole = Hole::new(&device, &queue, format, number("map", 4096.0) as u32);
    hole.step = number("step", f64::from(hole.step)) as u32;
    let mut time = gpu_time::GpuTime::new(&device, &queue);
    let wait = || {
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll")
    };
    println!(
        "place,look,width,height,all p50,all p99,all max,ray p50,ray p99,paint p50,paints,film p50,star p50,star p99"
    );
    for place in &PLACES {
        let asked = word("only").is_none_or(|o| o.split(',').any(|o| place.name.contains(o)));
        if !asked {
            continue;
        }
        let known = &hole::light::KNOWN[place.known];
        hole.disc = hole::Disc::default();
        hole.disc.matter = hole::light::Matter {
            suns: known.suns,
            fed: known.fed,
        };
        hole.disc.spin.a = place.spin;
        for look in ["true", "movie"] {
            let asked = word("looks").is_none_or(|l| l.split(',').any(|l| l == look));
            // A falling star has the movie look only.
            if !asked || (place.star && look == "true") {
                continue;
            }
            for (at, size) in sizes.iter().copied().enumerate() {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let view = texture.create_view(&Default::default());
                let row = (size.0 * 4).next_multiple_of(256);
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: u64::from(row * size.1),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                let mut fall = place.star.then(|| {
                    let turn = DQuat::from_rotation_z((place.from[2] - 90.0).to_radians())
                        * DQuat::from_rotation_x((55.0 - place.from[1]).to_radians());
                    let spin = hole.disc.spin;
                    let thrown = Thrown {
                        before: 330.0,
                        ..Thrown::past(spin, 100.0, 1.0075, turn)
                    };
                    let f = Fall::new(&device, &queue, &hole, thrown, 400_000);
                    for _ in 0..9 {
                        let mut enc = device.create_command_encoder(&Default::default());
                        f.go(
                            &device,
                            &queue,
                            &mut enc,
                            &mut hole,
                            &seen(place, 0.0),
                            20.0,
                        );
                        queue.submit([enc.finish()]);
                    }
                    wait();
                    f
                });
                hole.disc.dense = if place.star { 0.0 } else { 50.0 };
                let mut white: Option<f64> = None;
                let (mut all, mut ray, mut paint, mut film, mut star) =
                    (vec![], vec![], vec![], vec![], vec![]);
                let before = 8;
                for frame in 0..n + before {
                    let k = frame.saturating_sub(before);
                    let mut s = seen(place, f64::from(k) / f64::from(n.max(2) - 1));
                    let step = if place.star { 0.6 } else { 0.2 };
                    let gone = if number("still", 0.0) > 0.0 {
                        0.0
                    } else {
                        step
                    };
                    s.time = 400.0 + gone * f64::from(k);
                    s.accurate = look == "true";
                    s.camera = number("bare", 0.0) == 0.0;
                    s.white = 1.0;
                    s.more = number("more", f64::from(s.more)) as u32;
                    if place.star {
                        s.exposure = 0.8;
                    }
                    if s.accurate {
                        // The meter sees the same in every build.
                        let wide = f64::from(size.0) / f64::from(size.1);
                        s.white = *white.get_or_insert_with(|| hole.disc.meter(&s, wide));
                    }
                    if number("exact", 0.0) > 0.0 {
                        // Another disc, by less than anybody can see: painted anew.
                        hole.disc.rough = hole::Disc::default().rough + 1e-9 * f64::from(k + 1);
                    }
                    let painted = hole.painted();
                    let mut enc = device.create_command_encoder(&Default::default());
                    time.mark(&mut enc, "star");
                    if let Some(f) = &mut fall {
                        let gone = if frame < before { 0.0 } else { gone };
                        f.go(&device, &queue, &mut enc, &mut hole, &s, gone);
                    }
                    let fallen = fall.as_ref().map(|f| f.fallen());
                    time.mark(&mut enc, "look");
                    hole.look(&device, &queue, &mut enc, &s, fallen.as_ref(), size, (0, 1));
                    time.mark(&mut enc, "film");
                    hole.develop(&device, &queue, &mut enc, &view, size, 1.0);
                    time.end(&mut enc);
                    let kept = save && at == 0 && frame >= before && k % every == 0;
                    if kept {
                        enc.copy_texture_to_buffer(
                            texture.as_image_copy(),
                            wgpu::TexelCopyBufferInfo {
                                buffer: &buffer,
                                layout: wgpu::TexelCopyBufferLayout {
                                    offset: 0,
                                    bytes_per_row: Some(row),
                                    rows_per_image: None,
                                },
                            },
                            texture.size(),
                        );
                    }
                    queue.submit([enc.finish()]);
                    time.after_submit();
                    if kept {
                        buffer
                            .slice(..)
                            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
                    }
                    wait();
                    let took = time.take();
                    if kept {
                        let picture: Vec<u8> = {
                            let data = buffer.slice(..).get_mapped_range().expect("mapped");
                            data.chunks(row as usize)
                                .flat_map(|r| r[..size.0 as usize * 4].to_vec())
                                .collect()
                        };
                        buffer.unmap();
                        let path = folder.join(format!("{}-{look}-{k:03}.png", place.name));
                        let file = std::fs::File::create(path).expect("a file");
                        let mut png = png::Encoder::new(file, size.0, size.1);
                        png.set_color(png::ColorType::Rgba);
                        png.set_compression(png::Compression::Fast);
                        let mut png = png.write_header().expect("png");
                        png.write_image_data(&picture).expect("png");
                    }
                    if frame < before || took.len() < 3 {
                        continue;
                    }
                    let [a, b, c] = [took[0].1, took[1].1, took[2].1];
                    all.push(a + b + c);
                    let new = painted.is_nan() || painted != hole.painted();
                    if new { &mut paint } else { &mut ray }.push(b);
                    film.push(c);
                    star.push(a);
                }
                let paints = paint.len();
                println!(
                    "{},{look},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{paints},{:.2},{:.2},{:.2}",
                    place.name,
                    size.0,
                    size.1,
                    part(&mut all, 0.5),
                    part(&mut all, 0.99),
                    part(&mut all, 1.0),
                    part(&mut ray, 0.5),
                    part(&mut ray, 0.99),
                    part(&mut paint, 0.5),
                    part(&mut film, 0.5),
                    part(&mut star, 0.5),
                    part(&mut star, 0.99),
                );
            }
        }
    }
}
