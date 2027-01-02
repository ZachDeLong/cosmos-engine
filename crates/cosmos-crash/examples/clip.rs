//! Pictures and films of a crash without a window: every picture is worked out for its own
//! moment, however long that takes.
//!
//! `cargo run --release -p cosmos-crash --example clip -- OUT [key=value ...]`. OUT ends in
//! .mp4 for a film, else it is the beginning of the names of PNGs. at=0,2,8: moments of the
//! pictures, in hours after the touch. when=0:-1,4:0,12:6: seconds of a film and hours.
//! A film may change its look on the way: `far=0:5,4:3,12:4` goes through these at those
//! seconds. Two worlds: m=1,0.5 iron=0.3,0.3 ice=0,0 hot=0,0 day=0,0 angle= speed=; pieces=,
//! wide=, high=, quality= (crf), theta=, stuff=old. The eye: far, round, above, right, up,
//! open, tilt, x, y, z, follow=1 (x, y, z from the largest body on). The look (`Style`): sun, sunup,
//! bright, cooler, white, contrast, glow, thick, sky, rough, drops, spray, dust, vapour,
//! shadows, cut.
//!
//! b.out=OTHER.mp4: a second film of the same run, at the same moments; b.far= and so on
//! are its look. c.out= is a third.
//!
//! quick=1, late=1e-3: the pull leaf by leaf, and each as long as it is good (`Quick`).
//! from=STATE.bin time=T: a film begins with this state, T units after the touch.
//!
//! keep=FOLDER: the state at each picture of `at` is kept there, and taken from there the
//! next time, so that a look can be tried again without the crash.

use cosmos_crash::crash::{CLASSIC, Case};
use cosmos_crash::keep;
use cosmos_crash::live::{APART, Pull, Run};
use cosmos_crash::outcome::verdict;
use cosmos_crash::scene::{Eye, Style};
use cosmos_crash::stuff::Stuff;
use cosmos_crash::world::{HOUR, Recipe};
use cosmos_gas::card::Card;
use cosmos_gas::film::{Easel, Film, curve, save};
use cosmos_gas::gas::Quick;
use glam::DVec3;
use std::collections::HashMap;
use std::time::Instant;

/// `0:5,3:8`: at which second which number.
fn pairs(text: &str) -> Vec<(f64, f64)> {
    let one = |x: &str| x.parse().unwrap_or_else(|_| panic!("{text}: a number?"));
    text.split(',')
        .filter_map(|p| p.split_once(':'))
        .map(|(a, b)| (one(a), one(b)))
        .collect()
}

