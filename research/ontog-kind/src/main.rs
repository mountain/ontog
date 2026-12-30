use ontog_kind::{Args, Library};
use std::{env, error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let help =
        "ontog-kind DIR PAGE.ontog NAME.relation SEED OUTPUT[,OUTPUT...] DEST [KEY=VALUE ...]";
    let dir = args.next().ok_or(help)?;
    if dir == "check" {
        let usage = "ontog-kind check DIR PROGRAM.ontog";
        let mut lib = Library::new(args.next().ok_or(usage)?);
        let name = args.next().ok_or(usage)?;
        if args.next().is_some() {
            return Err(usage.into());
        }
        let report = lib.verify_flow(&name)?;
        if report.checks == 0 {
            println!("accepted pure flow (interface checks only)");
            return Ok(());
        }
        println!(
            "accepted configurations={} transitions={} consuming={} sinks={} checks={}",
            report.configurations,
            report.transitions,
            report.consuming,
            report.sinks,
            report.checks
        );
        return Ok(());
    }
    if dir == "flow" {
        let usage = "ontog-kind flow DIR PROGRAM.ontog [SEED]";
        let mut lib = Library::new(args.next().ok_or(usage)?);
        let program = args.next().ok_or(usage)?;
        let seed = args
            .next()
            .map(|s| s.parse::<u64>())
            .transpose()?
            .unwrap_or(42);
        if args.next().is_some() {
            return Err(usage.into());
        }
        lib.run_io(
            &program,
            seed,
            &mut std::io::stdin().lock(),
            &mut std::io::stdout().lock(),
        )?;
        return Ok(());
    }
    let mut lib = Library::new(dir);
    let page = lib.page(&args.next().ok_or(help)?, &args.next().ok_or(help)?)?;
    let seed = args.next().ok_or(help)?.parse()?;
    let outputs = args.next().ok_or(help)?;
    let dest = PathBuf::from(args.next().ok_or(help)?);
    let mut filters = Args::new();
    for arg in args {
        let (k, v) = arg.split_once('=').ok_or(help)?;
        if filters.insert(k.into(), v.into()).is_some() {
            return Err("repeated input".into());
        }
    }
    let mut session = lib.session(seed);
    let mut result = vec![];
    for out in outputs.split(',') {
        if !ontog_kind::source::valid_atom(out) {
            return Err("invalid output name".into());
        }
        result.push((out, session.project(&page, out, &filters)?));
    }
    fs::create_dir_all(&dest)?;
    for (output, val) in result {
        let ext = match val.media.as_str() {
            "text/plain" => "txt",
            "image/svg+xml" => "svg",
            _ => "bin",
        };
        let file = dest.join(format!("{output}.{ext}"));
        fs::write(&file, &val.bytes)?;
        println!("{} {} {} bytes", file.display(), val.media, val.bytes.len())
    }
    println!("{:?}", session.trace);
    Ok(())
}
