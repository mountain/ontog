//! Separate database construction from checking one goal in the loaded database.
use super::measure;
use ontog_m03::Machine;
use serde_json::json;
use std::{fmt::Write, io::Result};

fn database(shape: &str, n: usize) -> String {
    let mut text = String::from("$c |- T $.\nax $a |- T $.\n");
    if shape == "depth" {
        text.push_str("outer $e |- T $.\n");
        text.push_str(&"${\n".repeat(n));
        text.push_str("target $p |- T $= outer $.\n");
        text.push_str(&"$}\n".repeat(n));
    } else if shape == "diamond" {
        text.push_str(
            "${ h1 $e |- T $. h2 $e |- T $. join $a |- T $. $}\n\
             base $p |- T $= ax $.\n\
             left $p |- T $= base $.\n\
             right $p |- T $= base $.\n\
             target $p |- T $= left right join $.\n",
        );
    } else {
        let mut source = String::from("ax");
        for i in 0..n {
            writeln!(text, "t{i} $p |- T $= {source} $.").unwrap();
            if shape == "chain" {
                source = format!("t{i}");
            }
        }
        writeln!(text, "target $p |- T $= {source} $.").unwrap();
    }
    text
}

pub fn run() -> Result<()> {
    let mut cases = [
        ("unrelated", 0),
        ("unrelated", 64),
        ("unrelated", 1024),
        ("chain", 0),
        ("chain", 16),
        ("chain", 128),
        ("chain", 512),
        ("diamond", 3),
        ("depth", 0),
        ("depth", 1024),
    ];
    // Discard round zero. Rotate to spread process warm-up over the cases.
    for round in 0..=15 {
        for (shape, n) in cases {
            let text = database(shape, n);
            let (machine, load) =
                measure(|| Machine::from_mm("target/deployment", "examples", &text))?;
            let (report, verify) = measure(|| machine.verify("target"))?;
            assert!(report.valid, "{shape}/{n}: {}", report.reason);
            let w = &report.work;
            let expected = match shape {
                "unrelated" | "depth" => (1, 1, 0),
                "chain" => (n + 1, n + 1, 0),
                "diamond" => (4, 6, 1),
                _ => unreachable!(),
            };
            assert_eq!((w.proofs, w.steps, w.hits), expected, "{shape}/{n}");
            drop(report);
            // Fresh request with the same database, no retained proof cache.
            for _ in 0..3 {
                let r = machine.verify("target")?;
                assert!(r.valid);
                assert_eq!((r.work.proofs, r.work.steps, r.work.hits), expected);
            }
            let (report, warm) = measure(|| machine.verify("target"))?;
            let w = &report.work;
            assert!(report.valid);
            assert_eq!((w.proofs, w.steps, w.hits), expected);
            if round != 0 {
                println!(
                    "{}",
                    json!({
                        "shape":shape, "n":n, "round":round, "input_bytes":text.len(),
                        "proofs":w.proofs, "steps":w.steps, "hits":w.hits,
                        "load":load, "verify":verify, "warm":warm
                    })
                );
            }
        }
        cases.rotate_left(1);
    }
    Ok(())
}
