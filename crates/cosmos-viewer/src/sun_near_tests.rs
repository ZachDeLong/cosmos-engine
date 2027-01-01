use super::*;
use crate::render::flight::{Flight, sun_radius};

fn the_sun() -> Thing {
    Thing {
        who: Who::Sun,
        r: DVec3::ZERO,
        radius: sun_radius(),
        gm: 1.0,
        star: true,
        color: [1.0; 3],
        face: None,
        name: "Sun",
    }
}

/// There can be two at once. A third one waits until the oldest has faded, and then begins at
/// its beginning. Each ends by itself.
#[test]
fn eruptions_come_one_after_the_other() {
    let mut near = Near::default();
    let dt = 1.0 / 60.0;
    let mut minutes = 100.0;
    let mut go = |near: &mut Near, seconds: f64| {
        for _ in 0..(seconds / dt) as usize {
            minutes += dt;
            near.go_on(dt, minutes);
        }
        minutes
    };
    near.erupt(DVec3::X, DVec3::Z, 1.0);
    let now = go(&mut near, 10.0);
    let first = *near.eruption().expect("under way");
    assert!((now - first.began - 10.0).abs() < 0.1 && first.share == 1.0);
    near.erupt(DVec3::Y, DVec3::Z, 0.8);
    go(&mut near, 2.0);
    assert!(near.eruptions() == 2 && near.eruptions[0].share == 1.0);
    near.erupt(DVec3::Z, DVec3::X, 0.8);
    go(&mut near, 0.5 * MAKES_ROOM);
    let fades = near.eruptions[0];
    assert!(fades.at == DVec3::X && (0.3..0.7).contains(&fades.share));
    let now = go(&mut near, MAKES_ROOM);
    let third = *near.eruption().unwrap();
    assert!(third.at == DVec3::Z && third.share == 1.0 && now - third.began < MAKES_ROOM);
    assert!(near.eruptions() == 2 && near.eruptions[0].at == DVec3::Y);
    go(&mut near, 60.0);
    assert!(near.eruptions() == 0, "they are over");
}

/// The first eruption that somebody sees tears off. After that there are all kinds, and most
/// tear off or fall back.
#[test]
fn eruptions_are_of_all_kinds() {
    use crate::sun::extreme::Kind;
    let mut near = Near::default();
    let mut kinds = vec![];
    for k in 0..60 {
        near.erupt(DVec3::X, DVec3::Z, 1.0);
        // Until there is room for it, and it has begun.
        for j in 0..90 {
            near.go_on(1.0 / 60.0, 60.0 * k as f64 + j as f64 / 60.0);
        }
        kinds.push(near.eruption().expect("under way").kind);
    }
    assert_eq!(kinds[0], Kind::Leaves);
    let many = |kind| kinds.iter().filter(|k| **k == kind).count();
    let [leaves, falls, jets] = [Kind::Leaves, Kind::Falls, Kind::Jet].map(many);
    assert!(
        leaves > falls && falls > jets / 2 && jets > 4,
        "{leaves}, {falls}, {jets}"
    );
}

/// Too much for the card is not for good: it is tried again after a while, later each time,
/// and at once when somebody arrives.
#[test]
fn a_busy_card_is_asked_again() {
    let mut near = Near::default();
    assert_eq!(near.without(), Some(Without::Never));
    for k in 0..3 {
        near.rest();
        let long = RESTS * 2f64.powi(k);
        near.wait(long - 0.1);
        assert_eq!(near.without(), Some(Without::Busy), "{k}");
        near.wait(0.2);
        assert!(near.rests.is_none(), "{k}");
    }
    near.rest();
    near.try_again();
    assert!(near.rests.is_none());
}

/// Another program on the card makes most pictures late, but not all. A slow card is slow
/// in each.
#[test]
fn what_others_take_does_not_count() {
    let most = TOO_MUCH * NEAR_ENOUGH;
    let mut took: Vec<f64> = (0..TIMED).map(|k| if k < 6 { 4.0 } else { 60.0 }).collect();
    assert!(!is_too_much(&took));
    took.fill(1.1 * most);
    assert!(is_too_much(&took));
    took.fill(0.9 * most);
    assert!(!is_too_much(&took));
}

