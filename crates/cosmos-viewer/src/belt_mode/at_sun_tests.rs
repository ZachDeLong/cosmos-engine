use super::super::at_sun::{BUSY, GLOW, HOW};
use super::*;
use std::collections::HashMap;

/// Frames of a sixtieth until `there`, at most so many seconds of the game.
fn until(stage: &mut Stage, b: &mut BeltMode, most: f64, there: impl Fn(&BeltMode) -> bool) {
    let mut left = (most * 60.0) as usize;
    while !there(b) {
        stage.frame(b, 1.0 / 60.0, vec![], None);
        left -= 1;
        let (f, share) = (&b.flight, b.suns.near.share());
        let how = (f.flies(), f.at() == Who::Sun, share);
        assert!(left > 0, "not in {most} seconds: {how:?}");
    }
}

/// At the near Sun of the grade "Extreme", whatever this card would take.
fn arrive(stage: &mut Stage, b: &mut BeltMode) {
    b.which_sun("extreme");
    stage.ready(b);
    let begun = Instant::now();
    while !b.suns.near.is_ready() {
        stage.frames(b, 1);
        assert!(begun.elapsed().as_secs() < 120, "it is never made");
    }
    // As a player does: two clicks on the Sun.
    let [x, y, _] = b.view(SCREEN).place(DVec3::ZERO).unwrap();
    // Even if a planet's name passes over it just then.
    let name = egui::Rect::from_center_size(egui::pos2(x as f32, y as f32), egui::vec2(60.0, 16.0));
    let mercury = Who::Drawn(World::Mercury);
    b.names.shown.insert(mercury, (1.0, name));
    assert!(!b.fly_there((x, y), SCREEN, 1.0));
    assert!(b.fly_there((x, y), SCREEN, 1.0));
    assert!(b.flight.at() == Who::Sun, "it flies to something else");
    until(stage, b, 9.0, |b| {
        !b.flight.flies() && b.suns.near.share() >= 1.0
    });
    stage.frames(b, 2);
}

/// Two clicks on the Sun lead there, the button starts an eruption in the picture, the
/// planets wait meanwhile, and Esc and the button lead back, where all goes on.
#[test]
fn to_the_sun_and_back() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    b.speed = 10.0;
    arrive(&mut stage, &mut b);
    assert!(b.is_at_sun() && b.at_sun.covers);
    let was = (b.run.place().tick, b.left);
    let texts = stage.texts(&mut b);
    let has = |all: &[String], what: &str| all.iter().any(|t| t.contains(what));
    for what in [
        "The Sun",
        "What is real here?",
        "Back to the planets",
        "Numbers",
    ] {
        assert!(has(&texts, what), "{what}: {texts:?}");
    }
    assert!(has(&texts, GLOW) && has(&texts, HOW) && !has(&texts, "ASTEROID BELT"));

    // The button.
    stage.click(&mut b, "Eruption");
    stage.frames(&mut b, 60);
    let e = *b.suns.near.eruption().expect("the button starts one");
    let view = b.view(SCREEN);
    let [x, y, _] = view.place(e.at * b.things[0].radius).unwrap();
    assert!(x > 0.0 && x < SCREEN.0 as f64 && y > 0.0 && y < SCREEN.1 as f64);
    let texts = stage.texts(&mut b);
    assert!(has(&texts, "An eruption") && has(&texts, "km high") && has(&texts, "true pull"));

    // Its time: stopped, at the usual pace, and fast.
    let minute = |b: &BeltMode| b.suns.minutes(b.lived);
    assert!(b.key_at_sun(&Key::Named(NamedKey::Space)));
    let before = minute(&b);
    stage.frames(&mut b, 50);
    assert!((minute(&b) - before).abs() < 1e-9, "it stands");
    assert!(b.key_at_sun(&Key::Named(NamedKey::Space)));
    for (by, pace) in [(0, 1.0), (3, 8.0), (-7, 1.0 / 60.0)] {
        b.at_sun.change_speed(by);
        let before = minute(&b);
        (0..60).for_each(|_| stage.frame(&mut b, 1.0 / 60.0, vec![], None));
        let gone = minute(&b) - before;
        assert!((gone / pace - 1.0).abs() < 1e-6, "{gone}, not {pace}");
    }
    b.at_sun.change_speed(4);
    assert_eq!((b.run.place().tick, b.left), was, "the planets wait");

    // A click at the edge puts the next one there.
    let disc = view.pixels(&b.things[0]);
    let at = (0.5 * SCREEN.0 as f64 - disc, 0.5 * SCREEN.1 as f64);
    b.press_at_sun(true, at, SCREEN, 1.0);
    b.press_at_sun(false, at, SCREEN, 1.0);
    stage.frames(&mut b, 60);
    let new = *b.suns.near.eruption().unwrap();
    let [x, _, _] = b.view(SCREEN).place(new.at * b.things[0].radius).unwrap();
    assert!((x - at.0).abs() < 20.0, "{x}, not {}", at.0);

    // Down to the loops and up again.
    stage.click(&mut b, "Down to the loops");
    until(&mut stage, &mut b, 9.0, |b| !b.flight.flies());
    assert!(b.over_sun() < 0.12 && b.is_at_sun(), "{}", b.over_sun());
    stage.frames(&mut b, 2);
    stage.click(&mut b, "The whole Sun");
    until(&mut stage, &mut b, 9.0, |b| !b.flight.flies());

    // Back, by the button and by Esc.
    stage.click(&mut b, "Back to the planets");
    until(&mut stage, &mut b, 9.0, |b| !b.flight.flies());
    assert!(!b.is_at_sun() && b.suns.near.share() == 0.0);
    stage.frames(&mut b, 30);
    assert!(b.run.place().tick > was.0, "the planets go on");
    arrive(&mut stage, &mut b);
    assert!(
        !b.leaves() && b.flight.flies(),
        "Esc leads back to the planets"
    );
    until(&mut stage, &mut b, 9.0, |b| !b.flight.flies());
    assert!(!b.is_at_sun());
}

