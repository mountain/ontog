mod scope_probe;
use std::{io, time::Instant};

fn measure<T>(f: impl FnOnce() -> io::Result<T>) -> io::Result<(T, u128)> {
    let start = Instant::now();
    let value = f()?;
    Ok((value, start.elapsed().as_nanos()))
}

fn main() -> io::Result<()> {
    scope_probe::run()
}
