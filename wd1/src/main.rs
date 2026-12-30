//! Command-line adapter for the WD1 conformance suite.
use ontog::PyRandom;
use ontog_wd1::{Bundle, Numbers, Output, Table};
use std::{env, io, path::PathBuf};

fn invalid(t: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, t.into())
}

fn print_result(t: &Table, output: &Output) -> io::Result<()> {
    match output {
        Output::Rows(rows) => {
            for r in &rows.rows {
                println!("{}\n", r.join("\n"))
            }
        }
        Output::Sequence(_, _) => {
            for (_, role) in &t.keys {
                println!("{role} = {}", output.text(role)?)
            }
        }
        Output::Solved(None) => println!("Conflict"),
        Output::Solved(Some(values)) => {
            for (k, v) in values {
                println!("{k} = {v}")
            }
        }
    }
    Ok(())
}

fn arguments(mut args: impl Iterator<Item = String>) -> io::Result<(u64, Numbers)> {
    let seed = args
        .next()
        .unwrap_or_else(|| "42".into())
        .parse::<u64>()
        .map_err(|_| invalid("expected integer seed"))?;
    let mut given = Numbers::new();
    for arg in args {
        let (key, value) = arg.split_once('=').ok_or_else(|| invalid("expected a=4"))?;
        let number = value.parse().map_err(|_| invalid("expected integer"))?;
        if given.insert(key.into(), number).is_some() {
            return Err(invalid("duplicate input"));
        }
    }
    Ok((seed, given))
}

const USAGE: &str = "Usage: ONTOG_ROOT=DIR ontog-wd1 list | digests | where SPACE NAME | run SPACE NAME [SEED [a=4 b=9 ...]] | reverse SPACE NAME zh|en TEXT";

fn main() -> io::Result<()> {
    let project = env::var_os("ONTOG_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let args: Vec<_> = env::args().skip(1).collect();
    let [op, rest @ ..] = args.as_slice() else {
        return Err(invalid(USAGE));
    };
    if op == "--help" || op == "-h" {
        println!("{USAGE}");
        return Ok(());
    }
    if op == "digests" && rest.is_empty() {
        for (space, digest) in ontog_wd1::inspect_digests(&project)? {
            println!("{space}\t{digest}")
        }
        return Ok(());
    }
    let pkg = Bundle::load(project)?;
    if op == "list" && rest.is_empty() {
        for row in pkg.catalog.bindings().rows {
            println!("{}", row.join("\t"))
        }
        return Ok(());
    }
    let [space, name, params @ ..] = rest else {
        return Err(invalid(USAGE));
    };
    let id = pkg.catalog.resolve(space, name)?;
    let file = pkg.catalog.get(id)?;
    match op.as_str() {
        "where" if params.is_empty() => println!("{id}\n{}", file.path.display()),
        "run" => {
            let (seed, given) = arguments(params.iter().cloned())?;
            let mut rng = PyRandom::new(seed);
            if let Some((g, key)) = pkg
                .engine
                .as_ref()
                .and_then(|g| g.id(id).ok().map(|k| (g, k)))
            {
                if !given.is_empty() {
                    return Err(invalid("numeric givens require a constraint relation"));
                }
                let (pair, trace) = g.traced(key, &mut rng);
                println!("{}\n{}\n", pair[0], pair[1]);
                for item in g.explain(key, &trace) {
                    println!("{}[{}]", "  ".repeat(item.depth) + item.table, item.row)
                }
            } else {
                print_result(&file.data, &pkg.run(id, &given, &mut rng)?.output)?;
            }
        }
        "reverse" => {
            let [lang, text] = params else {
                return Err(invalid(USAGE));
            };
            let g = pkg.engine()?;
            let key = g.id(id)?;
            let f = match lang.as_str() {
                "zh" => g.reverse(key, Some(text), None)?,
                "en" => g.reverse(key, None, Some(text))?,
                _ => return Err(invalid(USAGE)),
            };
            println!("{} paths, mass {}", f.count(), f.mass());
            if let Some(path) = f.first() {
                for item in g.explain(key, &path) {
                    println!("{}[{}]", item.table, item.row)
                }
            }
        }
        _ => return Err(invalid(USAGE)),
    }
    Ok(())
}
