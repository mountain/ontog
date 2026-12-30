//! One workload for two executables. The timing build uses the system allocator.
use super::measure;
use ontog::bound::Bound;
use ontog_m01::Machine;
use serde_json::json;
use std::{hint::black_box, io};

const NESTED: &str = "|- ( ( ( Q -> R ) -> ( R -> P ) ) -> ( Q -> R ) )";
const CASES: [(&str, Option<&str>); 7] = [
    ("nested", Some(NESTED)),
    ("self", Some("|- ( ( Q -> P ) -> R )")),
    ("swap", Some("|- ( Q -> P )")),
    ("dv-ok", Some("|- ( ( u -> v ) -> w )")),
    ("dv-missing", None),
    ("dv-overlap", None),
    ("bad-type", None),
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
    let (result, first) = measure(|| machine.check("nested"))?;
    let checked = rss_kib()?;
    assert!(result.valid);
    assert_eq!(result.output.as_deref(), Some(NESTED));
    drop(result);
    println!(
        "{}",
        json!({"load":load, "first":first, "before_kib":before,
                          "loaded_kib":loaded, "first_kib":checked})
    );
    if n == 0 {
        return Ok(());
    }

    // Rendering reference only: precompiled template and two ready-made images.
    // Both lanes use the same tokens. No lookup, type or $d checks, or report.
    let pattern = "|- ( ( {wff:P} -> {wff:Q} ) -> {wff:P} )";
    let bound = Bound::new(pattern, pattern)?;
    let mut cases = CASES;
    for i in 0..=n {
        let mut row = json!({"i":i});
        for (case, expected) in cases {
            let (report, metric) = measure(|| machine.check(black_box(case)))?;
            assert_eq!(report.valid, expected.is_some(), "{case}");
            assert_eq!(report.output.as_deref(), expected, "{case}");
            row[case] = json!(metric);
        }
        cases.rotate_left(1);
        let (pair, metric) = measure(|| {
            black_box(&bound).expand::<io::Error>(|_, role| {
                let image = match role {
                    "P" => "( Q -> R )",
                    "Q" => "( R -> P )",
                    _ => unreachable!(),
                };
                Ok([image.into(), image.into()])
            })
        })?;
        assert!(pair.iter().all(|lane| lane == NESTED));
        row["bound"] = json!(metric);
        println!("{row}");
    }
    Ok(())
}
