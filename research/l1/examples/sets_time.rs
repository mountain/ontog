#[path = "common/sets.rs"]
mod sets;
use std::{io::Result, time::Instant};
fn measure<T>(f: impl FnOnce() -> Result<T>) -> Result<(T, u128)> {
    let start = Instant::now();
    let r = f()?;
    Ok((r, start.elapsed().as_nanos()))
}
fn main() -> Result<()> {
    sets::run()
}