/// Goes along smoothly from one to the next.
fn along(all: &[(f64, f64)], x: f64) -> f64 {
    let k = all.partition_point(|p| p.0 <= x);
    if k == 0 {
        return all[0].1;
    }
    if k == all.len() {
        return all[k - 1].1;
    }
    let (a, b) = (all[k - 1], all[k]);
    let t = (x - a.0) / (b.0 - a.0);
    a.1 + (b.1 - a.1) * t * t * (3.0 - 2.0 * t)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().ok_or("where to?")?;
    let keys: HashMap<&str, &str> = args[1..].iter().filter_map(|a| a.split_once('=')).collect();
    // A number, or what lies between some of them at a second.
    let at = |k: &str, own: f64, second: f64| -> f64 {
        match keys.get(k) {
            None => own,
            Some(text) if text.contains(':') => along(&pairs(text), second),
            Some(text) => text.parse().unwrap_or_else(|_| panic!("{k}: a number?")),
        }
    };
    let key = |k: &str, own: f64| at(k, own, 0.0);
    let two = |k: &str, own: [f64; 2]| -> [f64; 2] {
        let Some((a, b)) = keys.get(k).and_then(|t| t.split_once(',')) else {
            return own;
        };
        [a, b].map(|x| x.parse().unwrap_or_else(|_| panic!("{k}: two numbers?")))
    };
    let size = (key("wide", 1920.0) as u32, key("high", 1080.0) as u32);
    let (m, iron, ice) = (
        two("m", [0.887, 0.133]),
        two("iron", [0.3; 2]),
        two("ice", [0.0; 2]),
    );
    let (hot, day) = (two("hot", [0.0; 2]), two("day", [0.0; 2]));
    let case = Case {
        worlds: [0, 1].map(|k| Recipe {
            hot: hot[k] > 0.5,
            day: day[k],
            ..Recipe::new(m[k], iron[k], ice[k])
        }),
        angle: key("angle", CLASSIC.angle),
        speed: key("speed", CLASSIC.speed),
        ..CLASSIC
    };
    let stuff = if keys.get("stuff") == Some(&"old") {
        Stuff::Tillotson
    } else {
        Stuff::Tables
    };
    let card = Card::new()?;
    let easel = Easel::new(&card, size);
    let mut run = Run::new(
        &card,
        &case,
        key("pieces", 1e5) as usize,
        stuff,
        Pull {
            theta: key("theta", 0.5),
            quick: (key("quick", 0.0) > 0.5).then(|| Quick {
                late: key("late", 0.0) as f32,
                ..Default::default()
            }),
        },
        Easel::FORMAT,
    );
    if let Some(from) = keys.get("from") {
        let state = keep::load(from)?;
        run.start_unrested(&card, APART);
        run.go_on(&card, &state, run.before + key("time", 0.0));
    } else {
        run.start_now(&card);
    }
    let before = run.before;
    println!(
        "{} pieces, {:.1} h before they touch",
        run.gas.count,
        before / HOUR
    );
    let look = |of: &str, second: f64, main: DVec3| {
        let (eye, s) = (Eye::default(), Style::default());
        let at = |k: &str, own: f64| at(&format!("{of}{k}"), own, second);
        (
            Eye {
                to: DVec3::new(at("x", 0.0), at("y", 0.0), at("z", 0.0)) + main * at("follow", 0.0),
                far: at("far", eye.far),
                round: at("round", eye.round),
                above: at("above", eye.above),
                aside: (at("right", 0.0), at("up", 0.0)),
                open: at("open", eye.open),
                tilt: at("tilt", 0.0),
                exact: None,
            },
            Style {
                sun: (at("sun", s.sun.0), at("sunup", s.sun.1)),
                bright_sun: at("bright", s.bright_sun),
                cooler: at("cooler", s.cooler),
                white: at("white", s.white),
                contrast: at("contrast", s.contrast),
                glow: at("glow", s.glow),
                thick: at("thick", s.thick),
                sky: at("sky", s.sky),
                rough: at("rough", s.rough),
                drops: at("drops", s.drops),
                spray: at("spray", s.spray),
                dust: at("dust", s.dust),
                vapour: at("vapour", s.vapour),
                shadows: at("shadows", 1.0) > 0.5,
                cut: at("cut", 0.0) > 0.5,
                ..s
            },
        )
    };
    let paint = |run: &mut Run, of: &str, second: f64, since: f64, main: DVec3| {
        let (eye, style) = look(of, second, main);
        let moment = run.moment(since);
        easel.paint(&card, |encoder, view| {
            run.scene
                .picture(&card, encoder, &run.gas, &moment, &eye, &style, view, size);
        })
    };
    let began = Instant::now();
    if !out.ends_with(".mp4") {
        let all = keys.get("at").copied().unwrap_or("0,1,3,8,24");
        let folder = keys.get("keep").copied();
        for hours in all.split(',').filter_map(|x| x.parse::<f64>().ok()) {
            let time = (before + hours * HOUR).max(0.0);
            let since = time - run.time;
            let path = folder.map(|f| format!("{f}/{hours:05.2}.bin"));
            match path.as_ref().map(|p| keep::load(p)) {
                Some(Ok(state)) => {
                    run.go_on(&card, &state, time);
                    let v = verdict(&state, &run.worlds);
                    let mut both = [cosmos_crash::scene::Body::default(); 2];
                    for (b, r) in both.iter_mut().zip(&v.outcome.rests) {
                        b.x = r.x;
                        b.v = r.v;
                        b.radius =
                            run.worlds.earth.radius * (r.mass / run.worlds.earth.mass).cbrt();
                    }
                    run.scene.bodies(&card, &both);
                    // The crusts grow in steps, as they do when each picture is drawn.
                    for _ in 0..20 {
                        paint(&mut run, "", 0.0, since / 20.0, DVec3::ZERO);
                    }
                }
                _ => {
                    // As often as the eye would see it, so that the bodies are not lost.
                    let from = run.time;
                    let steps = (since / 0.15).ceil().max(1.0);
                    for k in 1..=steps as u32 {
                        run.go(&card, from + since * f64::from(k) / steps);
                        paint(&mut run, "", 0.0, since / steps, DVec3::ZERO);
                    }
                    if let Some(p) = &path {
                        keep::save(p, &run.state(&card).0)?;
                    }
                }
            }
            let v = verdict(&run.state(&card).0, &run.worlds);
            let main = v.outcome.rests.first().map_or(DVec3::ZERO, |r| r.x);
            println!(
                "{hours} h after {:.0} s: {} Largest at {main:.1}",
                began.elapsed().as_secs_f64(),
                v.words
            );
            let pixels = paint(&mut run, "", 0.0, 0.0, main);
            save(&format!("{out}{hours:05.2}.png"), size, &pixels)?;
        }
        return Ok(());
    }
    let when = pairs(keys.get("when").ok_or("when?")?);
    let frames = (when.last().ok_or("when?")?.0 * 60.0) as u32;
    let mut films = vec![];
    for of in ["", "b.", "c."] {
        let own = match of {
            "" => Some(out.as_str()),
            _ => keys.get(format!("{of}out").as_str()).copied(),
        };
        if let Some(own) = own {
            films.push((of, Film::new(own, size, key("quality", 16.0) as u32)?));
        }
    }
    let mut last = 0.0;
    // Where the largest body is, from now and then.
    let (mut main, mut wish) = (DVec3::ZERO, DVec3::ZERO);
    for k in 0..frames {
        let second = f64::from(k) / 60.0;
        let hours = curve(&when, second);
        let time = (before + hours * HOUR).max(0.0);
        run.go(&card, time);
        if k % 30 == 0 && hours > 0.5 {
            let v = verdict(&run.state(&card).0, &run.worlds);
            wish = v.outcome.rests.first().map_or(DVec3::ZERO, |r| r.x);
            if k % 60 == 0 {
                println!("  {hours:.2} h: {}", v.words);
            }
        }
        main += (wish - main) * 0.04;
        for (n, (of, film)) in films.iter_mut().enumerate() {
            let since = if n == 0 { time - last } else { 0.0 };
            film.add(&paint(&mut run, of, second, since, main))?;
        }
        last = time;
        if k % 60 == 0 {
            println!(
                "second {second:.0}: {hours:.2} h, {:.0} s",
                began.elapsed().as_secs_f64()
            );
        }
    }
    for (_, film) in films {
        film.end()?;
    }
    Ok(())
}
