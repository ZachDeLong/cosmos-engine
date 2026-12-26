//! Stills of a black hole (`src/hole.rs`) without a window, and what they cost.
//!
//! ```text
//! cargo run --release -p cosmos-viewer --example hole_still -- OUT.png WIDTH HEIGHT [key=value ...]
//!   r (distance), above (degrees over the disc), round (degrees)
//!   ahead, aside (turn the view, degrees), roll, fov (degrees, up)
//!   looks (taken for one picture), time, exposure, soft, sky, shift (1: as it is)
//!   r1, above1, round1 and so on: where the eye is at the end of a film
//!   frames, step (time from one to the next), first: OUT-000.png and so on, or a film OUT.mp4
//!   spin (0 to 0.998), true (1: the accurate look), stops (more light), known (0 to 4: which hole),
//!   suns, share (of the Eddington light), white (candela per square metre), limb, harder, stains
//!   fall (lets the eye go at r and follows it down to this radius), look (turn it then, degrees),
//!   after (a film of that: how long it falls in all, by its own clock; slower towards the end)
//!   faster (its speed around the hole over that of light), circle (1: as fast as a circle there)
//!   momentum (a star falls, with so much of it), or over (over the least that gets away), energy,
//!   far, before (for how long it falls before the first picture),
//!   turn, lean (its orbit, degrees), count (of pieces), light, gas (kelvin), torn, large
//!   tracks=SHOT.json: any of `r` to `fall` along curves over seconds, with `seconds` (the
//!   file OUT.mp4 is a master of ten bits then), after: its own time since it was let go;
//!   at=1,2.5: pictures of those seconds, OUT-01.00.png and so on
//!   inner, outer, dense, kelvin, rough, mist, cools, glare, veil, map, more (rays for a pixel at the edge)
//! ```

#[allow(dead_code)]
#[path = "../src/hole.rs"]
mod hole;
#[allow(dead_code)]
#[path = "../src/stars.rs"]
mod stars;

#[allow(dead_code)]
#[path = "films/track.rs"]
mod track;

use glam::DQuat;
use hole::fall::{Fall, Thrown};
use hole::{Hole, Seen};

thread_local! {
    /// Numbers of a shot that stay as they are.
    static SHOT: std::cell::RefCell<std::collections::HashMap<String, f64>> = Default::default();
}

/// Light as the card has it (16 bits each) as a screen's numbers of ten bits, with
/// a die's roll below the last one.
fn tens(light: &[u8], frame: u32) -> Vec<u8> {
    static TABLE: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let real = |h: u32| {
            let (e, m) = ((h >> 10) & 31, (h & 1023) as f32);
            match (h >> 15, e) {
                (1, _) | (_, 31) => 0.0,
                (_, 0) => m * 2f32.powi(-24),
                (_, e) => (1024.0 + m) * 2f32.powi(e as i32 - 25),
            }
        };
        let screen = |x: f32| match x {
            x if x <= 0.003_130_8 => 12.92 * x,
            x => 1.055 * x.min(1.0).powf(1.0 / 2.4) - 0.055,
        };
        (0..1u32 << 16).map(|h| screen(real(h)) * 1023.0).collect()
    });
    let mut die = 0x9E37_79B9u32.wrapping_mul(frame + 1) | 1;
    let mut roll = || {
        die ^= die << 13;
        die ^= die >> 17;
        die ^= die << 5;
        (die >> 8) as f32 / 16_777_216.0
    };
    let mut out = Vec::with_capacity(light.len() / 2);
    for p in light.as_chunks::<8>().0 {
        let mut one = |k: usize| {
            let v = table[u16::from_le_bytes([p[2 * k], p[2 * k + 1]]) as usize];
            (v + 0.5 + 0.5 * (roll() - roll())).clamp(0.0, 1023.0) as u32
        };
        let all = one(0) << 20 | one(1) << 10 | one(2);
        out.extend_from_slice(&all.to_le_bytes());
    }
    out
}

fn eights(ten: &[u8]) -> Vec<u8> {
    let all = ten.as_chunks::<4>().0.iter();
    all.flat_map(|b| {
        let x = u32::from_le_bytes(*b);
        [(x >> 22) as u8, (x >> 12) as u8, (x >> 2) as u8, 255]
    })
    .collect()
}

fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let size: (u32, u32) = (v[1].parse().unwrap(), v[2].parse().unwrap());
    let get = |key: &str, or: f64| {
        let or = SHOT.with(|s| s.borrow().get(key).copied()).unwrap_or(or);
        let word = v[3..]
            .iter()
            .find_map(|s| s.strip_prefix(key)?.strip_prefix('='));
        word.map_or(or, |t| t.parse().unwrap())
    };
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    desc.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(desc);
    let adapter =
        cubecl::future::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .expect("a Vulkan card");
    eprintln!("{}", adapter.get_info().name);
    let (device, queue) =
        cubecl::future::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .expect("a device");
    let begun = std::time::Instant::now();
    let word = |key: &str| {
        let mut all = v[3..].iter();
        all.find_map(|s| s.strip_prefix(key)?.strip_prefix('='))
    };
    let shot = word("tracks").map(|path| track::Shot::read(path.as_ref()));
    if let Some(s) = &shot {
        SHOT.with(|all| *all.borrow_mut() = s.numbers.clone());
    }
    let format = match shot {
        Some(_) => wgpu::TextureFormat::Rgba16Float,
        None => wgpu::TextureFormat::Rgba8UnormSrgb,
    };
    let pixel = if shot.is_some() { 8 } else { 4 };
    let mut hole = Hole::new(&device, &queue, format, get("map", 4096.0) as u32);
    eprintln!("made in {:.0} ms", begun.elapsed().as_secs_f64() * 1e3);
    let d = &mut hole.disc;
    d.outer = get("outer", d.outer);
    if get("inner", 0.0) > 0.0 {
        d.inner = Some(get("inner", 0.0));
    }
    d.dense = get("dense", d.dense);
    d.kelvin = get("kelvin", d.kelvin);
    d.rough = get("rough", d.rough);
    d.mist = get("mist", d.mist);
    d.cools = get("cools", d.cools);
    let known = get("known", -1.0);
    if let Some(known) = hole::light::KNOWN
        .get(known as usize)
        .filter(|_| known >= 0.0)
    {
        d.matter = hole::light::Matter {
            suns: known.suns,
            fed: known.fed,
        };
        d.spin.a = known.spin;
    }
    d.spin.a = get("spin", d.spin.a);
    d.matter.suns = get("suns", d.matter.suns);
    if get("share", 0.0) > 0.0 {
        d.matter.fed = hole::light::Fed::Eddington(get("share", 0.0));
    }
    d.limb = get("limb", 1.0) > 0.0;
    d.harder = get("harder", 1.0) > 0.0;
    d.stains.1 = get("stains", d.stains.1);
    let spin = d.spin;
    hole.glare = (get("glare", hole.glare.0), get("veil", hole.glare.1));
    // Where the eye is, a share `a` of the way to where the film ends.
    let seconds = shot.as_ref().map_or(0.0, |s| s.numbers["seconds"]);
    let pose = |a: f64| {
        let along = a;
        let curve = |key: &str, or: f64| {
            let s = shot.as_ref();
            s.and_then(|s| s.at(key, a * seconds)).unwrap_or(or)
        };
        let a = a * a * (3.0 - 2.0 * a);
        let on = |key: &str, or: f64| {
            let from = curve(key, get(key, or));
            (from, get(&format!("{key}1"), from))
        };
        let mix = |(x, y): (f64, f64)| x + (y - x) * a;
        let (near, far) = on("r", 40.0);
        let r = (near.ln() + (far / near).ln() * a).exp();
        let mut seen = Seen::at(r, mix(on("above", 6.0)), mix(on("round", 200.0)));
        let ahead = seen.up.cross(seen.right);
        let turn = DQuat::from_axis_angle(ahead, mix(on("roll", 0.0)).to_radians())
            * DQuat::from_axis_angle(seen.up, -mix(on("aside", 0.0)).to_radians())
            * DQuat::from_axis_angle(seen.right, mix(on("ahead", 0.0)).to_radians());
        (seen.right, seen.up) = (turn * seen.right, turn * seen.up);
        seen.tan = (0.5 * mix(on("fov", 38.0)).to_radians()).tan();
        seen.shift = get("shift", 1.0);
        seen.exposure = mix(on("exposure", 1.0));
        seen.sky = get("sky", 1.0);
        // In a file of tracks `soft` is how rounded their curves are.
        seen.soft = match shot {
            Some(_) => curve("soft_light", get("soft_light", seen.soft)),
            None => get("soft", seen.soft),
        };
        seen.accurate = get("true", 0.0) > 0.0;
        seen.camera = get("bare", 0.0) == 0.0;
        seen.white = get("white", 0.0);
        seen.more = get("more", seen.more as f64) as u32;
        let round = glam::DVec3::Z.cross(seen.eye).normalize();
        let fast = if get("circle", 0.0) > 0.0 {
            spin.circling(r)
        } else {
            get("faster", 0.0)
        };
        seen.speed = round * fast;
        let falls = shot.as_ref().is_some_and(|s| s.at("after", 0.0).is_some());
        let after = match falls {
            true => curve("after", 0.0),
            false => get("after", 0.0) * (1.0 - (1.0 - along).max(0.0).powf(2.5)),
        };
        if falls || get("fall", 0.0) + get("after", 0.0) > 0.0 {
            let mut eye = seen.body(spin);
            let zero = 2.0 * spin.tortoise(r).0 - r;
            if after > 0.0 {
                eye.sink(after);
            }
            while get("fall", 0.0) > 0.0 && eye.at().0 > get("fall", 0.0) {
                let r = eye.at().0;
                if eye.sink(0.01 * r * r.sqrt()) {
                    break;
                }
            }
            let r = eye.at().0;
            let down = eye.time + r + zero;
            let clocks = [(down - 2.0 * spin.tortoise(r).0).max(-1e6), down];
            let (s, c) = curve("look", get("look", 0.0)).to_radians().sin_cos();
            // Up from the hole's middle, and to the side.
            let (sb, cb) = curve("beside", 0.0).to_radians().sin_cos();
            let (sr, cr) = curve("lean_over", 0.0).to_radians().sin_cos();
            let ahead = glam::DVec3::new(sb, s * cb, c * cb);
            let right = glam::DVec3::new(cb, 0.0, -sb);
            let up = ahead.cross(right);
            let up = if up.y < 0.0 { -up } else { up };
            let (right, up) = (right * cr + up * sr, up * cr - right * sr);
            let eye = eye.turned(right, up);
            if along >= 1.0 || get("fall", 0.0) > 0.0 || get("told", 0.0) > 0.0 {
                eprintln!("fell to {r:.3}, horizon at {:.3}", spin.horizon());
            }
            seen.body = Some((eye, clocks));
        }
        seen
    };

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
    let looks = get("looks", 1.0) as u32;
    let wait = || {
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
    };
    wait();
    let mut fall = (get("momentum", 0.0) + get("over", 0.0) > 0.0).then(|| {
        let turn = DQuat::from_rotation_z(get("turn", 0.0).to_radians())
            * DQuat::from_rotation_x(get("lean", 0.0).to_radians());
        let far = get("far", 60.0);
        let l = get("momentum", 0.0);
        let mut thrown = match get("over", 0.0) {
            over if over > 0.0 => Thrown::past(spin, far, over, turn),
            _ => Thrown::sun(spin, far, l, get("energy", 1.0), turn),
        };
        thrown.before = get("before", 0.0);
        thrown.radius *= get("large", 1.0);
        thrown.torn = get("torn", thrown.torn);
        thrown.kelvin = get("gas", thrown.kelvin);
        thrown.light = get("light", thrown.light);
        Fall::new(&device, &queue, &hole, thrown, get("count", 2e5) as u32)
    });
    let (mut frames, step) = (get("frames", 1.0) as u32, get("step", 0.0));
    let picked: Option<Vec<f64>> =
        word("at").map(|l| l.split(',').map(|x| x.parse().unwrap()).collect());
    if shot.is_some() {
        frames = picked
            .as_ref()
            .map_or((seconds * 60.0) as u32, |p| p.len() as u32);
    }
    let first = get("first", 0.0);
    // To a file for each picture, or all of them into one video.
    let mut film = v[0].ends_with(".mp4").then(|| {
        use std::process::{Command, Stdio};
        let wide = format!("{}x{}", size.0, size.1);
        let kind = if pixel == 8 { "x2rgb10le" } else { "rgba" };
        let from = ["-y", "-f", "rawvideo", "-pix_fmt", kind, "-s", &wide];
        let to: &[&str] = match pixel {
            8 => &track::MASTER,
            _ => &["-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p"],
        };
        let mut ffmpeg = Command::new("ffmpeg");
        ffmpeg.args(["-v", "error"]).args(from);
        ffmpeg.args(["-r", &format!("{}", get("rate", 60.0)), "-i", "-"]);
        ffmpeg.args(to).args(["-movflags", "+faststart"]).arg(&v[0]);
        ffmpeg.stdin(Stdio::piped()).spawn().expect("ffmpeg")
    });
    let row = (size.0 * pixel).next_multiple_of(256);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (row * size.1) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    // Up to the first picture, in steps that the card's shader can take.
    if let Some(f) = &fall {
        for _ in 0..(first / 4.0) as u32 {
            let mut enc = device.create_command_encoder(&Default::default());
            f.go(&device, &queue, &mut enc, &mut hole, &pose(0.0), 4.0);
            queue.submit([enc.finish()]);
        }
        wait();
    }
    // Of the looks alone, each with the wait for the card.
    let (mut took, mut moved) = (vec![], vec![]);
    for frame in 0..frames {
        for k in 0..looks {
            // The shutter is open for half of the time from picture to picture.
            let open = get("shutter", 0.5) * k as f64 / looks as f64;
            let at = match &picked {
                Some(p) => p[frame as usize] * 60.0 + open,
                None => frame as f64 + open,
            };
            let whole = match shot {
                Some(_) => seconds * 60.0,
                None => (frames as f64 - 1.0).max(1.0),
            };
            let mut seen = pose(at / whole);
            // The time that has passed far away: evenly, or along a curve.
            let passed = shot.as_ref().and_then(|s| s.at("passed", at / 60.0));
            seen.time = get("time", 400.0) + passed.unwrap_or(at * step);
            if let Some((_, clocks)) = &mut seen.body {
                *clocks = clocks.map(|c| c + seen.time);
            }
            if seen.accurate && seen.white == 0.0 {
                let begun = std::time::Instant::now();
                seen.white = hole.disc.meter(&seen, size.0 as f64 / size.1 as f64);
                if k == 0 {
                    let took = begun.elapsed().as_secs_f64() * 1e3;
                    eprintln!("white is {:.3e} cd/m2, metered in {took:.2} ms", seen.white);
                }
                seen.white /= 2f64.powf(get("stops", 0.0));
            }
            let begun = std::time::Instant::now();
            let mut enc = device.create_command_encoder(&Default::default());
            if let Some(f) = &fall {
                let part = match (frame, k) {
                    (0, 0) => 0.0,
                    (_, 0) => 0.5 * step + 0.5 * step / looks as f64,
                    _ => 0.5 * step / looks as f64,
                };
                f.go(&device, &queue, &mut enc, &mut hole, &seen, part);
                queue.submit([enc.finish()]);
                wait();
                moved.push(begun.elapsed().as_secs_f64() * 1e3);
                enc = device.create_command_encoder(&Default::default());
            }
            let fallen = fall.as_ref().map(|f| f.fallen());
            hole.look(
                &device,
                &queue,
                &mut enc,
                &seen,
                fallen.as_ref(),
                size,
                (k, looks),
            );
            queue.submit([enc.finish()]);
            wait();
            took.push(begun.elapsed().as_secs_f64() * 1e3);
        }
        let mut enc = device.create_command_encoder(&Default::default());
        hole.develop(&device, &queue, &mut enc, &view, size, get("gain", 1.0));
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
        queue.submit([enc.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        wait();
        let picture: Vec<u8> = {
            let data = buffer.slice(..).get_mapped_range().expect("mapped");
            data.chunks(row as usize)
                .flat_map(|r| &r[..(size.0 * pixel) as usize])
                .copied()
                .collect()
        };
        buffer.unmap();
        let picture = if pixel == 8 {
            tens(&picture, frame)
        } else {
            picture
        };
        if let Some(film) = &mut film {
            let to = film.stdin.as_mut().expect("a pipe");
            std::io::Write::write_all(to, &picture).expect("write");
            continue;
        }
        let picture = if pixel == 8 {
            eights(&picture)
        } else {
            picture
        };
        let name = match (frames, &picked) {
            (_, Some(p)) => v[0].replace(".png", &format!("-{:05.2}.png", p[frame as usize])),
            (1, _) => v[0].clone(),
            _ => v[0].replace(".png", &format!("-{frame:03}.png")),
        };
        let file = std::io::BufWriter::new(std::fs::File::create(&name).expect("a file"));
        let mut png = png::Encoder::new(file, size.0, size.1);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        let mut png = png.write_header().expect("png");
        png.write_image_data(&picture).expect("png");
    }
    if let Some(mut film) = film {
        drop(film.stdin.take());
        assert!(film.wait().expect("ffmpeg").success());
    }
    took.sort_by(f64::total_cmp);
    moved.sort_by(f64::total_cmp);
    if let Some(ms) = moved.get(moved.len() / 2) {
        eprintln!("{ms:.2} ms of a look to move the pieces and find them");
    }
    eprintln!("{:.2} ms a look, saved {}", took[took.len() / 2], v[0]);
    let _ = fall.take();
}
