use ontog_m06::Machine;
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
            "expected all, prove NAME, explain NAME, script NAME LABEL..., draw NAME SEED, mm FILE [NAME], graph FILE NAME, why FILE NAME EVENT or trace FILE NAME NODE POSITION",
        )
    };
    let m = match cmd.as_slice() {
        ["mm" | "graph" | "trace" | "why", path, ..] => {
            Machine::from_mm(root, ns, &std::fs::read_to_string(path)?)?
        }
        _ => Machine::load(root, ns)?,
    };
    let (r, n) = match cmd.as_slice() {
        ["all"] | ["mm", _] => (m.verify_all()?, 0),
        ["prove" | "explain", goal]
        | ["mm" | "graph", _, goal]
        | ["why", _, goal, _]
        | ["trace", _, goal, _, _] => (m.verify(goal)?, 0),
        ["script", goal, ..] => (m.check_script(goal, &args[2..])?, 0),
        ["draw", goal, seed] => m.draw(
            goal,
            &mut ontog::PyRandom::new(seed.parse().map_err(|_| usage())?),
            1000,
        )?,
        _ => return Err(usage()),
    };
    if let ["why", _, _, event] = cmd.as_slice() {
        let row = m.justification(&r, event.parse().map_err(|_| usage())?)?;
        return Ok(json!({"valid":r.valid,"reason":r.reason,"justification":relation(&row)}));
    }
    if let ["trace", _, _, n, i] = cmd.as_slice() {
        return Ok(
            json!({"valid":r.valid,"trace":relation(&r.trace(n.parse().map_err(|_|usage())?,i.parse().map_err(|_|usage())?)?)}),
        );
    }
    let explain = matches!(cmd[0], "explain" | "graph");
    let values = if explain {
        let (symbols, sequences, formulas) = r.relations()?;
        Some(
            json!({"symbols":relation(&symbols),"sequences":relation(&sequences),"formulas":relation(&formulas),
            "equalities":relation(&r.equalities),"comparisons":relation(&r.comparisons),"checks":relation(&r.checks),"justifications":relation(&m.justifications(&r)?),"structure":relation(&m.inspect(&r)?),"instances":relation(&r.instances),"sites":relation(&r.sites),"expansions":relation(&r.expansions),
            "bindings":relation(&r.bindings),"placements":relation(&m.placements(&r)?)}),
        )
    } else {
        None
    };
    // Provide small text traces to the cross-checker. Never render an
    // unbounded intermediate as a side effect of asking whether a proof holds.
    let mut nodes = r.nodes.clone();
    let mut budget = 100_000usize;
    let mut text = cmd[0] == "mm";
    for i in 1..=nodes.rows.len() {
        if !text {
            break;
        }
        if let Some(left) = budget.checked_sub(r.len(i)?) {
            budget = left
        } else {
            text = false
        }
    }
    if text {
        for (i, row) in nodes.rows.iter_mut().enumerate() {
            row[4] = r.render(i + 1, 100_000)?;
        }
    } else {
        nodes.keys[4] = ("integer".to_owned(), "value".to_owned());
    }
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
        "nodes":relation(&nodes),"representation":if text{"text"}else{"value"},"values":values,"unique_sequences":r.unique_nodes(),"unique_values":r.unique_values(),"dependencies":relation(&r.dependencies),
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
        Err(e)
            if e.kind() == std::io::ErrorKind::InvalidData
                && e.to_string() != "work budget exceeded" =>
        {
            json!({"valid":false,"reason":e.to_string(),"entered":[]})
        }
        Err(e) => return Err(e),
    };
    println!("{result}");
    Ok(())
}