/// The button's eruption begins at the edge that is seen, with room over it, and a click
/// at the edge gives the place under the pointer. Where there is no edge in the picture
/// both say so.
#[test]
fn an_eruption_starts_where_it_can_be_seen() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let suns = Suns::new(&ctx.device, &ctx.queue);
    let mut f = Flight::new();
    let radius = sun_radius();
    let (w, h) = (1600.0, 900.0);
    let room = [0.03 * w, 60.0, 0.97 * w, h - 125.0];
    let size = (w as u32, h as u32);
    for way in [
        DVec3::NEG_X,
        DVec3::new(0.6, -0.8, 0.1),
        DVec3::new(0.2, 0.3, 0.9),
    ] {
        let eye = way.normalize() * 4.47 * radius;
        f.look_from(eye, DVec3::ZERO, [0.0; 2]);
        let view = f.view(size);
        let (at, along) = suns
            .best_place(&view, room)
            .expect("the whole Sun is there");
        assert!((at.length() - 1.0).abs() < 1e-9 && along.dot(at).abs() < 0.2);
        // At the edge: at a right angle to the way there, or almost.
        let to = (at * radius - eye).normalize();
        assert!(to.dot(at).abs() < 0.2, "{}", to.dot(at));
        for high in [1.0, 1.3] {
            let [x, y, _] = view.place(at * radius * high).unwrap();
            assert!(x > room[0] && x < room[2] && y > room[1] && y < room[3]);
        }
        // A click there.
        let disc = view.pixels(&the_sun());
        for k in 0..12 {
            let (s, c) = (f64::from(k) * 30.0).to_radians().sin_cos();
            let px = |far: f64| (0.5 * w + far * disc * c, 0.5 * h - far * disc * s);
            let (at, _) = suns.edge_at(&view, px(1.0)).expect("on the edge");
            let [x, y, _] = view.place(at * radius).unwrap();
            let off = (x - px(1.0).0).hypot(y - px(1.0).1);
            assert!(off < 6.0, "{off} pixels off");
            assert!(suns.edge_at(&view, px(0.7)).is_none(), "on the disc");
            assert!(suns.edge_at(&view, px(1.4)).is_none(), "beside it");
        }
    }
    // Straight down from low above.
    f.look_from(DVec3::X * 1.1 * radius, DVec3::ZERO, [0.0; 2]);
    let view = f.view(size);
    assert!(suns.best_place(&view, room).is_none());
    assert!(suns.edge_at(&view, (0.5 * w, 0.5 * h)).is_none());
}

/// A Sun that takes the place of another is painted beside the window, one piece after the
/// other: the card is never given one while it still has the last. Otherwise the window's next
/// picture waits for all of them.
#[test]
fn a_new_sun_is_painted_piece_by_piece() {
    let Some((ctx, _turn)) = crate::test_gpu::turn() else {
        return;
    };
    let suns = Suns::new(&ctx.device, &ctx.queue);
    let (device, queue, pipes) = (&ctx.device, &ctx.queue, &suns.pipes);
    let mut f = Flight::new();
    f.look_from(DVec3::NEG_X * 4.47 * sun_radius(), DVec3::ZERO, [0.0; 2]);
    let view = f.view((2560, 1440));
    let now = Moment {
        view: seen_from(&view),
        middle: -view.eye / UNIT,
        minutes: 900.0,
        eye: 0.0,
        light: None,
        outshine: 1.0,
    };
    for activity in [Activity::Quiet, Activity::Very] {
        let took = std::cell::RefCell::new(Vec::new());
        let begun = std::cell::Cell::new(std::time::Instant::now());
        let rest = || {
            assert!(rest_from(device, queue), "the card is not done");
            took.borrow_mut()
                .push(begun.get().elapsed().as_secs_f64() * 1e3 - PIECES as f64);
            begun.set(std::time::Instant::now());
        };
        let star = Star::sun_in(activity);
        let _rich = Rich::new(device, queue, pipes, &star, &rest);
        rest();
        let mut sun = Sun::new(device, queue, pipes, star, suns.grades[0]);
        sun.alive = true;
        rest();
        Extreme::paint_with((device, queue), pipes, &mut sun, &now, &rest);
        let took = took.borrow();
        let first: Vec<String> = took.iter().take(6).map(|t| format!("{t:.1}")).collect();
        let most = took.iter().skip(2).fold(0.0, |m: f64, t| m.max(*t));
        println!(
            "{activity:?}: {} pieces, first ms {}, most {most:.1}",
            took.len(),
            first.join(" ")
        );
        assert!(took.len() > 4);
    }
}

/// Whoever comes for the first time sees a large flare begin within half a minute, from
/// wherever they come, and it is one of the Sun's own list.
#[test]
fn a_flare_begins_soon_after_one_arrives() {
    let star = Star::sun_in(Activity::Very);
    for k in 0..12 {
        let (s, c) = (k as f64 / 12.0 * std::f64::consts::TAU).sin_cos();
        let eye = DVec3::new(c, s, 0.12).normalize();
        for pick in [0, 1, 7] {
            let minutes = arrival(&star, eye, pick).expect("there is one");
            let soon = list(&star, minutes, minutes + 30.0);
            let large = soon.iter().find(|e| e.class > 2e-5 && e.at.dot(eye) > 0.2);
            assert!(large.is_some_and(|e| e.erupts.is_some()), "{k}: {soon:?}");
        }
    }
}

fn world(who: Who, r: DVec3, radius: f64) -> Thing {
    Thing {
        who,
        r,
        radius,
        gm: 1e-6,
        star: false,
        ..the_sun()
    }
}

/// The whole Sun from `far` of its radii, and the camera.
fn from_afar(far: f64) -> View {
    let mut f = Flight::new();
    f.look_from(DVec3::NEG_X * far * sun_radius(), DVec3::ZERO, [0.0; 2]);
    f.view((1600, 900))
}

