//! Independent acceptance oracle: two distinct names and a comparison on skill.
//! Compare all 624 words, the index, the first hit and the following raw draw.
use ontog::{Pair, PyRandom};
use ontog_w1::Lab;
use ontog_wd1::Bundle;
use std::io::Result;

fn allowed(pair: &Pair) -> bool {
    let (a, rest) = pair[0]
        .split_once("是比")
        .or_else(|| pair[0].split_once("曾是比"))
        .unwrap();
    // The past-tense form has a final 曾 before 是比.
    let b = rest.split_once('更').unwrap().0;
    a.trim_end_matches('曾') != b && !rest.contains("更有名")
}

#[test]
fn complete_proposals_and_continuations() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let base = Bundle::load("target/scene")?;
    let engine = base.engine()?;
    let id = engine.id(base.catalog.resolve("lesson", "prompt")?)?;
    let mut total = 0;
    for seed in 0..1000 {
        let mut reference = PyRandom::new(seed);
        let mut observed = reference.clone();
        let mut n = 0;
        let expected = loop {
            n += 1;
            let pair = engine.draw(id, &mut reference);
            if allowed(&pair) {
                break pair;
            }
        };
        total += n;
        let (pair, tries, mut q) = lab.generate("ward", &mut observed, 100)?;
        assert_eq!((pair.clone(), tries), (expected, n));
        assert_eq!(observed.state(), reference.state());
        let mut en = lab.ask("ward", "en", &pair[1])?;
        assert_eq!(q.get("conclusion")?, en.get("conclusion")?);
        let why = q.explain()?;
        assert_eq!(en.explain()?, why);
        q.put("rot", "ward", "rotation", "team")?;
        assert!(q.get("conclusion")?.rows.is_empty());
        q.delete("rot")?;
        assert_eq!(q.explain()?, why);
        assert_eq!(lab.draw(&mut observed)?, engine.draw(id, &mut reference));
        assert_eq!(observed.state(), reference.state());
    }
    println!("Matched 1000 first hits and continuations from {total} full draws.");
    let mut rng = PyRandom::new(1);
    let start = rng.clone();
    assert!(lab.generate("ward", &mut rng, 0).is_err());
    assert_eq!(start.state(), rng.state());
    Ok(())
}