/// While the card is busy there is a line in place of the button, and the button comes back
/// by itself, or when one arrives again.
#[test]
fn without_eruptions_it_says_why() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    arrive(&mut stage, &mut b);
    let says = |stage: &mut Stage, b: &mut BeltMode| {
        let texts = stage.texts(b);
        let has = |what: &str| texts.iter().any(|t| t == what);
        (has("Eruption"), has(BUSY))
    };
    assert_eq!(says(&mut stage, &mut b), (true, false));
    b.suns.near.rest();
    until(&mut stage, &mut b, 3.0, |b| b.suns.near.share() <= 0.0);
    assert_eq!(says(&mut stage, &mut b), (false, true));
    until(&mut stage, &mut b, 12.0, |b| b.suns.near.share() >= 1.0);
    assert_eq!(says(&mut stage, &mut b), (true, false));

    assert!(!b.leaves());
    until(&mut stage, &mut b, 9.0, |b| !b.flight.flies());
    b.suns.near.rest();
    b.flight.fly(Who::Sun, &b.things);
    until(&mut stage, &mut b, 9.0, |b| {
        !b.flight.flies() && b.suns.near.share() >= 1.0
    });
    assert_eq!(says(&mut stage, &mut b), (true, false));
}

/// Where today's Sun becomes the near one, both have the same size, place and colour, and
/// no picture on the way differs much from the one before.
///
/// The light is the same, but not yet the curve that makes a picture of it: the far Sun goes
/// through `tone_fs` as all planets do, the near one through the film of its own camera. So
/// the colours are compared with the film's curve on both sides. As shown, the blue is some
/// 22 of 255 apart. That ends when all of the game has one camera; then [`through_film`] goes.
#[test]
fn the_sun_does_not_jump_on_the_way() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    arrive(&mut stage, &mut b);
    let radius = b.things[0].radius;
    // Both at the same place, half way from one to the other.
    let eye = DVec3::new(0.6, -0.8, 0.1).normalize() * (radius / (0.115 * 0.6886));
    let mut looks = vec![];
    let mut shown = [0.0; 3];
    for name in ["plain", "extreme"] {
        b.which_sun(name);
        b.flight.look_from(eye, DVec3::ZERO, [0.0; 2]);
        stage.frames(&mut b, 90);
        if name == "extreme" {
            b.suns.near.set_share(1.0);
        }
        if let Ok(dir) = std::env::var("SUN_PICTURES") {
            let path = format!("{dir}/{name}.png");
            stage.frame(&mut b, 0.0, vec![], Some(Path::new(&path)));
        }
        let mut look = Look::of(&mut stage, &mut b);
        if name == "plain" {
            shown = look.color;
            let mut known = HashMap::new();
            let film = |p: [u8; 3]| *known.entry(p).or_insert_with(|| through_film(p));
            look = Look::with(&mut stage, &mut b, film);
        }
        looks.push(look);
    }
    let [a, c] = [&looks[0], &looks[1]];
    println!("{a:?}\n{c:?}");
    println!("the far one as shown: {shown:?}");
    assert!((a.x - c.x).abs() < 1.5 && (a.y - c.y).abs() < 1.5);
    assert!((a.radius / c.radius - 1.0).abs() < 0.015);
    for k in 0..3 {
        assert!((a.color[k] - c.color[k]).abs() < 25.0, "colour {k}");
    }

    // The whole way there, picture after picture.
    b.flight.home(&b.things);
    until(&mut stage, &mut b, 9.0, |b| !b.flight.flies());
    stage.frames(&mut b, 30);
    b.flight.fly(Who::Sun, &b.things);
    let (mut last, mut worst): (Option<(f64, Look)>, f64) = (None, 0.0);
    while b.flight.flies() {
        stage.frame(&mut b, 1.0 / 60.0, vec![], None);
        let share = b.suns.near.share();
        // Until the disc is larger than the picture shows whole, there is an edge.
        if share <= 0.0 {
            continue;
        }
        let look = Look::of(&mut stage, &mut b);
        if let Some((_, l)) = &last {
            let by = (0..3).map(|k| (look.color[k] - l.color[k]).abs());
            worst = worst.max(by.fold(0.0, f64::max));
        }
        last = Some((share, look));
    }
    println!("from one picture to the next at most {worst:.1} of 255");
    assert!(worst < 8.0);
}

