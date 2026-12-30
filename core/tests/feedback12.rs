//! End-to-end feedback checks using tiny temporary dictionaries only.
use ontog::{Engine, PyRandom, Run};
use std::{
    fs, io,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open(files: &[(&str, &str)]) -> io::Result<Engine> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ontog-feedback12-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir)?;
    let temp = Temp(dir);
    for (name, text) in files {
        fs::write(temp.0.join(format!("{name}.txt")), text)?;
    }
    Engine::from_dir(&temp.0)
}

const DISPATCH: &str = "{relation:r}｜{{r}-rule:t}\n{relation:r}｜{{r}-rule:t}\n";

fn pair_of_tables() -> Engine {
    open(&[
        ("dispatch", DISPATCH),
        ("relation", "取首\nTake first\n\n转写\nCopy\n"),
        ("take-first-rule", "甲\n转写｜\n\n乙\n结果｜丙丁\n"),
        (
            "copy-rule",
            "乙\n结果｜荷𠮷\n\n𠮷\n结果｜甲\n\n甲\n结果｜\n",
        ),
    ])
    .unwrap()
}

#[test]
fn empty_and_two_symbol_writes_preserve_unicode_and_queue_order() {
    let g = pair_of_tables();
    let p = g.program().unwrap();
    assert_eq!(
        (p.relations(), p.transitions(), p.verify(&g).unwrap()),
        (2, 5, 5)
    );
    let entry = "取首";
    let input = "甲乙余";
    let mut log = Vec::new();
    let done = p
        .trace(entry, input, 4, |name, read, target| {
            log.push((name.to_owned(), read, target.to_owned()));
            Ok(())
        })
        .unwrap();
    assert_eq!(
        log,
        vec![
            ("取首".to_string(), '甲', "转写｜".to_string()),
            ("转写".to_string(), '乙', "结果｜荷𠮷".to_string()),
        ]
    );
    assert_eq!(
        done,
        Run {
            relation: "结果".into(),
            queue: "余荷𠮷".into(),
            steps: 2
        }
    );
    assert_eq!(
        p.run(entry, input, 1).unwrap(),
        Run {
            relation: "转写".into(),
            queue: "乙余".into(),
            steps: 1
        }
    );
    for budget in 0..=4 {
        assert_eq!(
            p.run(entry, input, budget).unwrap(),
            p.interpret(&g, entry, input, budget).unwrap()
        );
    }
    assert_eq!(p.run(entry, "甲𠮷", 2).unwrap().queue, "甲");
    assert_eq!(p.run(entry, "甲甲", 2).unwrap().queue, "");
    assert_eq!(p.run(entry, "乙", 1).unwrap().queue, "丙丁");
    assert_eq!(p.run(entry, input, 2).unwrap(), done);
    assert_eq!(p.run(entry, input, usize::MAX).unwrap(), done);
}

#[test]
fn nonterminating_cycle_resumes_without_consuming_the_next_symbol() {
    let g = open(&[
        ("dispatch", DISPATCH),
        ("relation", "取奇位\nOdd\n\n取偶位\nEven\n"),
        (
            "odd-rule",
            "一\n取偶位｜一\n\n二\n取偶位｜二\n\n三\n取偶位｜三\n",
        ),
        (
            "even-rule",
            "一\n取奇位｜一\n\n二\n取奇位｜二\n\n三\n取奇位｜三\n",
        ),
    ])
    .unwrap();
    let p = g.program().unwrap();
    let mut cursor = p.run("取奇位", "一二三", 0).unwrap();
    assert_eq!(
        cursor,
        Run {
            relation: "取奇位".into(),
            queue: "一二三".into(),
            steps: 0
        }
    );
    let mut elapsed = 0;
    for budget in [1, 2, 3, 0, 1, 4] {
        let a = p.run(&cursor.relation, &cursor.queue, budget).unwrap();
        let b = p
            .interpret(&g, &cursor.relation, &cursor.queue, budget)
            .unwrap();
        assert_eq!(a, b);
        assert_eq!(a.steps, budget);
        elapsed += budget;
        cursor = a;
        let uninterrupted = p.run("取奇位", "一二三", elapsed).unwrap();
        assert_eq!(uninterrupted.steps, elapsed);
        assert_eq!(cursor.queue, uninterrupted.queue);
        assert_eq!(cursor.relation, uninterrupted.relation);
    }
    assert_eq!(elapsed, 11);
    assert_eq!(cursor.relation, "取偶位");
    assert_eq!(cursor.queue, "三一二");
}

