//! The star of gas from end to end, without a window: what the window does for each picture, with
//! the panels, drawn into a texture.

use super::*;
use crate::hole_gas::card;
use cosmos_gpu::GpuContext;
use std::path::Path;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DT: f64 = 1.0 / 60.0;

/// A window that nobody sees.
struct Unseen<'a> {
    ctx: &'a GpuContext,
    size: (u32, u32),
    picture: wgpu::Texture,
    egui: egui::Context,
    renderer: egui_wgpu::Renderer,
    hole: HoleMode,
    fps: f64,
    /// What the panels say.
    words: Vec<String>,
}

impl<'a> Unseen<'a> {
    fn new(ctx: &'a GpuContext, size: (u32, u32), plan: &Plan, pieces: Option<usize>) -> Self {
        let mut hole = HoleMode::new(&ctx.device, &ctx.queue, FORMAT, plan, false);
        if let Some(pieces) = pieces {
            hole.gas = Some(GasStar::new(card(ctx), &hole.hole, FORMAT, pieces));
        }
        let picture = ctx.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("unseen"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self {
            ctx,
            size,
            picture,
            egui: egui::Context::default(),
            renderer: egui_wgpu::Renderer::new(&ctx.device, FORMAT, Default::default()),
            hole,
            fps: 60.0,
            words: vec![],
        }
    }

    /// One picture as `redraw_hole` makes it. `keep`: also a copy of it.
    fn frame(&mut self, dt: f64, keep: bool) -> Option<bench::Capture> {
        let (device, queue) = (&self.ctx.device, &self.ctx.queue);
        let h = &mut self.hole;
        h.step_gas(device, queue, dt.min(0.1));
        h.step(dt.min(0.1));
        let scale = self.size.1 as f32 / 1080.0;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(self.size.0 as f32, self.size.1 as f32) / scale,
            )),
            ..Default::default()
        };
        self.egui.set_pixels_per_point(scale);
        let fps = self.fps;
        let mut out = self.egui.run_ui(raw, |ui| h.ui(ui.ctx(), fps));
        self.words = (out.shapes.iter())
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        let jobs = self
            .egui
            .tessellate(bench::panels(out.shapes), out.pixels_per_point);
        for (id, deltas) in out.textures_delta.set.drain() {
            for delta in &deltas {
                self.renderer.update_texture(device, queue, id, delta);
            }
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.size.0, self.size.1],
            pixels_per_point: out.pixels_per_point,
        };
        let view = self.picture.create_view(&Default::default());
        let mut copy = None;
        let (renderer, picture) = (&mut self.renderer, &self.picture);
        let mut panels = |enc: &mut wgpu::CommandEncoder| {
            lay_panels(renderer, (device, queue), enc, &view, &jobs, &screen);
            if keep {
                copy = Some(bench::encode_capture(device, enc, picture));
            }
        };
        if h.shows_gas() {
            h.draw_gas(&view, self.size, dt, panels);
        } else {
            let (time, real) = (h.passes(dt.min(0.1)), if h.waits() { 0.0 } else { dt });
            let mut enc = h.draw(device, queue, &view, self.size, time, real);
            panels(&mut enc);
            queue.submit([enc.finish()]);
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
        }
        copy
    }

    fn key(&mut self, key: &str) {
        let h = &mut self.hole;
        assert!(h.key_for_gas(&Key::Character(key.into())), "{key}");
    }

    fn gas(&self) -> &GasStar {
        self.hole.gas.as_ref().expect("the switch is on")
    }

    fn show(&mut self) -> &mut cosmos_gas::show::Show {
        let gas = self.hole.gas.as_mut().expect("the switch is on");
        gas.show.as_mut().expect("the star is there")
    }

    /// Key 1, and pictures until the gas is seen and nothing is dark any more.
    fn throw(&mut self) {
        self.key("1");
        self.until(|h| h.shows_gas() && h.gas.as_ref().is_some_and(|g| g.dark == 0.0));
    }

    fn until(&mut self, done: impl Fn(&HoleMode) -> bool) {
        let begun = Instant::now();
        while !done(&self.hole) {
            self.frame(DT, false);
            assert!(begun.elapsed().as_secs() < 240, "it never comes");
            // The star comes to rest in what is left of the card, as beside a window.
            let waits = self.gas().show.is_none();
            std::thread::sleep(std::time::Duration::from_millis(if waits { 12 } else { 0 }));
        }
    }

    fn save(&mut self, path: &Path) {
        let copy = self.frame(DT, true).expect("a copy");
        bench::save_capture(&self.ctx.device, copy, path, FORMAT);
    }

    /// The movie look's sky from the place of the gas's eye, without a disc: what the gas's
    /// own sky is to match.
    fn sky_before(&mut self) -> bench::Capture {
        let accurate = std::mem::replace(&mut self.hole.accurate, false);
        let (goal, now) = (self.hole.goal, self.hole.now);
        let pose = Pose {
            far: 120.0,
            wide: 42.0,
            ..now
        };
        let h = &mut self.hole;
        (h.goal, h.now, h.show_disc, h.there) = (pose, pose, false, 0.0);
        for _ in 0..4 {
            self.frame(DT, false);
        }
        let copy = self.frame(DT, true).expect("a copy");
        let h = &mut self.hole;
        (h.goal, h.now, h.show_disc, h.there) = (goal, now, true, 1.0);
        h.accurate = accurate;
        copy
    }

    fn says(&self, words: &str) -> bool {
        self.words.iter().any(|w| w.contains(words))
    }
}