/// Whoever throws the Earth into the Sun and flies there sees it come down, however fast time
/// went before: at the Sun the planets wait, but not for that. It is told and leaves a flash.
#[test]
fn a_world_falls_into_the_sun_while_one_watches() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    b.speed = 1.0;
    arrive(&mut stage, &mut b);
    let id = World::Earth.id();
    let was = b.left;
    stage.frames(&mut b, 30);
    assert_eq!(b.left, was, "nothing falls, and all wait");
    // From the right, some way before the Sun, as this camera sees it.
    let view = b.view(SCREEN);
    let r = view.right * 0.45 - view.ahead * 0.9;
    let r = Vec3::new(r.x, r.y, r.z) * (12.0 * b.system().sun_radius);
    let v = r * (-6.0 / r.norm());
    assert!(b.act(Deed::Move { id, r, v }));
    let (mut frames, mut dark, mut told) = (0, 0, false);
    let clean = stage.texts(&mut b);
    while b.system().get(id).is_some() {
        stage.frame(&mut b, 1.0 / 60.0, vec![], None);
        frames += 1;
        assert!(b.suns.near.share() >= 1.0, "the near Sun stays");
        dark += before_the_disc(&view, &b.things).next().is_some() as usize;
        told |= frames % 20 == 0
            && stage
                .texts(&mut b)
                .iter()
                .any(|t| t == "The Earth is falling into the Sun");
        assert!(frames < 1200, "it never comes down: {:?}", b.at_sun.falls);
        if [100, 200, 300].contains(&frames) {
            picture_of(&mut stage, &mut b, &format!("fall-{frames}"));
        }
    }
    assert!(
        told && dark > 20 && frames > 120,
        "{told} {dark} {frames} {clean:?}"
    );
    stage.frames(&mut b, 8);
    picture_of(&mut stage, &mut b, "fall-hit");
    let texts = stage.texts(&mut b);
    let fell = |t: &String| t.starts_with("The Earth fell into the Sun at");
    assert!(texts.iter().any(fell), "{texts:?}");
    assert!(b.suns.near.eruptions() == 1, "and gas flies up there");
    stage.frames(&mut b, 700);
    picture_of(&mut stage, &mut b, "fall-after");
    let was = b.left;
    stage.frames(&mut b, 30);
    assert_eq!(b.left, was, "and all wait again");
}

/// `name`.png, if somebody wants to look.
fn picture_of(stage: &mut Stage, b: &mut BeltMode, name: &str) {
    if let Ok(dir) = std::env::var("COSMOS_PICTURES") {
        std::fs::create_dir_all(&dir).unwrap();
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        stage.frame(b, 0.0, vec![], Some(&path));
    }
}

