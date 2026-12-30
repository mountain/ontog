//! Synthetic typed sequences to separate support size from output size.
use super::measure;
use ontog_m01::Machine;
use serde_json::json;
use std::io::Result;

pub fn run() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let m = Machine::load(args.next().unwrap(), "examples")?;
    let n = args.next().unwrap().parse::<usize>().unwrap();
    let image = |letter: &str| {
        let mut s = "wff".to_string();
        for i in 0..n {
            s.push_str(&format!(" {letter}{i}"));
        }
        s
    };
    let x = image("a");
    let y = image("b");
    for (mode, context) in [("first-missing", "none"), ("all-licensed", "big")] {
        let apply = || m.apply("apart", context, &[("X", &x), ("Y", &y)]);
        let first = apply()?;
        assert_eq!(first.valid, mode == "all-licensed");
        assert_eq!(first.work.tokens, 2 * n);
        if first.valid {
            assert_eq!(
                first.output.unwrap().split_ascii_whitespace().count(),
                4 + 2 * n
            );
        } else {
            assert_eq!(first.witness["left"], "a0");
            assert_eq!(first.witness["right"], "b0");
        }
        for _ in 0..21 {
            let (r, cost) = measure(apply)?;
            assert_eq!(r.valid, first.valid);
            println!(
                "{}",
                json!({"mode":mode,"size":n,"visits":r.work.visits,"cost":cost})
            );
        }
    }
    Ok(())
}
