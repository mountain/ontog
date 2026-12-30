//! Prefix/full M0.6 control. Suppress rendering to match stream verification.
use std::{
    env, fs,
    io::{Error, Result},
};
fn main() -> Result<()> {
    let path = env::args()
        .nth(1)
        .ok_or_else(|| Error::other("expected FILE"))?;
    let text = fs::read_to_string(path)?;
    let m = ontog_m06::Machine::from_mm("../m06/target/deployment", "examples", &text)?;
    let r = m.verify_all()?;
    if !r.valid {
        return Err(Error::other(r.reason.clone()));
    }
    println!(
        "{}",
        serde_json::json!({"steps":r.work.steps,"theorems":r.work.proofs,"events":r.comparisons.rows.len(),"checks":r.checks.rows.len()})
    );
    Ok(())
}