/// A more active Sun takes the place of the one before without a jump, a black picture or
/// one of the two alone for a moment.
#[test]
fn a_more_active_sun_fades_in() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    arrive(&mut stage, &mut b);
    stage.frames(&mut b, 30);
    let off = |a: &[u8], c: &[u8]| {
        let all = a.iter().zip(c).map(|(a, c)| f64::from(a.abs_diff(*c)));
        all.sum::<f64>() / (0.75 * a.len() as f64)
    };
    let before = last_picture(&stage);
    b.suns.near.wish = crate::sun::Activity::Usual;
    let begun = Instant::now();
    let (mut last, mut worst, mut after) = (before.clone(), 0.0_f64, 0);
    // The card may find its pace meanwhile, which is another test's. One sees that in the
    // same picture or in the next one.
    let fine = |b: &BeltMode| b.suns.near.finish().map(|f| (f.samples, f.gas));
    let mut paces = [None; 2];
    while after < 75 {
        stage.frame(&mut b, 1.0 / 60.0, vec![], None);
        let new = last_picture(&stage);
        let pace = fine(&b);
        if paces == [pace; 2] {
            worst = worst.max(off(&last, &new));
        } else {
            assert!(b.suns.near.is_changing() || after > 1, "not at the change");
        }
        paces = [paces[1], pace];
        last = new;
        after += u32::from(!b.suns.near.is_changing());
        assert!(begun.elapsed().as_secs() < 120, "it never comes");
    }
    let whole = off(&before, &last);
    println!("from one picture to the next at most {worst:.2} of 255, in all {whole:.2}");
    assert!(whole > 1.0, "it is the same Sun");
    assert!(worst < 0.2 * whole, "it jumps");
}

/// Middle, size and colour of the disc in a picture.
#[derive(Debug)]
struct Look {
    x: f64,
    y: f64,
    radius: f64,
    color: [f64; 3],
}

impl Look {
    fn of(stage: &mut Stage, b: &mut BeltMode) -> Self {
        Self::with(stage, b, |p| p.map(f64::from))
    }

    /// The same, if each pixel had the colour that `shown` makes of it.
    fn with(
        stage: &mut Stage,
        b: &mut BeltMode,
        mut shown: impl FnMut([u8; 3]) -> [f64; 3],
    ) -> Self {
        let pixels = pixels(stage, b);
        let view = b.view(SCREEN);
        let [cx, cy, _] = view.place(DVec3::ZERO).unwrap();
        let far = view.pixels(&b.things[0]);
        let at = |x: f64, y: f64| -> [f64; 3] {
            let k = 4 * (y as usize * SCREEN.0 as usize + x as usize);
            [0, 1, 2].map(|c| f64::from(pixels[k + c]))
        };
        // The edge is where the light falls off most, from the middle outwards. Loops and
        // clouds stand there in some directions, but not in most.
        // The ground has patterns of its own, so what counts is the light of many
        // directions together.
        let ways = |from: f64| {
            let light = |r: f64| {
                let mut all: Vec<f64> = (0..45)
                    .map(|k| (from + (f64::from(k) - 22.0).to_radians()).sin_cos())
                    .map(|(s, c)| at(cx + r * c, cy + r * s).iter().sum())
                    .collect();
                all.sort_by(f64::total_cmp);
                all[10..35].iter().sum::<f64>()
            };
            let steps = (0..80).map(|k| far * (0.8 + 0.005 * k as f64));
            let fall = |r: &f64| light(r - 1.5) - light(r + 1.5);
            steps.max_by(|a, b| fall(a).total_cmp(&fall(b))).unwrap()
        };
        let [right, down, left, up] = [0.0, 90.0, 180.0, 270.0].map(|a: f64| ways(a.to_radians()));
        let radius = 0.25 * (right + down + left + up);
        let (mut n, mut color) = (0.0, [0.0; 3]);
        let wide = 0.9 * radius;
        for y in (cy - wide) as i32..(cy + wide) as i32 {
            for x in (cx - wide) as i32..(cx + wide) as i32 {
                if (f64::from(x) - cx).hypot(f64::from(y) - cy) < wide {
                    let p = shown(at(f64::from(x), f64::from(y)).map(|c| c as u8));
                    (0..3).for_each(|c| color[c] += p[c]);
                    n += 1.0;
                }
            }
        }
        Self {
            x: cx + 0.5 * (right - left),
            y: cy + 0.5 * (down - up),
            radius,
            color: color.map(|c| c / n),
        }
    }
}

