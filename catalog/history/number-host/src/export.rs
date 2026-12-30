//! Materialize one finite domain, then reopen it with the stock WD1 reader.
use crate::world::{table, truth, Result, World};
use ontog::bound::Bound;
use ontog::PyRandom;
use ontog_wd1::Bundle;
use serde_json::{json, Value};
use std::{fmt::Write, fs, path::Path};

pub fn opposite(b: &Bundle, s: &str) -> Result<String> {
    let g = b.engine()?;
    let id = g.id(b.catalog.resolve("math/integer", "opposite")?)?;
    let f = g.reverse(id, Some(s), None)?;
    if f.count().to_string() != "1" {
        return Err("not a canonical signed numeral in this domain".into());
    }
    Ok(g.render(id, &f.first().unwrap())[1].clone())
}

pub fn export(w: &mut World, top: i64, root: &Path) -> Result<Value> {
    w.ensure(top)?;
    if root.exists() {
        return Err("use a new output directory".into());
    }
    let mut div = String::from("{integer:n}｜{integer:d}｜{bool:divides}\n");
    let mut pri = String::from("{integer:n}｜{bool:prime}\n");
    let mut fac = String::from("{integer:n}｜{integer:d}｜{integer:q}\n");
    let mut stories = String::from("{word:zh}｜{word:en}\n");
    let mut signed = String::from("{integer:value}｜{integer:opposite}\n");
    let article = table(&w.bundle, "lesson", "description")?;
    let format = Bound::new(article.one(&[], "zh")?, article.one(&[], "en")?)?;
    let mut true_count = 0;
    let mut partitions = [
        String::from("{word:zh}｜{word:en}\n"),
        String::from("{word:zh}｜{word:en}\n"),
    ];
    let mut positive = 0;
    let mut evaluations = 0;
    for k in -top..=top {
        let opp = opposite(&w.bundle, &k.to_string())?;
        writeln!(signed, "\n{k}\n{opp}")?;
    }
    for n in 1..=top {
        let r = w.describe(n, |d, q| {
            evaluations += 1;
            writeln!(div, "\n{n}\n{d}\n{}", truth(q.is_some())).unwrap();
            if let Some(q) = q {
                positive += 1;
                writeln!(fac, "\n{n}\n{d}\n{q}").unwrap();
            }
        })?;
        let prime = r.category == "prime";
        if prime != w.alternative(n)? {
            return Err(format!("definitions disagree at {n}").into());
        }
        true_count += usize::from(prime);
        writeln!(partitions[usize::from(prime)], "\n{n}\n{n}")?;
        let v = truth(prime);
        writeln!(pri, "\n{n}\n{v}")?;
        let dict = table(&w.bundle, "logic/bool", "bool")?;
        let pair = format.expand::<Box<dyn std::error::Error>>(|t, k| match (t, k) {
            ("integer", "n") => Ok([n.to_string(), n.to_string()]),
            ("bool", "prime") => Ok([
                dict.one(&[("id", v)], "zh")?.into(),
                dict.one(&[("id", v)], "en")?.into(),
            ]),
            _ => Err("unexpected description slot".into()),
        })?;
        writeln!(stories, "\n{}\n{}", pair[0], pair[1])?;
    }
    let out = root.join("data");
    fs::create_dir_all(&out)?;
    fs::write(
        root.join("mounts.schemeta"),
        "{namespace:space}｜{directory:root}\n\nworld\ndata\n",
    )?;
    for (file, text) in [
        ("divisibility.relation", div),
        ("primality.relation", pri),
        ("factors.relation", fac),
        ("description.vocabulary", stories),
        ("opposites.relation", signed),
    ] {
        fs::write(out.join(file), text)?
    }
    // A second view on exactly the same facts. No empty branch is sampled.
    let dict = table(&w.bundle, "logic/bool", "bool")?;
    let mut keys = String::from("{word:zh}｜{word:en}\n");
    for (i, rows) in partitions.iter().enumerate() {
        if !rows.contains("\n\n") {
            continue;
        }
        let key = truth(i == 1);
        writeln!(
            keys,
            "\n{}\n{}",
            dict.one(&[("id", key)], "zh")?,
            dict.one(&[("id", key)], "en")?
        )?;
        fs::write(out.join(format!("{key}-integer.vocabulary")), rows)?;
    }
    fs::write(out.join("bool.vocabulary"), keys)?;
    let grouped = table(&w.bundle, "lesson", "by-truth")?;
    fs::write(
        out.join("by-truth.article"),
        format!(
            "{{template:zh}}｜{{template:en}}\n\n{}\n{}\n",
            grouped.one(&[], "zh")?,
            grouped.one(&[], "en")?
        ),
    )?;
    let pins = ontog_wd1::inspect_digests(root)?;
    fs::write(root.join("libraries.schemeta"),format!("{{namespace:space}}｜{{library:origin}}｜{{revision:revision}}｜{{digest:digest}}\n\nworld\nurn:ontog:demo:number-world\n1-to-{top}\n{}\n",pins["world"]))?;
    let roundtrip = check(root, top)?;
    Ok(
        json!({"bound":top,"signed":2*top+1,"divisibility":evaluations,"witnesses":positive,"primes":true_count,"two_definitions_agree":top,"readback":roundtrip}),
    )
}

