//! Load the expanded sources with the actual WD1 reader. Only the geometry
//! and rule compilers need projections to ordered pairs. Projection consumes no draws.
use ontog::{bound::Bound, Engine, PyRandom};
use ontog_wd1::{Bundle, Table};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn table<'a>(b: &'a Bundle, space: &str, local: &str) -> Result<&'a Table> {
    Ok(&b.catalog.get(b.catalog.resolve(space, local)?)?.data)
}
fn pairs(t: &Table, a: &str, b: &str) -> Result<Vec<String>> {
    Ok(t.column(a)?
        .into_iter()
        .zip(t.column(b)?)
        .map(|(x, y)| format!("{x}\n{y}"))
        .collect())
}
fn write(root: &Path, name: &str, rows: Vec<String>) -> Result<()> {
    let file = root.join(format!("{name}.txt"));
    fs::create_dir_all(file.parent().unwrap())?;
    fs::write(file, rows.join("\n\n") + "\n")?;
    Ok(())
}
fn vocabularies(b: &Bundle, space: &str, out: &Path) -> Result<()> {
    let mut sources = BTreeSet::new();
    if space != "next" {
        // compile_rules uses this exact dispatch and recognizes authoring
        // tables by suffix. Reject incompatible profiles before invoking it.
        let d = pairs(table(b, space, "dispatch")?, "before", "after")?;
        let expected = "{relation:r}｜{{r}-rule:t}";
        if d != [format!("{expected}\n{expected}")] {
            return Err("unsupported queue dispatch".into());
        }
        sources.extend(table(b, space, "sources")?.column("source")?);
    }
    for row in b.catalog.bindings().rows {
        let (owner, name, id) = (&row[0], &row[1], &row[2]);
        if owner != space || name.contains('.') {
            continue;
        }
        let def = b.catalog.get(id)?;
        if def.kind != "vocabulary" {
            continue;
        }
        if (name.ends_with("-facts") || name.ends_with("-patterns"))
            && !sources.remove(name.as_str())
        {
            continue;
        }
        write(out, name, pairs(&def.data, "zh", "en")?)?;
    }
    if !sources.is_empty() {
        return Err(format!("missing sources {sources:?}").into());
    }
    Ok(())
}
fn numbers(t: &Table, roles: &[String]) -> Result<Vec<String>> {
    if t.keys.len() != roles.len() {
        return Err("wrong number of sample columns".into());
    }
    let cols = roles
        .iter()
        .map(|x| t.column(x))
        .collect::<std::io::Result<Vec<_>>>()?;
    Ok((0..t.rows.len())
        .map(|j| {
            let text = cols.iter().map(|col| col[j]).collect::<Vec<_>>().join(" ");
            format!("{text}\n{text}")
        })
        .collect())
}
fn geometry(b: &Bundle, root: &Path) -> Result<()> {
    // The repository geometry runner has a fixed input domain.
    if pairs(table(b, "math", "n")?, "zh", "en")?
        != (1..=99).map(|n| format!("{n}\n{n}")).collect::<Vec<_>>()
    {
        return Err("ontog-geo requires input numbers 1..99".into());
    }
    for (id, def) in &b.catalog.files {
        let name = id.rsplit('/').next().unwrap().split('.').next().unwrap();
        if def.kind == "predicate" {
            let col = if def.space == "drawing" {
                "operation"
            } else {
                "math"
            };
            write(&root.join("dictionary"), name, pairs(&def.data, "zh", col)?)?;
        }
    }
    write(
        root,
        "paper",
        pairs(table(b, "drawing", "paper")?, "zh", "svg")?,
    )?;
    for (id, def) in &b.catalog.files {
        if !id.ends_with("/question.article") {
            continue;
        }
        let family = def
            .space
            .strip_prefix("geometry/")
            .ok_or("unknown family")?;
        let out = root.join("templates").join(family);
        let get = |name: &str| table(b, &def.space, name);
        let has = |name: &str| b.catalog.resolve(&def.space, name).is_ok();
        for (file, local, a, c) in [
            ("q", "question", "zh", "en"),
            ("read", "diagram-question", "zh", "en"),
            ("title", "title", "zh", "en"),
            ("steps", "solution", "zh", "en"),
            ("law", "conditions", "zh", "math"),
            ("target", "target", "math", "math"),
        ] {
            write(&out, file, pairs(get(local)?, a, c)?)?;
        }
        let mut points = pairs(get("points")?, "zh", "operation")?;
        // WD1 separates the angle law from the construction. The older
        // compiler reads that law just before the first use of its output.
        if has("orientation") {
            let at = points
                .iter()
                .position(|s| s.contains("{n:other}"))
                .ok_or("unused orientation")?;
            points.splice(at..at, pairs(get("orientation")?, "zh", "math")?);
        }
        write(&out, "construction", points)?;
        let q = get("question")?;
        let mut roles = Bound::new(q.one(&[], "zh")?, q.one(&[], "en")?)?
            .keys
            .into_iter()
            .map(|(_, k)| k)
            .collect::<Vec<_>>();
        write(&out, "samples", numbers(get("samples")?, &roles)?)?;
        for (file, local, role) in [
            ("order", "order", "rank"),
            ("defaults/angle", "angle", "angle"),
        ] {
            if has(local) {
                write(&out, file, numbers(get(local)?, &[role.into()])?)?;
            }
        }
        if has("alternate") {
            roles.push("angle".into());
            write(
                &out,
                "alternates/angle",
                numbers(get("alternate")?, &roles)?,
            )?;
        }
        let layers = get("layers")?;
        let mut groups = BTreeMap::<String, Vec<String>>::new();
        for ((order, stage), row) in layers
            .column("order")?
            .into_iter()
            .zip(layers.column("stage")?)
            .zip(pairs(layers, "zh", "svg")?)
        {
            let (order, stage) = (order.parse::<usize>()?, stage.parse::<usize>()?);
            groups
                .entry(format!("figure/{order:02}-{stage}"))
                .or_default()
                .push(row);
        }
        for (file, rows) in groups {
            write(&out, &file, rows)?;
        }
    }
    Ok(())
}