/// What the film of the near Sun's camera (`film` in `camera.rs`) makes of the light that
/// `tone_fs` has made this pixel of.
fn through_film(pixel: [u8; 3]) -> [f64; 3] {
    let luma = |c: [f64; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let curve = |x: f64| 1.0 - (1.0 + 0.5 * x).powi(-2);
    let step = |from: f64, to: f64, x: f64| {
        let k = ((x - from) / (to - from)).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let half = |mut low: f64, mut high: f64, less: &dyn Fn(f64) -> bool| {
        for _ in 0..50 {
            let mid = 0.5 * (low + high);
            *if less(mid) { &mut low } else { &mut high } = mid;
        }
        low
    };
    let linear = pixel.map(|c| match f64::from(c) / 255.0 {
        x if x <= 0.04045 => x / 12.92,
        x => ((x + 0.055) / 1.055).powf(2.4),
    });
    // Back through `tone_fs`: for a brightness each colour follows, and that has to have it.
    let light = |l: f64| {
        let kept = 0.6 * curve(l) / l;
        linear.map(|y| half(0.0, 60.0, &|x| 0.4 * curve(x) + kept * x < y))
    };
    let c = light(half(1e-6, 60.0, &|l| luma(light(l)) > l));

    let red = c[0].max(1e-4);
    let stain = |c: f64, much: f64| c + (1.0 - (c / red).min(1.0)) * much * red;
    let c = [
        c[0],
        stain(c[1], 0.20 * step(1.0, 14.0, red)),
        stain(c[2], 0.24 * step(4.0, 34.0, red)),
    ];
    let film = |x: f64| curve(x) * (curve(x) + 0.02) / (curve(x) + 0.075);
    let l = luma(c).max(1e-6);
    let keep = 0.62 * (1.0 - step(1.2, 9.0, l));
    c.map(|x| {
        let y = (1.0 - keep) * film(x) + keep * x * film(l) / l;
        let y = y.clamp(0.0, 1.0);
        255.0
            * if y <= 0.003_130_8 {
                12.92 * y
            } else {
                1.055 * y.powf(1.0 / 2.4) - 0.055
            }
    })
}

/// The picture of this moment, as it is shown.
fn pixels(stage: &mut Stage, b: &mut BeltMode) -> Vec<u8> {
    stage.frame(b, 0.0, vec![], None);
    last_picture(stage)
}

/// The picture that was drawn last.
fn last_picture(stage: &Stage) -> Vec<u8> {
    let device = &stage.ctx.device;
    let mut enc = device.create_command_encoder(&Default::default());
    let c = bench::encode_capture(device, &mut enc, &stage.target);
    stage.ctx.queue.submit([enc.finish()]);
    let all = c.buffer.slice(..);
    all.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    let done = device.poll(wgpu::PollType::wait_indefinitely());
    done.expect("poll");
    let data = all.get_mapped_range().expect("mapped");
    let rows = data.chunks(c.row as usize);
    rows.flat_map(|r| r[..4 * c.width as usize].to_vec())
        .collect()
}

/// Puts a world of the run somewhere, `r` from the Sun in its radii, at rest.
fn put(stage: &mut Stage, b: &mut BeltMode, world: World, r: DVec3) {
    let long = r * b.system().sun_radius;
    let r = Vec3::new(long.x, long.y, long.z);
    let v = Vec3::new(0.0, 0.0, 0.0);
    let id = world.id();
    assert!(b.act(Deed::Move { id, r, v }), "{:?}", b.said);
    stage.frame(b, 0.0, vec![], None);
}

fn thing(b: &BeltMode, world: World) -> Thing {
    let is = |t: &&Thing| t.face.is_some_and(|f| f.world == world && f.moon.is_none());
    *b.things.iter().find(is).expect("it is there")
}

/// Its radius in pixels, 0 when it is gone.
fn view_of(b: &BeltMode, world: World, size: (u32, u32)) -> f64 {
    let is = |t: &&Thing| t.face.is_some_and(|f| f.world == world && f.moon.is_none());
    b.things
        .iter()
        .find(is)
        .map_or(0.0, |t| b.view(size).pixels(t))
}

/// The mean light of a picture where `inside` says so, 0 to 255.
fn mean(picture: &[u8], size: (u32, u32), inside: impl Fn(f64, f64) -> bool) -> f64 {
    let (mut n, mut sum) = (0.0, 0.0);
    for (k, p) in picture.chunks(4).enumerate() {
        let (x, y) = (k % size.0 as usize, k / size.0 as usize);
        if inside(x as f64 + 0.5, y as f64 + 0.5) {
            sum += p[..3].iter().map(|c| f64::from(*c)).sum::<f64>() / 3.0;
            n += 1.0;
        }
    }
    assert!(n > 20.0, "only {n} pixels");
    sum / n
}

/// The Earth close before the Sun: it is the near Sun that one sees around it, as bright as
/// without the Earth, and the Earth is dark on it and hides it.
#[test]
fn a_world_stands_before_the_near_sun() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    arrive(&mut stage, &mut b);
    let view = b.view(SCREEN);
    let radius = b.things[0].radius;
    let clean = pixels(&mut stage, &mut b);
    // Left of the middle, on the disc.
    let at = view.eye * 0.978 - view.right * 0.012 * radius;
    put(&mut stage, &mut b, World::Earth, at / radius);
    let earth = thing(&b, World::Earth);
    let ([x, y, _], round) = (view.place(earth.r).unwrap(), view.pixels(&earth));
    assert!(round > 60.0 && round < 300.0, "{round} pixels");
    stage.frames(&mut b, 3);
    assert!(b.suns.near.share() >= 1.0, "the near Sun stays");
    let picture = pixels(&mut stage, &mut b);
    picture_of(&mut stage, &mut b, "before-the-sun");
    let from = |px: f64, py: f64| (px - x).hypot(py - y) / round;
    let inside = |px, py| from(px, py) < 0.8;
    let around = |px, py| (1.15..1.6).contains(&from(px, py));
    let [dark, was] = [&picture, &clean].map(|p| mean(p, SCREEN, inside));
    let [now, then] = [&picture, &clean].map(|p| mean(p, SCREEN, around));
    println!(
        "the Earth {dark:.1}, the Sun there {was:.1}; around it {now:.1}, without it {then:.1}"
    );
    assert!(dark < 0.35 * was, "the Sun shines through it");
    assert!((now - then).abs() < 0.12 * then, "another Sun around it");
}

/// Jupiter comes round from behind the Sun, close beside it, and nothing jumps where it
/// passes from what is behind the Sun to what is before it.
#[test]
fn a_world_comes_round_the_sun_without_a_jump() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    arrive(&mut stage, &mut b);
    let view = b.view(SCREEN);
    let away = view.eye.length() / b.things[0].radius;
    // On one line of sight, so that the picture is the same but for how far it is.
    let way = (view.right * 1.5 - view.eye / b.things[0].radius).normalize();
    let mut all = vec![];
    for k in -4..=4 {
        let far = away - 0.02 * f64::from(k) + if k > 0 { 0.01 } else { -0.01 };
        let r = view.eye / b.things[0].radius + way * far;
        put(&mut stage, &mut b, World::Jupiter, r);
        let one = thing(&b, World::Jupiter);
        let ([x, y, _], round) = (view.place(one.r).unwrap(), view.pixels(&one));
        let picture = pixels(&mut stage, &mut b);
        if k == 0 {
            picture_of(&mut stage, &mut b, "beside-the-sun");
        }
        all.push(mean(&picture, SCREEN, |px, py| {
            (px - x).hypot(py - y) < 0.8 * round
        }));
    }
    println!("{all:.1?}");
    let jump = |w: &[f64]| (w[1] - w[0]).abs();
    let worst = all.windows(2).map(jump).fold(0.0, f64::max);
    assert!(worst < 3.0, "{worst:.1} of 255");
}

