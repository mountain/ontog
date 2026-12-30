//! Without options there is no proof export or log. The other modes use
//! the same verifier and only address committed theorems.
use ontog_m07::{Machine, Summary};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Error, Result, Write},
    time::Instant,
};
fn row(w: &mut Vec<u8>, s: &Summary, deps: &[&str]) -> Result<()> {
    let c = &s.counts;
    writeln!(
        w,
        "{}\t{}\t{}\t{}\t{}",
        s.name,
        c.steps,
        c.saves,
        c.reads,
        deps.join(" ")
    )
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let usage = || {
        Error::other("stream ROOT FILE [trace NEW.tsv | audit NEW.tsv | why NAME | deps NAME | sample NAME...]")
    };
    let [root, path, tail @ ..] = args.as_slice() else {
        return Err(usage());
    };
    let command: Vec<_> = tail.iter().map(String::as_str).collect();
    let trace = matches!(command.as_slice(), ["trace", _]);
    let start = Instant::now();
    let m = Machine::load(root, "examples")?;
    let input = fs::read_to_string(path)?;
    let setup = start.elapsed();
    let mut output = vec![];
    let db = m.observe(&input, |s, deps| {
        if trace {
            row(&mut output, s, deps)
        } else {
            Ok(())
        }
    })?;
    let elapsed = start.elapsed();
    let stats = db.stats();
    let c = &stats.totals;
    let mut answer = json!({"theorems":stats.theorems,"axioms":stats.axioms,"steps":c.steps,"saves":c.saves,
        "reads":c.reads,"dependencies":c.dependencies,"checks":c.checks,"events":c.events,"proofs":c.proofs,
        "nodes":c.nodes,"retained_graphs":stats.retained_graphs,"retained_edges":stats.retained_edges,
        "most_events":stats.most_events,"most_nodes":stats.most_nodes,
        "setup_ns":setup.as_nanos(),"verify_ns":(elapsed-setup).as_nanos()});
    match command.as_slice() {
        [] => {}
        ["trace" | "audit", path] => {
            if !trace {
                let now = Instant::now();
                db.audit(|s, deps| row(&mut output, s, deps))?;
                answer["audit_ns"] = json!(now.elapsed().as_nanos());
            }
            // Never replace the input, an alias of it, or an existing export.
            fs::File::create_new(path)?.write_all(&output)?;
        }
        ["deps", name] => {
            let (replayed, t) = db.dependencies(name)?;
            answer["dependencies"] = json!({"replayed":replayed,"keys":t.keys,"rows":t.rows});
        }
        ["why", name] => {
            let e = db.explain(name)?;
            answer["replayed"] = json!(e.replayed);
            let mut tables = serde_json::Map::new();
            for (n, t) in e.relations {
                tables.insert(n.into(), json!({"keys":t.keys,"rows":t.rows}));
            }
            answer["relations"] = Value::Object(tables);
        }
        ["sample", names @ ..] if !names.is_empty() => {
            let mut samples = vec![];
            for name in names {
                let start = Instant::now();
                let (replayed, dependencies) = db.dependencies(name)?;
                let deps_ns = start.elapsed().as_nanos();
                let start = Instant::now();
                let info = db.explain(name)?;
                let ns = start.elapsed().as_nanos();
                let relations: std::collections::BTreeMap<_, _> = info
                    .relations
                    .iter()
                    .map(|(k, t)| (*k, (&t.keys, &t.rows)))
                    .collect();
                // A digest of the export is used for replication only.
                // Exact comparison is performed by the benchmark driver.
                let bytes = serde_json::to_vec(&(&dependencies.rows, relations))?;
                let dest =
                    std::path::Path::new(&std::env::var("ONTOG_SAMPLE").map_err(Error::other)?)
                        .join(format!("{}.json", db.summary(name)?.ordinal));
                fs::File::create_new(dest)?.write_all(&bytes)?;
                samples.push(json!({"label":name,"ordinal":db.summary(name)?.ordinal,"bytes":bytes.len(),
                    "deps_ns":deps_ns,"deps_replayed":replayed,"replayed":info.replayed,"explain_ns":ns}));
            }
            answer["samples"] = json!(samples);
        }
        _ => return Err(usage()),
    }
    println!("{answer}");
    Ok(())
}
