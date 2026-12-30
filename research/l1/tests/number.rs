#[path = "../examples/common/resident.rs"]
mod setup;
use ontog::PyRandom;
use ontog_l1::Sets;
use ontog_wd1::Numbers;
use std::io::Result;

#[test]
fn both_presentations_agree() -> Result<()> {
    let db = Sets::load("target/deployment", "examples")?;
    let explicit = db.occurrences("listed")?;
    assert_eq!(db.members("divisors")?, explicit);
    let result = db.occurrences("divisors")?;
    assert_eq!(result, explicit);
    assert_eq!(db.work().guards, 360);
    assert_eq!(result.rows.len(), 24);
    let common = db.members("common-divisors")?;
    assert_eq!(common.column("d")?, ["1", "2", "3", "4", "6", "12"]);
    for n in 0..=361 {
        let s = n.to_string();
        let v = [("d", s.as_str())];
        let want = n > 0 && 360 % n == 0;
        assert_eq!(db.member("divisors", &v)?, want);
        assert_eq!(db.work().guards, usize::from((1..=360).contains(&n)));
        assert_eq!(db.member("listed", &v)?, want);
        assert_eq!(db.member("common-divisors", &v)?, want && 84 % n == 0);
        assert!(db.work().guards <= 2);
    }
    for d in ["-4", "01", "1.0", ""] {
        assert!(!db.member("divisors", &[("d", d)])?);
    }
    assert!(db.member("divisors", &[]).is_err());
    assert!(db.member("divisors", &[("unknown", "3")]).is_err());
    assert!(db.exists("divisors", &[])?);
    assert_eq!(db.work().guards, 1);
    Ok(())
}

#[test]
fn both_sampling_contracts() -> Result<()> {
    let db = Sets::load("target/deployment", "examples")?;
    let listed = db.occurrences("listed")?;
    let mut attempts = 0;
    for seed in 0..1000 {
        let mut reference = PyRandom::new(seed);
        let mut flat = reference.clone();
        let mut ext = flat.clone();
        let expected = db
            .bundle()
            .run_rows(
                "examples/draw.vocabulary",
                &listed,
                &Numbers::new(),
                &mut reference,
            )?
            .output
            .rows()?;
        assert_eq!(
            db.sample("divisors", &mut flat)?.as_ref(),
            expected.rows.first()
        );
        assert_eq!(db.work().guards, if seed == 0 { 360 } else { 0 });
        assert_eq!(
            db.sample("listed", &mut ext)?.as_ref(),
            expected.rows.first()
        );
        assert_eq!(flat.state(), reference.state());
        assert_eq!(ext.state(), reference.state());

        let mut stream = PyRandom::new(seed);
        let mut from_domain = stream.clone();
        let mut tries = 0;
        let d = loop {
            tries += 1;
            let d = 1 + stream.below(360);
            if 360 % d == 0 {
                break d;
            }
        };
        let (value, n) = db.propose("divisor", &mut from_domain, 1000)?;
        attempts += n;
        assert_eq!(value, [d.to_string()]);
        assert_eq!(n, tries);
        assert_eq!(db.work().guards, n);
        assert_eq!(stream.state(), from_domain.state());
    }
    println!("1000 exact position draws and 1000 exact first hits over {attempts} proposals.");
    Ok(())
}
#[test]
fn paired_setup_works() -> Result<()> {
    let db = setup::resident()?;
    assert_eq!(db.members("common-divisors")?.rows.len(), 6);
    Ok(())
}
