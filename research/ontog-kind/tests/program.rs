use ontog::PyRandom;
use ontog_kind::{source, Args, Library, Module, Value};
use ontog_wd1::{Bundle, Numbers, Table};
use std::{
    fs, io,
    path::PathBuf,
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static I: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!(
            "kind-test-{}-{}",
            std::process::id(),
            I.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn put(&self, n: &str, body: &str) {
        fs::write(self.0.join(n), body).unwrap()
    }
    fn examples() -> Self {
        let dir = Self::new();
        for name in [
            "weather.ontog",
            "bulletin.ontog",
            "geometry.ontog",
            "page.ontog",
            "prelude.ontog",
        ] {
            dir.put(
                name,
                &fs::read_to_string(format!("examples/{name}")).unwrap(),
            );
        }
        dir
    }
    fn edit(&self, n: &str, from: &str, to: &str) {
        let s = fs::read_to_string(self.0.join(n)).unwrap();
        assert!(s.contains(from));
        self.put(n, &s.replacen(from, to, 1));
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}
fn text(v: &Value) -> &str {
    std::str::from_utf8(&v.bytes).unwrap()
}
fn arg(k: &str, v: &str) -> Args {
    Args::from([(k.into(), v.into())])
}
fn example(l: &Library, name: &str) -> Table {
    l.page("page.ontog", &format!("{name}.relation")).unwrap()
}

#[test]
fn query_members_without_running_and_read_assets_without_parsing() -> io::Result<()> {
    let mut lib = Library::new("examples");
    let m = lib.load("geometry.ontog")?;
    assert_eq!(
        m.members()
            .one(&[("member", "square.predicate")], "origin")?,
        "prelude.ontog"
    );
    assert_eq!(
        m.members().one(&[("member", "figure.article")], "origin")?,
        "geometry.ontog"
    );
    let raw = Table::parse("icon.relation", "{bytes:icon}\n\n[icon]")?;
    lib.asset(
        "icon",
        "application/octet-stream",
        &[0, 255, 123, 10, 13, 0],
    );
    let mut s = lib.session(10);
    assert_eq!(
        &*s.project(&raw, "icon", &Args::new())?.bytes,
        &[0, 255, 123, 10, 13, 0]
    );
    assert_eq!(s.trace.calls, 0);
    assert!(s.trace.draws.is_empty());
    let pure = Table::parse("pure.relation", "{text:zh}\n\n{(prelude.ontog)}")?;
    assert!(s
        .project(&pure, "zh", &Args::new())
        .unwrap_err()
        .to_string()
        .contains("data-only"));
    Ok(())
}

#[test]
fn evaluation_is_incremental_and_cached() -> io::Result<()> {
    let mut lib = Library::new("examples");
    let sheet = example(&lib, "exercise");
    for (a, b, c) in [(3, 4, 5), (6, 8, 10), (5, 12, 13), (8, 15, 17)] {
        let mut s = lib.session(42);
        let args = arg("leg", &a.to_string());
        let zh = s.project(&sheet, "zh", &args)?;
        assert!(text(&zh).contains(&format!("AC = {a}，BC = {b}")));
        assert_eq!(s.trace.rendered, ["zh"]);
        assert!(s.trace.solved.is_empty());
        let fig = s.project(&sheet, "svg", &args)?;
        assert_eq!(fig.media, "image/svg+xml");
        assert!(text(&fig).contains(&format!("AC = {a} · BC = {b} · AB = ?")));
        assert!(!text(&fig).contains('｜'));
        assert!(s.trace.solved.is_empty());
        let en = s.project(&sheet, "solution-en", &args)?;
        assert!(text(&en).contains(&format!("√{} = {c}.", a * a + b * b)));
        assert!(text(&s.project(&sheet, "solution-zh", &args)?).contains(&format!("= {c}。")));
        assert!(Rc::ptr_eq(
            &zh.bytes,
            &s.project(&sheet, "zh", &args)?.bytes
        ));
        assert!(Rc::ptr_eq(
            &fig.bytes,
            &s.project(&sheet, "svg", &args)?.bytes
        ));
        assert_eq!(s.trace.hits, 2);
        assert_eq!(s.trace.solved, ["pythagoras.law"]);
        assert_eq!(s.trace.calls, 1);
        assert_eq!(s.trace.draws, [(0, 1)]);
    }
    Ok(())
}

#[test]
fn invalid_unused_projection_is_never_expanded_and_failure_cannot_resample() -> io::Result<()> {
    let dir = Temp::examples();
    dir.edit(
        "geometry.ontog",
        "height=\"{coord:height}",
        "height=\"{coord:unavailable}",
    );
    let mut lib = Library::new(&dir.0);
    let t = example(&lib, "exercise");
    let mut s = lib.session(42);
    let args = Args::new();
    s.project(&t, "zh", &args)?;
    let previous = s.rng().clone();
    assert!(s
        .project(&t, "svg", &args)
        .unwrap_err()
        .to_string()
        .contains("unavailable"));
    assert!(s.project(&t, "zh", &args).is_err());
    assert_eq!(s.rng().state(), previous.state());
    assert_eq!(s.trace.calls, 1);
    assert_eq!(s.trace.rendered, ["zh"]);
    Ok(())
}

#[test]
fn failed_solve_is_not_a_retry() -> io::Result<()> {
    let d = Temp::examples();
    d.edit("geometry.ontog", "    3\n    4\n", "    3\n    5\n");
    let mut lib = Library::new(&d.0);
    let t = example(&lib, "exercise");
    let mut s = lib.session(101);
    let args = arg("leg", "3");
    s.project(&t, "zh", &args)?;
    assert!(s
        .project(&t, "solution-zh", &args)
        .unwrap_err()
        .to_string()
        .contains("conflict"));
    assert_eq!(s.trace.draws, [(0, 1)]);
    assert_eq!(s.trace.solved.len(), 1);
    Ok(())
}

#[test]
fn profile_data_controls_dispatch_grouping_and_representation() -> io::Result<()> {
    let dir = Temp::examples();
    // Same executable. Move the interface, change the sampling plan and layout.
    dir.edit("prelude.ontog", "    entry.relation", "    start.relation");
    dir.edit("weather.ontog", "entry.relation {", "start.relation {");
    dir.edit("prelude.ontog", "    forecast\n    by-city\n", "");
    dir.edit("prelude.ontog", "    paragraphs", "    source");
    let mut lib = Library::new(&dir.0);
    let t = example(&lib, "bulletin");
    let mut s = lib.session(42);
    let v = s.project(&t, "zh", &Args::new())?;
    assert!(text(&v).contains('｜'));
    assert_eq!(s.trace.draws, [(0, 4)]);
    Ok(())
}

#[test]
fn errors_scopes_and_witnesses() -> io::Result<()> {
    let mut lib = Library::new("examples");
    let t = example(&lib, "bulletin");
    let a = arg("city", "hangzhou");
    let b = arg("city", "nanjing");
    for invalid in [arg("city", "elsewhere"), arg("bogus", "hangzhou")] {
        let mut s = lib.session(19);
        assert!(s.project(&t, "zh", &invalid).is_err());
        assert!(s.trace.draws.is_empty());
    }
    let wrong = Table::parse("wrong.relation", "{bytes:zh}\n\n[(weather.ontog):w]")?;
    let mut s = lib.session(91);
    assert!(s.project(&wrong, "zh", &a).is_err());
    assert_eq!(s.trace.calls, 0);
    let mut s = lib.session(42);
    let headline = s.project(&t, "headline", &a)?;
    assert_eq!(text(&headline), "杭州今日阵雨，最高气温23℃");
    assert!(s.trace.solved.is_empty());
    assert_eq!(s.trace.draws, [(0, 1), (0, 3)]);
    assert!(s.project(&t, "en", &b).is_err());
    let pair = Table::parse(
        "pair.relation",
        "{text:zh}｜{text:en}\n\n{(weather.ontog):w}\n{(weather.ontog):x}",
    )?;
    let mut s = lib.session(42);
    assert!(text(&s.project(&pair, "zh", &a)?).contains("杭州"));
    assert!(text(&s.project(&pair, "en", &b)?).contains("Nanjing"));
    assert_eq!(s.trace.calls, 2);
    let anonymous = Table::parse(
        "anon.relation",
        "{text:zh}｜{bytes:svg}\n\n{(geometry.ontog)}\n[(geometry.ontog)]",
    )?;
    let mut s = lib.session(42);
    s.project(&anonymous, "svg", &Args::new())?;
    s.project(&anonymous, "zh", &Args::new())?;
    assert_eq!(s.trace.calls, 1);
    Ok(())
}

#[test]
fn cycle_collision_and_diamond() {
    let d = Temp::new();
    d.put("a.ontog", "{b.ontog}\n{c.ontog}");
    d.put("b.ontog", "{shared.ontog}");
    d.put("c.ontog", "{shared.ontog}");
    d.put("shared.ontog", "x.relation {\n{word:label}\n\nhello\n}");
    assert_eq!(
        Module::load(&d.0, "a.ontog").unwrap().members().rows.len(),
        1
    );
    d.put("c.ontog", "x.relation {\n{word:label}\n\ncollision\n}");
    assert!(Module::load(&d.0, "a.ontog").is_err());
    d.put("c.ontog", "{a.ontog}");
    assert!(Module::load(&d.0, "a.ontog").is_err());
    assert!(Module::load(&d.0, "../a.ontog").is_err());
}

// Independent of the wrapper: materialize each ordinary WD1 file, call Bundle
// directly on the entry, compare with two orders of demand AND all RNG words.
fn split_wd1(file: &str) -> io::Result<Bundle> {
    let d = Temp::new();
    let mut files = vec!["prelude.ontog", file];
    if file == "weather.ontog" {
        files.push("bulletin.ontog");
    }
    for n in files {
        for (key, body) in source::parse(&fs::read_to_string(format!("examples/{n}"))?)?.definitions
        {
            d.put(&key, &body)
        }
    }
    Bundle::load(&d.0)
}

#[test]
fn differential() -> io::Result<()> {
    const N: u64 = 10_000;
    let mut lib = Library::new("examples");
    let inputs = Args::new();
    for (module, entry, page, order) in [
        (
            "weather.ontog",
            "observations.forecast",
            "bulletin",
            vec!["headline", "zh", "en"],
        ),
        (
            "geometry.ontog",
            "triangles.vocabulary",
            "exercise",
            vec!["zh", "en", "svg", "solution-en", "solution-zh"],
        ),
    ] {
        let baseline = split_wd1(module)?;
        let t = example(&lib, page);
        let mut paths = std::collections::BTreeMap::new();
        for seed in 0..N {
            let mut rng = PyRandom::new(seed);
            let expected = baseline.run(&format!("main/{entry}"), &Numbers::new(), &mut rng)?;
            let row = expected.output.rows()?;
            *paths.entry(expected.draws.clone()).or_insert(0usize) += 1;
            let mut collect =
                |keys: &[&str]| -> io::Result<std::collections::BTreeMap<String, Value>> {
                    let mut s = lib.session(seed);
                    let mut values = std::collections::BTreeMap::new();
                    for &k in keys {
                        values.insert(k.into(), s.project(&t, k, &inputs)?);
                        assert_eq!(s.rng().state(), rng.state());
                    }
                    assert_eq!(s.trace.draws, expected.draws);
                    assert_eq!(s.trace.calls, 1);
                    assert_eq!(s.trace.solved.len(), 1);
                    Ok(values)
                };
            let got = collect(&order)?;
            let rev = order.iter().copied().rev().collect::<Vec<_>>();
            assert_eq!(got, collect(&rev)?);
            if page == "bulletin" {
                let low = row.one(&[], "low")?.parse::<i32>().unwrap();
                let high = row.one(&[], "high")?.parse::<i32>().unwrap();
                assert!(text(&got["zh"]).contains(row.one(&[], "place")?));
                assert!(text(&got["en"]).contains(row.one(&[], "english")?));
                assert!(text(&got["zh"]).contains(&format!("温差{}℃", high - low)));
                assert!(text(&got["en"]).contains(&format!("by {}°C", high - low)));
            } else {
                let a = row.one(&[], "a")?;
                let b = row.one(&[], "b")?;
                let c = match a {
                    "3" => 5,
                    "6" => 10,
                    "5" => 13,
                    "8" => 17,
                    _ => unreachable!(),
                };
                assert!(text(&got["zh"]).contains(&format!("AC = {a}，BC = {b}")));
                assert!(text(&got["en"]).contains(&format!("AC = {a} and BC = {b}")));
                assert!(text(&got["svg"]).contains(&format!("AC = {a} · BC = {b}")));
                assert!(text(&got["solution-en"]).contains(&format!("= {c}.")));
            }
        }
        assert_eq!(paths.len(), 4);
        eprintln!("{module} seeds 0..{N} forward & reverse order: {paths:?}")
    }
    Ok(())
}

#[test]
fn fresh_params_bind_without_sampling_or_textual_reparse() -> io::Result<()> {
    let mut lib = Library::new("examples");
    let t = example(&lib, "station");
    for (lo, hi) in [(17, 31), (1, 2), (21, 36)] {
        let mut args = arg("minimum", &lo.to_string());
        args.insert("maximum".into(), hi.to_string());
        let mut s = lib.session(1);
        let headline = s.project(&t, "headline", &args)?;
        assert!(text(&headline).contains(&format!("{hi}℃")));
        assert!(s.trace.solved.is_empty());
        let en = s.project(&t, "en", &args)?;
        assert!(text(&en).contains(&format!("by {}°C", hi - lo)));
        let zh = s.project(&t, "zh", &args)?;
        assert!(text(&zh).contains(&format!("温差{}℃", hi - lo)));
        assert_eq!(s.trace.solved, ["change.law"]);
        assert!(s.trace.draws.is_empty());
    }
    for args in [
        arg("minimum", "10"),
        Args::from([
            ("minimum".into(), "-1".into()),
            ("maximum".into(), "31".into()),
        ]),
    ] {
        assert!(lib.session(3).project(&t, "zh", &args).is_err());
    }
    Ok(())
}

#[test]
fn changing_the_provider_changes_which_slots_trigger_the_same_solver() -> io::Result<()> {
    let dir = Temp::examples();
    let filename = dir.0.join("geometry.ontog");
    let src = fs::read_to_string(&filename)?;
    let (start, rest) = src.split_once("pythagoras.law {").unwrap();
    let (laws, tail) = rest.split_once("question.article {").unwrap();
    // Keep C7's n syntax inside the law. The program uses length elsewhere.
    fs::write(
        filename,
        format!(
            "{}pythagoras.law {{{laws}question.article {{{}",
            start.replace("{n:", "{length:"),
            tail.replace("{n:", "{length:")
        ),
    )?;
    let mut lib = Library::new(&dir.0);
    let sheet = example(&lib, "exercise");
    let args = arg("leg", "5");
    let mut s = lib.session(9);
    s.project(&sheet, "zh", &args)?;
    assert!(s.project(&sheet, "solution-zh", &args).is_err());
    assert!(s.trace.solved.is_empty());
    dir.edit("prelude.ontog", "    n\n    rules", "    length\n    rules");
    let mut lib = Library::new(&dir.0);
    let mut s = lib.session(9);
    assert!(text(&s.project(&sheet, "solution-zh", &args)?).contains("√169 = 13"));
    assert_eq!(s.trace.solved, ["pythagoras.law"]);
    Ok(())
}
