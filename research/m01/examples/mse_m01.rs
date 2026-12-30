//! Time unmodified MSE-12 × 5 with or without an idle M0.1 verifier.
//! The M0.1 setup and RSS probes run outside the timed cycles.
#[allow(dead_code)]
#[path = "../../mse12/src/bin/mse5/pipeline.rs"]
mod pipeline;
#[allow(dead_code)]
#[path = "../../mse12/src/bin/mse5/run.rs"]
mod run;
#[path = "common/resident.rs"]
mod setup;

use pipeline::{invalid, Suite, R};
use run::{Clock, Probe};
use serde_json::json;
use std::{hint::black_box, time::Instant};

fn rss() -> R<[u64; 2]> {
    let stat = std::fs::read_to_string("/proc/self/status")?;
    let kib = |key: &str| -> R<u64> {
        stat.lines()
            .find_map(|line| line.strip_prefix(key))
            .and_then(|s| s.split_whitespace().next())
            .ok_or_else(|| invalid(format!("missing {key}")))?
            .parse()
            .map_err(invalid)
    };
    Ok([kib("VmRSS:")?, kib("VmHWM:")?])
}

fn main() -> R<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [arm, start, count] = args.as_slice() else {
        return Err(invalid("expected <math|resident> <first seed> <count>"));
    };
    let with_m01 = match arm.as_str() {
        "math" => false,
        "resident" => true,
        _ => return Err(invalid("unknown arm")),
    };
    let start: u64 = start.parse().map_err(invalid)?;
    let count: u64 = count.parse().map_err(invalid)?;
    let (suite, load) = Clock.measure(|| Suite::load("."))?;
    let before = rss()?;
    let (resident, setup) = Clock.measure(|| with_m01.then(setup::resident).transpose())?;
    let after = rss()?;
    println!(
        "{}",
        json!({"with_m01":resident.is_some(),"m01_checks":with_m01.then_some(setup::CASES),"math_ns":load,"setup_ns":setup,"before":before,"after":after})
    );
    for seed in start..start + count {
        for id in suite.ids() {
            let now = Instant::now();
            let (rec, ns) = run::cycle(&suite, id, seed, 100_000, &mut Clock)?;
            let total = now.elapsed().as_nanos();
            let mut row = rec.value(&suite, seed)?;
            row["total_ns"] = json!(total);
            row["ns"] = json!(run::PHASES
                .iter()
                .zip(ns)
                .collect::<std::collections::BTreeMap<_, _>>());
            println!("{row}");
        }
        println!("{}", json!({"rss":rss()?}));
    }
    black_box(resident);
    Ok(())
}
