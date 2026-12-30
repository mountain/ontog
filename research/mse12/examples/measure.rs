//! Indicative warm timings, not a conformance requirement.
use ontog_finite::Program;
use std::{hint::black_box, time::Instant};

fn main() -> std::io::Result<()> {
    let p = Program::load(".")?;
    println!("name\tinput\trows\truns\tmedian_us\tp95_us");
    for (name, key, value) in [
        ("divisors", "n", "360"),
        ("divisor-count", "n", "360"),
        ("has-divisor", "n", "360"),
        ("largest-prime", "limit", "100"),
        ("nearest-by-count", "limit", "100"),
        ("largest-by-absence", "limit", "100"),
        ("nearest-prime", "limit", "100"),
        ("count-after-maximum", "limit", "100"),
    ] {
        let args = [(key, value)];
        let run = || p.run("numbers", name, &args);
        let expected = run()?.table;
        for _ in 0..3 {
            assert_eq!(run()?.table, expected);
        }
        let mut t = Vec::new();
        for _ in 0..51 {
            let start = Instant::now();
            let out = black_box(run()?);
            t.push(start.elapsed().as_secs_f64() * 1e6);
            assert_eq!(out.table, expected);
        }
        t.sort_by(f64::total_cmp);
        println!(
            "{name}\t{key}={value}\t{}\t{}\t{:.1}\t{:.1}",
            expected.rows.len(),
            t.len(),
            t[25],
            t[48]
        );
    }
    Ok(())
}
