//! Interleave two independent warm suites to reduce clock drift. Measure memory
//! separately with mse5_heap because both catalogs are resident in this process.
#[allow(dead_code)]
#[path = "../src/bin/mse5/pipeline.rs"]
mod pipeline;
#[allow(dead_code)]
#[path = "../src/bin/mse5/run.rs"]
mod run;
use pipeline::{invalid, Suite, R};
use run::{cycle, Clock, Record};
use serde_json::{json, Value};
use std::time::Instant;

fn sample(s: &Suite, id: &str, seed: u64) -> R<(Record, Value)> {
    let start = Instant::now();
    let (rec, ns) = cycle(s, id, seed, 100_000, &mut Clock)?;
    let total = start.elapsed().as_nanos();
    let stats = json!({"total_ns":total,"ns":ns,"entered":rec.entered,"prefix_cuts":rec.prefix_cuts,"skipped_slots":rec.skipped_slots});
    Ok((rec, stats))
}
fn main() -> R<()> {
    // Single-threaded executable. The mode is captured by load().
    std::env::set_var("ONTOG_PREFIX", "off");
    let full = Suite::load(".")?;
    std::env::remove_var("ONTOG_PREFIX");
    let pruned = Suite::load(".")?;
    for seed in 0..=100 {
        for (j, id) in full.ids().enumerate() {
            let first = (seed as usize + j) % 2 == 0;
            let ((a, old), (b, new)) = if first {
                (sample(&full, id, seed)?, sample(&pruned, id, seed)?)
            } else {
                let b = sample(&pruned, id, seed)?;
                (sample(&full, id, seed)?, b)
            };
            if a.attempts != b.attempts
                || a.request != b.request
                || a.question != b.question
                || a.table != b.table
                || a.answer != b.answer
                || a.work != b.work
                || b.entered + b.prefix_cuts != b.attempts
            {
                return Err(invalid(format!(
                    "different pair or missing plan {id} {seed}"
                )));
            }
            println!(
                "{}",
                json!({"id":id,"seed":seed,"old_first":first,"attempts":a.attempts,"old":old,"new":new})
            );
        }
    }
    Ok(())
}