fn check(root: &Path, top: i64) -> Result<Value> {
    let b = Bundle::load(root)?;
    let g = b.engine()?;
    let id = g.id(b.catalog.resolve("world", "description")?)?;
    let p = table(&b, "world", "primality")?;
    let stories = table(&b, "world", "description")?;
    let div = table(&b, "world", "divisibility")?;
    let factors = table(&b, "world", "factors")?;
    let opposite = table(&b, "world", "opposites")?;
    if p.rows.len() != top as usize
        || stories.rows.len() != p.rows.len()
        || opposite.rows.len() != 2 * p.rows.len() + 1
    {
        return Err("wrong domain on reload".into());
    }
    let mass = if top == 1 {
        "1".to_string()
    } else {
        format!("1/{top}")
    };
    let grouped = g.id(b.catalog.resolve("world", "by-truth")?)?;
    let keys = table(&b, "world", "bool")?.column("en")?;
    let partitions: Vec<_> = keys
        .iter()
        .map(|k| {
            p.rows
                .iter()
                .enumerate()
                .filter_map(|(i, row)| (row[1] == *k).then_some(i))
                .collect::<Vec<usize>>()
        })
        .collect();
    let mut weights = std::collections::BTreeMap::new();
    for (index, [zh, en]) in stories.rows.iter().map(|r| [&r[0], &r[1]]).enumerate() {
        let group = keys
            .iter()
            .position(|k| p.rows[index][1] == *k)
            .ok_or("unknown boolean")?;
        let denominator = keys.len() * partitions[group].len();
        let grouped_mass = if denominator == 1 {
            "1".to_string()
        } else {
            format!("1/{denominator}")
        };
        weights.insert(keys[group], grouped_mass.clone());
        for (z, e) in [
            (Some(zh.as_str()), None),
            (None, Some(en.as_str())),
            (Some(zh.as_str()), Some(en.as_str())),
        ] {
            let by = g.reverse(grouped, z, e)?;
            if by.count().to_string() != "1" || by.mass().to_string() != grouped_mass {
                return Err("conditional mass mismatch".into());
            }
            let f = g.reverse(id, z, e)?;
            if f.count().to_string() != "1" || f.mass().to_string() != mass {
                return Err("description not unique or wrong probability".into());
            }
        }
    }
    let mut rng = PyRandom::new(42);
    let mut control = rng.clone();
    let mut uniform_hits = 0;
    let mut balanced_hits = 0;
    for _ in 0..10000 {
        let (pair, t) = g.traced(id, &mut rng);
        uniform_hits += usize::from(p.rows[t.row][1] == "true");
        if t.row != control.below(top as usize)
            || !t.children.is_empty()
            || g.render(id, &t) != pair
        {
            return Err("trace mismatch".into());
        }
    }
    if rng.state() != control.state() {
        return Err("extra random choices".into());
    }
    let mut rng = PyRandom::new(42);
    let mut control = rng.clone();
    for _ in 0..10000 {
        let (pair, t) = g.traced(grouped, &mut rng);
        control.below(1);
        let group = control.below(keys.len());
        let row = partitions[group][control.below(partitions[group].len())];
        balanced_hits += usize::from(p.rows[row][1] == "true");
        if pair.as_slice() != stories.rows[row] || g.render(grouped, &t) != pair {
            return Err("conditional path mismatch".into());
        }
    }
    if rng.state() != control.state() {
        return Err("conditional RNG mismatch".into());
    }
    let key = top.to_string();
    let ds = div.select(&[("n", &key), ("divides", "true")], "d")?;
    if ds != factors.select(&[("n", &key)], "d")? {
        return Err("witness projection mismatch".into());
    }
    Ok(
        json!({"exact_reverse_per_view":3*top,"draws_per_view":10000,"seed":42,"number_first":{"true":uniform_hits,"per_record":mass},"truth_first":{"true":balanced_hits,"per_record":weights},"last_divisors":ds,"prime_rows":p.select(&[("prime","true")],"n")?.len()}),
    )
}
