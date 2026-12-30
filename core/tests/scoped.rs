//! A physical path supplies bytes only. These fixtures have intentionally
//! meaningless file names, and the corpus is removed before the first draw.
use ontog::{snapshot::build_named, Engine, PyRandom};
use std::{
    collections::HashMap,
    fs, io,
    sync::atomic::{AtomicUsize, Ordering},
};

fn open(files: &[(&str, &str)], aliases: &[(&str, &str, &str)]) -> io::Result<Engine> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ontog-scope-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir)?;
    let result = (|| {
        let mut entries = Vec::new();
        for (i, (id, body)) in files.iter().enumerate() {
            let path = dir.join(format!("file{i}.txt"));
            fs::write(&path, body)?;
            entries.push((id.to_string(), path));
        }
        let snapshot = dir.join("db.ogi");
        build_named(entries, &snapshot)?;
        let mut locals = HashMap::new();
        for &(space, local, target) in aliases {
            locals
                .entry(space.to_string())
                .or_insert_with(HashMap::new)
                .insert(local.to_string(), target.to_string());
        }
        Engine::open_scoped(snapshot, &locals)
    })();
    fs::remove_dir_all(dir)?;
    result
}

const ROUTE: &str =
    "{province:p}{{p}-city:c}{{c}-district:d}\n{{c}-district:d}, {{p}-city:c}, {province:p}\n";

#[test]
fn owners_follow_imported_roots_at_every_depth() -> io::Result<()> {
    let g = open(
        &[
            ("rel-weather/cn/today.article", ROUTE),
            ("facts-other/today.article", ROUTE),
            ("geo/cn/province.vocabulary", "江苏\nJiangsu\n"),
            ("geo/cn/jiangsu-city.vocabulary", "苏州\nSuzhou\n"),
            (
                "geo/cn/jiangsu-suzhou-district.vocabulary",
                "姑苏区\nGusu\n",
            ),
            ("other/province.vocabulary", "甲\nJiangsu\n"),
            ("other/jiangsu-city.vocabulary", "乙\nSuzhou\n"),
            ("other/jiangsu-suzhou-district.vocabulary", "丙\nC\n"),
            ("rel-weather/cn/jiangsu-city.vocabulary", "错误\nBad\n"),
        ],
        &[
            ("rel-weather/cn", "province", "geo/cn/province.vocabulary"),
            ("facts-other", "province", "other/province.vocabulary"),
        ],
    )?;
    for (caller, owner, expected) in [
        (
            "rel-weather/cn",
            "geo/cn",
            ["江苏苏州姑苏区", "Gusu, Suzhou, Jiangsu"],
        ),
        ("facts-other", "other", ["甲乙丙", "C, Suzhou, Jiangsu"]),
    ] {
        let id = g.id(&format!("{caller}/today.article"))?;
        let (pair, trace) = g.traced(id, &mut PyRandom::new(42));
        assert_eq!(pair, expected);
        let f = g.reverse(id, Some(&pair[0]), Some(&pair[1]))?;
        assert!(f.has(&trace));
        assert_eq!(f.mass().to_string(), "1");
        for step in g.explain(id, &trace).iter().skip(1) {
            assert!(step.table.starts_with(&format!("{owner}/")));
        }
    }
    assert!(g.related("city", Some("苏州"), None, "district").is_err());
    Ok(())
}

#[test]
fn aliases_cannot_supply_missing_dynamic_children() {
    let files = [
        ("caller/main.article", ROUTE),
        ("a/province.vocabulary", "江苏\nJiangsu\n"),
        ("a/江苏-city.vocabulary", "旧\nLegacy\n"),
        ("a/jiangsu-city.article", "错\nWrong\n"),
        ("b/jiangsu-city.vocabulary", "苏州\nSuzhou\n"),
        ("b/jiangsu-suzhou-district.vocabulary", "姑苏区\nGusu\n"),
    ];
    let aliases = [
        ("caller", "province", "a/province.vocabulary"),
        ("a", "jiangsu-city", "b/jiangsu-city.vocabulary"),
    ];
    let error = open(&files, &aliases).err().unwrap();
    assert!(
        error
            .to_string()
            .contains("requires table a/jiangsu-city.vocabulary"),
        "{error}"
    );
}

#[test]
fn imported_templates_keep_their_own_lexical_environment() -> io::Result<()> {
    let files = [
        (
            "a/view.article",
            "{imported:x} / {name:y}\n{imported:x} / {name:y}\n",
        ),
        ("a/name.vocabulary", "甲\nalice\n"),
        ("morpheme/b/view.article", "{name:x}\n{name:x}\n"),
        ("morpheme/b/name.vocabulary", "乙\nbob\n"),
    ];
    let aliases = [
        ("a", "name", "a/name.vocabulary"),
        ("a", "imported", "morpheme/b/view.article"),
        ("morpheme/b", "name", "morpheme/b/name.vocabulary"),
    ];
    let g = open(&files, &aliases)?;
    let id = g.id("a/view.article")?;
    let (pair, t) = g.traced(id, &mut PyRandom::new(0));
    assert_eq!(pair, ["乙 / 甲", "Bob / Alice"]);
    assert!(g.reverse(id, None, Some(&pair[1]))?.has(&t));
    Ok(())
}

#[test]
fn no_implicit_visibility_or_global_fallback() {
    for source in ["{a/name.vocabulary:x}", "{name:x}"] {
        let text = format!("{source}\n{source}\n");
        let files = [("a/name.vocabulary", "甲\nA\n"), ("a/test.article", &text)];
        let err = open(&files, &[("a", "other", "a/name.vocabulary")])
            .err()
            .unwrap();
        assert!(err.to_string().contains("Unknown class"), "{err}");
    }
    assert!(open(&[], &[]).is_err());
}