/// Pictures of a fall with today's Sun and with the near one, and of our Moon before the
/// Sun, into the folder that `COSMOS_PICTURES` names. `COSMOS_MAPS` has the maps.
#[test]
#[ignore = "to look at"]
fn pictures_of_worlds_before_the_sun() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    const SIZE: (u32, u32) = (2560, 1440);
    let mut stage = Stage::of_size(ctx, SIZE);
    let mut b = BeltMode::new(ctx, &few(100_000));
    arrive(&mut stage, &mut b);
    let way = DVec3::new(0.55, -0.83, 0.12).normalize();
    let aside = way.cross(DVec3::Z).normalize();
    // How far it is from the Sun, in its radii, and the camera from it, in its own.
    let cases = [
        ("fall-far", World::Earth, 11.0, 6.0),
        ("fall-near", World::Earth, 4.5, 7.0),
        ("fall-last", World::Earth, 1.6, 12.0),
        ("moon", World::Moon, 6.0, 9.0),
        ("saturn", World::Saturn, 6.0, 9.0),
        ("jupiter", World::Jupiter, 3.0, 12.0),
    ];
    for (k, (name, world, far, near)) in cases.into_iter().enumerate() {
        put(&mut stage, &mut b, world, way * far);
        let one = thing(&b, world);
        // Over its shoulder.
        let eye = one.r + (way + aside * 0.22 + DVec3::Z * 0.08) * (near * one.radius);
        for (kind, which) in [("before", "plain"), ("after", "extreme")] {
            b.which_sun(which);
            b.flight.look_from(eye, DVec3::ZERO, [0.0; 2]);
            // It waits there for its pictures.
            for _ in 0..90 {
                (b.paused, b.at_sun.paused) = (true, true);
                stage.frame(&mut b, 1.0 / 60.0, vec![], None);
            }
            picture_of(&mut stage, &mut b, &format!("{name}-{kind}"));
            let share = b.suns.near.share();
            println!(
                "{name}-{kind}: {:.0} pixels, share {share:.2}",
                b.view(SIZE).pixels(&one)
            );
        }
        put(
            &mut stage,
            &mut b,
            world,
            way * 300.0 + aside * (k as f64 * 90.0 + 40.0),
        );
    }
}

