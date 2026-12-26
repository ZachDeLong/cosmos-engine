//! Writes the ground that the program makes up for small worlds (`planet_draw/made.rs`), to
//! be measured against ground that was seen. Needs no graphics card.
//!
//! ```text
//! cargo run --release -p cosmos-viewer --example made_ground -- OUT NAME [FACES]
//! ```
//!
//! For each face `NAME-K.high`: heights over the body's axes in its mean radii as `f32`, one
//! texel more on every side, and `NAME-K.rgb`: its colours. `NAME.axes`: half the axes
//! in the same measure. A direction is the real one from the middle, as in the shader.

#[allow(dead_code)]
#[path = "../src/camera.rs"]
mod camera;
#[allow(dead_code)]
#[path = "../src/gpu_time.rs"]
mod gpu_time;
#[allow(dead_code)]
#[path = "../src/render.rs"]
mod render;

use render::planet_draw::made::World;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(out), Some(name)) = (args.next(), args.next()) else {
        return Err("made_ground OUT NAME [FACES]".into());
    };
    let faces = args.next().map_or(Ok(6), |n| n.parse::<usize>())?;
    let begun = std::time::Instant::now();
    let world = World::new(&name).ok_or("its ground is not made here")?;
    println!("{name}: laid out in {:?}", begun.elapsed());
    let axes = world.small.axes.map(|a| a / world.small.radius_km());
    let [a, b, c] = axes;
    std::fs::write(format!("{out}/{name}.axes"), format!("{a} {b} {c}"))?;
    for k in 0..faces.min(6) {
        let begun = std::time::Instant::now();
        let (high, _) = world.heights(k);
        let colour = world.face(k).colour;
        println!("face {k}: {:?} for both", begun.elapsed());
        let high: Vec<u8> = high.iter().flat_map(|h| h.to_le_bytes()).collect();
        std::fs::write(format!("{out}/{name}-{k}.high"), high)?;
        std::fs::write(format!("{out}/{name}-{k}.rgb"), colour)?;
    }
    Ok(())
}