/// The lock of the graphics card that the agents on this machine share, if
/// `COSMOS_CARD_LOCK` names it: long runs hold it for some minutes at a time.
struct Lock(Option<std::path::PathBuf>, Instant);

impl Lock {
    fn new() -> Self {
        let path = std::env::var_os("COSMOS_CARD_LOCK").map(Into::into);
        let mut own = Self(path, Instant::now());
        own.take();
        // The minutes count from when it is ours.
        own.1 = Instant::now();
        own
    }

    fn take(&self) {
        if let Some(path) = &self.0 {
            while std::fs::create_dir(path).is_err() {
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
        }
    }

    /// Between two pictures, when the card has nothing to do: lets others have it if it was
    /// ours for so many minutes.
    fn share(&mut self, minutes: f64) {
        if self.0.is_some() && self.1.elapsed().as_secs_f64() > 60.0 * minutes {
            self.leave();
            std::thread::sleep(std::time::Duration::from_secs(20));
            self.take();
            self.1 = Instant::now();
        }
    }

    fn leave(&self) {
        if let Some(path) = &self.0 {
            let _ = std::fs::remove_dir(path);
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        self.leave();
    }
}

/// Pictures of the whole show at moments, with the panels, into `COSMOS_GAS_PICTURES`; the
/// clock runs as the card can. `COSMOS_GAS_AT`: moments in GM/c³. `COSMOS_GAS_LINES`: how high.
#[test]
#[ignore = "pictures to look at, some minutes of the card"]
fn pictures_of_the_show() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut lock = Lock::new();
    let var = |k: &str| std::env::var(k).ok();
    let folder = var("COSMOS_GAS_PICTURES").expect("COSMOS_GAS_PICTURES");
    let folder = Path::new(&folder);
    let lines: u32 = var("COSMOS_GAS_LINES").map_or(1440, |l| l.parse().unwrap());
    let pieces = var("COSMOS_GAS_PIECES").map_or(PIECES_IN_GAME, |l| l.parse().unwrap());
    let at = var("COSMOS_GAS_AT").unwrap_or("20,350,450,700,1400,2050,2400,3000".into());
    let at: Vec<f64> = at.split(',').map(|x| x.parse().unwrap()).collect();
    let size = (lines * 16 / 9, lines);
    let mut w = Unseen::new(ctx, size, &Plan::default(), Some(pieces));
    for _ in 0..30 {
        w.frame(DT, false);
    }
    w.save(&folder.join("before.png"));
    let c = w.sky_before();
    bench::save_capture(&w.ctx.device, c, &folder.join("sky.png"), FORMAT);
    w.key("1");
    w.until(HoleMode::shows_gas);
    for (k, moment) in at.iter().enumerate() {
        while w.show().time < *moment {
            w.frame(DT, false);
            lock.share(5.0);
        }
        println!("{moment}: {:?}", w.gas().record.expect("thrown").shares);
        w.save(&folder.join(format!("gas-{k}-{moment:.0}.png")));
    }
    if let Some(far) = var("COSMOS_GAS_NEAR") {
        // From near by, and past the hole.
        let gas = w.hole.gas.as_mut().unwrap();
        gas.goal.far = far.parse().unwrap();
        for _ in 0..90 {
            w.frame(DT, false);
        }
        w.save(&folder.join("near.png"));
        w.hole.gas.as_mut().unwrap().look(4000.0, 0.0, 1080.0);
        for _ in 0..90 {
            w.frame(DT, false);
        }
        w.save(&folder.join("aside.png"));
    }
    w.key("0");
    w.until(|h| !h.waits() && h.gas.as_ref().is_some_and(|g| g.dark == 0.0));
    w.save(&folder.join("after.png"));
}

/// The gas at moments of the show, all that the card knows of it, into `COSMOS_GAS_KEPT`: so
/// that ways to draw it can be set beside each other. `COSMOS_GAS_AT` as above.
#[test]
#[ignore = "some minutes of the card"]
fn the_show_is_kept() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut lock = Lock::new();
    let var = |k: &str| std::env::var(k).ok();
    let folder = var("COSMOS_GAS_KEPT").expect("COSMOS_GAS_KEPT");
    let at = var("COSMOS_GAS_AT").expect("COSMOS_GAS_AT");
    let own = card(ctx);
    // Small pictures: nearly all of the card is for the gas.
    let mut w = Unseen::new(ctx, (320, 180), &Plan::default(), Some(PIECES_IN_GAME));
    w.throw();
    for moment in at.split(',').map(|x| x.parse::<f64>().unwrap()) {
        while w.show().time < moment {
            w.frame(DT, false);
            lock.share(5.0);
        }
        let (kept, clock) = (w.show().gas.keep(&own), w.show().gas.now(&own).time);
        println!("{moment}: {clock:.2}, {} MB", kept.len() / 1_000_000);
        let path = Path::new(&folder).join(format!("{moment:.0}.gas"));
        std::fs::write(path, [&clock.to_le_bytes()[..], &kept].concat()).expect("the gas");
    }
}

