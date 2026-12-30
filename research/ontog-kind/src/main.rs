use ontog_kind::{Args, Library};
use std::{env, error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let help =
        "ontog-kind DIR PAGE.ontog NAME.relation SEED OUTPUT[,OUTPUT...] DEST [KEY=VALUE ...]";
    let dir = args.next().ok_or(help)?;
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
