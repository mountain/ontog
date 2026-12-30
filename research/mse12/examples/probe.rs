//! One query per fresh process. No custom allocator in the timed executable.
use ontog_finite::Program;
use serde_json::json;
use std::{env, fs, hint::black_box, io, time::Instant};

fn memory() -> io::Result<[usize; 2]> {
    let status = fs::read_to_string("/proc/self/status")?;
    let kib = |field: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(field))?
            .split_whitespace()
            .next()?
            .parse::<usize>()
            .ok()
    };
    match (kib("VmRSS:"), kib("VmHWM:")) {
        (Some(rss), Some(hwm)) => Ok([rss, hwm]),
        _ => Err(io::Error::other("missing Linux RSS counters")),
    }
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [name, role, value] = args.as_slice() else {
        panic!("use probe name role value")
    };
    let before = memory()?;
    let start = Instant::now();
    let p = Program::load(".")?;
    let load = start.elapsed().as_nanos();
    let loaded = memory()?;
    let run = || p.run("numbers", name, &[(role, value)]);
    let start = Instant::now();
    let expected = black_box(run()?);
    let first = start.elapsed().as_nanos();
    let after_first = memory()?;
    for _ in 0..3 {
        assert_eq!(run()?.table, expected.table);
    }
    let mut warm = [0u128; 9];
    for ns in &mut warm {
        let start = Instant::now();
        let answer = black_box(run()?);
        *ns = start.elapsed().as_nanos();
        assert_eq!(answer.table, expected.table);
    }
    let after_warm = memory()?;
    println!(
        "{}",
        json!({
            "load_ns":load, "first_ns":first, "warm_ns":warm,
            "rss_hwm_KiB":[before,loaded,after_first,after_warm],
            "keys":expected.table.keys, "rows":expected.table.rows,
        })
    );
    Ok(())
}
