//! Pictures and films of the white dwarf without a window.
//!
//! `cargo run --release -p cosmos-gas --example film -- OUT [key=value ...]`
//! OUT ends in .mp4 for a film, else it is the beginning of the names of PNGs.
//! when=0:330,4:620,16:3300: seconds of the film and moments of the star, in place of the
//! three below. at= moments of the pictures, with commas; or start=, end=, seconds= of a film. A film
//! may change its look on the way: `far=170:120` goes from one to the other.
//! pieces=, wide=, high=, quality= (crf), pressure=0, einstein=0; far, round, above,
//! right, up, open (the eye); thick, cooler, bright, ember, contrast, stars, sky, glare;
//! turn, lean: the game's sky for a star with these (see `hole_still` of the viewer).

use cosmos_gas::card::Card;
use cosmos_gas::draw::{Eye, Style};
use cosmos_gas::film::{Film, Stage, curve, save};
use cosmos_gas::gas::Law;
use cosmos_gas::throw::Throw;
use std::collections::HashMap;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().ok_or("where to?")?;
    let keys: HashMap<&str, &str> = args[1..].iter().filter_map(|a| a.split_once('=')).collect();
    // A number, or what lies between two of them at `t` from 0 to 1.
    let at = |k: &str, own: f64, t: f64| -> f64 {
        let Some(text) = keys.get(k) else { return own };
        let all: Vec<f64> = text.split(':').filter_map(|x| x.parse().ok()).collect();
        let s = t * t * (3.0 - 2.0 * t);
        match all[..] {
            [a] => a,
            [a, b] => a + (b - a) * s,
            _ => panic!("{k}: a number or two"),
        }
    };
    let key = |k: &str, own: f64| at(k, own, 0.0);
    let size = (key("wide", 1920.0) as u32, key("high", 1080.0) as u32);
    let mut throw = Throw::dwarf();
    throw.near = key("near", throw.near);
    throw.far = key("orbit", throw.far);
    throw.einstein = key("einstein", throw.einstein);
    let card = Card::new()?;
    let law = Law {
        pressure: key("pressure", 1.0) > 0.0,
        widest: 10.0,
        ..throw.law()
    };
    let mut stage = Stage::new(&card, throw, key("pieces", 100_000.0) as usize, law, size);
    if keys.contains_key("turn") {
        let (turn, lean) = (key("turn", 0.0), key("lean", 0.0));
        stage.draw.sky_of_the_game(&card, turn, lean);
    }
    let look = |t: f64| {
        let (eye, style) = (Eye::default(), Style::default());
        (
            Eye {
                far: at("far", eye.far, t),
                round: at("round", eye.round, t),
                above: at("above", eye.above, t),
                aside: (at("right", eye.aside.0, t), at("up", eye.aside.1, t)),
                open: at("open", eye.open, t),
                exact: None,
            },
            Style {
                thick: at("thick", style.thick, t),
                cooler: at("cooler", style.cooler, t),
                bright: at("bright", style.bright, t),
                ember: at("ember", style.ember, t),
                contrast: at("contrast", style.contrast, t),
                white: at("white", style.white, t),
                stars: at("stars", style.stars, t),
                dots: at("dots", style.dots, t),
                sky: at("sky", style.sky, t),
                glare: at("glare", style.glare, t),
                shifted: at("shifted", 1.0, t) > 0.0,
                spread: None,
            },
        )
    };
    if !out.ends_with(".mp4") {
        let all = keys.get("at").copied().unwrap_or("300,1000,2200");
        for time in all.split(',').filter_map(|x| x.parse::<f64>().ok()) {
            stage.go(&card, time);
            let (eye, style) = look(0.0);
            let pixels = stage.picture(&card, time, &eye, &style);
            save(&format!("{out}-{time:04.0}.png"), size, &pixels)?;
        }
        return Ok(());
    }
    let when: Vec<(f64, f64)> = match keys.get("when") {
        Some(text) => text
            .split(',')
            .filter_map(|p| p.split_once(':'))
            .map(|(a, b)| (a.parse().expect("seconds"), b.parse().expect("a moment")))
            .collect(),
        None => vec![
            (0.0, key("start", 100.0)),
            (key("seconds", 15.0), key("end", 2600.0)),
        ],
    };
    let many = (when.last().ok_or("when?")?.0 * 60.0) as u32;
    let mut film = Film::new(out, size, key("quality", 16.0) as u32)?;
    let began = std::time::Instant::now();
    for k in 0..many {
        let t = f64::from(k) / f64::from(many - 1);
        let time = curve(&when, f64::from(k) / 60.0);
        stage.go(&card, time);
        let (eye, style) = look(t);
        film.add(&stage.picture(&card, time, &eye, &style))?;
        if k % 60 == 0 {
            println!("{k} of {many}, {:.0} s", began.elapsed().as_secs_f64());
        }
    }
    film.end()
}
