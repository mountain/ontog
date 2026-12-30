//! Keep the native dependent draw and a flat WD1 occurrence draw separate.
//! Equality of pair frequencies in this balanced fixture cannot test RNG parity.
use ontog::{Engine, PyRandom};
use ontog_l1::Sets;
use ontog_wd1::{Numbers, Table};
use std::collections::BTreeSet;
use std::io::Result;

#[test]
fn place_identity_membership_intersection_and_projection() -> Result<()> {
    let db = Sets::load("target/deployment", "examples")?;
    let pairs = db.members("geo-pairs")?;
    assert_eq!(pairs.rows.len(), 9);
    assert_eq!(db.members("geo-derived")?, pairs);
    assert_eq!(db.occurrences("geo-derived")?, pairs);
    let ids = db.members("geo-ids")?;
    assert_eq!(ids.column("p")?, ["zhejiang", "jiangsu", "anhui"]);
    let selection = db.members("geo-selection")?;
    assert_eq!(db.members("geo-common")?, selection);
    assert_eq!(
        selection.column("c")?,
        ["zhejiang-hangzhou", "jiangsu-suzhou", "anhui-suzhou"]
    );
    for p in ids.column("p")? {
        for c in pairs.column("c")? {
            let key = [("p", p), ("c", c)];
            let valid = c.split_once('-').unwrap().0 == p;
            for name in ["geo-pairs", "geo-derived"] {
                assert_eq!(db.member(name, &key)?, valid, "{name} {p} {c}");
            }
            let suzhou = c.ends_with("-suzhou");
            assert_eq!(db.member("geo-homonyms", &key)?, valid && suzhou);
            assert_eq!(
                db.member("geo-common", &key)?,
                valid && (suzhou || c == "zhejiang-hangzhou")
            );
        }
    }
    let homonyms = db.members("geo-homonyms")?;
    assert_eq!(homonyms.column("c")?, ["jiangsu-suzhou", "anhui-suzhou"]);
    assert_eq!(db.members("geo-projected")?, ids);
    assert_eq!(
        db.occurrences("geo-projected")?.column("p")?,
        pairs.column("p")?
    );
    Ok(())
}

#[test]
fn cascade_matches_original_template_and_stream() -> Result<()> {
    let db = Sets::load("target/deployment", "examples")?;
    let engine = Engine::from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo"))?;
    let place = engine.id("place")?;
    let mut seen = BTreeSet::new();
    for seed in 0..1_000 {
        let mut reference = PyRandom::new(seed);
        let mut actual = reference.clone();
        // Use the original bilingual template, including its singleton outer draw.
        let [zh, en] = engine.draw(place, &mut reference);
        let (city, province) = en.split_once(", ").unwrap();
        let p = province.to_ascii_lowercase();
        let c = format!("{p}-{}", city.to_ascii_lowercase());
        let (keys, tries) = db.propose("place", &mut actual, 1)?;
        assert_eq!(tries, 1);
        assert_eq!(keys, [p, c], "seed {seed} {zh}");
        assert_eq!(actual.state(), reference.state(), "seed {seed}");
        seen.insert(zh);
    }
    assert_eq!(seen.len(), 9);
    assert!(seen.contains("江苏苏州") && seen.contains("安徽宿州"));
    println!("Matched 1000 original place draws and RNG states across all nine city IDs.");
    Ok(())
}

#[test]
fn spelling_occurrences_and_explicit_distinct_match_wd1_draws() -> Result<()> {
    let db = Sets::load("target/deployment", "examples")?;
    // Keep both Suzhou positions in the native demo order, independently of L1.
    let names = [
        "Hangzhou", "Ningbo", "Shaoxing", "Nanjing", "Suzhou", "Wuxi", "Hefei", "Suzhou", "Wuhu",
    ];
    let all = Table {
        keys: vec![("word".into(), "cityEn".into())],
        rows: names.map(|name| vec![name.to_owned()]).to_vec(),
    };
    let mut unique = all.clone();
    unique.rows.remove(7);
    assert_eq!(db.members("geo-spellings")?, unique);
    let given = Numbers::new();
    for (name, expected) in [("geo-spellings", &all), ("geo-distinct", &unique)] {
        assert_eq!(&db.occurrences(name)?, expected);
        let mut seen = vec![false; expected.rows.len()];
        for seed in 0..1_000 {
            let mut native = PyRandom::new(seed);
            let mut actual = native.clone();
            let run =
                db.bundle()
                    .run_rows("examples/draw.vocabulary", expected, &given, &mut native)?;
            let [(index, size)] = run.draws.as_slice() else {
                panic!("expected one WD1 draw")
            };
            assert_eq!(*size, expected.rows.len());
            seen[*index] = true;
            assert_eq!(
                db.sample(name, &mut actual)?.as_ref(),
                run.output.rows()?.rows.first(),
                "{name} seed {seed}"
            );
            assert_eq!(actual.state(), native.state(), "{name} seed {seed}");
        }
        assert!(seen.iter().all(|hit| *hit));
    }
    println!(
        "Matched 2000 WD1 spelling draws and RNG states with and without duplicate occurrences."
    );
    Ok(())
}
