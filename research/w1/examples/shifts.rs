//! Opt in to each requested scene. Consecutive snapshots reference one board.
use ontog_w1::Lab;
use ontog_wd1::Table;
use serde_json::{json, Map, Value};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{Error, Result},
    rc::Rc,
};
fn rows(t: &Table) -> Vec<Value> {
    t.rows
        .iter()
        .map(|r| {
            Value::Object(
                t.keys
                    .iter()
                    .zip(r)
                    .map(|((_, role), v)| (role.clone(), Value::String(v.clone())))
                    .collect(),
            )
        })
        .collect()
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [lang, text, log, scenes @ ..] = args.as_slice() else {
        return Err(Error::other(
            "use shifts zh|en TEXT EDITS.relation SCENE ...",
        ));
    };
    if scenes.is_empty() {
        return Err(Error::other("expected at least one scene"));
    }
    let edits = Table::parse("edits.relation", &fs::read_to_string(log)?)?;
    if edits.keys
        != Table::parse(
            "edits.relation",
            "{operation:edit}｜{source:id}｜{scope:scope}｜{event:event}｜{string:person}",
        )?
        .keys
    {
        return Err(Error::other("unexpected edit columns"));
    }
    let lab = Lab::load("target/scene")?;
    let mut board = lab.board(lang, text)?;
    let mut previous = BTreeMap::new();
    for step in 0..=edits.rows.len() {
        let before: Vec<_> = scenes.iter().map(|s| board.work(s)).collect();
        let mut update = json!("initial");
        if step != 0 {
            let edit = &edits.rows[step - 1];
            let applied = match edit[0].as_str() {
                "put" => board.put(&edit[1], &edit[2], &edit[3], &edit[4])?,
                "delete" => board.delete(&edit[1])?,
                _ => return Err(Error::other("bad edit")),
            };
            update = json!({"operation":edit[0],"id":edit[1],"applied":applied});
        }
        let mut snapshots = Map::new();
        for (s, work) in scenes.iter().zip(before) {
            assert_eq!(work, board.work(s));
            let status = board.get(s, "status")?;
            let answers = board.get(s, "answers")?;
            let answer = board.get(s, "conclusion")?;
            let why = board.explain(s)?;
            let old = previous.insert(s, (answer.clone(), why.clone()));
            let reused = old
                .as_ref()
                .is_some_and(|(a, b)| Rc::ptr_eq(a, &answer) && Rc::ptr_eq(b, &why));
            let changed = old.as_ref().is_some_and(|(a, _)| a != &answer);
            if step != 0 && !board.touched().contains(s) {
                assert!(reused);
                assert_eq!(work, board.work(s))
            }
            let snapshot = json!({"status":status.one(&[],"reading")?,"candidates":answers.column("answer")?,
                "conclusion":answer.column("answer")?,"changed":changed,"reused":reused,
                "finite_work":board.work(s)-work,"explanation":if reused {None}else{Some(rows(&why))}});
            snapshots.insert(s.clone(), snapshot);
        }
        println!(
            "{}",
            json!({"step":step,"edit":update,"invalidated":board.touched(),"scenes":snapshots})
        );
    }
    Ok(())
}
