//! Same process image in both arms. Load W1 after the mathematics suite
//! and retain a resolved inquiry while running the unchanged five stages.
#[allow(dead_code)]
#[path = "../../mse12/src/bin/mse5/pipeline.rs"]
mod pipeline;
#[allow(dead_code)]
#[path = "../../mse12/src/bin/mse5/run.rs"]
mod run;
use ontog_w1::Lab;
use pipeline::{Suite, R};
use run::{Clock, Probe};
use serde_json::json;
use std::{hint::black_box, time::Instant};

fn rss() -> R<[u64; 2]> {
    let stat = std::fs::read_to_string("/proc/self/status")?;
    Ok(["VmRSS:", "VmHWM:"].map(|k| {
        stat.lines()
            .find(|line| line.starts_with(k))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap()
    }))
}
fn main() -> R<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let resident = match args[0].as_str() {
        "resident" => true,
        "alone" => false,
        _ => return Err(std::io::Error::other("unknown arm")),
    };
    let start: u64 = args[1].parse().unwrap();
    let count: u64 = args[2].parse().unwrap();
    let (suite, load) = Clock.measure(|| Suite::load("."))?;
    let before = rss()?;
    let time = Instant::now();
    let lab = resident
        .then(|| Lab::load("../w1/target/scene"))
        .transpose()?;
    let mut query = lab
        .as_ref()
        .map(|l| {
            l.ask(
                "ward",
                "zh",
                "小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。",
            )
        })
        .transpose()?;
    if let Some(q) = query.as_mut() {
        assert_eq!(q.get("conclusion")?.one(&[], "answer")?, "Xiao Li");
    }
    let extra = time.elapsed().as_nanos();
    let after = rss()?;
    println!(
        "{}",
        json!({"math_ns":load,"extra_ns":extra,"before":before,"after":after})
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
    black_box(query);
    Ok(())
}
