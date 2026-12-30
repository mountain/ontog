//! Warm the same verifier before either probe in the resident arm.
use ontog_m01::Machine;
use std::io::{Error, Result};

pub const CASES: [(&str, bool); 6] = [
    ("nested", true),
    ("self", true),
    ("swap", true),
    ("dv-ok", true),
    ("dv-missing", false),
    ("dv-overlap", false),
];

pub fn resident() -> Result<Machine> {
    let machine = Machine::load("../m01/target/deployment", "examples")?;
    for (name, expected) in CASES {
        let report = machine.check(name)?;
        if report.valid != expected {
            return Err(Error::other(format!("M0.1 warm check failed for {name}")));
        }
    }
    Ok(machine)
}
