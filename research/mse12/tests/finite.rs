use ontog_finite::{encode, Program};
use ontog_wd1::Table;
type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn all_divisors_and_trials() -> Test {
    let p = Program::load(".")?;
    let args = [("n", "360")];
    let answer = p.run("numbers", "divisors", &args)?;
    assert_eq!(answer.stats.laws["math/positive/divides.law"], 360);
    assert_eq!(
        answer.table.column("d")?,
        "1 2 3 4 5 6 8 9 10 12 15 18 20 24 30 36 40 45 60 72 90 120 180 360"
            .split_whitespace()
            .collect::<Vec<_>>()
    );
    for (name, expected) in [
        ("divisor-count", "24"),
        ("largest-divisor", "360"),
        ("has-divisor", "true"),
    ] {
        let out = p.run("numbers", name, &args)?;
        assert_eq!(out.table.rows, vec![vec![expected]]);
        assert_eq!(out.table, p.reduce("numbers", name, &answer.table)?.table);
        if name == "has-divisor" {
            assert_eq!(out.stats.laws["math/positive/divides.law"], 1);
        }
    }
    Ok(())
}
#[test]
fn maximum_is_an_ordinary_input_even_after_reload() -> Test {
    let p = Program::load(".")?;
    let args = [("limit", "100")];
    let largest = p.run("numbers", "largest-prime", &args)?;
    assert_eq!(largest.stats.laws["math/positive/divides.law"], 5050);
    assert_eq!(largest.stats.visits["numbers/primes.collect"], 25);
    let data = encode(&largest.table)?;
    assert_eq!(data, "{integer:n}\n\n97\n");
    let table = Table::parse("saved.relation", &data)?;
    let divs = p.apply("numbers", "divisors", &table)?.table;
    assert_eq!(divs.column("d")?, ["1", "97"]);
    assert_eq!(p.run("numbers", "divisors-of-largest", &args)?.table, divs);
    let count = p.reduce("numbers", "divisor-count", &divs)?.table;
    assert_eq!(count.column("total")?, ["2"]);
    assert_eq!(p.run("numbers", "count-after-maximum", &args)?.table, count);
    assert_eq!(
        p.apply("numbers", "is-prime", &table)?
            .table
            .column("prime")?,
        ["true"]
    );
    assert_eq!(
        p.run("numbers", "with-three-divisors", &args)?
            .table
            .column("n")?,
        ["4", "9", "25", "49"]
    );
    assert_eq!(
        p.run("numbers", "largest-of-three", &args)?
            .table
            .column("n")?,
        ["49"]
    );
    // Extra columns are neither parameters nor filters. Occurrences stay distinct.
    let input = Table::parse(
        "extra.relation",
        "{integer:n}｜{integer:q}\n\n6\n500\n\n6\n23",
    )?;
    assert_eq!(
        p.apply("numbers", "divisors", &input)?.table.column("d")?,
        ["1", "2", "3", "6", "1", "2", "3", "6"]
    );
    Ok(())
}
#[test]
fn short_circuit_stays_local_to_one_consumer() -> Test {
    let p = Program::load(".")?;
    let q = p.run("numbers", "nearest-prime", &[("limit", "100")])?;
    assert_eq!(q.table.column("n")?, ["97"]);
    assert_eq!(q.stats.visits["numbers/descending.interval"], 4);
    assert_eq!(q.stats.laws["math/positive/nontrivial.law"], 104);
    assert_eq!(q.stats.stops["numbers/has-factor.exists"], 3);
    assert_eq!(q.stats.stops["numbers/nearest-prime.first"], 1);
    // Check *all* descending survivors even after many inner early stops.
    let limit = [("limit", "360")];
    let a = p.run("numbers", "primes", &limit)?.table;
    let mut b = p.run("numbers", "primes-down", &limit)?.table;
    b.rows.reverse();
    assert_eq!(a, b);
    assert_eq!(b.rows.len(), 72);
    for (limit, expected) in [
        ("2", "2"),
        ("3", "3"),
        ("4", "3"),
        ("49", "47"),
        ("97", "97"),
        ("100", "97"),
    ] {
        for q in [
            "largest-prime",
            "nearest-prime",
            "largest-by-absence",
            "nearest-by-count",
        ] {
            assert_eq!(
                p.run("numbers", q, &[("limit", limit)])?
                    .table
                    .column("n")?,
                [expected]
            );
        }
    }
    Ok(())
}
#[test]
fn zero_false_and_no_row_have_different_meanings() -> Test {
    let p = Program::load(".")?;
    for bound in ["1", "0", "-7"] {
        let a = [("limit", bound)];
        for name in ["nearest-prime", "largest-prime"] {
            let empty = p.run("numbers", name, &a)?.table;
            assert_eq!(encode(&empty)?, "{integer:n}\n");
            assert!(p
                .apply("numbers", "divisors", &empty)?
                .table
                .rows
                .is_empty());
        }
        assert_eq!(
            p.run("numbers", "prime-count", &a)?
                .table
                .column("amount")?,
            ["0"]
        );
        assert_eq!(
            p.run("numbers", "has-prime", &a)?.table.column("present")?,
            ["false"]
        );
    }
    let a = [("limit", "1")];
    assert_eq!(
        p.run("numbers", "flags", &a)?.table.column("prime")?,
        ["false"]
    );
    assert_eq!(
        p.run("numbers", "has-statement", &a)?
            .table
            .column("present")?,
        ["true"]
    );
    assert_eq!(
        p.run("numbers", "has-statement", &[("limit", "0")])?
            .table
            .column("present")?,
        ["false"]
    );
    Ok(())
}
#[test]
fn numeric_maximum_on_unordered_bag_and_typed_empty() -> Test {
    let p = Program::load(".")?;
    let t = Table::parse("data.relation", "{integer:d}\n\n3\n\n10\n\n10\n\n2\n")?;
    assert_eq!(
        p.reduce("numbers", "largest-divisor", &t)?
            .table
            .column("value")?,
        ["10"]
    );
    assert_eq!(
        p.reduce("numbers", "divisor-count", &t)?
            .table
            .column("total")?,
        ["4"]
    );
    let no = Table::parse("empty.relation", "{integer:d}\n")?;
    assert_eq!(
        encode(&p.reduce("numbers", "largest-divisor", &no)?.table)?,
        "{integer:value}\n"
    );
    for s in [
        "{bool:d}\n\ntrue",
        "{integer:d}\n\n0",
        "{integer:d}\n\n1000001",
        "{integer:d}\n\n-1",
        "{integer:d}\n\n03",
        "{integer:x}",
    ] {
        assert!(p
            .reduce(
                "numbers",
                "largest-divisor",
                &Table::parse("bad.relation", s)?
            )
            .is_err());
    }
    let hash = Table {
        keys: vec![("word".into(), "label".into())],
        rows: ["# hi", "  # abc", r"\#", "{city:c}｜x"]
            .map(|s| vec![s.to_owned()])
            .to_vec(),
    };
    assert_eq!(Table::parse("hash.relation", &encode(&hash)?)?, hash);
    Ok(())
}
#[test]
fn incomplete_search_never_looks_like_absence() -> Test {
    let mut p = Program::load(".")?;
    for n in ["0", "-1", "01", "+1", "1000001"] {
        assert!(p.run("numbers", "divisors", &[("n", n)]).is_err());
    }
    assert!(p
        .run("numbers", "largest-prime", &[("limit", "0100")])
        .is_err());
    assert!(p
        .run("numbers", "divisors", &[("n", "4"), ("q", "1")])
        .is_err());
    assert!(p.run("numbers", "divisors", &[("q", "4")]).is_err());
    assert!(p
        .run("numbers", "divisors", &[("n", "4"), ("n", "1")])
        .is_err());
    assert!(p
        .apply(
            "numbers",
            "divisors",
            &Table::parse("empty.relation", "{integer:d}")?
        )
        .is_err());
    p.budget = 20;
    assert_eq!(
        p.run("numbers", "has-divisor", &[("n", "360")])?
            .table
            .column("found")?,
        ["true"]
    );
    for (q, k, n) in [
        ("divisors", "n", "360"),
        ("has-factor", "n", "97"),
        ("nearest-prime", "limit", "97"),
        ("prime-count", "limit", "100"),
    ] {
        let e = p.run("numbers", q, &[(k, n)]).unwrap_err();
        assert!(e.to_string().contains("budget exhausted"));
    }
    Ok(())
}
