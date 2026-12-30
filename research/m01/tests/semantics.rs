//! Sampling is compared to unmodified OntoG, including the next RNG state.
use ontog::PyRandom;
use ontog_m01::Machine;
use ontog_wd1::Bundle;
use std::io::Result;

fn accepts(x: &str, y: &str) -> bool {
    let vars = |v: &str| -> u8 {
        v.split_ascii_whitespace().fold(0, |m, w| {
            m | match w {
                "u" => 1,
                "v" => 2,
                "w" => 4,
                "P" => 8,
                "T" | "(" | ")" | "->" => 0,
                _ => panic!("outside test vocabulary"),
            }
        })
    };
    let a = vars(x);
    let b = vars(y);
    a == 0 || b == 0 || (a & b == 0 && (a | b) & 8 == 0)
}

#[test]
fn original_occurrences_and_complete_rng_state() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    let b = Bundle::load("target/deployment")?;
    let engine = b.engine()?;
    for (name, root) in [
        ("nested", "examples/repeat.vocabulary"),
        ("apart", "examples/choice.vocabulary"),
    ] {
        let id = engine.id(root)?;
        let mut attempts = 0;
        let mut first_rows = [0; 7];
        for seed in 0..1000 {
            let mut native = PyRandom::new(seed);
            let mut actual = native.clone();
            let mut oracle = native.clone();
            let mut count = 0;
            let expected = loop {
                let (pair, t) = engine.traced(id, &mut native);
                // Seven vocabulary occurrences include two separate v rows.
                oracle.below(1);
                let left = oracle.below(7);
                let right = oracle.below(7);
                if count == 0 {
                    first_rows[left] += 1;
                }
                assert_eq!(t.children.len(), 2);
                assert_eq!([t.children[0].row, t.children[1].row], [left, right]);
                count += 1;
                let values = engine.bindings(id, &t);
                if name == "nested"
                    || accepts(
                        &values["examples/wff.vocabulary:X"][0],
                        &values["examples/wff.vocabulary:Y"][0],
                    )
                {
                    break pair;
                }
            };
            let (r, n) = m.draw(name, &mut actual, 100)?;
            assert!(r.valid);
            assert_eq!(r.output.as_ref(), Some(&expected[0]));
            assert_eq!(n, count);
            assert_eq!(r.work.fills, 2);
            assert_eq!(native.state(), actual.state());
            assert_eq!(native.state(), oracle.state());
            attempts += n;
        }
        assert!(first_rows.iter().all(|n| *n > 0));
        if name == "nested" {
            assert_eq!(attempts, 1000);
        } else {
            assert!(attempts > 1000);
        }
        println!("{name}: {attempts} proposals for 1000 first hits, all RNG states equal, first rows {first_rows:?}");
    }
    let mut zero = PyRandom::new(5);
    assert!(m.draw("apart", &mut zero, 0).is_err());
    assert_eq!(zero.state(), PyRandom::new(5).state());
    Ok(())
}

#[test]
fn two_readings_and_token_boundaries() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    let r = m.check("nested")?;
    assert_eq!(r.output, m.check("plain")?.output);
    let rows = r.sequence().unwrap().rows;
    assert_eq!(rows[0], ["0", "|-"]);
    assert_eq!(rows.last().unwrap()[0], (rows.len() - 1).to_string());
    assert_eq!(m.check("literal")?.output.as_deref(), Some("|- { P Q }"));
    assert_eq!(
        m.apply("unit", "none", &[])?.output.as_deref(),
        Some("wff T")
    );
    assert!(m.verify("swap", " \t|- ( Q \n -> P ) ")?.valid);
    assert!(!m.verify("swap", "|- ( Q ->P )")?.valid);
    assert!(!m.verify("self", "|- ( ( R -> P ) -> R )")?.valid);
    assert_eq!(m.check("empty")?.output.as_deref(), Some("|- ( -> R )"));
    let p = m.apply("plain", "none", &[("P", "wff { P }"), ("Q", "wff PP")])?;
    assert_eq!(p.output.as_deref(), Some("|- ( ( { P } -> PP ) -> { P } )"));
    // The caller provides typed stack entries. No wff grammar is inferred.
    assert!(
        m.apply("arrow", "none", &[("P", "wff )"), ("Q", "wff Q")])?
            .valid
    );
    Ok(())
}

#[test]
fn scope_witnesses_and_demand() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    for (case, a, b) in [
        ("dv-missing", "v", "w"),
        ("dv-overlap", "v", "v"),
        ("dv-group-missing", "v", "w"),
    ] {
        assert!(m.check("dv-ok")?.valid);
        let r = m.check(case)?;
        assert!(r.sequence().is_none());
        assert_eq!(r.witness["left"], a);
        assert_eq!(r.witness["right"], b);
        assert_eq!(r.work.fills, 0);
        assert!(m.check("dv-ok")?.valid);
    }
    let fail = m.apply(
        "triple",
        "all",
        &[("X", "wff u"), ("Y", "wff u"), ("Z", "wff w")],
    )?;
    assert_eq!(fail.work.obligations, 1);
    assert_eq!(m.check("dv-group")?.work.obligations, 3);
    let huge = format!("setvar {}", "u ".repeat(100_000));
    let fail = m.apply("apart", "none", &[("X", &huge), ("Y", "wff w")])?;
    assert_eq!(fail.reason, "type-mismatch");
    assert_eq!(
        (fail.work.tokens, fail.work.obligations, fail.work.fills),
        (0, 0, 0)
    );
    for n in [1, 64, 512] {
        let image = format!("wff {}", "u ".repeat(n));
        let r = m.apply("nested", "none", &[("P", &image), ("Q", "wff w")])?;
        assert_eq!(r.work.tokens, n + 1);
        assert_eq!(r.work.fills, 2);
        assert_eq!(r.work.obligations, 0);
        assert_eq!(
            r.output
                .unwrap()
                .split_ascii_whitespace()
                .filter(|t| *t == "u")
                .count(),
            2 * n
        );
    }
    Ok(())
}