/// The hole with the gas of a moment that [`the_show_is_kept`] kept, not moving.
fn kept<'a>(ctx: &'a GpuContext, size: (u32, u32), folder: &str, moment: &str) -> Unseen<'a> {
    let mut w = Unseen::new(ctx, size, &Plan::default(), None);
    let own = card(ctx);
    let throw = cosmos_gas::throw::Throw::dwarf();
    let star = cosmos_gas::star::Star::new();
    let calm = star.pieces(PIECES_IN_GAME, throw.mass(), throw.radius(), 1.2);
    let show = cosmos_gas::show::Show::in_game_of(&own, calm, FORMAT, w.hole.hole.night());
    w.hole.gas = Some(GasStar::with(own.clone(), show));
    w.throw();
    let all = std::fs::read(Path::new(folder).join(format!("{moment}.gas"))).expect("kept");
    let (time, all) = all.split_at(8);
    let time = f64::from_le_bytes(time.try_into().unwrap());
    let show = w.show();
    show.go_on(&own, all, time).expect("the same pieces");
    show.paused = true;
    if let Ok(all) = std::env::var("COSMOS_GAS_TUNE") {
        tune(show, &all);
    }
    w
}

/// Other numbers for the look, as `holds=0.1,clear=0.5`, to try them without a new program.
fn tune(show: &mut cosmos_gas::show::Show, all: &str) {
    for one in all.split(',') {
        let (name, x) = one.split_once('=').expect("name=number");
        let x: f64 = x.parse().unwrap();
        let style = &mut show.style;
        let spread = style.spread.as_mut().unwrap();
        *match name {
            "cooler" => &mut spread.cooler,
            "white" => &mut spread.white,
            "bright" => &mut spread.bright,
            "contrast" => &mut spread.contrast,
            "ember" => &mut spread.ember,
            "sky" => &mut style.sky,
            "stars" => &mut style.stars,
            "holds" => &mut spread.holds,
            "dense" => &mut spread.dense,
            "power" => &mut spread.power,
            "near" => &mut spread.near,
            "longer" => &mut spread.longer,
            "thick" => &mut spread.thick,
            "glows" => &mut spread.glows,
            "strands" => &mut spread.strands,
            "threads" => &mut spread.threads,
            "hotter" => &mut spread.hotter,
            "fine" => &mut spread.fine,
            "drawn" => &mut spread.drawn,
            "clear" => &mut spread.clear,
            "step" => &mut spread.step,
            "rough" => &mut spread.rough,
            other => panic!("{other}?"),
        } = x;
    }
}

/// Pictures of what was kept, without the panels: `COSMOS_GAS_KEPT`, `COSMOS_GAS_AT`,
/// `COSMOS_GAS_PICTURES`, and `COSMOS_GAS_NEAR`, how far away the eye is each time. Then how
/// long the card needs for one.
#[test]
#[ignore = "pictures to look at"]
fn pictures_of_what_was_kept() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let _lock = Lock::new();
    let var = |k: &str| std::env::var(k).ok();
    let [from, to, at] = ["KEPT", "PICTURES", "AT"].map(|k| var(&format!("COSMOS_GAS_{k}")));
    let (from, to, at) = (from.unwrap(), to.unwrap(), at.unwrap());
    let fars = var("COSMOS_GAS_NEAR").unwrap_or("120".into());
    let lines: u32 = var("COSMOS_GAS_LINES").map_or(1440, |l| l.parse().unwrap());
    bench::hide_panels();
    for moment in at.split(',') {
        let mut w = kept(ctx, (lines * 16 / 9, lines), &from, moment);
        for far in fars.split(',') {
            let gas = w.hole.gas.as_mut().unwrap();
            gas.goal.far = far.parse().unwrap();
            gas.now = gas.goal;
            let mut took = vec![];
            let clock = cosmos_gas::gpu_time::GpuTime::new(&ctx.device, &ctx.queue);
            w.show().draw.volume.as_mut().unwrap().clock = Some(clock);
            let mut parts: Vec<Vec<(&str, f64)>> = vec![];
            for _ in 0..12 {
                w.frame(DT, false);
                took.push(w.show().pace.last.picture);
                let clock = w.show().draw.volume.as_mut().unwrap().clock.as_mut();
                let clock = clock.unwrap();
                clock.after_submit();
                let _ = ctx.device.poll(wgpu::PollType::wait_indefinitely());
                parts.push(clock.take());
            }
            parts.sort_by(|a, b| {
                let all = |p: &[(&str, f64)]| p.iter().map(|x| x.1).sum::<f64>();
                all(a).total_cmp(&all(b))
            });
            let parts = &parts[parts.len() / 2];
            let parts: Vec<_> = parts.iter().map(|(n, t)| format!("{n} {t:.2}")).collect();
            took.drain(..4);
            took.sort_by(f64::total_cmp);
            w.save(&Path::new(&to).join(format!("{moment}-{far}.png")));
            println!(
                "{moment} from {far}: {:.2} ms: {}",
                took[took.len() / 2],
                parts.join(", ")
            );
        }
    }
    bench::show_panels();
}

