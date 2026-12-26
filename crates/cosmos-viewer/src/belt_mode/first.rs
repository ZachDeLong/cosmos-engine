//! What the card meets for the first time, and how long the window waits for it.

use super::*;

/// The longest of a few frames after each thing that is new, in milliseconds. In a
/// process of its own, or it is no longer the first time.
#[test]
#[ignore = "a measurement"]
fn what_comes_for_the_first_time() {
    let begun = Instant::now();
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    println!("{}", ctx.adapter_summary());
    println!("  the card is there after {:.0} ms", ms(begun));
    let begun = Instant::now();
    let mut stage = Stage::new(ctx);
    println!("  pictures' programs {:.0} ms", ms(begun));
    let begun = Instant::now();
    let mut b = BeltMode::new(ctx, &few(200_000));
    println!("  the belt and the Sun {:.0} ms", ms(begun));
    let begun = Instant::now();
    stage.ready(&mut b);
    println!("  its asteroids {:.0} ms", ms(begun));
    let mut run = |b: &mut BeltMode, what: &str| {
        let mut all = vec![];
        for _ in 0..12 {
            let begun = Instant::now();
            stage.frame(b, 1.0 / 60.0, vec![], None);
            let done = ctx.device.poll(wgpu::PollType::wait_indefinitely());
            done.expect("poll");
            all.push(ms(begun));
        }
        let first = all[0].max(all[1]).max(all[2]);
        let rest = all[6..].iter().copied().fold(0.0, f64::max);
        let slow = all.iter().enumerate().filter(|a| *a.1 > 25.0);
        let slow: Vec<String> = slow.map(|(k, ms)| format!("{k}: {ms:.0}")).collect();
        println!(
            "  {what:<20} {first:>7.1} ms, then {rest:>6.1}. {}",
            slow.join(", ")
        );
    };
    run(&mut b, "the first frames");
    run(&mut b, "again");
    for k in 1..=4 {
        b.throw_for_me();
        run(&mut b, &format!("star {k}"));
    }
    b.go(ctx, Goal::before(0));
    run(&mut b, "back to the start");
    b.paused = true;
    for name in [
        "Mercury", "Saturn", "Earth", "Moon", "Jupiter", "Ceres", "Sun",
    ] {
        b.things = b.everything();
        let Some(t) = b.things.iter().find(|t| t.name == name).copied() else {
            continue;
        };
        let way = (-t.r).normalize_or(DVec3::Y) + DVec3::new(0.3, 0.4, 0.3);
        b.flight
            .look_from(t.r + way * (4.5 * t.radius), t.r, [0.0; 2]);
        run(&mut b, name);
    }
    b.leave(ctx, &mut stage.renderer);
}
