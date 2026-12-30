//! The extensional W1 oracle is kept out of every intensional plan edge.
use ontog::PyRandom;
use ontog_l1::Sets;
use std::io::Result;

const LI: &str = "Xiao Li";
const ZHANG: &str = "Xiao Zhang";
const STEPS: [(&str, &[&str]); 10] = [
    ("day", &[LI]),
    ("day-cover", &[ZHANG]),
    ("day-restored", &[LI]),
    ("night", &[ZHANG, LI]),
    ("night-regular", &[LI]),
    ("night-cover", &[ZHANG]),
    ("night-conflict", &[]),
    ("night-repaired", &[ZHANG]),
    ("night-restored", &[LI]),
    ("night-open", &[ZHANG, LI]),
];

#[test]
fn shifts_agree_with_bilingual_w1_and_independent_cases() -> Result<()> {
    let db = Sets::load("target/deployment", "examples")?;
    let truth = db.occurrences("ward-truth")?;
    assert_eq!(truth, db.occurrences("ward-answers")?);
    assert_eq!(truth, db.members("ward-answers")?);
    let common = db.members("ward-common")?;
    assert_eq!(common.rows.len(), 6);
    for (scene, expected) in STEPS {
        assert_eq!(truth.select(&[("scene", scene)], "answer")?, expected);
        for person in [LI, ZHANG] {
            let binding = [("scene", scene), ("answer", person)];
            assert_eq!(
                db.member("ward-answers", &binding)?,
                expected.contains(&person)
            );
            assert_eq!(
                db.member("ward-truth", &binding)?,
                expected.contains(&person)
            );
            assert_eq!(
                db.member("ward-common", &binding)?,
                person == LI && expected.contains(&LI)
            );
        }
    }
    Ok(())
}

#[test]
fn projecting_people_keeps_occurrences_until_distinct_is_requested() -> Result<()> {
    let db = Sets::load("target/deployment", "examples")?;
    let ordered = db.occurrences("ward-truth")?;
    assert_eq!(ordered.rows.len(), 11);
    assert_eq!(
        db.occurrences("ward-people")?.column("answer")?,
        ordered.column("answer")?
    );
    assert_eq!(db.members("ward-people")?.column("answer")?, [LI, ZHANG]);
    for seed in 0..32 {
        let mut rng = PyRandom::new(seed);
        let mut reference = rng.clone();
        let j = reference.below(ordered.rows.len());
        assert_eq!(
            db.sample("ward-people", &mut rng)?,
            Some(vec![ordered.rows[j][1].clone()])
        );
        assert_eq!(rng.state(), reference.state());
    }
    Ok(())
}

// Borrow the live board's inputs, never the W1 winner. No data are installed
// into the shared bundle. Every new proposal has a fresh view.
fn live(db: &Sets, board: &mut ontog_w1::Board<'_>, scene: &str) -> Result<Vec<String>> {
    use ontog_wd1::Table;
    let spec = &db
        .bundle()
        .catalog
        .get("examples/ward-exports.relation")?
        .data;
    let mut current = Vec::new();
    for row in &spec.rows {
        if row[0] == "answers" {
            continue;
        }
        let t = board.get(scene, &row[0])?;
        let mut view = Table::parse("input.relation", &format!("{{scene:scene}}｜{}", row[2]))?;
        let positions: Vec<_> = view.keys[1..]
            .iter()
            .map(|c| t.keys.iter().position(|k| k == c).unwrap())
            .collect();
        view.rows = t
            .rows
            .iter()
            .map(|r| {
                std::iter::once(scene.to_string())
                    .chain(positions.iter().map(|&j| r[j].clone()))
                    .collect()
            })
            .collect();
        current.push((row[1].as_str(), view));
    }
    let inputs: Vec<_> = current.iter().map(|(k, t)| (*k, t)).collect();
    Ok(db
        .evaluate("ward-answers", &inputs)?
        .column("answer")?
        .iter()
        .map(|s| s.to_string())
        .collect())
}

#[test]
fn original_proposals_with_live_l1_acceptance() -> Result<()> {
    let lab = ontog_w1::Lab::load("../w1/target/scene")?;
    let db = Sets::load("target/deployment", "examples")?;
    let mut total = 0;
    for seed in 0..1000 {
        let mut rng = PyRandom::new(seed);
        let mut native = rng.clone();
        let (expected, n, mut old) = lab.generate_board("day-2", &mut native, 100)?;
        let mut hit = false;
        for i in 1..=100 {
            let p = lab.draw(&mut rng)?;
            let mut b = match lab.board("en", &p[1]) {
                Ok(b) => b,
                Err(e) if e.to_string() == "distinct participants required" => continue,
                Err(e) => return Err(e),
            };
            let answers = live(&db, &mut b, "day-2")?;
            if answers.len() != 1 {
                continue;
            }
            assert_eq!(p, expected);
            assert_eq!(i, n);
            assert_eq!(answers, old.get("day-2", "conclusion")?.column("answer")?);
            assert_eq!(native.state(), rng.state());
            assert_eq!(lab.draw(&mut native)?, lab.draw(&mut rng)?);
            assert_eq!(native.state(), rng.state());
            total += n;
            hit = true;
            break;
        }
        assert!(hit);
    }
    assert_eq!(total, 1907);
    assert_eq!(db.members("ward-answers")?, db.members("ward-truth")?);
    println!("1000 bilingual W1 first hits + answers, complete states and continuations matched over {total} original proposals.");
    Ok(())
}