/// How much the picture changes from one to the next, and all of its light, from `COSMOS_GAS_AT`
/// on until `COSMOS_GAS_UNTIL` or for 10 seconds, at `COSMOS_GAS_NEAR`. With
/// `COSMOS_GAS_PICTURES` those of the first 10 GM/c^3, one for each 2.
#[test]
#[ignore = "some minutes of the card"]
fn how_the_spread_gas_changes() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let _lock = Lock::new();
    let var = |k: &str| std::env::var(format!("COSMOS_GAS_{k}")).ok();
    let (from, at) = (var("KEPT").unwrap(), var("AT").unwrap());
    let until: Option<f64> = var("UNTIL").map(|t| t.parse().unwrap());
    let to = var("PICTURES");
    let lines = if to.is_some() { 1440 } else { 720 };
    bench::hide_panels();
    for moment in at.split(',') {
        let mut w = kept(ctx, (lines * 16 / 9, lines), &from, moment);
        let gas = w.hole.gas.as_mut().unwrap();
        gas.goal.far = var("NEAR").map_or(60.0, |f| f.parse().unwrap());
        gas.now = gas.goal;
        w.show().paused = false;
        for _ in 0..4 {
            w.frame(DT, false);
        }
        let begun = w.show().time;
        let (mut last, mut all, mut k) = (Vec::<u8>::new(), vec![], 0);
        let mut next = 0.0;
        loop {
            let now = w.show().time;
            let on = match until {
                Some(t) => now < t,
                None => k < 600,
            };
            if !on || (to.is_some() && next > 10.0) {
                break;
            }
            let row = w.frame(DT, true).expect("a copy");
            let own = pixels(ctx, &row);
            let count = (own.len() / 4 * 3) as f64;
            let light = own.chunks(4).flat_map(|p| &p[..3]);
            let light = light.map(|x| f64::from(*x)).sum::<f64>() / count;
            if !last.is_empty() {
                let apart = own.chunks(4).zip(last.chunks(4));
                let apart = apart.flat_map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c])));
                let apart = apart.map(f64::from).sum::<f64>() / count;
                all.push((now, light, apart));
            }
            last = own;
            if let Some(to) = &to
                && now - begun >= next
            {
                println!("picture {next} at {:.3}", now - begun);
                w.save(&Path::new(to).join(format!("{moment}-goes-{next:.0}.png")));
                next += 2.0;
            }
            k += 1;
        }
        let mut sorted: Vec<f64> = all.iter().map(|a| a.2).collect();
        sorted.sort_by(f64::total_cmp);
        let middle = sorted[sorted.len() / 2];
        let most = all.iter().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
        println!(
            "{moment}: {} pictures to {:.0}, change {middle:.3} (middle), {:.3} at {:.1} (most): {:.2}",
            all.len(),
            all.last().unwrap().0,
            most.2,
            most.0,
            most.2 / middle
        );
        let mut steps: Vec<(f64, f64)> = (all.windows(2))
            .map(|p| (100.0 * (p[1].1 / p[0].1 - 1.0).abs(), p[1].0))
            .collect();
        steps.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("  light changes by at most {:.2?} percent", &steps[..5]);
        for a in all.iter().step_by(all.len() / 12 + 1) {
            println!("  {:.0}: light {:.2}", a.0, a.1);
        }
    }
    bench::show_panels();
}

/// The sky of the gas is that of the hole, turned as the way of the star is: each star and the
/// Milky Way are seen where they were seen before the throw.
#[test]
fn the_sky_stays_where_it_was() {
    use crate::hole::{sky, turned as game};
    use crate::stars;
    for (above, round) in [(7.0, 200.0), (-40.0, 13.0), (80.0, 301.0)] {
        let eye = Pose {
            above,
            round,
            ..Pose::START
        };
        let way = hole_gas::turned(&eye);
        let (stars, galaxy) = cosmos_gas::night::turned_in_the_game(way);
        for dir in [DVec3::X, DVec3::Y, DVec3::Z, DVec3::new(0.6, -0.64, 0.48)] {
            let here = game() * stars::to_world(dir.as_vec3()).as_dvec3();
            assert!((way * (stars * dir) - here).length() < 1e-6, "{eye:?}");
        }
        let own = sky::axes(|v| (game() * stars::to_world(v).as_dvec3()).as_vec3());
        for (a, b) in own
            .iter()
            .zip([galaxy.x_axis, galaxy.y_axis, galaxy.z_axis])
        {
            assert!((way * b - *a).length() < 1e-6, "{eye:?}");
        }
    }
}

/// Wherever the eye is, it sees the way of the star from its side, 30 degrees above it. What
/// it sees of everything else is as before.
#[test]
fn the_star_falls_as_the_trial_has_it() {
    use cosmos_gas::draw::Eye as Trial;
    for (above, round, roll) in [(9.0, 200.0, 0.0), (-60.0, 10.0, 0.0), (9.0, 200.0, -7.0)] {
        let eye = Pose {
            far: 120.0,
            above,
            round,
            roll,
            up: 0.0,
            aside: 0.0,
            wide: 42.0,
        };
        let way = hole_gas::turned(&eye);
        let (own, trial) = (hole_gas::view(&eye, way), Trial::default().view());
        assert!((own.eye - trial.eye).length() < 1e-9);
        assert!((own.ahead - trial.ahead).length() < 1e-9 && (own.tan - trial.tan).abs() < 1e-9);
        let turned = own.right.dot(trial.right).clamp(-1.0, 1.0).acos();
        assert!((turned.to_degrees() - roll.abs()).abs() < 1e-5, "{turned}");
        assert!((way * own.up - eye.seen().up).length() < 1e-9);
    }
}

