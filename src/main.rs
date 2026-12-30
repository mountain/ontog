//! Path-initialized, read-only OntoG service and its local command line.
mod server;
mod wire;

use ontog::{Engine, IndexPolicy, PyRandom};
use std::{
    env,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use wire::Wire;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const USAGE: &str = "OntoG
  ontog-service render DIR TABLE [SEED]       bilingual paragraphs
  ontog-service explain DIR TABLE [SEED]      paragraphs and source choices
  ontog-service draw DIR TABLE [SEED]         exact UTF-8 fields as JSON
  ontog-service reverse DIR TABLE zh|en|both TEXT [EN_TEXT]
  ontog-service related DIR FROM zh|en|both TEXT [EN_TEXT] TO
  ontog-service run|trace DIR RELATION QUEUE [STEPS]
  ontog-service stats|index-stats|program-stats DIR
  ontog-service serve DIR [127.0.0.1:0] [var|resp|net]
  ontog-service serve-snapshot FILE.ogi [127.0.0.1:0] [var|resp|net]

Try: ontog-service explain stdlib weather 42
Index policy: ONTOG_INDEX=auto|mapped|eager";

fn new_rng() -> PyRandom {
    // This is a template sampler. A supplied decimal seed always bypasses this clock.
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    PyRandom::new(time.as_nanos() as u64 ^ (u64::from(std::process::id()) << 32))
}

fn input<'a>(lang: &str, text: &'a [&'a str]) -> Result<(Option<&'a str>, Option<&'a str>)> {
    match (lang, text) {
        ("zh", [z]) => Ok((Some(*z), None)),
        ("en", [e]) => Ok((None, Some(*e))),
        ("both", [z, e]) => Ok((Some(*z), Some(*e))),
        _ => Err("expected zh TEXT, en TEXT or both ZH_TEXT EN_TEXT".into()),
    }
}

// Both the network and local commands use this application-level string interface.
fn command(engine: &Engine, args: &[&str], rng: &mut PyRandom) -> Result<Vec<String>> {
    let mut result = vec!["ok".to_string()];
    match args {
        ["ping"] => result.push("pong".into()),
        ["index-stats"] => {
            for s in engine.index_stats() {
                result.extend([
                    s.parent,
                    s.suffix,
                    s.lane.into(),
                    s.state.into(),
                    s.sources.to_string(),
                    s.rows.to_string(),
                    s.threshold.to_string(),
                    s.cold_requests.to_string(),
                    s.bytes.to_string(),
                    s.build_ns.to_string(),
                    s.attempts.to_string(),
                ]);
            }
        }
        ["program-stats"] => {
            let p = engine.program()?;
            result.extend([
                "relations".into(),
                p.relations().to_string(),
                "transitions".into(),
                p.transitions().to_string(),
                "table_bytes".into(),
                p.table_bytes().to_string(),
            ]);
        }
        [op @ ("run" | "trace"), entry, word, args @ ..] if args.len() <= 1 => {
            let trace = *op == "trace";
            let p = engine.program()?;
            let budget = args
                .first()
                .map(|s| s.parse::<usize>())
                .transpose()?
                .unwrap_or(if trace { 2048 } else { 1_000_000 });
            if budget == 0 || budget > if trace { 8192 } else { 10_000_000 } {
                return Err("invalid step budget".into());
            }
            let mut log = vec![];
            let mut log_bytes = 0usize;
            let v = if trace {
                p.trace(entry, word, budget, |name, c, edge| {
                    log_bytes += name.len() + edge.len() + c.len_utf8();
                    if log_bytes > 16 * 1024 * 1024 {
                        return Err(std::io::Error::other("trace too large"));
                    }
                    log.extend([name.to_owned(), c.to_string(), edge.to_owned()]);
                    Ok(())
                })?
            } else {
                p.run(entry, word, budget)?
            };
            if v.relation != ontog::feedback::DONE {
                result.push("未完成".into());
            }
            result.extend([v.relation, v.queue, v.steps.to_string()]);
            result.extend(log);
        }
        ["stats"] => {
            let tables = &engine.snapshot.tables;
            result.extend([
                "tables".to_string(),
                tables.len().to_string(),
                "rows".to_string(),
                tables.iter().map(|t| t.n).sum::<usize>().to_string(),
                "templates".to_string(),
                tables.iter().filter(|t| t.rule).count().to_string(),
                "relations".to_string(),
                engine.relation_count().to_string(),
            ]);
        }
        ["draw", table] => result.extend(engine.draw(engine.id(table)?, rng)),
        ["draw", table, seed] => {
            result.extend(engine.draw(engine.id(table)?, &mut PyRandom::new(seed.parse()?)))
        }
        ["reverse", table, language, text @ ..] => {
            let (zh, en) = input(language, text)?;
            let id = engine.id(table)?;
            let forest = engine.reverse(id, zh, en)?;
            result.extend([forest.count().to_string(), forest.mass().to_string()]);
            if let Some(path) = forest.first() {
                result.extend(engine.render(id, &path));
                for (key, pair) in engine.bindings(id, &path) {
                    result.push(key);
                    result.extend(pair);
                }
            }
        }
        ["related" | "neighbors", from, language, text @ .., to] => {
            let (zh, en) = input(language, text)?;
            let pairs = engine.related(from, zh, en, to)?;
            result.push(pairs.len().to_string());
            result.extend(pairs.into_iter().flatten());
        }
        _ => return Err("unknown command or wrong arity".into()),
    }
    Ok(result)
}

// Human-facing views are local only. Raw fields on the wire never contain
// formatting added here and can be used directly for reverse lookup.
fn display(engine: &Engine, dir: &str, params: &[&str], explain: bool) -> Result<()> {
    let [name, rest @ ..] = params else {
        return Err(USAGE.into());
    };
    let mut rng = match rest {
        [] => new_rng(),
        [seed] => PyRandom::new(seed.parse()?),
        _ => return Err(USAGE.into()),
    };
    let id = engine.id(name)?;
    let ([zh, en], trace) = engine.traced(id, &mut rng);
    let paragraphs = |s: &str| {
        s.split('｜')
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("\n\n")
    };
    println!("{}\n\n{}", paragraphs(&zh), paragraphs(&en));
    if explain {
        let paths = ontog::snapshot::sources(Path::new(dir))?
            .into_iter()
            .collect::<std::collections::HashMap<_, _>>();
        println!("\n取值来源 / Sources");
        for row in engine.explain(id, &trace) {
            let indent = "  ".repeat(row.depth);
            let path = paths.get(row.table).ok_or("source directory changed")?;
            let label = row.slot.as_deref().unwrap_or(row.table);
            println!("{indent}{label}  {}:{}", path.display(), row.line());
            if path.extension().is_some_and(|ext| ext == "article") {
                for (z, e) in row.source.0.split('｜').zip(row.source.1.split('｜')) {
                    println!("{indent}  {z}\n{indent}  {e}");
                }
            } else {
                println!("{indent}  {}\n{indent}  {}", row.source.0, row.source.1);
            }
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let words = args.iter().map(String::as_str).collect::<Vec<_>>();
    if matches!(words.as_slice(), ["--help"] | ["-h"]) {
        println!("{USAGE}");
        return Ok(());
    }
    let [op, dir, params @ ..] = words.as_slice() else {
        return Err(USAGE.into());
    };
    let policy = match env::var("ONTOG_INDEX").as_deref() {
        Ok("auto") | Err(env::VarError::NotPresent) => IndexPolicy::Auto,
        Ok("mapped") => IndexPolicy::Mapped,
        Ok("eager") => IndexPolicy::Eager,
        _ => return Err("ONTOG_INDEX must be auto, mapped or eager".into()),
    };
    if matches!(*op, "serve" | "serve-snapshot") {
        let (address, proto) = match params {
            [] => ("127.0.0.1:0", "var"),
            [address] => (*address, "var"),
            [address, proto] => (*address, *proto),
            _ => return Err(USAGE.into()),
        };
        let wire = match proto {
            "var" => Wire::Var,
            "net" => Wire::Net,
            "resp" => Wire::Resp,
            _ => return Err(USAGE.into()),
        };
        let engine = if *op == "serve-snapshot" {
            Engine::open_with_policy(Path::new(dir), policy)?
        } else {
            Engine::from_dir_with_policy(Path::new(dir), policy)?
        };
        server::serve(engine, address, wire)
    } else {
        let mut cmd = vec![*op];
        cmd.extend_from_slice(params);
        let engine = Engine::from_dir_with_policy(Path::new(dir), policy)?;
        if matches!(*op, "render" | "explain") {
            return display(&engine, dir, params, *op == "explain");
        }
        let result = command(&engine, &cmd, &mut new_rng())?;
        println!("{}", serde_json::to_string(&result)?);
        Ok(())
    }
}
