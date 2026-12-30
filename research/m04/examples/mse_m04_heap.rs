//! Mirror MSE-12 heap probes for the same three arms. No timing here.
#[path = "../../m03/examples/common/heap.rs"]
mod heap;
#[allow(dead_code)]
#[path = "../../mse12/src/bin/mse5/pipeline.rs"]
mod pipeline;
#[allow(dead_code)]
#[path = "../../mse12/src/bin/mse5/run.rs"]
mod run;
#[path = "common/resident.rs"]
mod setup;
use heap::measure;
use pipeline::{invalid, Suite, R};
use run::Probe;
use serde_json::json;
use std::hint::black_box;

struct Heap;
impl Probe for Heap {
    type Sample = [usize; 5];
    fn measure<T>(&mut self, f: impl FnOnce() -> R<T>) -> R<(T, Self::Sample)> {
        measure(f)
    }
}

fn main() -> R<()> {
    let arm = std::env::args()
        .nth(1)
        .ok_or_else(|| invalid("missing benchmark arm"))?;
    let (suite, load) = measure(|| Suite::load("."))?;
    let (resident, setup) = measure(|| setup::Resident::load(&arm))?;
    let ids: Vec<_> = suite.ids().collect();
    for seed in 0..21 {
        for id in &ids {
            let (rec, stats) = run::cycle(&suite, id, seed, 100_000, &mut Heap)?;
            let peak = stats.iter().map(|s| s[0] + s[1]).max().unwrap() - stats[0][0];
            let (fresh, s) = measure(|| suite.solve(&rec.request))?;
            if fresh.table != rec.table || fresh.stats.work != rec.work {
                return Err(invalid("resume mismatch"));
            }
            println!(
                "{}",
                json!({"arm":resident.arm(),"id":id,"seed":seed,"attempts":rec.attempts,"load":load,"setup":setup,
                "extra_peak":peak,"end":stats[4][2],"phases":stats,"fresh":s,"rows":rec.table.rows.len()})
            );
        }
    }
    black_box(resident);
    Ok(())
}
