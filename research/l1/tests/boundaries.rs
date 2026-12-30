use ontog::PyRandom;
use ontog_l1::Sets;
use std::{fs, io::Result, path::PathBuf};

#[test]
fn legacy_integer_rows_and_short_circuit() -> Result<()> {
    let db = Sets::load("target/deployment", "examples")?;
    let base = ontog_finite::Program::load("../mse12")?;
    assert_eq!(
        db.occurrences("divisors")?,
        base.run("numbers", "divisors", &[("n", "360")])?.table
    );
    let mut prefix = Vec::new();
    db.visit("common-divisors", &[], |v| {
        prefix.push(v[0].clone());
        Ok(prefix.len() < 2)
    })?;
    assert_eq!(prefix, ["1", "2"]);
    assert_eq!(db.work().guards, 4);
    assert_eq!(db.work().positions, 4);
    // A lookup in an abbreviated row is existential, never complete membership.
    assert!(db.exists("geo-derived", &[("p", "anhui")])?);
    assert!(db.member("geo-derived", &[("p", "anhui")]).is_err());
    assert!(db
        .member("geo-derived", &[("p", "anhui"), ("p", "jiangsu")])
        .is_err());
    assert!(!db.exists("ward-answers", &[("scene", "night-conflict")])?);
    let empty = db.occurrences("geo-provinces")?;
    let mut rows = empty.clone();
    rows.rows.clear();
    assert!(db
        .evaluate("geo-derived", &[("geo-provinces", &rows)])?
        .rows
        .is_empty());
    assert_eq!(db.members("geo-derived")?.rows.len(), 9);
    assert!(db.evaluate("geo-derived", &[("geo-ids", &empty)]).is_err());
    assert!(db
        .evaluate(
            "geo-derived",
            &[("geo-provinces", &rows), ("geo-provinces", &rows)]
        )
        .is_err());
    assert!(db
        .evaluate("geo-derived", &[("geo-derived", &rows)])
        .is_err());
    assert!(db
        .evaluate("divisors", &[("bounds", &db.occurrences("bounds")?)])
        .is_err());
    Ok(())
}

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn duplicate_paths_big_rank_and_empty_draw() -> Result<()> {
    let f = Fixture(PathBuf::from(format!(
        "target/ranks-{}",
        std::process::id()
    )));
    fs::create_dir(&f.0)?;
    for name in ["sets.schemeta", "plans.schemeta", "sampling.schemeta"] {
        let header = fs::read_to_string(format!("data/{name}"))?
            .lines()
            .next()
            .unwrap()
            .to_string();
        let tail = match name {
            "sets.schemeta" => "\n\nreadings\nplans\nsampling",
            "plans.schemeta" => "\n\nqueries",
            _ => "",
        };
        fs::write(f.0.join(name), header + tail + "\n")?;
    }
    fs::copy(
        "packages/set/finite/data/readings.schemeta",
        f.0.join("readings.schemeta"),
    )?;
    fs::write(f.0.join("queries.schemeta"),"{relation:result}｜{relation:reading}｜{relation:source}｜{template:argument}\n\nall\njoin\na\nb\n\nempty\nwithout\na\nb\n")?;
    fs::write(
        f.0.join("a.relation"),
        "{kind:k}｜{item:x}\n\nshared\nfirst\n\nshared\nlast\n",
    )?;
    let mut b = String::from("{kind:k}｜{item:y}\n");
    for i in 0..70 {
        b += &format!("\nshared\n{}\n", i % 53)
    }
    fs::write(f.0.join("b.relation"), b)?;
    let mut db = Sets::load(&f.0, "main")?;
    assert_eq!(db.members("all")?.rows.len(), 106);
    assert_eq!(db.occurrences("all")?.rows.len(), 140);
    let mut rng = PyRandom::new(42);
    let mut other = rng.clone();
    assert!(db.sample("empty", &mut rng)?.is_none());
    assert_eq!(rng.state(), other.state());
    db.budget = 10;
    assert!(db.sample("all", &mut rng).is_err());
    assert_eq!(rng.state(), other.state());
    db.budget = 1000;
    for i in 0..1000 {
        let j = other.below(140);
        assert_eq!(
            db.sample("all", &mut rng)?,
            Some(vec![
                "shared".into(),
                if j < 70 { "first" } else { "last" }.into(),
                (j % 70 % 53).to_string()
            ])
        );
        assert_eq!(rng.state(), other.state());
        let w = db.work();
        assert_eq!(w.cache_hits, usize::from(i > 0));
        assert_eq!(w.positions, j + 2 + j / 70 + if i == 0 { 142 } else { 0 });
    }
    Ok(())
}
