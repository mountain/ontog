//! Compile one corpus and print the builder's elapsed wall time in microseconds.
use std::{env, io, path::Path, time::Instant};

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [data, target] = args.as_slice() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: build_case DATA_DIR SNAPSHOT.ogi",
        ));
    };
    let t = Instant::now();
    ontog::snapshot::build(Path::new(data), Path::new(target))?;
    println!("{}", t.elapsed().as_micros());
    Ok(())
}