/// The Earth `far` of the Sun's radii from it and at rest, and somebody who does as a player
/// does: flies to it, and drags around it until the Sun is behind it.
fn beside_the_earth(stage: &mut Stage, b: &mut BeltMode, far: f64, size: (u32, u32)) {
    let way = DVec3::new(0.55, -0.83, 0.12).normalize();
    put(stage, b, World::Earth, way * far);
    b.speed = 0.0005;
    let who = thing(b, World::Earth).who;
    b.flight.fly(who, &b.things);
    until(stage, b, 20.0, |b| !b.flight.flies());
    for _ in 0..600 {
        let view = b.view(size);
        if (-view.eye).normalize().dot(view.ahead) > 14f64.to_radians().cos() {
            return;
        }
        b.flight.orbit(12.0, view.ahead.z.signum() * 2.0, &b.things);
        stage.frame(b, 1.0 / 60.0, vec![], None);
    }
    panic!("the Sun is nowhere behind it");
}

/// Whoever goes with the Earth into the Sun has the near Sun before them, to the end. The
/// planets wait for a visitor at the Sun, but not for this one.
#[test]
fn one_falls_into_the_near_sun_beside_the_earth() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    arrive(&mut stage, &mut b);
    beside_the_earth(&mut stage, &mut b, 10.0, SCREEN);
    let id = World::Earth.id();
    let (mut frames, mut full) = (0, false);
    while b.system().get(id).is_some() {
        stage.frame(&mut b, 1.0 / 60.0, vec![], None);
        frames += 1;
        assert!(frames < 3000, "it stops on the way");
        let share = b.suns.near.share();
        assert!(!full || share >= 1.0, "the near Sun goes away again");
        full |= share >= 1.0;
    }
    assert!(full && frames > 60, "{full} {frames}");
}