fn compare(
    bundle: &Bundle,
    repo: &Path,
    space: Option<&str>,
    entries: &[(&str, &str)],
) -> Result<()> {
    let old = Engine::from_dir(repo)?;
    let new = bundle.engine()?;
    let mut count = 0;
    for (id, def) in &bundle.catalog.files {
        if def.kind == "schemeta" || space.is_some_and(|s| s != def.space) {
            continue;
        }
        let name = id.rsplit('/').next().unwrap().split('.').next().unwrap();
        let (a, b) = (old.id(name)?, new.id(id)?);
        let n = old.snapshot.tables[a].n;
        assert_eq!(n, new.snapshot.tables[b].n, "{id}");
        for i in 0..n {
            assert_eq!(
                old.snapshot.row(a, i),
                new.snapshot.row(b, i),
                "{id} row {i}"
            );
        }
        count += 1;
    }
    assert_eq!(count, old.snapshot.tables.len(), "unmigrated tables");
    for &(space, name) in entries {
        let (a, b) = (old.id(name)?, new.id(bundle.catalog.resolve(space, name)?)?);
        for seed in 0..256 {
            let (mut r, mut s) = (PyRandom::new(seed), PyRandom::new(seed));
            let (pair, p) = old.traced(a, &mut r);
            let (rendered, q) = new.traced(b, &mut s);
            assert_eq!(pair, rendered, "{name} seed {seed}");
            assert_eq!(r.state(), s.state(), "{name} seed {seed}");
            let path = |engine: &Engine, id, t: &ontog::Trace| {
                engine
                    .explain(id, t)
                    .into_iter()
                    .map(|v| {
                        let name = v
                            .table
                            .rsplit('/')
                            .next()
                            .unwrap()
                            .split('.')
                            .next()
                            .unwrap();
                        (v.depth, name.to_owned(), v.row)
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(path(&old, a, &p), path(new, b, &q), "{name} seed {seed}");
            if seed < 8 {
                let (z, e) = (Some(pair[0].as_str()), Some(pair[1].as_str()));
                for (zh, en) in [(z, None), (None, e), (z, e)] {
                    let (f, g) = (old.reverse(a, zh, en)?, new.reverse(b, zh, en)?);
                    assert!(f.has(&p) && g.has(&q), "{name} seed {seed}");
                    assert_eq!(f.count(), g.count(), "{name} seed {seed}");
                    assert_eq!(f.mass(), g.mass(), "{name} seed {seed}");
                }
            }
        }
    }
    println!(
        "{} tables, {} seeded draws, {} reverse checks ({})",
        count,
        entries.len() * 256,
        entries.len() * 24,
        repo.display()
    );
    Ok(())
}
fn main() -> Result<()> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    if !(2..=3).contains(&args.len()) {
        return Err("bridge WD1_ROOT NEW_OUTPUT_DIR [REFERENCE_REPO]".into());
    }
    let (src, out) = (Path::new(&args[0]), Path::new(&args[1]));
    fs::create_dir(out)?;
    let text = Bundle::load(src.join("text"))?;
    let examples = Bundle::load(src.join("examples"))?;
    let programs = Bundle::load(src.join("programs"))?;
    geometry(&Bundle::load(src.join("geometry"))?, &out.join("geometry"))?;
    for space in ["arithmetic", "turing"] {
        vocabularies(&programs, space, &out.join(space))?;
    }
    vocabularies(&examples, "next", &out.join("next"))?;
    if let Some(repo) = args.get(2).map(Path::new) {
        compare(
            &text,
            &repo.join("demo"),
            None,
            &[
                ("geo/cn", "place"),
                ("cv", "resume"),
                ("cv", "resume-short"),
                ("weather", "weather"),
                ("weather", "weather-short"),
                ("outlook", "weather-national"),
                ("outlook", "summer-outlook"),
                ("outlook", "winter-outlook"),
            ],
        )?;
        compare(
            &examples,
            &repo.join("examples/address"),
            Some("address"),
            &[
                ("address", "address"),
                ("address", "located"),
                ("address", "district-only"),
            ],
        )?;
        compare(
            &examples,
            &repo.join("examples/next"),
            Some("next"),
            &[("next", "dispatch")],
        )?;
    }
    Ok(())
}
