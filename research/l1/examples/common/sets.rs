//! Both binaries run the same instrumented calls, never clocks in the allocator probe.
use super::measure;
use ontog::PyRandom;
use ontog_l1::Sets;
use serde_json::{json, Map, Value};
use std::{hint::black_box, io::Result};

fn rss() -> Result<usize> {
    Ok(std::fs::read_to_string("/proc/self/status")?
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap())
}

pub fn run() -> Result<()> {
    let n: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let (db, load) = measure(|| Sets::load("target/deployment", "examples"))?;
    let after = rss()?;
    let (value, first) = measure(|| db.member("divisors", &[("d", "360")]))?;
    assert!(value);
    println!(
        "{}",
        json!({"load":load,"first":first,"loaded_kib":after,"first_kib":rss()?})
    );
    if n == 0 {
        return Ok(());
    }
    let groups: [(&str, &str, &[(&str, &str)], &str, usize, &str, usize); 3] = [
        (
            "listed",
            "divisors",
            &[("d", "360")],
            "common-divisors",
            6,
            "divisors",
            24,
        ),
        (
            "geo-pairs",
            "geo-derived",
            &[("p", "anhui"), ("c", "anhui-suzhou")],
            "geo-common",
            3,
            "geo-projected",
            3,
        ),
        (
            "ward-truth",
            "ward-answers",
            &[("scene", "night-cover"), ("answer", "Xiao Zhang")],
            "ward-common",
            6,
            "ward-people",
            2,
        ),
    ];
    for i in 0..=n {
        let mut row = Map::new();
        row.insert("i".into(), json!(i));
        for (ext, derived, key, intersection, count, projection, projected) in groups {
            let ordered = if i % 2 == 0 {
                [ext, derived]
            } else {
                [derived, ext]
            };
            for name in ordered {
                let (v, m) = measure(|| db.member(black_box(name), black_box(key)))?;
                assert!(v);
                row.insert(format!("{name}.member"), json!(m));
                let (v, m) = measure(|| db.occurrences(black_box(name)))?;
                assert!(!black_box(v).rows.is_empty());
                row.insert(format!("{name}.all"), json!(m));
            }
            let (v, m) = measure(|| db.members(black_box(intersection)))?;
            assert_eq!(v.rows.len(), count);
            row.insert(format!("{intersection}.set"), json!(m));
            let (v, m) = measure(|| db.members(black_box(projection)))?;
            assert_eq!(v.rows.len(), projected);
            row.insert(format!("{projection}.set"), json!(m));
            db.forget_samples();
            let mut a = PyRandom::new(i as u64);
            let mut b = a.clone();
            let mut c = a.clone();
            let (x, m) = measure(|| db.sample(ext, &mut a))?;
            row.insert(format!("{ext}.draw"), json!(m));
            let (y, m) = measure(|| db.sample(derived, &mut b))?;
            row.insert(format!("{derived}.cold"), json!(m));
            let (z, m) = measure(|| db.sample(derived, &mut c))?;
            row.insert(format!("{derived}.hot"), json!(m));
            assert_eq!(x, y);
            assert_eq!(x, z);
            assert_eq!(a.state(), b.state());
            assert_eq!(a.state(), c.state());
        }
        let mut p = PyRandom::new(i as u64);
        let ((v, tries), m) = measure(|| db.propose("divisor", &mut p, 2000))?;
        assert_eq!(360 % v[0].parse::<usize>().unwrap(), 0);
        row.insert("tries".into(), json!(tries));
        row.insert("divisor.propose".into(), json!(m));
        let ((v, t), m) = measure(|| db.propose("place", &mut p, 1))?;
        assert_eq!(t, 1);
        assert!(db.member("geo-pairs", &[("p", &v[0]), ("c", &v[1])])?);
        row.insert("place.propose".into(), json!(m));
        println!("{}", Value::Object(row));
    }
    Ok(())
}
