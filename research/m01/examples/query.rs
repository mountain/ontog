use ontog_m01::Machine;
use serde_json::json;
use std::io::{Error, Result};

fn main() -> Result<()> {
    let argv: Vec<_> = std::env::args().skip(1).collect();
    let a: Vec<_> = argv.iter().map(String::as_str).collect();
    let usage =
        || Error::other("query ROOT NS (check CASE | verify CASE CLAIM | draw PATTERN SEED)");
    let [root, ns, rest @ ..] = a.as_slice() else {
        return Err(usage());
    };
    let machine = Machine::load(root, ns)?;
    let (r, n) = match rest {
        ["check", case] => (machine.check(case)?, 0),
        ["verify", case, claim] => (machine.verify(case, claim)?, 0),
        ["draw", pattern, seed] => machine.draw(
            pattern,
            &mut ontog::PyRandom::new(seed.parse().map_err(|_| usage())?),
            1000,
        )?,
        _ => return Err(usage()),
    };
    println!(
        "{}",
        json!({"valid":r.valid,"output":r.output,"reason":r.reason,"witness":r.witness,"attempts":n,
       "tokens":r.work.tokens,"visits":r.work.visits,"obligations":r.work.obligations,"fills":r.work.fills})
    );
    Ok(())
}
