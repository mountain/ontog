//! Independent finite checks of the actual stack transitions. Build the
//! premises directly from literal bodies, without any OntoG substitution.
use ontog_m02::Machine;
use std::io::Result;

fn join(parts: &[&str]) -> String {
    parts
        .iter()
        .copied()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn frame(p: &str, q: &str) -> [String; 4] {
    [
        join(&["wff", p]),
        join(&["wff", q]),
        join(&["|-", p]),
        join(&["|-", "(", p, "->", q, ")"]),
    ]
}

#[derive(Default)]
struct Stats {
    checked: usize,
    accepted: usize,
}

impl Stats {
    fn trial(
        &mut self,
        m: &Machine,
        rule: &str,
        context: &str,
        input: &[String],
        expected: Option<&str>,
    ) -> Result<()> {
        let mut stack = m.stack()?;
        for text in input {
            stack.push(text)?;
        }
        let mut after = stack.table().clone();
        assert_eq!(
            after.rows,
            input.iter().map(|s| vec![s.clone()]).collect::<Vec<_>>()
        );
        if let Some(result) = expected {
            // Consume exactly the final four rows. Rejection preserves the whole table.
            after.rows.truncate(input.len() - 4);
            after.rows.push(vec![result.to_owned()]);
            self.accepted += 1;
        }
        let report = m.apply(rule, context, &mut stack)?;
        assert_eq!(
            report.valid,
            expected.is_some(),
            "{rule} {context} {input:?}: {} {:?}",
            report.reason,
            report.witness
        );
        assert_eq!(
            report.output.as_deref(),
            expected,
            "{rule} {context} {input:?}"
        );
        assert_eq!(stack.table(), &after, "{rule} {context} {input:?}");
        self.checked += 1;
        Ok(())
    }

    fn exercise(
        &mut self,
        m: &Machine,
        rule: &str,
        context: &str,
        p: &str,
        q: &str,
        allowed: bool,
    ) -> Result<()> {
        let correct = frame(p, q);
        let conclusion = join(&["|-", q]);
        // Each mutation changes exactly one premise. The first four preserve
        // the bodies, the final two preserve the typecodes.
        let other = |s| if s == "T" { "F" } else { "T" };
        let changes = [
            (0, join(&["|-", p])),
            (1, join(&["|-", q])),
            (2, join(&["wff", p])),
            (3, join(&["wff", "(", p, "->", q, ")"])),
            (2, join(&["|-", other(p)])),
            (3, join(&["|-", "(", p, "->", other(q), ")"])),
        ];
        for prefix in [0, 1] {
            let mut input = vec!["wff T".to_owned(); prefix];
            input.extend_from_slice(&correct);
            self.trial(
                m,
                rule,
                context,
                &input,
                allowed.then_some(conclusion.as_str()),
            )?;
            for (i, change) in &changes {
                input[prefix + *i] = change.clone();
                self.trial(m, rule, context, &input, None)?;
                input[prefix + *i] = correct[*i].clone();
            }
        }
        Ok(())
    }

    fn report(&self, rule: &str, expected_count: usize) {
        assert_eq!(self.checked, expected_count);
        println!(
            "{rule}: {} applications, {} accepted, {} rejected.",
            self.checked,
            self.accepted,
            self.checked - self.accepted
        );
    }
}

#[test]
fn simultaneous_mp_and_single_premise_changes() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    let bodies = [
        "",
        "T",
        "F",
        "P",
        "Q",
        "R",
        "( Q -> P )",
        "( P -> P )",
        "( ( P -> Q ) -> R )",
        "( R -> ( Q -> P ) )",
    ];
    let mut stats = Stats::default();
    for p in bodies {
        for q in bodies {
            stats.exercise(&m, "mp", "none", p, q, true)?;
        }
    }
    assert_eq!(stats.accepted, 200);
    stats.report("mp", 1400);
    Ok(())
}

// Literal masks for occurrences. A context contains undirected edges, never
// loops. Every cross pair must be licensed, including the last one in a body.
const U: u8 = 1;
const V: u8 = 2;
const W: u8 = 4;
const UV: u8 = 1;
const UW: u8 = 2;
const VW: u8 = 4;

fn distinct(a: u8, b: u8, edges: u8) -> bool {
    a & b == 0
        && [(U, V, UV), (U, W, UW), (V, W, VW)]
            .into_iter()
            .all(|(x, y, edge)| {
                let required = (a & x != 0 && b & y != 0) || (a & y != 0 && b & x != 0);
                !required || edges & edge != 0
            })
}

#[test]
fn restricted_mp_in_five_scopes() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    let bodies = [
        ("", 0),
        ("T", 0),
        ("( u -> u )", U),
        ("v", V),
        ("w", W),
        ("( v -> u )", V | U),
        ("( w -> u )", W | U),
        ("( v -> w )", V | W),
        ("( ( u -> v ) -> w )", U | V | W),
    ];
    let mut stats = Stats::default();
    for (scope, edges) in [
        ("none", 0),
        ("uw", UW),
        ("uw-vw", UW | VW),
        ("all", UV | UW | VW),
        ("uv-uw", UV | UW),
    ] {
        for (p, a) in bodies {
            for (q, b) in bodies {
                stats.exercise(&m, "separate", scope, p, q, distinct(a, b, edges))?;
            }
        }
    }
    // In scope order, admissible ordered pairs, with and without a prefix.
    assert_eq!(stats.accepted, 2 * (32 + 34 + 38 + 44 + 38));
    stats.report("separate", 5670);
    Ok(())
}

#[test]
fn short_stacks_and_wrong_sort_are_atomic() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    let mut stats = Stats::default();
    for rule in ["mp", "separate"] {
        for n in 0..4 {
            stats.trial(&m, rule, "all", &frame("u", "w")[..n], None)?;
        }
        let mut wrong = frame("x", "w");
        wrong[0] = "setvar x".to_owned();
        stats.trial(&m, rule, "all", &wrong, None)?;
    }
    stats.report("short / setvar", 10);
    Ok(())
}
