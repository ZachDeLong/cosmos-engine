//! EXP-047 Stage 2, post hoc: content overlap between record schedules.
//! Compares decoded headers and event sequences (advances and edits), not
//! end digests. Usage: exp047-overlap A.cosmosrp B.cosmosrp [...pairs]
use cosmos_core::replay::{Event, Replay};
use serde_json::json;

fn load(p: &str) -> Replay {
    Replay::decode(&std::fs::read(p).expect(p)).expect(p)
}

fn summary(r: &Replay) -> serde_json::Value {
    let adv: Vec<u64> = r.advances().collect();
    let edits: Vec<_> = r.edits().map(|e| json!([e.tick, e.before, e.after])).collect();
    json!({
        "tracers": r.header().tracers, "seed": r.header().seed, "final_tick": r.final_tick(),
        "events": r.events().len(), "advances": adv.len(),
        "multi_step_advances": adv.iter().filter(|&&a| a > 1).count(),
        "max_batch": r.max_batch(), "edits": edits.len(), "edit_list": edits,
        "receipt_revision": r.receipt().revision,
    })
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut out = Vec::new();
    for pair in a.chunks(2) {
        let (x, y) = (load(&pair[0]), load(&pair[1]));
        let (ex, ey) = (x.events(), y.events());
        let common = ex.iter().zip(ey).take_while(|(p, q)| p == q).count();
        let first_div = (common < ex.len().max(ey.len())).then(|| {
            json!({"index": common, "a": format!("{:?}", ex.get(common)), "b": format!("{:?}", ey.get(common))})
        });
        // Tick at which the schedules diverge (completed steps before it).
        let mut tick = 0u64;
        for e in &ex[..common] {
            if let Event::Advance(s) = e { tick += s; }
        }
        let ea: Vec<_> = x.edits().map(|e| (e.tick, e.before.to_bits(), e.after.to_bits())).collect();
        let eb: Vec<_> = y.edits().map(|e| (e.tick, e.before.to_bits(), e.after.to_bits())).collect();
        out.push(json!({
            "a": pair[0], "b": pair[1],
            "headers_equal": x.header() == y.header(),
            "event_sequences_identical": ex == ey,
            "common_prefix_events": common,
            "common_prefix_ticks": tick,
            "a_is_prefix_of_b": common == ex.len() && ex.len() <= ey.len(),
            "edit_lists_identical": ea == eb,
            "first_divergence": first_div,
            "a_summary": summary(&x), "b_summary": summary(&y),
        }));
    }
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
