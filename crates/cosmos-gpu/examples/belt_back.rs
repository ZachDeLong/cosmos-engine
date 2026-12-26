//! What going back in a belt costs, in memory and time (ADR-052):
//! `cargo run --release -p cosmos-gpu --example belt_back -- 1 10 50` (millions).
//!
//! A star is thrown through the belt in year 10 and the run goes on to year 40,
//! as in the window: keeping moments as it would. Then back to just before the
//! throw, to the end again, and to places in between.

use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, Deed, Look, Record};
use cosmos_core::replay::Receipt;
use cosmos_gpu::GpuContext;
use cosmos_gpu::belt_run::{BYTES_EACH, CardBelt, CardRun, TAKEN_EACH, keeps_for};
use cosmos_reference::belt::{AU, Asteroid, years};
use cosmos_reference::belt_run::{Goal, Stepper, block, blocks, start};
use std::time::Instant;

fn tick(year: f64) -> u64 {
    (year / years(1)) as u64
}

fn main() {
    let ctx = GpuContext::new().expect("a graphics card");
    println!("{}", ctx.adapter_summary());
    for n in std::env::args().skip(1) {
        let millions: f64 = n.parse().expect("millions of asteroids");
        measure(&ctx, (millions * 1e6) as u64);
    }
}

fn measure(ctx: &GpuContext, n: u64) {
    let wait = || cubecl::future::block_on(ctx.client.sync()).expect("the card");
    let free = || {
        wait();
        ctx.free_memory(u64::MAX).unwrap_or(0) as f64 / 1e9
    };
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let _ = ctx.client.memory_cleanup();
    let empty = free();
    let begin = start(0, n);
    let t = Instant::now();
    let mut belt = CardBelt::new(ctx, &begin);
    // Three threads, as in the window.
    let all: Vec<u64> = (0..blocks(&begin)).collect();
    for some in all.chunks(3) {
        let parts: Vec<Vec<Asteroid>> = std::thread::scope(|s| {
            let hands = some
                .iter()
                .map(|&k| s.spawn(move || block(&start(0, n), k)));
            let hands: Vec<_> = hands.collect();
            hands.into_iter().map(|h| h.join().unwrap()).collect()
        });
        parts.iter().for_each(|p| belt.add(p));
    }
    wait();
    println!("\n{n} asteroids, made in {:.1} s", ms(t) / 1e3);
    let _ = ctx.client.memory_cleanup();
    let with = free();
    // A moment in new memory, and again in the same.
    let mut old = None;
    let took = [0; 4].map(|_| {
        let t = Instant::now();
        old = belt.keep(old.take());
        wait();
        ms(t)
    });
    println!(
        "a moment in new memory {:.1} ms, in old {:.1?} ms",
        took[0],
        &took[1..]
    );
    drop(old);
    let _ = ctx.client.memory_cleanup();
    let record = Record::new(begin, Receipt::default()).unwrap();
    // The belt is there already, so what is free is for moments.
    let room = keeps_for(n, ctx.free_memory(u64::MAX));
    let mut run = CardRun::new(belt, record, None, Receipt::default(), room);
    let t = Instant::now();
    run.begin().unwrap();
    wait();
    println!(
        "belt {:.2} GB (28 bytes each are {:.2}, counted {:.2}); room for {room} moments; hash \
         and first moment {:.0} ms",
        empty - with,
        (n * BYTES_EACH) as f64 / 1e9,
        (n * TAKEN_EACH) as f64 / 1e9,
        ms(t)
    );

    let most = (1.2e8 / n as f64).max(1.0) as usize;
    // Each call is waited for, as the window does with a frame.
    let mut longest = [0.0f64; 2];
    let mut play = |run: &mut CardRun, to: u64| {
        let t = Instant::now();
        loop {
            let (kept, f) = (run.kept(), Instant::now());
            let reached = run.go(Goal::before(to), None, most).unwrap().reached;
            wait();
            let one = &mut longest[(run.kept() > kept) as usize];
            *one = one.max(ms(f));
            if reached {
                break;
            }
        }
        ms(t)
    };
    let before = play(&mut run, tick(10.0));
    let thrown = run.place();
    let speed = std::f64::consts::TAU * AU / 11.862;
    run.act(Deed::Add(Body {
        id: 100,
        look: Look::NONE,
        radius: 0.0,
        gm: 0.5,
        r: Vec3::new(-16.0, -11.0, 5.0) * (1.0 / AU),
        v: Vec3::new(3.06, 0.9, -0.9) * (1.0 / speed),
    }))
    .unwrap();
    let after = play(&mut run, tick(40.0));
    let end = run.place();
    println!(
        "{} steps to the throw in {before:.0} ms, {} after it in {after:.0} ms; {} moments kept, \
         {:.2} GB in use for them; longest call {:.0} ms, and {:.0} when one was kept",
        thrown.steps,
        end.steps - thrown.steps,
        run.kept(),
        with - free(),
        longest[0],
        longest[1],
    );
    let t = Instant::now();
    let hash = run.belt().hash();
    println!("hash {:.1} ms", ms(t));
    let seek = |run: &mut CardRun, goal: Goal| {
        let t = Instant::now();
        let from = run.place().steps;
        assert!(run.back_to(goal));
        let kept = run.place().steps;
        while !run
            .seek(goal, (2.5e8 / n as f64).max(1.0) as usize)
            .unwrap()
            .reached
        {}
        wait();
        let steps = run.place().steps - kept;
        println!(
            "  from step {from} to {:>5}: {:>6.0} ms, {steps} steps from what was kept",
            run.place().steps,
            ms(t)
        );
    };
    seek(&mut run, Goal::before(thrown.tick));
    seek(&mut run, Goal::ON);
    assert_eq!(run.belt().hash(), hash);
    for year in [35.0, 20.0, 14.0, 8.0, 0.0, 39.0] {
        seek(&mut run, Goal::before(tick(year)));
    }
    seek(&mut run, Goal::ON);
    assert_eq!(run.belt().hash(), hash);
    println!("the same bits at the end");
}