/// What the player has set of the hole that was there, bit by bit.
fn all_of(h: &HoleMode) -> String {
    let d = &h.disc;
    let numbers: Vec<u64> = [h.time, h.there, h.speed, h.stops, h.fell, h.metered]
        .into_iter()
        .chain(h.white)
        .chain([d.outer, d.dense, d.mist, d.spin.a, d.matter.suns])
        .chain(h.goal.numbers())
        .chain(h.now.numbers())
        .map(f64::to_bits)
        .collect();
    format!(
        "{numbers:x?} {:?} {} {} {:?} {:?}",
        h.known, h.accurate, h.paused, h.going, h.falling
    )
}

fn pixels(ctx: &GpuContext, c: &bench::Capture) -> Vec<u8> {
    let all = c.buffer.slice(..);
    all.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    let done = ctx.device.poll(wgpu::PollType::wait_indefinitely());
    done.expect("poll");
    all.get_mapped_range().expect("mapped").to_vec()
}

/// From the throw and back, twice, with a small star: the giant with its disc is there again
/// as it was, to the bit; the throw is the same to the bit; and what is asked for happens.
#[test]
fn a_star_is_thrown_and_taken_back() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut w = Unseen::new(ctx, (640, 360), &Plan::default(), Some(20_000));
    let at = Pose {
        round: 171.3,
        above: 21.7,
        far: 64.0,
        ..w.hole.goal
    };
    (w.hole.goal, w.hole.now) = (at, at);
    for _ in 0..60 {
        w.frame(DT, false);
    }
    // Stopped, so that two pictures of it can be the same. The disc is painted to its end.
    w.hole.paused = true;
    for _ in 0..30 {
        w.frame(DT, false);
    }
    let before = (all_of(&w.hole), w.hole.hole.painted().to_bits());
    let picture = |w: &mut Unseen| {
        bench::hide_panels();
        let c = w.frame(DT, true).expect("a copy");
        bench::show_panels();
        pixels(w.ctx, &c)
    };
    let seen = picture(&mut w);
    let mut records = vec![];
    for _ in 0..2 {
        w.throw();
        let took = w.hole.took.len();
        assert!(w.says("Another hole: 10,000 Suns"), "{:?}", w.words);
        assert!(w.says("The giant would swallow this star whole."));
        assert!(w.says("MOVIE LOOK") && w.says("20,000 pieces") && !w.says("Spin"));
        records.push(w.gas().record.expect("thrown"));
        // Time goes on, and only there.
        let time = w.show().time;
        for _ in 0..30 {
            w.frame(DT, false);
        }
        assert!(w.show().time > time + 1.0);
        assert_eq!(w.hole.took.len(), took, "the other pacer runs");
        w.hole
            .gas
            .as_mut()
            .unwrap()
            .key(&Key::Named(NamedKey::Space));
        let time = w.show().time;
        for _ in 0..5 {
            w.frame(DT, false);
        }
        assert!(w.show().time == time && w.says("Stopped"));
        w.hole
            .gas
            .as_mut()
            .unwrap()
            .key(&Key::Named(NamedKey::Space));
        w.key("]");
        assert_eq!(w.show().fast, 2.0);
        w.key("[");
        w.key("g");
        w.frame(DT, false);
        assert!(w.says("cannot fall in") && w.hole.going == Going::Hovers);
        // The eye: never nearer than 20, and where it looks there is something to see.
        let gas = w.hole.gas.as_mut().unwrap();
        gas.zoom(100.0);
        gas.look(-4000.0, 3000.0, 360.0);
        gas.drag(50.0, 10.0);
        assert_eq!(gas.goal.far, 20.0);
        assert!(gas.goal.up.hypot(gas.goal.aside) < 42.0 && gas.goal.aside > 10.0);
        // Again, from the beginning.
        w.key("1");
        let late = w.show().time;
        w.until(|h| h.gas.as_ref().is_some_and(|g| g.dark == 1.0));
        w.until(|h| h.gas.as_ref().is_some_and(|g| g.dark == 0.0));
        assert!(w.show().time < late, "{} and {late}", w.show().time);
        assert_eq!(w.gas().record.map(|r| (r.throw, r.turn)), {
            let r = records.last().unwrap();
            Some((r.throw, r.turn))
        });
        w.key("0");
        w.until(|h| !h.waits());
        assert!(
            all_of(&w.hole) == before.0,
            "{}\n{}",
            all_of(&w.hole),
            before.0
        );
        w.until(|h| h.gas.as_ref().is_some_and(|g| g.dark == 0.0));
        assert!(w.says("Back where you were."));
        assert_eq!(all_of(&w.hole), before.0);
        assert_eq!(w.hole.hole.painted().to_bits(), before.1);
        assert!(picture(&mut w) == seen, "another picture");
    }
    let bits = |r: &cosmos_gas::throw::Record| {
        let (x, v) = r.throw.middle(500.0);
        let all = [x.x, x.y, v.x, v.y, r.turn.x, r.turn.y, r.turn.z, r.turn.w];
        all.map(f64::to_bits)
    };
    assert_eq!(records[0], records[1]);
    assert_eq!(bits(&records[0]), bits(&records[1]));

    // The last wish counts, also while it goes dark: before the gas is there, and after.
    w.key("1");
    w.until(HoleMode::waits);
    w.key("0");
    while w.hole.waits() {
        w.frame(DT, false);
        assert!(!w.hole.shows_gas());
    }
    assert_eq!(all_of(&w.hole), before.0);

    // From there to another star, which is no gas.
    w.hole.paused = false;
    w.throw();
    w.key("1");
    w.key("2");
    w.until(|h| !h.waits());
    assert_eq!(w.hole.falling, Some(1));
}

