use ontog_m04::Machine;
use ontog_wd1::Table;
use serde_json::{json, Value};
use std::io::{Error, Result};
fn relation(t: &Table) -> Value {
    json!({"keys":t.keys,"rows":t.rows})
}
fn query(root: &str, ns: &str, args: &[String]) -> Result<Value> {
    let cmd = args.iter().map(String::as_str).collect::<Vec<_>>();
    let usage = || {
        Error::other(
            "expected all, prove NAME, explain NAME, script NAME LABEL..., draw NAME SEED, or mm FILE [NAME]",
        )
    };
    let m = match cmd.as_slice() {
        ["mm", path, ..] => Machine::from_mm(root, ns, &std::fs::read_to_string(path)?)?,
        _ => Machine::load(root, ns)?,
    };
    let (r, n) = match cmd.as_slice() {
        ["all"] | ["mm", _] => (m.verify_all()?, 0),
        ["prove" | "explain", goal] | ["mm", _, goal] => (m.verify(goal)?, 0),
        ["script", goal, ..] => (m.check_script(goal, &args[2..])?, 0),
        ["draw", goal, seed] => m.draw(
            goal,
            &mut ontog::PyRandom::new(seed.parse().map_err(|_| usage())?),
            1000,
        )?,
        _ => return Err(usage()),
    };
    let explain = cmd[0] == "explain";
    let history = if explain {
        Some(relation(&m.history(&r)?))
    } else {
        None
    };
    let support = if explain {
        Some(relation(&m.support(&r)?))
    } else {
        None
    };
    Ok(
        json!({"valid":r.valid,"reason":r.reason,"entered":r.entered,"attempts":n,
        "work":{"steps":r.work.steps,"proofs":r.work.proofs,"hits":r.work.hits,"letters":r.letters,"headers":r.headers},
        "scopes":relation(&m.scopes()?),"references":relation(&r.references),
        "nodes":relation(&r.nodes),"dependencies":relation(&r.dependencies),
        "saves":relation(&r.saves),"reads":relation(&r.reads),"history":history,"support":support,"completed":relation(&r.completed),"failure":r.failure}),
    )
}
fn main() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let [root, ns, rest @ ..] = args.as_slice() else {
        return Err(Error::other("query ROOT NS COMMAND"));
    };
    let result = match query(root, ns, rest) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
            json!({"valid":false,"reason":e.to_string(),"entered":[]})
        }
        Err(e) => return Err(e),
    };
    println!("{result}");
    Ok(())
}
