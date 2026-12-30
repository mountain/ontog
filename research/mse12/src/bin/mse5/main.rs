//! Two language channels, one execution. All identifiers are read from ordinary tables.
mod pipeline;
mod run;
use pipeline::*;
use run::*;
use serde_json::json;
use std::{env, time::Instant};

const CAP: usize = 100_000;
const HELP:&str="mse5 generate|draw ID SEED [MAX_TRIES] | parse|ask zh|en TEXT | verify zh|en TEXT ANSWER | verify both ZH EN ZH_ANSWER EN_ANSWER | bench START COUNT [ID] | baseline | domain ID | project FILE ROLE [NAME=INT ...] | intersect X Y | compatible X Y";
fn n<T: std::str::FromStr>(s: &str) -> R<T> {
    s.parse().map_err(|_| invalid("invalid numeric input"))
}
fn memory() -> serde_json::Value {
    let mut obj = json!({});
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for l in status.lines() {
            if let Some((name, value)) = l.split_once(':') {
                if matches!(name, "VmRSS" | "VmHWM") {
                    obj[name] = json!(value
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse::<usize>().ok()));
                }
            }
        }
    }
    obj
}
fn main() -> R<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let (suite, load) = Clock.measure(|| Suite::load("."))?;
    match args.as_slice() {
        [op, ..]
            if matches!(
                op.as_str(),
                "domain" | "intersect" | "project" | "compatible"
            ) =>
        {
            print!("{}", ontog_finite::encode(&suite.domain_command(&args)?)?);
        }
        [op] if op == "load" => println!("{}", json!({"load_ns":load,"kib":memory()})),
        [op, id, s, rest @ ..] if (op == "generate" || op == "draw") && rest.len() <= 1 => {
            let cap = rest.first().map(|x| n(x)).transpose()?.unwrap_or(CAP);
            let seed = n(s)?;
            if op == "draw" {
                let d = suite.construct(id, seed, cap)?;
                if suite.parse(both(&d.pair))? != d.request {
                    return Err(invalid("question did not round-trip"));
                }
                println!(
                    "{}",
                    json!({"id":id,"seed":seed,"attempts":d.attempts,"params":params(&d.request),"question":d.pair})
                );
            } else {
                let (record, _) = cycle(&suite, id, seed, cap, &mut Clock)?;
                println!("{}", record.value(&suite, seed)?);
            }
        }
        [op, lang, q] if op == "parse" || op == "ask" => {
            let r = suite.parse(mono(lang, q)?)?;
            if op == "parse" {
                println!("{}", json!({"id":suite.name(&r),"params":params(&r)}));
            } else {
                let t = suite.solve(&r)?;
                let a = suite.answer(&r, &t.table)?;
                println!(
                    "{}",
                    json!({"id":suite.name(&r),"params":params(&r),"rows":rows(&t.table)?,"answer":a})
                );
            }
        }
        [op, lang, q, a] if op == "verify" => {
            println!("{}", suite.verify(mono(lang, q)?, mono(lang, a)?)?)
        }
        [op, mode, z, e, za, ea] if op == "verify" && mode == "both" => println!(
            "{}",
            suite.verify([Some(z), Some(e)], [Some(za), Some(ea)])?
        ),
        [op] if op == "baseline" => {
            for id in suite.ids() {
                println!("{}", json!({"id":id,"raw_ns":raw(&suite,id,2000)?}));
            }
        }
        [op, s, count, filter @ ..] if op == "bench" && filter.len() <= 1 => {
            let first: u64 = n(s)?;
            let stop = first
                .checked_add(n(count)?)
                .ok_or_else(|| invalid("seed overflow"))?;
            let ids = suite
                .ids()
                .filter(|id| filter.is_empty() || *id == filter[0])
                .collect::<Vec<_>>();
            if first == stop || ids.is_empty() {
                return Err(invalid("empty benchmark"));
            }
            let initial = memory();
            for seed in first..stop {
                for id in &ids {
                    let start = Instant::now();
                    let (record, ns) = cycle(&suite, id, seed, CAP, &mut Clock)?;
                    let total = start.elapsed().as_nanos();
                    // Time a conventional full solve separately. Check continuation parity.
                    let (fresh, control) = Clock.measure(|| suite.solve(&record.request))?;
                    if fresh.table != record.table || fresh.stats.work != record.work {
                        return Err(invalid("resumed solver disagrees with fresh evaluation"));
                    }
                    let mut value = record.value(&suite, seed)?;
                    value["fresh_ns"] = json!(control);
                    value["ns"] = json!(PHASES
                        .iter()
                        .zip(ns)
                        .collect::<std::collections::BTreeMap<_, _>>());
                    value["total_ns"] = json!(total);
                    value["load_ns"] = json!(load);
                    if id == ids.last().unwrap() {
                        value["kib"] = memory();
                    }
                    if id == ids.first().unwrap() && seed == first {
                        value["loaded_kib"] = initial.clone();
                    }
                    println!("{value}");
                }
            }
        }
        _ => return Err(invalid(HELP)),
    }
    Ok(())
}
