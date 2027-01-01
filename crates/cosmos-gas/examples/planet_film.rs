//! Pictures and films of the planet at its star without a window.
//!
//! `cargo run --release -p cosmos-gas --example planet_film -- OUT [key=value ...]`
//! OUT ends in .mp4 for a film, else it is the beginning of the names of PNGs.
//! at=4,8,12: moments of the pictures; when=0:4,10:12: seconds of a film and moments of the
//! planet. A film may change its look on the way: `far=5:3` goes from one to the other,
//! `far=0:5,4:3,12:4` goes through these at those seconds (the last is the film's end).
//! pieces=, wide=, high=, quality= (crf), minutes= (on the star's surface, in a second);
//! heavy=1 (`Dive::heavy`), mass=, size=, from=, near=, drag=, dragged=, weightless=, core= (`planet::Dive`); far,
//! round, above, right, up, open, tilt (the eye); thick, cooler, contrast, bright, shone,
//! star, eye, sky, deep (`lit::Style`).

use cosmos_gas::card::Card;
use cosmos_gas::dive::Run;
use cosmos_gas::film::{Easel, Film, curve, save};
use cosmos_gas::lit::{Eye, Style};
use cosmos_gas::planet::Dive;
use std::collections::HashMap;

/// `0:5,3:8`: at which second which number.
fn pairs(text: &str) -> Vec<(f64, f64)> {
    let one = |x: &str| x.parse().unwrap_or_else(|_| panic!("{text}: a number?"));
    text.split(',')
        .filter_map(|p| p.split_once(':'))
        .map(|(a, b)| (one(a), one(b)))
        .collect()
}

/// Where the thickest hundredth of the planet is, to aim the eye: degrees around the star
/// and radii of the star from its middle.
fn thickest(card: &Card, run: &Run) -> (f32, f32) {
    let now = run.gas.now(card);
    let mut own: Vec<usize> = (0..run.of_planet as usize).collect();
    own.sort_by(|a, b| now.dense[*b].x.total_cmp(&now.dense[*a].x));
    own.truncate(own.len() / 100);
    let sum: glam::Vec3 = own.iter().map(|i| now.place[*i].truncate()).sum();
    let at = sum / own.len() as f32;
    (at.y.atan2(at.x).to_degrees(), at.length())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().ok_or("where to?")?;
    let keys: HashMap<&str, &str> = args[1..].iter().filter_map(|a| a.split_once('=')).collect();
    // A number, or what lies between two of them at `t` from 0 to 1.
    let at = |k: &str, own: f64, t: f64| -> f64 {
        let Some(text) = keys.get(k) else { return own };
        let all: Vec<f64> = text.split(':').filter_map(|x| x.parse().ok()).collect();
        if text.contains(',') {
            let all: Vec<(f64, f64)> = pairs(text);
            return curve(&all, t * all.last().expect("some").0);
        }
        let s = t * t * (3.0 - 2.0 * t);
        match all[..] {
            [a] => a,
            [a, b] => a + (b - a) * s,
            _ => panic!("{k}: a number or two"),
        }
    };
    let key = |k: &str, own: f64| at(k, own, 0.0);
    let size = (key("wide", 1920.0) as u32, key("high", 1080.0) as u32);
    let d = if key("heavy", 0.0) > 0.5 {
        Dive::heavy()
    } else {
        Dive::default()
    };
    let far = key("from", d.far);
    let dive = Dive {
        mass: key("mass", d.mass),
        wide: key("size", d.wide),
        far,
        near: key(
            "near",
            if keys.contains_key("from") {
                far
            } else {
                d.near
            },
        ),
        drag: key("drag", d.drag),
        dragged: key("dragged", d.dragged),
        weightless: key("weightless", d.weightless),
        core: key("core", d.core),
        ..d
    };
    let card = Card::new()?;
    let easel = Easel::new(&card, size);
    let mut run = Run::new(
        &card,
        dive,
        key("pieces", 36_000.0) as usize,
        Easel::FORMAT,
        true,
    );
    println!(
        "{} pieces, {} of them the planet's",
        run.gas.count, run.of_planet
    );
    let look = |t: f64| {
        let (eye, s) = (Eye::default(), Style::default());
        (
            Eye {
                far: at("far", eye.far, t),
                round: at("round", eye.round, t),
                above: at("above", eye.above, t),
                aside: (at("right", eye.aside.0, t), at("up", eye.aside.1, t)),
                open: at("open", eye.open, t),
                tilt: at("tilt", eye.tilt, t),
            },
            Style {
                thick: at("thick", s.thick, t),
                cooler: at("cooler", s.cooler, t),
                contrast: at("contrast", s.contrast, t),
                bright: at("bright", s.bright, t),
                shone: at("shone", s.shone, t),
                star: at("star", s.star, t),
                by_eye: at("eye", s.by_eye, t),
                sky: at("sky", s.sky, t),
                deep: at("deep", s.deep, t),
            },
        )
    };
    let paint = |run: &mut Run, time: f64, minutes: f64, t: f64| {
        run.go(&card, time);
        let (eye, style) = look(t);
        easel.paint(&card, |encoder, view| {
            run.scene.picture(
                &card, encoder, &run.gas, time, minutes, &eye, &style, view, size,
            );
        })
    };
    if !out.ends_with(".mp4") {
        let all = keys.get("at").copied().unwrap_or("4,8,12,16,20,30");
        for time in all.split(',').filter_map(|x| x.parse::<f64>().ok()) {
            let pixels = paint(&mut run, time, 3.0, 0.0);
            save(&format!("{out}-{time:05.2}.png"), size, &pixels)?;
            let (round, far) = thickest(&card, &run);
            println!(
                "t {time}: the planet's thickest part is at {round:.0} degrees, {far:.2} radii"
            );
        }
        return Ok(());
    }
    let when = pairs(keys.get("when").ok_or("when?")?);
    let many = (when.last().ok_or("when?")?.0 * 60.0) as u32;
    let mut film = Film::new(out, size, key("quality", 16.0) as u32)?;
    let began = std::time::Instant::now();
    for k in 0..many {
        let t = f64::from(k) / f64::from(many - 1);
        let seconds = f64::from(k) / 60.0;
        let minutes = 3.0 + seconds * key("minutes", 1.0);
        film.add(&paint(&mut run, curve(&when, seconds), minutes, t))?;
        if k % 120 == 0 {
            println!("{k} of {many}, {:.0} s", began.elapsed().as_secs_f64());
        }
    }
    film.end()
}
