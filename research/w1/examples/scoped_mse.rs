//! Retain the same six answers, either in six inquiries or in one shared board.
//! Use the same executable, static W1 deployment and five-stage math evaluator.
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

const TEXT: &str = "小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。";
const SCENES: [&str; 6] = ["day-1", "night-1", "day-2", "night-2", "day-3", "night-3"];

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
    let shared = match args[0].as_str() {
        "scoped" => true,
        "separate" => false,
        _ => return Err(std::io::Error::other("unknown arm")),
    };
    let start: u64 = args[1].parse().unwrap();
    let count: u64 = args[2].parse().unwrap();
    let (suite, load) = Clock.measure(|| Suite::load("."))?;
    let before = rss()?;
    let (lab, lab_ns) = Clock.measure(|| Lab::load("../w1/target/scene"))?;
    let loaded = rss()?;
    let now = Instant::now();
    let mut board = shared.then(|| lab.board("zh", TEXT)).transpose()?;
    let mut separate = Vec::new();
    for scene in SCENES {
        let night = scene.starts_with("night-");
        let (status, answers, conclusion) = if let Some(b) = board.as_mut() {
            (
                b.get(scene, "status")?,
                b.get(scene, "answers")?,
                b.get(scene, "conclusion")?,
            )
        } else {
            let mut q = lab.ask(scene, "zh", TEXT)?;
            if night {
                q.put("night-policy", scene, "rotation", "team")?;
            }
            let rows = (q.get("status")?, q.get("answers")?, q.get("conclusion")?);
            separate.push(q);
            rows
        };
        let mut names = answers.column("answer")?;
        names.sort_unstable();
        if night {
            assert_eq!(status.one(&[], "reading")?, "ambiguous");
            assert_eq!(names, ["Xiao Li", "Xiao Zhang"]);
            assert!(conclusion.rows.is_empty());
        } else {
            assert_eq!(status.one(&[], "reading")?, "unique");
            assert_eq!(names, ["Xiao Li"]);
            assert_eq!(conclusion.one(&[], "answer")?, "Xiao Li");
        }
    }
    let setup = now.elapsed().as_nanos();
    let after = rss()?;
    println!(
        "{}",
        json!({"math_ns":load,"lab_ns":lab_ns,"setup_ns":setup,"before":before,"loaded":loaded,"after":after})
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
    black_box((board, separate));
    Ok(())
}
