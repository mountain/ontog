//! Identical databases on the M0.5 and M0.6 backends. The two compact
//! proofs reuse one formula. The third saves only a prefix and forces
//! comparison of independently constructed values of the same length.
use super::measure;
use serde_json::{json, Value};
use std::{hint::black_box, io::Result};

const LOOKUPS: usize = 128;
const MAX_RENDER_BODY: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Family {
    Doubling,
    Shifted,
    Regroup,
}

impl Family {
    fn name(self) -> &'static str {
        match self {
            Self::Doubling => "doubling",
            Self::Shifted => "shifted",
            Self::Regroup => "regroup",
        }
    }
}

struct Case {
    family: Family,
    depth: usize,
    width: usize,
    // Both inputs of drop have the same width. Step numbers start at one.
    left: usize,
    right: usize,
    text: String,
}

impl Case {
    fn new(family: Family, depth: usize) -> Self {
        let b = "B".repeat(depth);
        let n = 1usize << depth;
        let (alphabet, extra, labels, script, width, left) = match family {
            Family::Doubling => ("A", "", "a dup drop", format!("A{b}ZDC"), n, depth + 1),
            Family::Shifted => (
                "A B",
                "tail $a wff x B $. ",
                "a dup tail drop",
                format!("A{b}C{b}ZED"),
                (n + 1) * n,
                2 * depth + 2,
            ),
            // P = A^n. Compare (P B)^n with ((P B P) B)^(n/2).
            // Z saves P, F recalls it. Neither side computes the other.
            Family::Regroup => (
                "A B",
                "tail $a wff x B $. middle $a wff x B x $. ",
                "a dup tail middle drop",
                format!("A{b}ZC{b}FDC{}E", &b[1..]),
                (n + 1) * n,
                2 * depth + 2,
            ),
        };
        let text = format!(
            "$c wff {alphabet} $. $v x $. fx $f wff x $. a $a wff A $. dup $a wff x x $. \
             {extra}${{ hx $e wff x $. drop $a wff A $. $}} test $p wff A $= ( {labels} ) {script} $."
        );
        // One Z is not a proof step. drop is the last step.
        Self {
            family,
            depth,
            width,
            left,
            right: script.len() - 2,
            text,
        }
    }

    fn expected(&self, position: usize) -> &'static str {
        if position == 0 {
            "wff"
        } else if self.family != Family::Doubling && position % ((1usize << self.depth) + 1) == 0 {
            "B"
        } else {
            "A"
        }
    }

    fn check_contents(&self, text: &str) {
        assert_eq!(text.len(), 3 + 2 * self.width);
        assert!(text.starts_with("wff"));
        for (i, pair) in text.as_bytes()[3..].chunks_exact(2).enumerate() {
            assert_eq!(pair, [b' ', self.expected(i + 1).as_bytes()[0]]);
        }
    }

    fn stats05(&self, _: &ontog_m05::Report) -> Value {
        json!({"engine":"m05", "equalities":null,"comparisons":null,"reuse_hits":null})
    }

    fn stats06(&self, r: &ontog_m06::Report) -> Value {
        assert_eq!(r.checks.rows.len(), 2); // One essential premise and one claim.
        let hits = r
            .comparisons
            .rows
            .iter()
            .filter(|x| x[6] == "reuse")
            .count();
        if self.family == Family::Regroup {
            assert!(hits > 0, "expected sibling interval reuse");
        }
        json!({"engine":"m06", "equalities":r.equalities.rows.len(),
               "comparisons":r.comparisons.rows.len(),"reuse_hits":hits})
    }
}

