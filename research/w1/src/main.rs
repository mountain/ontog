//! One question, one mutable evidence map. Read WD1 updates one record at a time.
use ontog_w1::Lab;
use ontog_wd1::Table;
use serde_json::{json, Map, Value};
use std::{
    env, fs,
    io::{Error, Result},
};

fn rows(t: &Table) -> Value {
    Value::Array(
        t.rows
            .iter()
            .map(|row| {
                Value::Object(
                    t.keys
                        .iter()
                        .zip(row)
                        .map(|((_, k), v)| (k.clone(), Value::String(v.clone())))
                        .collect(),
                )
            })
            .collect(),
    )
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    if let [op, scene, seed] = args.as_slice() {
        if op == "sample" {
            let lab = Lab::load("target/scene")?;
            let mut rng = ontog::PyRandom::new(seed.parse().map_err(Error::other)?);
            let (pair, draws, mut q) = lab.generate(scene, &mut rng, 10000)?;
            println!(
                "{}",
                json!({"question":pair,"draws":draws,"conclusion":rows(q.get("conclusion")?.as_ref()),"explain":rows(&q.explain()?)})
            );
            return Ok(());
        }
    }
    let [scene, lang, text, updates, goals @ ..] = args.as_slice() else {
        return Err(Error::other(
            "use ontog-w1 SCENE zh|en TEXT EDITS.relation [QUERY ...]",
        ));
    };
    let lab = Lab::load("target/scene")?;
    let mut q = lab.ask(scene, lang, text)?;
    let log = Table::parse("edits.relation", &fs::read_to_string(updates)?)?;
    if log.keys
        != Table::parse(
            "edits.relation",
            "{operation:edit}｜{source:id}｜{scene:scene}｜{event:event}｜{string:person}",
        )?
        .keys
    {
        return Err(Error::other("unexpected edit columns"));
    }
    for step in 0..=log.rows.len() {
        let mut change = json!("initial");
        if step > 0 {
            let r = &log.rows[step - 1];
            let changed = match r[0].as_str() {
                "put" => q.put(&r[1], &r[2], &r[3], &r[4])?,
                "delete" => q.delete(&r[1])?,
                _ => return Err(Error::other("unknown edit")),
            };
            change = json!({"op":r[0],"source":r[1],"changed":changed});
        }
        let work = q.work;
        let mut result = Map::new();
        for goal in goals
            .iter()
            .map(String::as_str)
            .chain(["status", "answers", "conclusion"])
        {
            let data = if goal == "explain" {
                rows(&q.explain()?)
            } else {
                rows(q.get(goal)?.as_ref())
            };
            result.insert(goal.into(), data);
        }
        println!(
            "{}",
            json!({"step":step,"change":change,"relations":result,"computed":q.computed,"finite_work":q.work-work})
        );
        q.computed.clear();
    }
    Ok(())
}
