// Compiled in a disposable crate with three independently sourced adapters.
// Only the immutable core, WD1 reader and finite interpreter are shared.
use serde_json::{json, Value};
use std::{env, io, time::Instant};

macro_rules! adapter {
    ($module:ident,$root:literal) => {
        #[allow(dead_code)]
        mod $module {
            #[path = "pipeline.rs"]
            pub mod pipeline;
            #[path = "run.rs"]
            pub mod run;
            use super::*;
            pub fn sample(
                s: &pipeline::Suite,
                id: &str,
                seed: u64,
            ) -> io::Result<(Value,Value)> {
                let start = Instant::now();
                let (r,ns) = run::cycle(s,id,seed,100_000,&mut run::Clock)?;
                let total = start.elapsed().as_nanos();
                let mut evidence = r.value(s,seed)?;
                let mut metrics=json!({"total_ns":total, "ns":ns});
                for k in ["entered","prefix_cuts","skipped_slots"] {
                    metrics[k] = evidence.as_object_mut().unwrap().remove(k).unwrap_or(json!(0));
                }
                Ok((evidence,metrics))
            }
            pub fn load()->io::Result<pipeline::Suite>{pipeline::Suite::load($root)}
        }
    };
}
fn main() -> io::Result<()> {
    let a = full::load()?;
    let b = rust::load()?;
    let c = relations::load()?;
    let orders = [
        [0, 1, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
        [1, 0, 2],
        [0, 2, 1],
    ];
    let names = ["full", "rust", "relations"];
    let end = env::args().nth(1).unwrap().parse::<usize>().unwrap();
    for seed in 0..=end {
        for (j, id) in a.ids().enumerate() {
            let order = orders[(seed + j) % orders.len()];
            let mut out = json!({"id":id,"seed":seed,"order":order.map(|i|names[i])});
            let mut expected = None;
            let seed = seed as u64;
            for i in order {
                let (evidence, stats) = match i {
                    0 => full::sample(&a, id, seed)?,
                    1 => rust::sample(&b, id, seed)?,
                    _ => relations::sample(&c, id, seed)?,
                };
                if let Some(v) = &expected {
                    assert_eq!(v, &evidence, "{id} {seed}")
                } else {
                    out["attempts"] = evidence["attempts"].clone();
                    expected = Some(evidence)
                }
                out[names[i]] = stats;
            }
            println!("{out}");
        }
    }
    Ok(())
}
