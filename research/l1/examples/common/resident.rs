use ontog::PyRandom;
use ontog_l1::Sets;
use std::io::Result;
/// Load the configured deployment and warm the queries named by its host.
/// Used by the paired MSE experiment, run from the neighboring math crate.
pub fn resident() -> Result<Sets> {
    let db = Sets::load("../l1/target/deployment", "examples")?;
    let suite = &db.bundle().catalog.get("examples/warm.relation")?.data;
    for q in suite.column("source")? {
        if db.sample(q, &mut PyRandom::new(7))?.is_none() {
            return Err(std::io::Error::other("empty warm query"));
        }
    }
    Ok(db)
}
