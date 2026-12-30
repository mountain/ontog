//! Independent, finite oracles for simultaneous substitution and $d.
//! These tests supply typed strings. No formula grammar is presumed here.
use ontog_m01::Machine;
use std::io::Result;

// Only walk the original pattern. Even a formal inside an inserted image
// is now a literal token. The first token of each image is its typecode.
fn substitute(pattern: &str, mapping: &[(&str, &str)]) -> String {
    let mut tokens = Vec::new();
    for token in pattern.split_ascii_whitespace() {
        if let Some((_, image)) = mapping.iter().find(|(v, _)| *v == token) {
            tokens.extend(image.split_ascii_whitespace().skip(1));
        } else {
            tokens.push(token);
        }
    }
    tokens.join(" ")
}

#[test]
fn simultaneous_in_both_map_orders() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    let images = [
        "wff",
        "wff T",
        "wff F",
        "wff P",
        "wff Q",
        "wff R",
        "wff ( P -> P )",
        "wff ( Q -> P )",
        "wff ( P -> Q )",
        "wff ( ( R -> P ) -> Q )",
        "wff ( Q -> ( P -> R ) )",
    ];
    let mut checks = 0;
    for (name, pattern) in [
        ("arrow", "|- ( P -> Q )"),
        ("nested", "|- ( ( P -> Q ) -> P )"),
    ] {
        for p in images {
            for q in images {
                let mut mapping = [("P", p), ("Q", q)];
                let expected = substitute(pattern, &mapping);
                for _ in 0..2 {
                    let report = m.apply(name, "none", &mapping)?;
                    assert!(report.valid, "{name} {mapping:?}");
                    assert_eq!(
                        report.output.as_deref(),
                        Some(expected.as_str()),
                        "{name} {mapping:?}"
                    );
                    mapping.reverse();
                    checks += 1;
                }
            }
        }
    }
    assert_eq!(checks, 484);
    println!("Checked {checks} simultaneous applications in both binding orders.");
    Ok(())
}

// Independent variable-occurrence masks. Both the empty body and a body
// containing only constants impose no obligations on the other operand.
const U: u8 = 1;
const V: u8 = 2;
const W: u8 = 4;
const IMAGES: [(&str, u8); 9] = [
    ("wff", 0),
    ("wff T", 0),
    ("wff ( u -> u )", U),
    ("wff v", V),
    ("wff w", W),
    ("wff ( v -> u )", V | U),
    ("wff ( u -> w )", U | W),
    ("wff ( w -> v )", W | V),
    ("wff ( ( u -> v ) -> w )", U | V | W),
];

// Row i of this symmetric, irreflexive matrix lists every variable
// declared distinct from i. Unmentioned pairs stay forbidden.
fn allowed(left: u8, right: u8, matrix: [u8; 3]) -> bool {
    [U, V, W]
        .into_iter()
        .zip(matrix)
        .all(|(bit, neighbors)| left & bit == 0 || right & !neighbors == 0)
}

#[test]
fn all_variable_subsets_in_pair_and_group_rules() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    let mut checks = 0;
    let mut passed = 0;
    for (context, matrix) in [
        ("none", [0, 0, 0]),
        ("uw", [W, 0, U]),
        ("uw-vw", [W, W, U | V]),
        ("uv-uw", [V | W, U, U]),
        ("all", [V | W, U | W, U | V]),
    ] {
        for (x, a) in IMAGES {
            for (y, b) in IMAGES {
                let xy = allowed(a, b, matrix);
                let pair = [("Y", y), ("X", x)];
                let report = m.apply("apart", context, &pair)?;
                assert_eq!(report.valid, xy, "{context} {pair:?}");
                if xy {
                    assert_eq!(report.output, Some(substitute("|- ( X -> Y )", &pair)));
                    passed += 1;
                }
                checks += 1;
                for (z, c) in IMAGES {
                    let ok = xy && allowed(a, c, matrix) && allowed(b, c, matrix);
                    let triple = [("Z", z), ("X", x), ("Y", y)];
                    let report = m.apply("triple", context, &triple)?;
                    assert_eq!(report.valid, ok, "{context} {triple:?}");
                    if ok {
                        assert_eq!(
                            report.output,
                            Some(substitute("|- ( ( X -> Y ) -> Z )", &triple))
                        );
                        passed += 1;
                    }
                    checks += 1;
                }
            }
        }
    }
    assert_eq!(checks, 4050);
    println!(
        "Checked {checks} pair and group applications, {passed} accepted, {} rejected.",
        checks - passed
    );
    Ok(())
}

#[test]
fn declared_variables_remain_variables_inside_images() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    // The active u,w pair alone cannot license X,w. Re-expanding X,
    // forgetting X or ignoring the second token would change this result.
    for x in ["wff ( X -> u )", "wff ( u -> X )", "wff ( u -> w )"] {
        assert!(!m.apply("apart", "uw", &[("X", x), ("Y", "wff w")])?.valid);
    }
    assert!(
        m.apply("apart", "none", &[("X", "wff T"), ("Y", "wff T")])?
            .valid
    );
    Ok(())
}

#[test]
fn maps_are_total_typed_and_single_valued() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    let invalid: &[&[(&str, &str)]] = &[
        &[],
        &[("P", "wff P")],
        &[("P", "wff P"), ("Q", "wff Q"), ("R", "wff R")],
        &[("P", "wff P"), ("P", "wff P"), ("Q", "wff Q")],
        &[("P", "wff P"), ("Q", "wff Q"), ("P", "wff R")],
        &[("P", "setvar x"), ("Q", "wff Q")],
        &[("P", "wff P"), ("Q", "wff ( u -> unknown-token )")],
    ];
    let identity = [("P", "wff P"), ("Q", "wff Q")];
    for &mapping in invalid {
        assert!(!m.apply("arrow", "none", mapping)?.valid, "{mapping:?}");
        let clean = m.apply("arrow", "none", &identity)?;
        assert!(clean.valid);
        assert_eq!(clean.output.as_deref(), Some("|- ( P -> Q )"));
    }
    assert!(m.apply("unregistered-pattern", "none", &identity).is_err());
    assert!(m.apply("arrow", "unregistered-context", &identity).is_err());
    Ok(())
}