/// A world before the Sun is no reason to draw another Sun. A second star is: the camera is
/// set for one of them.
#[test]
fn only_a_star_before_it_takes_the_near_sun_away() {
    let sun = the_sun();
    let view = from_afar(4.47);
    let at = |x: f64| DVec3::NEG_X * x * sun_radius();
    let earth = world(Who::Run(3), at(3.0), 0.05 * sun_radius());
    assert!(view.pixels(&earth) > 14.0);
    let star = Thing {
        star: true,
        ..earth
    };
    let behind = Thing {
        r: at(-9.0),
        ..star
    };
    assert!(!a_star_before(&view, &sun, &[sun, earth]));
    assert!(a_star_before(&view, &sun, &[sun, star]));
    assert!(!a_star_before(&view, &sun, &[sun, behind]));
}

/// What is farther than the Sun is drawn before it, what is nearer after it, each thing once.
#[test]
fn the_picture_is_parted_at_the_sun() {
    let view = from_afar(4.47);
    let at = |x: f64, y: f64| DVec3::new(-x, y, 0.0) * sun_radius();
    // So small that all of them have dots.
    let small = 0.004 * sun_radius();
    let all = [
        world(Who::Run(1), at(2.0, 0.3), small),
        the_sun(),
        world(Who::Run(2), at(-6.0, 3.0), small),
        world(Who::Run(3), at(3.0, -0.2), small),
        world(Who::Run(4), at(-2.0, 1.8), small),
    ];
    let ring = Default::default();
    let mut pieces = crate::render::flight_draw::pieces(&view, &all, &ring, 0.0, false);
    let (farther, nearer) = pieces.around_the_sun();
    let count = |some: &[Piece]| -> u32 {
        let balls = |p: &Piece| match p {
            Piece::Balls(b) => b.end - b.start,
            _ => 0,
        };
        some.iter().map(balls).sum()
    };
    assert_eq!((count(farther), count(nearer)), (2, 2));
    assert_eq!(nearer[0], Piece::Star(Who::Sun));
    // Both that are nearer stand before the disc, and have no dots of light there.
    assert_eq!(before_the_disc(&view, &all).count(), 2);
    pieces.without_dots(&view, before_the_disc(&view, &all), 1.0);
    let lit = pieces.balls.iter().filter(|b| b.dot() > 0.0).count();
    assert_eq!(lit, 2, "those behind the Sun keep theirs");
    // Without a Sun all is behind.
    pieces.order.retain(|p| *p != Piece::Star(Who::Sun));
    assert!(pieces.around_the_sun().1.is_empty());
}

/// When a world comes round from behind the Sun, its glow and the camera's setting go away
/// little by little, from what they are for all that is behind it.
#[test]
fn nothing_jumps_where_a_world_passes_the_sun() {
    let view = from_afar(4.47);
    let sun = the_sun();
    let mut last = 1.0;
    let lost = lost(&view, &sun);
    assert!(lost > 0.1);
    for k in 1..400 {
        // From beside the Sun towards the camera, always as far aside.
        let away = view.eye.length();
        let way = DVec3::new(1.0, 0.5, 0.0).normalize();
        let r = view.eye + way * (away - 0.01 * k as f64 * sun_radius());
        let one = world(Who::Run(1), r, 0.05 * sun_radius());
        let veils = veils(&view, &sun, &[one]);
        let glow = veils.first().map_or(0.0, |(_, v)| v.glow);
        assert!(glow <= last && last - glow < 0.022, "{k}: {last} {glow}");
        if let Some((_, v)) = veils.first() {
            assert!((v.lost - lost * glow).abs() < 1e-9);
            let [x, y, wide, high] = v.rect.map(f64::from);
            let [px, py, _] = view.place(r).unwrap();
            let round = view.pixels(&one);
            assert!(x <= px - round || x == 0.0);
            assert!(x + wide >= px + round || x + wide == 1600.0);
            assert!(y <= py - round && y + high >= py + round);
        }
        last = glow;
    }
    assert!(last < 0.02, "well in front there is little of it: {last}");
    assert_eq!(glow_before(6.0, 1.0), 0.0);
    let behind = world(Who::Run(1), DVec3::X * 3.0 * sun_radius(), sun_radius());
    assert!(veils(&view, &sun, &[behind]).is_empty());
}

/// Each veil is laid when its own world is there and nothing nearer is.
#[test]
fn what_is_before_the_sun_is_drawn_in_stages() {
    let some = [
        Piece::Star(Who::Sun),
        Piece::Balls(3..6),
        Piece::Ring,
        Piece::Balls(6..9),
    ];
    let balls = |a, b| Piece::Balls(a..b);
    let [sun, _, ring, _] = some.clone();
    assert_eq!(Pieces::stages(&some, &[]), [some.to_vec()]);
    assert_eq!(
        Pieces::stages(&some, &[3, 5, 7]),
        [
            vec![sun, balls(3, 4)],
            vec![balls(4, 6)],
            vec![ring, balls(6, 8)],
            vec![balls(8, 9)],
        ]
    );
    assert_eq!(Pieces::stages(&some, &[5, 8]).last(), Some(&vec![]));
}
