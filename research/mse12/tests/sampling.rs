//! The WD1 draws stay outside the deterministic finite interpreter.
use ontog::PyRandom;
use ontog_finite::Program;
use ontog_wd1::{Bundle, Numbers, Table};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

#[test]
fn both_world_views_preserve_exact_mass_and_seeded_paths() -> Result {
    let b = Bundle::load("examples/world")?;
    let g = b.engine()?;
    let flat = g.id("world/description.vocabulary")?;
    let grouped = g.id("world/by-truth.article")?;
    let rows = &b.catalog.get("world/description.vocabulary")?.data.rows;
    let flags = b
        .catalog
        .get("world/primality.relation")?
        .data
        .column("prime")?;
    assert_eq!(rows.len(), 360);
    assert_eq!(flags.len(), rows.len());

    // Recover the reference order independently from the original facts.
    let mut bins = [Vec::new(), Vec::new()];
    for (i, row) in rows.iter().enumerate() {
        let prime = flags[i].parse::<bool>()?;
        bins[usize::from(prime)].push(i);
        let (zh, en) = (row[0].as_str(), row[1].as_str());
        for (view, mass) in [
            (flat, "1/360"),
            (grouped, if prime { "1/144" } else { "1/576" }),
        ] {
            for (z, e) in [(Some(zh), None), (None, Some(en)), (Some(zh), Some(en))] {
                let f = g.reverse(view, z, e)?;
                assert_eq!(f.count().to_string(), "1");
                assert_eq!(f.mass().to_string(), mass);
                let path = f.first().expect("unique path");
                assert!(f.has(&path));
                assert_eq!(g.render(view, &path).as_slice(), row.as_slice());
            }
        }
    }
    assert_eq!([bins[0].len(), bins[1].len()], [288, 72]);
    for (view, expected_true) in [(flat, 2020), (grouped, 4955)] {
        let mut rng = PyRandom::new(42);
        let mut control = rng.clone();
        let mut hits = 0;
        for _ in 0..10_000 {
            let (pair, path) = g.traced(view, &mut rng);
            let expected = if view == flat {
                let index = control.below(360);
                assert!(path.children.is_empty());
                assert_eq!(path.row, index);
                index
            } else {
                assert_eq!(path.row, control.below(1));
                let group = control.below(2);
                let member = control.below(bins[group].len());
                assert_eq!(path.children.len(), 1);
                assert_eq!(path.children[0].row, group);
                assert_eq!(path.children[0].children.len(), 1);
                assert_eq!(path.children[0].children[0].row, member);
                assert!(path.children[0].children[0].children.is_empty());
                bins[group][member]
            };
            assert_eq!(pair.as_slice(), rows[expected].as_slice());
            assert_eq!(pair, g.render(view, &path));
            assert_eq!(rng.state(), control.state());
            hits += usize::from(flags[expected] == "true");
        }
        assert_eq!(hits, expected_true);
    }
    Ok(())
}

#[test]
fn computed_relations_feed_the_existing_occurrence_reader() -> Result {
    let program = Program::load(".")?;
    let mut rng = PyRandom::new(42);
    let mut control = rng.clone();
    let answer = program.run("numbers", "divisors", &[("n", "360")])?;
    let factors = answer.table;
    assert_eq!(factors.column("d")?.len(), 24);
    let singleton = program.run("numbers", "divisors", &[("n", "1")])?.table;
    assert_eq!(singleton.column("d")?, ["1"]);
    let repeated = Table {
        keys: factors.keys.clone(),
        rows: [0, 1, 0].map(|j| factors.rows[j].clone()).to_vec(),
    };
    assert_eq!(repeated.column("d")?, ["1", "2", "1"]);
    let vocabulary = "logic/finite/occurrence.vocabulary";
    let given = Numbers::new();
    for table in [&factors, &repeated, &singleton] {
        let mut seen = vec![false; table.rows.len()];
        for _ in 0..1_000 {
            let k = control.below(table.rows.len());
            let r = program
                .bundle()
                .run_rows(vocabulary, table, &given, &mut rng)?;
            assert_eq!(r.draws, [(k, table.rows.len())]);
            let sample = r.output.rows()?;
            assert_eq!(sample.keys, table.keys);
            assert_eq!(sample.rows, [table.rows[k].clone()]);
            assert_eq!(rng.state(), control.state());
            seen[k] = true;
        }
        assert!(seen.into_iter().all(|hit| hit));
    }
    // Taking an empty relation as a lottery is an error before any draw.
    let empty = Table {
        keys: factors.keys,
        rows: Vec::new(),
    };
    assert!(program
        .bundle()
        .run_rows(vocabulary, &empty, &given, &mut rng)
        .is_err());
    assert_eq!(rng.state(), control.state());
    Ok(())
}
