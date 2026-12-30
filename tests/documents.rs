//! The same binding should survive paragraph breaks, language changes,
//! snapshot reloads and explanations.
use ontog::{Engine, PyRandom};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn library() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("stdlib")
}

#[test]
fn national_story_keeps_the_same_observations_across_sections() {
    let e = Engine::from_dir(library()).unwrap();
    let id = e.id("weather-national").unwrap();
    let mut seen = [0, 0];
    for seed in 0..48 {
        let ([z, en], t) = e.traced(id, &mut PyRandom::new(seed));
        seen[t.row] += 1;
        assert_eq!(z.split('｜').count(), 8);
        assert_eq!(en.split('｜').count(), 8);
        for (left, right) in [
            (Some(&*z), Some(&*en)),
            (Some(&*z), None),
            (None, Some(&*en)),
        ] {
            assert!(e.reverse(id, left, right).unwrap().has(&t));
        }
        let rows = e.explain(id, &t);
        let (region, quantity) = if t.row == 0 {
            ("snow-belt", "cooling")
        } else {
            ("rain-belt", "heat-peak")
        };
        let source = |kind| rows.iter().find(|s| s.table == kind).unwrap().source;
        let (place, name) = source(region);
        assert_eq!(z.matches(place).count(), 4);
        assert_eq!(en.matches(name).count(), 4);
        let (value, english) = source(quantity);
        assert_eq!(z.matches(&format!("{value}℃")).count(), 2);
        assert_eq!(en.matches(&format!("{english}°C")).count(), 2);
        let new_value = if t.row == 0 { "6到8" } else { "37" };
        let replacement = if value != new_value {
            new_value
        } else if t.row == 0 {
            "8到10"
        } else {
            "38"
        };
        let changed = z.replacen(&format!("{value}℃"), &format!("{replacement}℃"), 1);
        assert!(e.reverse(id, Some(&changed), None).unwrap().is_empty());
    }
    assert!(seen.iter().all(|&n| n > 0));
}

#[test]
fn article_scopes_are_single_draws_and_source_paths_are_physical() {
    let e = Engine::from_dir(library()).unwrap();
    let id = e.id("resume").unwrap();
    let mut rng = PyRandom::new(42);
    let mut other = rng.clone();
    let (pair, t) = e.traced(id, &mut rng);
    let rows = e.explain(id, &t);
    assert_eq!(e.draw(id, &mut other), pair);
    assert_eq!(rng.state(), other.state());
    let jobs: Vec<_> = rows
        .iter()
        .filter(|s| s.slot.as_deref() == Some("{{degree}-role:job}"))
        .collect();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].source, ("制图师", "Cartographer"));
    assert_eq!(jobs[0].table, "shiguang-college-cartography-role");
    assert_eq!(jobs[0].line(), 4);
    let matches = e.reverse(id, Some(&pair[0]), Some(&pair[1])).unwrap();
    assert_eq!(e.explain(id, &matches.first().unwrap()), rows);
    for op in ["explain", "render"] {
        let output = Command::new(env!("CARGO_BIN_EXE_ontog-service"))
            .arg(op)
            .arg(library())
            .args(["resume", "42"])
            .output()
            .unwrap();
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.starts_with(&pair.join("｜").replace('｜', "\n\n")));
        assert_eq!(
            text.contains("shiguang-college-cartography-role.txt:4"),
            op == "explain"
        );
    }
}

#[test]
fn article_reuses_the_ordinary_compiler_and_rejects_partial_pairs() {
    let tmp = std::env::temp_dir().join(format!("ontog-doc-{}", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    let path = tmp.join("story.article");
    fs::write(tmp.join("place.txt"), "甲\nA\n\n乙\nB\n").unwrap();
    fs::write(
        tmp.join("flat.txt"),
        "到{place:p}｜离开{place:p}\nArrive at {place:p}｜Leave {place:p}\n",
    )
    .unwrap();
    fs::write(
        &path,
        "到{place:p}\r\nArrive at {place:p}\r\n\r\n离开{place:p}\r\nLeave {place:p}",
    )
    .unwrap();
    let snap = tmp.join("library.ogi");
    ontog::snapshot::build(&tmp, &snap).unwrap();
    {
        let e = Engine::open(&snap).unwrap();
        for seed in 0..32 {
            let trace = |k| e.traced(e.id(k).unwrap(), &mut PyRandom::new(seed));
            assert_eq!(trace("flat"), trace("story"));
        }
        assert!(e
            .reverse(e.id("story").unwrap(), Some("到甲｜离开乙"), None)
            .unwrap()
            .is_empty());
    }
    for invalid in [
        "",
        "到{place:p}\n",
        "a\nb\nc\nd",
        "a｜b\nx\n",
        "\n\n",
        "一\none\n\n二",
    ] {
        fs::write(&path, invalid).unwrap();
        let err = Engine::from_dir(&tmp).err().unwrap();
        assert!(err.to_string().contains("story.article"));
    }
    fs::remove_dir_all(tmp).unwrap();
}