/// Without the switch no key means anything else. With it only a hole without spin has gas, and
/// the screen says so.
#[test]
fn only_with_the_switch_and_without_spin() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut w = Unseen::new(ctx, (320, 180), &Plan::default(), None);
    for key in ["0", "1", "2", "g", "f"] {
        assert!(!w.hole.key_for_gas(&Key::Character(key.into())));
    }
    assert!(!w.hole.waits() && !w.hole.shows_gas());
    let gas = GasStar::new(card(ctx), &w.hole.hole, FORMAT, 8_000);
    w.hole.gas = Some(gas);
    w.hole.disc.spin.a = 0.5;
    assert!(!w.hole.key_for_gas(&Key::Character("1".into())));
    w.hole.throw(&ctx.device, &ctx.queue, 0);
    // The panels need a picture or two before they are there.
    for _ in 0..3 {
        w.frame(DT, false);
    }
    assert!(w.says("This hole spins"), "{:?}", w.words);
    // Asked for, and then something else before the star is ready or the picture dark.
    (w.hole.falling, w.hole.disc.spin.a) = (None, 0.0);
    w.key("1");
    assert!(!w.hole.key_for_gas(&Key::Character("0".into())));
    for _ in 0..5 {
        w.frame(DT, false);
    }
    assert!(!w.hole.waits());
}

/// A count in plain words.
#[test]
fn shares_in_words() {
    let shares = cosmos_gas::throw::Shares {
        time: 0.0,
        eaten: 0.031,
        bound: 0.9688,
    };
    let text = "3.1% is swallowed. 96.9% goes round the hole. Nothing flies off for good.";
    assert_eq!(hole_gas::in_words(&shares), text);
    let shares = cosmos_gas::throw::Shares {
        eaten: 0.0,
        bound: 1.0,
        ..shares
    };
    let text = "Nothing is swallowed. All of it goes round the hole. Nothing flies off for good.";
    assert_eq!(hole_gas::in_words(&shares), text);
}

/// Points 3, 4 and 8 of stage 1 in research/notes/gas-in-game.md: the star of the game, as the
/// game lets it fall, looked at every 10 GM/c³; then the same throw again.
/// `COSMOS_GAS_UNTIL`: 6600 if nothing is said.
#[test]
#[ignore = "half an hour of the card"]
fn the_gas_in_the_game() {
    use cosmos_gas::near::{Piece, ends, follow, told};
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let mut lock = Lock::new();
    let var = |k: &str| std::env::var(k).ok().and_then(|x| x.parse::<f64>().ok());
    let until = var("COSMOS_GAS_UNTIL").unwrap_or(6600.0);
    let pieces = var("COSMOS_GAS_PIECES").map_or(PIECES_IN_GAME, |n| n as usize);
    let own = card(ctx);
    let mut w = Unseen::new(ctx, (1280, 720), &Plan::default(), Some(pieces));
    w.key("1");
    let mut all = vec![];
    for turn in 0..2 {
        w.until(HoleMode::shows_gas);
        let throw = w.show().throw;
        let mut looks = Piece::all(&throw, w.show().gas.count as usize);
        let (mut samples, mut before, mut next) = (vec![], 0.0, 10.0);
        while before < until {
            w.frame(DT, false);
            if w.show().done >= next {
                let now = w.show().gas.now(&own);
                assert_eq!(now.full, 0, "something did not fit");
                let sample = follow(&mut looks, &now, before, throw.einstein);
                (before, next) = (sample.time, sample.time + 10.0);
                if samples.len() % 40 == 0 {
                    println!("{turn}: {before:.0}, eaten {:.4}", sample.eaten);
                }
                samples.push(sample);
                lock.share(5.0);
            }
        }
        told(&samples, &looks, &throw);
        for time in [3000.0, 6600.0].into_iter().filter(|t| *t <= until) {
            let e = ends(&samples, time);
            println!("throw {turn} by {time:.0}: eaten, bound, made {e:.6?}");
            all.push(e);
        }
        println!("told: {:?}", w.gas().record.expect("thrown"));
        if turn == 0 {
            w.key("1");
            w.until(|h| h.gas.as_ref().is_some_and(|g| g.dark == 1.0));
        }
    }
    let half = all.len() / 2;
    for (a, b) in all[..half].iter().zip(&all[half..]) {
        for k in 0..2 {
            assert!((a[k] - b[k]).abs() < 0.01, "{a:?} and {b:?}");
        }
    }
}

