//! Warm the native M0.3 database before either resident probe.
use ontog_m03::Machine;
use std::io::{Error, Result};

pub const CASES: [(&str, bool); 4] = [
    ("test", true),
    ("old lemma", false),
    ("fresh lemma", true),
    ("fact lemma", true),
];

pub fn resident() -> Result<Machine> {
    let machine = Machine::load(
        concat!(env!("CARGO_MANIFEST_DIR"), "/target/deployment"),
        "examples",
    )?;
    for (name, expected) in CASES {
        let report = if name == "test" {
            machine.verify("test")?
        } else {
            let steps: Vec<_> = name.split_ascii_whitespace().map(str::to_owned).collect();
            machine.check_script("test", &steps)?
        };
        if report.valid != expected || (!expected && report.reason != "inactive-hypothesis") {
            return Err(Error::other(format!(
                "M0.3 warm check failed for {name}: {}",
                report.reason
            )));
        }
    }
    Ok(machine)
}