/// How long the card and all else take for pictures while one falls into the Sun beside the
/// Earth, with today's Sun and with the near one, 2560 x 1440. With `COSMOS_PICTURES` there is a
/// picture every second too, and the times do not count. `COSMOS_FROM`: from how many of the
/// Sun's radii, 24 if it is not said.
#[test]
#[ignore = "a measurement"]
fn frame_times_beside_a_falling_world() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    const SIZE: (u32, u32) = (2560, 1440);
    println!("{}", ctx.adapter_summary());
    let looks = std::env::var_os("COSMOS_PICTURES").is_some();
    let from = std::env::var("COSMOS_FROM").map_or(24.0, |x| x.parse().unwrap());
    for which in ["plain", "extreme"] {
        let mut stage = Stage::of_size(ctx, SIZE);
        let mut b = BeltMode::new(ctx, &few(1_000_000));
        arrive(&mut stage, &mut b);
        b.which_sun(which);
        beside_the_earth(&mut stage, &mut b, from, SIZE);
        let id = World::Earth.id();
        let (mut parts, mut k) = (vec![vec![]; 5], 0);
        while b.system().get(id).is_some() {
            let far = thing(&b, World::Earth).r.length() / b.things[0].radius;
            let begun = Instant::now();
            stage.frame(&mut b, 1.0 / 60.0, vec![], None);
            let wait = ctx.device.poll(wgpu::PollType::wait_indefinitely());
            wait.expect("poll");
            let took = begun.elapsed().as_secs_f64() * 1e3;
            let part = [16.0, 9.0, 4.0, 2.0].iter().filter(|x| far < **x).count();
            parts[part].push((took, b.suns.near.share()));
            if k % 20 == 0 && b.suns.near.share() > 0.0 {
                let (samples, gas, card) = b.suns.near.how();
                let earth = view_of(&b, World::Earth, SIZE);
                println!(
                    "  {far:>5.1} radii: {samples} samples, gas {gas}, {card:.1} ms on the card, the Earth {earth:.0} pixels"
                );
            }
            k += 1;
            if looks && k % 60 == 0 {
                picture_of(&mut stage, &mut b, &format!("beside-{which}-{:02}", k / 60));
            }
            assert!(k < 6000, "it never comes down, {far:.1} radii");
        }
        println!("{which}: {k} pictures");
        let names = ["from 24 radii", "from 16", "from 9", "from 4", "from 2"];
        for (name, part) in names.iter().zip(&parts).filter(|(_, p)| !p.is_empty()) {
            let mut ms: Vec<f64> = part.iter().map(|p| p.0).collect();
            ms.sort_by(f64::total_cmp);
            let at = |x: f64| ms[((ms.len() - 1) as f64 * x) as usize];
            let near = part.iter().map(|p| p.1).sum::<f64>() / part.len() as f64;
            println!(
                "  {name:<14} {:>5} pictures, median {:>6.2} ms, 99% {:>6.2}, longest {:>6.2}, near Sun {near:.2}",
                ms.len(),
                at(0.5),
                at(0.99),
                at(1.0)
            );
        }
    }
}

/// What is behind the Sun has no name on the Sun's disc, and what is just beside its edge has
/// its name on the other side. With either Sun.
#[test]
fn no_name_of_what_is_behind_lies_on_the_sun() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    arrive(&mut stage, &mut b);
    let view = b.view(SCREEN);
    let sun = b.things[0];
    assert_eq!(sun.who, Who::Sun);
    let radius = view.pixels(&sun);
    let eye = view.eye / sun.radius;
    // At so many radii of the disc from its middle, to the left and up or to the right.
    let place = |by: f64, side: DVec3| {
        let px = view.pixel() * radius * by;
        eye + (view.ahead + side * px) * 60.0
    };
    let left = (view.up * 0.8 - view.right * 0.6).normalize();
    for which in ["plain", "extreme"] {
        b.which_sun(which);
        for (by, side, seen) in [
            (0.6, left, false),
            (1.06, left, true),
            (1.06, view.right, true),
            (1.06, -view.right, true),
        ] {
            put(&mut stage, &mut b, World::Uranus, place(by, side));
            for _ in 0..90 {
                (b.paused, b.at_sun.paused) = (true, true);
                stage.frame(&mut b, 1.0 / 60.0, vec![], None);
            }
            let who = thing(&b, World::Uranus).who;
            let shown = b.names.shown.get(&who).copied();
            if seen {
                picture_of(&mut stage, &mut b, &format!("name-{which}"));
            }
            assert_eq!(
                shown.is_some_and(|s| s.0 > 0.9),
                seen,
                "{which} {by} {side}"
            );
            if let Some((_, rect)) = shown {
                let middle = egui::pos2(SCREEN.0 as f32 * 0.5, SCREEN.1 as f32 * 0.5);
                let off = f64::from(rect.distance_to_pos(middle));
                assert!(off >= radius, "{which} {by}: {rect:?} is on the disc");
            }
        }
    }
}
