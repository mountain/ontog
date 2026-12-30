#[path = "common/growth.rs"]
mod growth;

use std::{io::Result, time::Instant};

fn measure<T>(f: impl FnOnce() -> Result<T>) -> Result<(T, u128)> {
    let start = Instant::now();
    let value = f()?;
    Ok((value, start.elapsed().as_nanos()))
}

fn main() -> Result<()> {
    growth::run()
}
