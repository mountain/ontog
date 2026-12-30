use ontog::PyRandom;
use ontog_finite::Program;
type Test = Result<(), Box<dyn std::error::Error>>;
#[test]
fn ordinary_boolean_facts() -> Test {
    let p = Program::load(".")?;
    let get = |name: &str| {
        p.bundle()
            .catalog
            .get(&format!("logic/bool/{name}.relation"))
            .map(|x| &x.data)
    };
    for x in [true, false] {
        let a = x.to_string();
        assert_eq!(get("not")?.one(&[("x", &a)], "out")?, (!x).to_string());
        for y in [true, false] {
            let b = y.to_string();
            for (op, truth) in [("and", x && y), ("or", x || y)] {
                assert_eq!(
                    get(op)?.one(&[("x", &a), ("y", &b)], "out")?,
                    truth.to_string()
                );
            }
        }
    }
    Ok(())
}
#[test]
fn canonical_integers_and_exact_opposites() -> Test {
    let w = Program::load(".")?;
    let g = w.bundle().engine()?;
    let integer = g.id("math/integer/integer.vocabulary")?;
    let opposite = g.id("math/integer/opposite.vocabulary")?;
    for i in -9999i64..=9999 {
        let a = i.to_string();
        let b = (-i).to_string();
        let f = g.reverse(integer, Some(&a), Some(&a))?;
        assert_eq!(f.count().to_string(), "1", "{a}");
        let mass = match i.abs() {
            0 => "1/3",
            1..=9 => "1/108",
            10..=99 => "1/1080",
            100..=999 => "1/10800",
            _ => "1/108000",
        };
        assert_eq!(f.mass().to_string(), mass, "{a}");
        let out = g.reverse(opposite, Some(&a), None)?;
        let back = g.reverse(opposite, None, Some(&b))?;
        assert_eq!(out.count().to_string(), "1", "{a}");
        assert_eq!(back.count().to_string(), "1", "{b}");
        let path = out.first().unwrap();
        assert!(back.has(&path));
        assert_eq!(g.render(opposite, &path), [a, b]);
    }
    for s in [
        "", "-", "-0", "00", "002", "+1", "-01", "0001", "-0001", "+1000", "10000", "-10000", " 3",
        "3 ", "2.0", "1e2",
    ] {
        for id in [integer, opposite] {
            assert!(g.reverse(id, Some(s), None)?.is_empty(), "{s}");
            assert!(g.reverse(id, None, Some(s))?.is_empty(), "{s}");
        }
    }
    Ok(())
}

#[test]
fn layered_choice_mass_and_trace() -> Test {
    let w = Program::load(".")?;
    let g = w.bundle().engine()?;
    let id = g.id("math/integer/integer.vocabulary")?;
    let mut rng = PyRandom::new(42);
    let mut control = rng.clone();
    for _ in 0..1000 {
        let branch = control.below(3);
        let expected = if branch == 0 {
            // The zero vocabulary still consumes a draw for its single row.
            control.below(1);
            0
        } else {
            let places = 1 + control.below(4);
            let mut value = 1 + control.below(9) as i64;
            for _ in 1..places {
                value = 10 * value + control.below(10) as i64;
            }
            if branch == 1 {
                value
            } else {
                -value
            }
        }
        .to_string();
        let (v, t) = g.traced(id, &mut rng);
        assert_eq!(v, [expected.clone(), expected]);
        assert_eq!(t.row, branch);
        assert_eq!(rng.state(), control.state());
        assert_eq!(g.render(id, &t), v);
        assert!(g.reverse(id, Some(&v[0]), Some(&v[1]))?.has(&t));
    }
    Ok(())
}