#[test]
fn reject_invalid_names_and_nondeterministic_or_ill_formed_rules_at_load() {
    let bad = |names: &str, rules: &str, message: &str| {
        let error = open(&[
            ("dispatch", DISPATCH),
            ("relation", names),
            ("read-rule", rules),
            ("more-rule", "乙\n结果｜\n"),
        ])
        .err()
        .expect("invalid program must fail during loading");
        assert!(error.to_string().contains(message), "{message}: {error}");
    };
    let names = "读字\nRead\n";
    let rule = "甲\n结果｜\n";
    bad(
        names,
        "甲\n结果｜乙\n\n甲\n结果｜甲\n",
        "ambiguous transition",
    );
    bad(
        names,
        "甲\n结果｜乙\n\n甲\n结果｜乙\n",
        "ambiguous transition",
    );
    bad(names, "甲乙\n结果｜\n", "one input symbol");
    bad(names, "甲\n失踪｜\n", "unknown next relation");
    bad(names, "甲\n结果｜木𠮷水\n", "two output symbols");
    bad(names, "甲\n结果\n", "expected relation");
    bad("读字\nRead\n\n读字\nMore\n", rule, "duplicate relation");
    bad("读字\nRead\n\n识字\nREAD\n", rule, "collision");
    bad("结果\nRead\n", rule, "invalid name");
    bad("读｜字\nRead\n", rule, "invalid name");
}

#[test]
fn missing_edges_empty_queues_and_cross_engine_calls_are_errors() {
    let g = pair_of_tables();
    let other = pair_of_tables();
    let p = g.program().unwrap();
    assert_eq!(
        p.verify(&other).unwrap_err().to_string(),
        "program belongs to another engine"
    );
    assert!(p.interpret(&other, "取首", "乙", 1).is_err());
    assert!(p.run("未定义", "甲", 0).is_err());
    assert!(p.run("取首", "", 1).is_err());
    assert!(p.run("取首", "甲", 2).is_err());
    assert!(p.run("取首", "木", 1).is_err());
    assert!(p.interpret(&g, "取首", "木", 1).is_err());
    let err = p
        .trace("取首", "甲乙", 2, |_, _, _| {
            Err(io::Error::other("stop logging"))
        })
        .unwrap_err();
    assert_eq!(err.to_string(), "stop logging");
}

#[test]
fn ordinary_tables_with_similar_names_keep_their_original_draw_and_reverse_api() {
    // This table intentionally has duplicate physical inputs and no execution
    // separator. Different named roles make it an ordinary, non-program template.
    let g = open(&[
        (
            "dispatch",
            "{relation:p}｜{{p}-rule:c}\n{relation:p}｜{{p}-rule:c}\n",
        ),
        ("relation", "色彩\nColor\n"),
        ("color-rule", "红\nRed\n\n红\nRed\n"),
    ])
    .unwrap();
    assert!(g.program().is_err());
    let id = g.id("dispatch").unwrap();
    let mut a = PyRandom::new(123);
    let mut b = a.clone();
    let (text, path) = g.traced(id, &mut a);
    assert_eq!(g.draw(id, &mut b), text);
    assert_eq!(a.state(), b.state());
    assert_eq!(text, ["色彩｜红", "Color｜Red"]);
    let f = g.reverse(id, Some(&text[0]), Some(&text[1])).unwrap();
    assert_eq!(f.count().to_string(), "2");
    assert_eq!(f.mass().to_string(), "1");
    assert!(f.has(&path));
    let plain = open(&[
        ("relation", "你好\nHello\n"),
        ("dispatch", "告别\nFarewell\n"),
    ])
    .unwrap();
    assert!(plain.program().is_err());
    assert_eq!(
        plain.draw(plain.id("dispatch").unwrap(), &mut b),
        ["告别", "Farewell"]
    );
}

#[test]
fn on_demand_cache_only_fills_visited_pairs() {
    let g = pair_of_tables();
    let mut memo = g.memoized_feedback().unwrap();
    assert_eq!(memo.entries(), 0);
    for (b, n) in [(1, 1), (2, 2), (4, 2), (1, 2)] {
        assert_eq!(
            memo.run("取首", "甲乙", b).unwrap(),
            g.program().unwrap().run("取首", "甲乙", b).unwrap()
        );
        assert_eq!(memo.entries(), n);
    }
    assert!(memo.run("取首", "木", 8).is_err());
    assert_eq!(memo.entries(), 2);
}
