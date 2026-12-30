//! One workload for two executables. The timing build uses the system allocator.
use super::measure;
use ontog_m02::Machine;
use serde_json::json;
use std::{hint::black_box, io};

const MP: &str = "|- w";
const WI: &str = "wff ( u -> v )";
const CASES: [(&str, Option<&str>); 12] = [
    ("mp", Some(MP)),
    ("mp-wrong", None),
    ("mp-first", None),
    ("bad-type", None),
    ("dv-ok", Some(MP)),
    ("dv-missing", None),
    ("dv-overlap", None),
    ("self", Some("|- R")),
    ("short", None),
    ("wi", Some(WI)),
    ("m01-mp", Some(MP)),
    ("m01-wi", Some(WI)),
];

fn rss_kib() -> io::Result<usize> {
    std::fs::read_to_string("/proc/self/status")?
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .and_then(|s| s.split_whitespace().next()?.parse().ok())
        .ok_or_else(|| io::Error::other("missing VmRSS"))
}

pub fn run() -> io::Result<()> {
    let n: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let before = rss_kib()?;
    let (machine, load) = measure(|| Machine::load("target/deployment", "examples"))?;
    let loaded = rss_kib()?;
    let (result, first) = measure(|| machine.check("mp"))?;
    let checked = rss_kib()?;
    assert!(result.valid);
    assert_eq!(result.output.as_deref(), Some(MP));
    drop(result);
    println!(
        "{}",
        json!({"load":load, "first":first, "before_kib":before,
               "loaded_kib":loaded, "first_kib":checked})
    );
    if n == 0 {
        return Ok(());
    }

    // Same conclusions, explicit typed maps. M0.1 checks substitution only.
    // Its separate machine is absent from all cold samples and RSS readings.
    let m01 = ontog_m01::Machine::load("target/deployment", "examples")?;
    let mut cases = CASES;
    for i in 0..=n {
        let mut row = json!({"i":i});
        for (case, expected) in cases {
            let (valid, output, metric) = match case {
                "m01-mp" | "m01-wi" => {
                    let (pattern, map): (&str, &[(&str, &str)]) = if case == "m01-mp" {
                        ("consequent", &[("Q", "wff w")])
                    } else {
                        ("implication", &[("P", "wff u"), ("Q", "wff v")])
                    };
                    let (r, m) = measure(|| m01.apply(black_box(pattern), "none", black_box(map)))?;
                    (r.valid, r.output, m)
                }
                _ => {
                    let (r, m) = measure(|| machine.check(black_box(case)))?;
                    (r.valid, r.output, m)
                }
            };
            assert_eq!(valid, expected.is_some(), "{case}");
            assert_eq!(output.as_deref(), expected, "{case}");
            row[case] = json!(metric);
        }
        cases.rotate_left(1);
        println!("{row}");
    }
    Ok(())
}