// Keep timed bodies identical and avoid wrapping either backend's report
// in a heap-allocated adapter. All correctness checks are outside timings.
macro_rules! sample {
    ($case:expr, $engine:ident, $root:literal, $stats:ident, $different:expr) => {{
        let c = $case;
        let (m, load) = measure(|| $engine::Machine::from_mm($root, "examples", &c.text))?;
        let check = |r: &$engine::Report| -> Result<()> {
            assert!(r.valid, "{:?} {}: {}", c.family, c.depth, r.reason);
            assert_eq!(r.nodes.rows.len(), c.right + 1);
            assert_eq!(r.reads.rows.len(), 1);
            assert_eq!(r.len(c.left)?, c.width + 1);
            assert_eq!(r.len(c.right)?, c.width + 1);
            assert_eq!(r.len(c.right + 1)?, 2);
            assert_eq!(r.value_id(c.left)? != r.value_id(c.right)?, $different);
            Ok(())
        };
        let (first, verify) = measure(|| m.verify("test"))?;
        check(&first)?;
        let unique = first.unique_nodes();
        drop(first);
        for _ in 0..3 {
            check(&m.verify("test")?)?;
        }
        let (r, warm) = measure(|| m.verify("test"))?;
        check(&r)?;
        assert_eq!(r.unique_nodes(), unique);
        let (last, lookup) = measure(|| {
            let mut last = "";
            for _ in 0..LOOKUPS {
                last = black_box(r.token(black_box(c.right), black_box(c.width))?);
            }
            Ok(last)
        })?;
        assert_eq!(last, c.expected(c.width));
        assert_eq!(r.render(c.right + 1, 2)?, "wff A");
        let period = (1usize << c.depth) + 1;
        for i in [
            0,
            1,
            period - 1,
            period,
            period + 1,
            c.width / 2,
            c.width - 1,
            c.width,
        ] {
            if i <= c.width {
                for id in [c.left, c.right] {
                    assert_eq!(r.token(id, i)?, c.expected(i));
                }
            }
        }
        let (path, trace) = measure(|| r.trace(c.right, c.width))?;
        let trace_steps = path.rows.len();
        let regroup = c.family == Family::Regroup;
        assert_eq!(trace_steps, c.depth + if regroup { 0 } else { 2 });
        assert_eq!(path.rows[0][3] == "recall", !regroup);
        let source = path.rows.last().unwrap();
        assert_eq!(
            source[2],
            if c.family == Family::Doubling {
                "a"
            } else {
                "tail"
            }
        );
        if regroup {
            // The rightmost B on each side is a different invocation of tail.
            let earlier = r.trace(c.left, c.width)?;
            assert_eq!(earlier.rows.last().unwrap()[0], (c.depth + 2).to_string());
            assert_eq!(source[0], (2 * c.depth + 5).to_string());
        }
        drop(path);
        let render = if c.width <= MAX_RENDER_BODY {
            let (text, cost) = measure(|| r.render(c.right, c.width + 1))?;
            c.check_contents(&text);
            assert_eq!(text, r.render(c.left, c.width + 1)?);
            Some(cost)
        } else {
            None
        };
        let mut row = c.$stats(&r);
        row["unique_nodes"] = json!(unique);
        row["load"] = json!(load);
        row["verify"] = json!(verify);
        row["warm"] = json!(warm);
        row["lookup"] = json!(lookup);
        row["trace"] = json!(trace);
        row["trace_steps"] = json!(trace_steps);
        row["render"] = json!(render);
        row
    }};
}

// Separate process. No time or heap sample is assigned to an undecided proof.
fn check_limits(cases: &[(Family, usize)]) -> Result<()> {
    for &(family, depth) in cases {
        if family == Family::Doubling || depth <= 12 {
            continue;
        }
        let c = Case::new(family, depth);
        let m = ontog_m05::Machine::from_mm("../m05/target/deployment", "examples", &c.text)?;
        let err = m
            .verify("test")
            .expect_err("M0.5 should exceed its normalization budget");
        assert_eq!(err.kind(), std::io::ErrorKind::Other);
        assert_eq!(err.to_string(), "sequence normalization budget exceeded");
        println!(
            "{}",
            json!({"engine":"m05","family":family.name(),"depth":depth,
            "input_bytes":c.text.len(),"tokens":c.width+1,"nodes":c.right+1,
            "reason":err.to_string()})
        );
    }
    Ok(())
}

// Change only interval.schemeta. Keep the same source, verify the final
// claim and time whole requests (including the proof and use rows).
fn policies(right: &str, fresh: &str) -> Result<()> {
    let profiles = [
        ("left", "target/deployment"),
        ("right", right),
        ("fresh", fresh),
    ];
    for depth in [4, 8, 10] {
        let c = Case::new(Family::Regroup, depth);
        let mut machines = vec![];
        for (name, dir) in profiles {
            let m = ontog_m06::Machine::from_mm(dir, "examples", &c.text)?;
            assert!(m.verify("test")?.valid);
            machines.push((name, m));
        }
        for round in 0..7 {
            for (profile, m) in &machines {
                let (r, cost) = measure(|| m.verify("test"))?;
                assert!(r.valid);
                assert_ne!(r.value_id(c.left)?, r.value_id(c.right)?);
                let uses = r.comparisons.rows.len();
                let proofs = r.equalities.rows.len();
                let hits = r
                    .comparisons
                    .rows
                    .iter()
                    .filter(|r| r[6] == "reuse")
                    .count();
                assert_eq!(uses, proofs + hits);
                if *profile == "fresh" {
                    assert_eq!(hits, 0);
                    assert_eq!(uses, 4usize << depth);
                } else {
                    assert!(hits > 0);
                }
                println!(
                    "{}",
                    json!({"depth":depth,"profile":profile,"round":round,"uses":uses,"proofs":proofs,
                    "hits":hits,"nodes":r.unique_nodes(),"cost":cost})
                );
            }
            machines.rotate_left(1);
        }
    }
    Ok(())
}

