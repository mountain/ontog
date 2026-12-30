//! Print any declared relation or probe a tuple. Arguments use alternating role and value.
use ontog::PyRandom;
use ontog_l1::Sets;
use serde_json::json;
use std::{
    env,
    io::{Error, Result},
};
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [root, space, verb, name, tail @ ..] = &args[..] else {
        return Err(Error::other("ROOT SPACE VERB NAME [ARGS]"));
    };
    let db = Sets::load(root, space)?;
    let output = match (verb.as_str(), tail) {
        ("member" | "exists", values) if values.len() % 2 == 0 => {
            let b = values
                .chunks_exact(2)
                .map(|p| (p[0].as_str(), p[1].as_str()))
                .collect::<Vec<_>>();
            json!(if verb == "exists" {
                db.exists(name, &b)?
            } else {
                db.member(name, &b)?
            })
        }
        ("sample", [seed]) => json!(db.sample(
            name,
            &mut PyRandom::new(seed.parse().map_err(Error::other)?)
        )?),
        ("propose", [seed, n]) => json!(db.propose(
            name,
            &mut PyRandom::new(seed.parse().map_err(Error::other)?),
            n.parse().map_err(Error::other)?
        )?),
        ("members" | "occurrences", []) => {
            let t = if verb == "members" {
                db.members(name)?
            } else {
                db.occurrences(name)?
            };
            json!({"columns":t.keys,"rows":t.rows})
        }
        _ => {
            return Err(Error::other(
                "use member, exists, sample, propose, members or occurrences",
            ))
        }
    };
    let w = db.work();
    println!(
        "{}",
        json!({"output":output,"positions":w.positions,"guards":w.guards,"visits":w.visits})
    );
    Ok(())
}
