//! A binary derivation with two equal premises. Every expression is |- T.
//! Changing the representation changes neither the claim nor its axioms.
use super::measure;
use ontog_m04::Machine;
use serde_json::json;
use std::{fmt::Write, io::Result};

const PRELUDE: &str = "$c |- T $.\nfact $a |- T $.\n\
    ${ left $e |- T $. right $e |- T $. merge $a |- T $. $}\n";

// Positive base-5 prefix followed by one terminal base-20 digit.
fn index(code: &mut String, n: usize) {
    fn prefix(code: &mut String, q: usize) {
        if q > 0 {
            prefix(code, (q - 1) / 5);
            code.push((b'U' + ((q - 1) % 5) as u8) as char);
        }
    }
    prefix(code, (n - 1) / 20);
    code.push((b'A' + ((n - 1) % 20) as u8) as char);
}

fn script(shape: &str, depth: usize) -> String {
    // The two label slots are fact (A) and merge (B). The first Z makes
    // slot 3 (C) available. Its first use takes a second stack position.
    if shape == "shared" {
        let mut code = String::from("( fact merge ) A");
        for d in 0..depth {
            code.push('Z');
            index(&mut code, 3 + d);
            code.push('B');
        }
        return code;
    }
    // Materialize the control proofs only for the explicitly small depths.
    assert!(depth <= 10);
    let coded = shape == "coded";
    let mut tree = String::from(if coded { "A" } else { "fact" });
    for _ in 0..depth {
        tree = if coded {
            format!("{tree}{tree}B")
        } else {
            format!("{tree} {tree} merge")
        };
    }
    if coded {
        format!("( fact merge ) {tree}")
    } else {
        tree
    }
}

fn database(proof: &str, unused: usize) -> String {
    let mut text = String::from(PRELUDE);
    if unused != 0 {
        writeln!(text, "other $p |- T $= {} $.", script("shared", unused)).unwrap();
    }
    writeln!(text, "target $p |- T $= {proof} $.").unwrap();
    text
}

pub fn run() -> Result<()> {
    let mut cases = vec![];
    for d in [0, 4, 8, 10] {
        cases.extend([("plain", d, 0), ("coded", d, 0), ("shared", d, 0)]);
    }
    for d in [32, 128, 1024] {
        cases.push(("shared", d, 0));
    }
    cases.push(("shared", 4, 1024));
    // One discarded round. Rotate case order for the retained samples.
    for round in 0..=11 {
        for &(shape, depth, unused) in &cases {
            let proof = script(shape, depth);
            let text = database(&proof, unused);
            let expected = if shape == "shared" {
                (2 * depth + 1, depth, depth)
            } else {
                ((1usize << (depth + 1)) - 1, 0, 0)
            };
            let (machine, load) =
                measure(|| Machine::from_mm("target/deployment", "examples", &text))?;
            let check = |r: &ontog_m04::Report| {
                assert!(r.valid, "{shape}/{depth}/{unused}: {}", r.reason);
                let counts = (r.nodes.rows.len(), r.saves.rows.len(), r.reads.rows.len());
                assert_eq!(counts, expected, "{shape}/{depth}/{unused}");
                counts
            };
            let (first, verify) = measure(|| machine.verify("target"))?;
            check(&first);
            drop(first);
            for _ in 0..3 {
                check(&machine.verify("target")?);
            }
            let (fifth, warm) = measure(|| machine.verify("target"))?;
            let (nodes, saves, reads) = check(&fifth);
            if round != 0 {
                println!(
                    "{}",
                    json!({
                        "shape":shape, "depth":depth, "unused":unused, "round":round,
                        "input_bytes":text.len(), "proof_bytes":proof.len(),
                        "nodes":nodes, "saves":saves, "reads":reads,
                        "load":load, "verify":verify, "warm":warm
                    })
                );
            }
        }
        cases.rotate_left(5);
    }
    Ok(())
}