/// Point 7: how long each picture takes at 2560 x 1440, with the panels, from its beginning
/// until the card is done with it, 60 a second, from the throw to t = 3,000. With
/// `COSMOS_GAS_FLOWS` as the window has it instead: no picture waits for its own, and what
/// counts is how far apart two of them begin. Into `COSMOS_GAS_TIMES`, a table.
#[test]
#[ignore = "eight minutes of the card, and nothing else beside it"]
fn frame_times_of_the_show() {
    use std::fmt::Write;
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let _lock = Lock::new();
    let var = |k: &str| std::env::var(k).ok();
    let flows = var("COSMOS_GAS_FLOWS").is_some();
    let until = var("COSMOS_GAS_UNTIL").map_or(3000.0, |x| x.parse().unwrap());
    let pieces = var("COSMOS_GAS_PIECES").map_or(PIECES_IN_GAME, |n| n.parse().unwrap());
    let begun = Instant::now();
    let mut w = Unseen::new(ctx, (2560, 1440), &Plan::default(), Some(pieces));
    println!("opened after {:.1} s", begun.elapsed().as_secs_f64());
    let tick = std::time::Duration::from_secs_f64(DT);
    let mut table = String::from("time,real,ms,apart,card,picture,rounds,really,shown\n");
    let mut all: Vec<(f64, f64, f64, f64)> = vec![];
    let begun = Instant::now();
    let (mut next, mut last, mut thrown) = (begun, begun, None::<Instant>);
    let mut ready = None;
    let mut rests = vec![];
    loop {
        let start = Instant::now();
        let apart = (start - last).as_secs_f64();
        last = start;
        w.frame(apart.clamp(1e-3, 0.1), false);
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let is_there = w.gas().show.is_some();
        if thrown.is_none() {
            rests.push(ms);
            if is_there && ready.is_none() {
                ready = Some(begun.elapsed().as_secs_f64());
                w.show().pace.waits = !flows;
            }
            if ready.is_some_and(|r| begun.elapsed().as_secs_f64() > r + 1.0) {
                w.key("1");
                thrown = Some(Instant::now());
            }
        } else {
            let real = thrown.map_or(0.0, |t| (start - t).as_secs_f64());
            let shown = w.hole.shows_gas();
            let s = w.show();
            let (time, seen) = (if shown { s.time } else { 0.0 }, s.pace.last);
            let _ = writeln!(
                table,
                "{time:.2},{real:.3},{ms:.3},{:.3},{:.3},{:.3},{},{:.3},{shown}",
                apart * 1e3,
                seen.gas + seen.picture,
                seen.picture,
                seen.rounds,
                s.really
            );
            all.push((time, real, ms, apart * 1e3));
            if time >= until || real > 420.0 {
                break;
            }
        }
        next += tick;
        match next.checked_duration_since(Instant::now()) {
            Some(rest) => std::thread::sleep(rest),
            None => next = Instant::now(),
        }
    }
    if let Some(path) = var("COSMOS_GAS_TIMES") {
        std::fs::write(path, table).expect("the table");
    }
    let report = |name: &str, own: &mut Vec<f64>| {
        own.sort_by(f64::total_cmp);
        let part = |p: f64| own[((own.len() - 1) as f64 * p) as usize];
        let late = own.iter().filter(|x| **x > 1e3 / 60.0).count() as f64 / own.len() as f64;
        println!(
            "{name}: {} pictures, median {:.1} ms, 95 of 100 below {:.1}, 99 below {:.1}, longest {:.1}; over 16.7: {:.2}%",
            own.len(),
            part(0.5),
            part(0.95),
            part(0.99),
            part(1.0),
            100.0 * late
        );
    };
    println!("the star was ready after {:.1} s", ready.unwrap());
    report("the giant while it comes to rest", &mut rests);
    let own = |from: f64, to: f64| -> Vec<f64> {
        let some = all.iter().skip(1).filter(|a| a.0 >= from && a.0 < to);
        some.map(|a| if flows { a.3 } else { a.2 }).collect()
    };
    report("whole show", &mut own(0.0, 1e9));
    for (from, to) in [
        (0.0, 450.0),
        (450.0, 1800.0),
        (1800.0, 3000.0),
        (2000.0, 3000.0),
    ] {
        report(&format!("{from} to {to}"), &mut own(from, to));
    }
    let throw = all.iter().skip(1).filter(|a| a.1 < 2.0);
    let throw = throw.map(|a| if flows { a.3 } else { a.2 });
    println!(
        "longest in the 2 s after the key: {:.1} ms",
        throw.fold(0.0, f64::max)
    );
    for moment in [450.0, 1800.0, 1980.0, 3000.0] {
        if let Some(a) = all.iter().find(|a| a.0 >= moment) {
            println!("t = {moment} after {:.0} s", a.1);
        }
    }
    println!("told: {:?}", w.gas().record);
}

/// The same as [`frame_times_of_the_show`] for the spread gas, which would take long to come
/// to: `COSMOS_GAS_SECONDS` from each of the moments `COSMOS_GAS_AT` on, at `COSMOS_GAS_NEAR`.
#[test]
#[ignore = "some minutes of the card, and nothing else beside it"]
fn frame_times_of_the_spread_gas() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let _lock = Lock::new();
    let var = |k: &str| std::env::var(format!("COSMOS_GAS_{k}")).ok();
    let (from, at) = (var("KEPT").unwrap(), var("AT").unwrap());
    let long: f64 = var("SECONDS").map_or(30.0, |s| s.parse().unwrap());
    let tick = std::time::Duration::from_secs_f64(DT);
    for far in var("NEAR").unwrap_or("120".into()).split(',') {
        let mut together = vec![];
        for moment in at.split(',') {
            let mut w = kept(ctx, (2560, 1440), &from, moment);
            let gas = w.hole.gas.as_mut().unwrap();
            gas.goal.far = far.parse().unwrap();
            gas.now = gas.goal;
            (w.show().pace.waits, w.show().paused) = (true, false);
            let (time, begun) = (w.show().time, Instant::now());
            let (mut next, mut last, mut all) = (begun, begun, vec![]);
            while begun.elapsed().as_secs_f64() < long {
                let start = Instant::now();
                let apart = (start - last).as_secs_f64();
                last = start;
                w.frame(apart.clamp(1e-3, 0.1), false);
                let ms = start.elapsed().as_secs_f64() * 1e3;
                // At first it learns how long things take from here.
                if begun.elapsed().as_secs_f64() > 2.0 {
                    let seen = w.show().pace.last;
                    all.push((ms, seen.gas + seen.picture, seen.picture));
                }
                next = (next + tick).max(Instant::now());
                std::thread::sleep(next.saturating_duration_since(Instant::now()));
            }
            let passed = (w.show().time - time) / begun.elapsed().as_secs_f64();
            println!("from {far}, t = {moment} on, {passed:.2} GM/c^3 a second:");
            let pace = &w.show().pace;
            println!(
                "  the last one: gas {:.1} ms of {:.1} aimed at, {} rounds, spare {:.1}, picture {:.1}",
                pace.last.gas, pace.last.aimed, pace.last.rounds, pace.spare, pace.picture
            );
            together.extend_from_slice(&all);
            told_times(&all);
        }
        println!("from {far}, all:");
        told_times(&together);
    }
}