// Rotate a whole period rather than regrouping just the bottom pair.
// For n=2^k and P=A^n compare (PB)^n with P(BP)^(n-1)B. A stack
// recurrence R -> R R BP builds BP, (BP)^3, ... without long input.
fn rotation() -> Result<()> {
    for depth in [4, 8, 12, 14, 20, 30] {
        let prefix="$c wff A B $. $v x y $. fx $f wff x $. fy $f wff y $. a $a wff A $. dup $a wff x x $. tail $a wff x B $. head $a wff B x $. cat $a wff x y $. ${ hx $e wff x $. drop $a wff A $. $} test $p wff A $= ( a dup tail head cat drop ) ";
        let code = format!(
            "A{0}ZC{0}GGDZ{1}ECF",
            "B".repeat(depth),
            "BHE".repeat(depth - 1)
        );
        let source = format!("{prefix}{code} $.");
        let m = ontog_m06::Machine::from_mm("target/deployment", "examples", &source)?;
        let n = 1usize << depth;
        let width = n * (n + 1);
        let render = if depth <= 8 {
            Some(format!("wff{}", (" A".repeat(n) + " B").repeat(n)))
        } else {
            None
        };
        for round in 0..=7 {
            let (r, cost) = measure(|| m.verify("test"))?;
            assert!(r.valid);
            let (l, h) = (2 * depth + 2, r.nodes.rows.len() - 1);
            assert_ne!(r.value_id(l)?, r.value_id(h)?);
            for node in [l, h] {
                assert_eq!(r.len(node)?, width + 1);
                assert_eq!(r.token(node, n)?, "A");
                assert_eq!(r.token(node, n + 1)?, "B");
                assert_eq!(r.token(node, width)?, "B");
                if let Some(t) = &render {
                    assert_eq!(&r.render(node, width + 1)?, t)
                }
            }
            if round == 0 {
                continue;
            }
            let uses = r.comparisons.rows.len();
            let proofs = r.equalities.rows.len();
            let hits = r
                .comparisons
                .rows
                .iter()
                .filter(|x| x[6] == "reuse")
                .count();
            assert_eq!(uses, proofs + hits);
            println!(
                "{}",
                json!({"depth":depth,"width":width,"uses":uses,"proofs":proofs,"hits":hits,
                "nodes":r.unique_nodes(),"steps":r.nodes.rows.len(),"round":round,"cost":cost})
            );
        }
    }
    Ok(())
}

pub fn run() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--rotation") {
        return rotation();
    }
    if let [_, mode, right, fresh] = std::env::args().collect::<Vec<_>>().as_slice() {
        if mode == "--policies" {
            return policies(right, fresh);
        }
    }
    assert!(
        usize::BITS >= 64,
        "the largest logical length needs 64-bit usize"
    );
    let mut cases = vec![];
    for d in [0, 4, 8, 12, 14, 20, 40, 60] {
        cases.push((Family::Doubling, d));
    }
    for k in [4, 6, 8, 10, 12, 14, 20, 30] {
        cases.push((Family::Shifted, k));
        cases.push((Family::Regroup, k));
    }
    if std::env::args().nth(1).as_deref() == Some("--budgets") {
        return check_limits(&cases);
    }
    for round in 0usize..=7 {
        for (i, &(family, depth)) in cases.iter().enumerate() {
            let c = Case::new(family, depth);
            for j in 0..2 {
                // Alternate which engine runs first within each pair.
                let old = (round + i + j) % 2 == 0;
                if old && family != Family::Doubling && depth > 12 {
                    continue;
                }
                let mut record = if old {
                    sample!(&c, ontog_m05, "../m05/target/deployment", stats05, false)
                } else {
                    sample!(
                        &c,
                        ontog_m06,
                        "target/deployment",
                        stats06,
                        family == Family::Regroup
                    )
                };
                if round != 0 {
                    record["round"] = json!(round);
                    record["family"] = json!(family.name());
                    record["depth"] = json!(depth);
                    record["input_bytes"] = json!(c.text.len());
                    record["nodes"] = json!(c.right + 1);
                    record["tokens"] = json!(c.width + 1);
                    record["formula_bytes"] = json!(3 + 2 * c.width);
                    record["lookup_batch"] = json!(LOOKUPS);
                    println!("{record}");
                }
            }
        }
        cases.rotate_left(4);
    }
    Ok(())
}
