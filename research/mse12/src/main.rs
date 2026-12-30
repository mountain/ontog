use ontog::PyRandom;
use ontog_finite::{encode, Answer, Program};
use ontog_wd1::{Numbers, Table};
use std::{env, error::Error, fs};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn ask(p: &Program, lang: &str, text: &str) -> Result<Answer> {
    let (zh, en) = match lang {
        "zh" => (Some(text), None),
        "en" => (None, Some(text)),
        _ => return Err("expected zh or en".into()),
    };
    let g = p.bundle().engine()?;
    let c = &p.bundle().catalog;
    let spec = &c.get(c.resolve("lesson", "requests")?)?.data;
    let mut matched = None;
    for form in spec.column("question")? {
        let id = g.id(c.resolve("lesson", form)?)?;
        let forest = g.reverse(id, zh, en)?;
        let Some(path) = forest.first() else { continue };
        if forest.count().to_string() != "1" || matched.is_some() {
            return Err("ambiguous question".into());
        }
        matched = Some((
            spec.one(&[("question", form)], "target")?,
            g.bindings(id, &path),
        ));
    }
    let (target, args) = matched.ok_or("no exact question template matched")?;
    let mut bindings = vec![];
    for (key, value) in &args {
        let (_, role) = key.rsplit_once(':').ok_or("invalid binding")?;
        bindings.push((role, value[1].as_str()));
    }
    if let Ok(id) = c.resolve("lesson", "defaults") {
        let defaults = &c.get(id)?.data;
        for k in defaults.select(&[("target", target)], "role")? {
            let value = defaults.one(&[("target", target), ("role", k)], "value")?;
            if !bindings.iter().any(|(role, _)| *role == k) {
                bindings.push((k, value));
            }
        }
    }
    Ok(p.run("numbers", target, &bindings)?)
}
fn start<'p>(p: &'p Program, name: &str, params: &[String]) -> Result<ontog_finite::Session<'p>> {
    let bindings = params
        .iter()
        .map(|s| s.split_once('=').ok_or("expected role=value"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(p.start("numbers", name, &bindings)?)
}

fn sample(p: &Program, mut answer: Answer, seed: &str) -> Result<Answer> {
    let mut rng = PyRandom::new(seed.parse()?);
    let pick = p.bundle().run_rows(
        "logic/finite/occurrence.vocabulary",
        &answer.table,
        &Numbers::new(),
        &mut rng,
    )?;
    answer.table = pick.output.rows()?;
    Ok(answer)
}
fn main() -> Result<()> {
    let p = Program::load(".")?;
    let args: Vec<_> = env::args().skip(1).collect();
    let a = match args.as_slice() {
        [op, lang, text] if op == "ask" => ask(&p, lang, text)?,
        [op, name, path] if op == "apply" || op == "reduce" => {
            let table = Table::parse("input.relation", &fs::read_to_string(path)?)?;
            if op == "apply" {
                p.apply("numbers", name, &table)?
            } else {
                p.reduce("numbers", name, &table)?
            }
        }
        [op, name, rest @ ..] if op == "run" => start(&p, name, rest)?.finish()?,
        [op, name, seed, rest @ ..] if op == "sample" => {
            sample(&p, start(&p, name, rest)?.finish()?, seed)?
        }
        [op, dir, steps, name, rest @ ..] if op == "pause" => {
            let mut q = start(&p, name, rest)?;
            q.advance(steps.parse()?)?;
            q.save(dir)?;
            return Ok(());
        }
        [op, dir, dest, steps] if op == "advance" => {
            let mut q = p.restore(dir)?;
            q.advance(steps.parse()?)?;
            q.save(dest)?;
            return Ok(());
        }
        [op, dir] if op == "resume" => p.restore(dir)?.finish()?,
        [op, dir, seed] if op == "resume" => sample(&p, p.restore(dir)?.finish()?, seed)?,
        _ => {
            return Err(concat!(
            "use run NAME [role=value ...] | ask zh|en TEXT | ",
            "apply|reduce NAME TABLE | sample NAME SEED [role=value ...] | ",
            "pause DIR STEPS NAME [role=value ...] | advance DIR DEST STEPS | resume DIR [SEED]"
        )
            .into())
        }
    };
    let text = encode(&a.table)?;
    eprintln!(
        "{}",
        serde_json::json!({"work":a.stats.work,"laws":a.stats.laws,"visits":a.stats.visits,"stops":a.stats.stops,"rows":a.table.rows.len()})
    );
    print!("{text}");
    Ok(())
}