/// The middle one, 99 of 100 and the longest: of the whole picture, of the card's part of it,
/// and of drawing it.
fn told_times(all: &[(f64, f64, f64)]) {
    let line = |name: &str, mut own: Vec<f64>| {
        own.sort_by(f64::total_cmp);
        let at = |share: f64| own[((own.len() - 1) as f64 * share) as usize];
        println!(
            "  {name}: {:.1} ms, 99 of 100 {:.1}, longest {:.1}, of {}",
            at(0.5),
            at(0.99),
            at(1.0),
            own.len()
        );
    };
    line("picture", all.iter().map(|a| a.0).collect());
    line("card", all.iter().map(|a| a.1).collect());
    line("drawing", all.iter().map(|a| a.2).collect());
}

/// The pictures of the giant that take long, with the star coming to rest beside them and
/// without one: when each began, in seconds from the first, and its milliseconds.
#[test]
#[ignore = "a minute of the card, and nothing else beside it"]
fn long_pictures_beside_the_star() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let _lock = Lock::new();
    for star in [None, Some(PIECES_IN_GAME)] {
        let mut w = Unseen::new(ctx, (2560, 1440), &Plan::default(), star);
        let begun = Instant::now();
        let (mut next, mut ready) = (begun, None);
        let mut all = vec![];
        while begun.elapsed().as_secs_f64() < ready.map_or(40.0, |r: f64| r + 3.0) {
            let start = Instant::now();
            w.frame(DT, false);
            all.push((
                (start - begun).as_secs_f64(),
                start.elapsed().as_secs_f64() * 1e3,
            ));
            if ready.is_none() && w.hole.gas.as_ref().is_some_and(|g| g.show.is_some()) {
                ready = Some(begun.elapsed().as_secs_f64());
            }
            next += std::time::Duration::from_secs_f64(DT);
            match next.checked_duration_since(Instant::now()) {
                Some(rest) => std::thread::sleep(rest),
                None => next = Instant::now(),
            }
        }
        println!("star: {star:?}, ready after {ready:.1?} s");
        for (k, (at, ms)) in all.iter().enumerate().filter(|(_, a)| a.1 > 14.0) {
            println!("  picture {k} at {at:.2} s: {ms:.1} ms");
        }
        let longest = all.iter().map(|a| a.1).fold(0.0, f64::max);
        println!("  longest of {}: {longest:.1} ms", all.len());
    }
}

/// The gas's sky is as bright as the movie look's from the same place, and its stars as wide:
/// what a player sees there before the throw is what they see after it.
#[test]
fn the_sky_is_as_bright_as_before() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let size = (960, 540);
    let mut w = Unseen::new(ctx, size, &Plan::default(), Some(8_000));
    bench::hide_panels();
    let before = w.sky_before();
    let row = before.row as usize;
    let before = pixels(ctx, &before);
    w.key("1");
    w.until(|h| h.shows_gas() && h.gas.as_ref().is_some_and(|g| g.dark == 0.0));
    let after = w.frame(DT, true).expect("a copy");
    let after = pixels(ctx, &after);
    bench::show_panels();
    // Away from the words above and from the star, which is on the right.
    for (what, x, y) in [
        ("Milky Way", 230..400, 40..160),
        ("round the hole", 320..640, 170..400),
        ("below", 450..700, 430..530),
        ("dark", 740..950, 60..300),
    ] {
        let sum = |p: &[u8]| -> (f64, f64) {
            let all = y.clone().flat_map(|y| x.clone().map(move |x| (x, y)));
            let light = all.map(|(x, y)| (0..3).map(|c| f64::from(p[y * row + 4 * x + c])).sum());
            let light: Vec<f64> = light.collect();
            let n = light.len() as f64;
            let bright = light.iter().filter(|l| **l > 90.0).count() as f64;
            (light.iter().sum::<f64>() / n, bright / n)
        };
        let ((a, more), (b, less)) = (sum(&before), sum(&after));
        println!("{what}: {a:.2} before, {b:.2} after; bright {more:.4}, {less:.4}");
        assert!((b / a - 1.0).abs() < 0.12, "{what}: {a} before, {b} after");
    }
}
