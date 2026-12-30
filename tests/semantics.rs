use ontog::{Engine, Probability, PyRandom};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
struct Files(PathBuf);
impl Files {
    fn new() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(1);
        let path = std::env::temp_dir().join(format!(
            "onto-test-{}-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(path.join("kb")).unwrap();
        let d = Files(path);
        d.put("a.txt", "甲\nA\n\n乙\nB\n\n丙\nC");
        d.put(
            "kb/b.ontog",
            "一\r\nOne\r\n\r\n一\r\nOne\r\n\r\n二\r\nTwo\r\n",
        );
        d.put("kb/rel-demo.txt", "{a:row}→{b:row}\n{b:row} from {a:row}\n");
        d.put(
            "facts-demo.txt",
            "甲→一\nOne from A\n\n甲→二\nTwo from A\n\n乙→二\nTwo from B\n",
        );
        d.put("msg.txt", "{b:k}是{a:k}的{b:k}。\n{a:k}-{b:k}-{b:k}");
        d
    }
    fn put(&self, p: &str, txt: &str) {
        fs::write(self.0.join(p), txt).unwrap()
    }
    fn open(&self) -> Engine {
        Engine::from_dir(&self.0).unwrap()
    }
    fn fails(&self) {
        assert!(Engine::from_dir(&self.0).is_err())
    }
}
impl Drop for Files {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn p(n: u32, d: u32) -> Probability {
    Probability::new(n.into(), d.into())
}
#[test]
fn nested_project_repeat_and_isolation() {
    let d = Files::new();
    d.put("nested.txt", "人说{msg}\nSays {msg}\n");
    d.put("separate.txt", "{a:x}{b:y}\n{b:y}-{a:x}\n");
    d.put("plain.txt", "{a}{b}\n{b}-{a}\n");
    d.put("two.txt", "{b:t}{b:u}和{a:t}{a:u}\n{a:u}{a:t}-{b:t}{b:u}\n");
    let e = d.open();
    let id = e.id("msg").unwrap();
    let mut rng = PyRandom::new(13);
    let f = e.reverse(id, Some("一是甲的一。"), None).unwrap();
    assert_eq!(f.count().to_string(), "2");
    assert_eq!(f.mass(), &p(1, 3));
    assert!(e
        .reverse(id, Some("一是甲的二。"), None)
        .unwrap()
        .is_empty());
    assert!(e
        .reverse(id, Some("二是乙的二。"), Some("A-Two-Two"))
        .unwrap()
        .is_empty());
    for (name, z, a, m) in [
        ("nested", "人说一是甲的一。", "Says A-One-One", p(1, 3)),
        ("two", "一二和甲乙", "BA-OneTwo", p(1, 6)),
        ("plain", "丙一", "One-C", p(2, 9)),
        ("separate", "丙一", "One-C", p(2, 9)),
    ] {
        let id = e.id(name).unwrap();
        let f = e.reverse(id, Some(z), Some(a)).unwrap();
        assert_eq!(f.mass(), &m);
        for _ in 0..100 {
            let (v, t) = e.traced(id, &mut rng);
            assert_eq!(v, e.render(id, &t));
            let forest = e.reverse(id, Some(&v[0]), Some(&v[1])).unwrap();
            assert!(forest.has(&t));
            assert_eq!(v, e.render(id, &forest.sample(&mut rng).unwrap()));
        }
    }
    assert_eq!(e.related("a", Some("甲"), None, "b").unwrap().len(), 2);
    assert!(e.related("a", Some("丙"), None, "b").unwrap().is_empty());
}
#[test]
fn strict_loading() {
    for (file, content) in [
        ("kb/a.ontog", "X\nY"),
        ("facts-demo.txt", "甲→一\nOne from B\n"),
        ("facts-demo.txt", "甲→三\nThree from A\n"),
        ("facts-demo.txt", "甲→二\nTwo from A\n\n甲→二\nTwo from A\n"),
        ("facts-alone.txt", "甲\nA\n"),
        ("rel-alone.txt", "{a:o}{b:o}\n{a:o}{b:o}"),
        ("kb/rel-demo.txt", "{a:r}{b:s}\n{a:r}{b:s}\n"),
        ("msg.txt", "{a:r}\n{z:r}\n"),
        ("msg.txt", "{msg}\n{msg}"),
        ("msg.txt", "{a:r}\n{a:r}\n\n甲\nA"),
    ] {
        let d = Files::new();
        d.put(file, content);
        d.fails();
    }
    let d = Files::new();
    d.put("c.txt", "丙\nC\n");
    d.put("rel-new.txt", "{c:o}{a:o}\n{a:o}{c:o}");
    d.put("facts-new.txt", "丙甲\nAC\n");
    d.put("conflict.txt", "{a:k}{b:k}{c:k}\n{a:k}{b:k}{c:k}");
    d.fails();
}
#[test]
fn unequal_degree_posterior() {
    let d = Files::new();
    d.put("a.txt", "甲\nA\n\n乙\nA\n");
    d.put(
        "facts-demo.txt",
        "甲→一\nOne from A\n\n甲→二\nTwo from A\n\n乙→二\nTwo from A\n",
    );
    let e = d.open();
    let id = e.id("msg").unwrap();
    let f = e.reverse(id, None, Some("A-Two-Two")).unwrap();
    assert_eq!(f.count().to_string(), "2");
    assert_eq!(f.mass(), &p(2, 3));
    assert_eq!(
        e.reverse(id, Some("二是甲的二。"), Some("A-Two-Two"))
            .unwrap()
            .mass(),
        &p(1, 6)
    );
    let mut rng = PyRandom::new(74);
    let mut a = 0;
    for _ in 0..20000 {
        if e.render(id, &f.sample(&mut rng).unwrap())[0].contains('甲') {
            a += 1
        }
    }
    assert!((4600..5400).contains(&a), "{a}");
}
fn family() -> Files {
    let d = Files::new();
    for f in ["kb/rel-demo.txt", "facts-demo.txt", "msg.txt", "kb/b.ontog"] {
        fs::remove_file(d.0.join(f)).unwrap();
    }
    d.put("a.txt", "甲\nA\n\n乙\nB");
    d.put("kb/甲-value.ontog", "京\nJ\n\n杭\nH\n\n杭\nH");
    d.put("乙-value.txt", "津\nJ");
    d.put("left.txt", "{{p}-value:c}位于{a:p}\n{{p}-value:c} in {a:p}");
    d.put("right.txt", "{a:p}有{{p}-value:c}\n{{p}-value:c} in {a:p}");
    d
}
#[test]
fn dependent_index_without_global_child_table() {
    let d = family();
    d.put("two.txt","{{p}-value:first}和{{p}-value:second}都在{a:p}\n{a:p}: {{p}-value:second}, {{p}-value:first}");
    d.put("kb/甲-kind.txt", "丙\nC");
    d.put("乙-kind.txt", "丁\nD");
    d.put(
        "more.txt",
        "{{p}-kind:k}{{p}-value:c}和{a:p}\n{a:p}-{{p}-value:c}-{{p}-kind:k}",
    );
    d.put("outer.txt", "请说{left}。\nSay {left}.");
    let e = d.open();
    assert!(e.id("value").is_err());
    assert_eq!(e.related("value", None, Some("J"), "a").unwrap().len(), 2);
    assert_eq!(e.related("a", Some("甲"), None, "value").unwrap().len(), 2);
    let id = e.id("left").unwrap();
    assert_eq!(
        e.reverse(id, Some("杭位于甲"), None).unwrap().mass(),
        &p(1, 3)
    );
    assert!(e.reverse(id, Some("杭位于乙"), None).unwrap().is_empty());
    assert!(e
        .reverse(id, Some("京位于甲"), Some("J in B"))
        .unwrap()
        .is_empty());
    let mut l = PyRandom::new(99);
    let mut r = l.clone();
    for _ in 0..300 {
        let a = e.draw(id, &mut l);
        let b = e.draw(e.id("right").unwrap(), &mut r);
        assert_eq!(a[1], b[1]);
        assert_eq!(l.state(), r.state());
    }
    let id = e.id("two").unwrap();
    assert_eq!(
        e.reverse(id, Some("杭和杭都在甲"), None).unwrap().mass(),
        &p(2, 9)
    );
    assert!(e
        .reverse(id, Some("京和津都在甲"), None)
        .unwrap()
        .is_empty());
    for tab in ["two", "more", "outer"] {
        let id = e.id(tab).unwrap();
        for _ in 0..400 {
            let ([z, h], trace) = e.traced(id, &mut r);
            let f = e.reverse(id, Some(&z), Some(&h)).unwrap();
            assert!(f.has(&trace));
            assert_eq!(e.render(id, &trace), [z, h]);
        }
    }
}
#[test]
fn dependent_bad_sources() {
    for (name, value) in [
        ("a.txt", "甲\nA\n\n丙\nC"),
        ("a.txt", "{left}\n{left}"),
        ("乙-value.txt", "{a}\n{a}"),
        ("left.txt", "{{x}-value:c}位于{a:p}\n{{x}-value:c} in {a:p}"),
        ("left.txt", "{{p}-value:c}位于{a:p}\n{{p}-value:d} in {a:p}"),
        ("left.txt", "{{p}-value}位于{a:p}\n{{p}-value} in {a:p}"),
        ("left.txt", "{{p}-value:c}位于{a:p}\n{{p}-kind:c} in {a:p}"),
        (
            "left.txt",
            "{{p}-value:c}位于{a:p}{乙-value:p}\n{{p}-value:c} in {a:p}{乙-value:p}",
        ),
        (
            "left.txt",
            "{{p}-value:c}位于{{c}-a:p}\n{{p}-value:c} in {{c}-a:p}",
        ),
    ] {
        let d = family();
        d.put(name, value);
        d.fails();
    }
}

#[test]
fn new_names_are_checked_before_sampling() {
    let d = family();
    // For a gradual migration use a new name in one row and a legacy name in another.
    fs::rename(d.0.join("kb/甲-value.ontog"), d.0.join("kb/a-value.ontog")).unwrap();
    let e = d.open();
    let t = e.id("left").unwrap();
    assert_eq!(
        e.reverse(t, Some("杭位于甲"), None).unwrap().mass(),
        &p(1, 3)
    );
    assert_eq!(
        e.reverse(t, Some("津位于乙"), None).unwrap().mass(),
        &p(1, 2)
    );
    d.put("甲-value.txt", "新\nNew");
    let m = Engine::from_dir(&d.0).err().unwrap().to_string();
    assert!(m.contains("a-value") && m.contains("甲-value"), "{m}");
    fs::remove_file(d.0.join("甲-value.txt")).unwrap();
    d.put("A-value.txt", "另一表\nOther");
    let m = Engine::from_dir(&d.0).err().unwrap().to_string();
    assert!(m.contains("a-value") && m.contains("A-value"), "{m}");
}

#[test]
fn aliases_and_empty_english_are_explicit() {
    let d = family();
    d.put("a.txt", "甲\nA!\n\n乙\n...A...");
    let m = Engine::from_dir(&d.0).err().unwrap().to_string();
    assert!(
        m.contains("collision")
            && m.contains("row 1")
            && m.contains("row 2")
            && m.contains("a-value"),
        "{m}"
    );
    d.put("a.txt", "甲\n—\n\n乙\nB");
    let e = d.open();
    assert_eq!(e.related("a", Some("甲"), None, "value").unwrap().len(), 2);
    fs::remove_file(d.0.join("kb/甲-value.ontog")).unwrap();
    let m = Engine::from_dir(&d.0).err().unwrap().to_string();
    assert!(
        m.contains("no ASCII token") && m.contains("甲-value"),
        "{m}"
    );
}

#[test]
fn separate_families_cannot_claim_the_same_key_for_different_rows() {
    let d = family();
    d.put("a.txt", "甲\nNew Town");
    d.put("new-town-value.txt", "一\nOne");
    fs::remove_file(d.0.join("kb/甲-value.ontog")).unwrap();
    d.put("district.txt", "乙地\nNew");
    d.put(
        "other.txt",
        "{{q}-town-value:j}/{district:q}\n{district:q}/{{q}-town-value:j}",
    );
    let m = Engine::from_dir(&d.0).err().unwrap().to_string();
    assert!(
        m.contains("new-town-value")
            && m.contains("collision")
            && m.contains("district")
            && m.contains("甲"),
        "{m}"
    );
}

// Same last-level English and Chinese surfaces on unrelated paths. The
// conditional denominators differ and cannot be recovered from the text.
#[test]
fn hidden_paths_probabilities_and_replay() {
    let d = family();
    d.put("a-j-end.txt", "同\nSame\n\n另\nOther");
    d.put("a-h-end.txt", "末\nLast");
    d.put("b-j-end.txt", "同\nSame");
    let projected = "{{{a:p}-value:c}-end:d}";
    d.put("only.txt", &format!("{projected}\n{projected}"));
    d.put(
        "mixed.txt",
        "{{{a:p}-value:c}-end:d}\n{{c}-end:d} in {{p}-value:c}, {a:p}",
    );
    d.put("outer.txt", "见{only}\nSee {only}");
    d.put(
        "branch.txt",
        "{a:p}{{p}-value:c}{{c}-end:d}和{{c}-end:e}\n{{c}-end:e}:{{c}-end:d}:{{p}-value:c}:{a:p}",
    );
    let e = d.open();
    let id = e.id("only").unwrap();
    let f = e.reverse(id, Some("同"), Some("Same")).unwrap();
    assert_eq!(f.count().to_string(), "2");
    // (1/2 * 1/3 * 1/2) + (1/2 * 1 * 1) = 7/12.
    assert_eq!(f.mass(), &p(7, 12));
    let mut rng = PyRandom::new(133);
    let mut first = 0;
    for _ in 0..7000 {
        let t = f.sample(&mut rng).unwrap();
        let b = e.bindings(id, &t);
        if b["a:p"][0] == "甲" {
            first += 1;
            assert_eq!(b["value:c"][0], "京");
        } else {
            assert_eq!(b["value:c"][0], "津");
        }
    }
    assert!((860..1140).contains(&first), "{first}");
    let mixed = e.id("mixed").unwrap();
    assert_eq!(
        e.reverse(mixed, Some("同"), Some("Same in J, A"))
            .unwrap()
            .mass(),
        &p(1, 12)
    );
    assert_eq!(
        e.reverse(mixed, Some("同"), Some("Same in J, B"))
            .unwrap()
            .mass(),
        &p(1, 2)
    );
    assert!(e
        .reverse(mixed, Some("另"), Some("Other in J, B"))
        .unwrap()
        .is_empty());
    let ff = e.reverse(id, Some("末"), None).unwrap();
    assert_eq!(ff.count().to_string(), "2");
    assert_eq!(ff.mass(), &p(1, 3));
    let first = ff.first().unwrap();
    let second = ff.at(&1u32.into()).unwrap();
    assert_ne!(first, second);
    assert_eq!(e.render(id, &first), e.render(id, &second));
    assert_eq!(e.related("value", None, Some("J"), "end").unwrap().len(), 2);
    assert_eq!(
        e.related("value", Some("津"), None, "end").unwrap().len(),
        1
    );
    assert_eq!(
        e.related("end", Some("同"), None, "value").unwrap().len(),
        2
    );
    assert_eq!(
        e.related("end", None, Some("Other"), "value").unwrap()[0][0],
        "京"
    );
    assert!(e
        .related("value", Some("津"), Some("H"), "end")
        .unwrap()
        .is_empty());
    for name in ["only", "outer", "branch", "mixed"] {
        let key = e.id(name).unwrap();
        let mut fast = rng.clone();
        for _ in 0..512 {
            let (pair, trace) = e.traced(key, &mut rng);
            assert_eq!(pair, e.draw(key, &mut fast));
            assert_eq!(fast.state(), rng.state());
            assert_eq!(pair, e.render(key, &trace));
            for (z, en) in [(true, true), (false, true), (true, false)] {
                let found = e
                    .reverse(key, z.then_some(&pair[0]), en.then_some(&pair[1]))
                    .unwrap();
                assert!(found.has(&trace));
            }
        }
    }
}

#[test]
fn collisions_after_path_flattening_are_not_silent_aliases() {
    let d = family();
    fs::remove_file(d.0.join("乙-value.txt")).unwrap();
    fs::remove_file(d.0.join("kb/甲-value.ontog")).unwrap();
    d.put("a.txt", "甲\nA-B\n\n乙\nA");
    d.put("a-b-value.txt", "一\nC");
    d.put("a-value.txt", "二\nB C");
    d.put("a-b-c-end.txt", "末\nLast");
    d.put(
        "only.txt",
        "{{{a:p}-value:c}-end:d}\n{{{a:p}-value:c}-end:d}",
    );
    let err = Engine::from_dir(&d.0).err().unwrap().to_string();
    assert!(
        err.contains("collision") && err.contains("a-b-c-end"),
        "{err}"
    );
}

#[test]
fn three_braces_are_independent_of_cascade_length() {
    let address = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/address");
    let e = Engine::from_dir(address).unwrap();
    let id = e.id("district-only").unwrap();
    let mut rng = PyRandom::new(312);
    let mut full = rng.clone();
    for _ in 0..512 {
        let (pair, trace) = e.traced(id, &mut rng);
        let (_, all) = e.traced(e.id("address").unwrap(), &mut full);
        assert_eq!(rng.state(), full.state());
        assert_eq!(trace, all);
        let rows = e.reverse(id, Some(&pair[0]), Some(&pair[1])).unwrap();
        assert!(rows.has(&trace));
        assert_eq!(e.bindings(id, &trace).len(), 3);
    }
    assert_eq!(
        e.related("city", None, Some("Suzhou"), "district")
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        e.related("city", Some("苏州"), None, "district")
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        e.related("city", Some("宿州"), None, "district")
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn every_directory_uses_the_file_stem_only() {
    let d = family();
    d.put("a-j-end.txt", "末\nEnd");
    d.put("a-h-end.txt", "首\nStart");
    d.put("b-j-end.txt", "中\nMid");
    d.put(
        "only.txt",
        "{{{a:p}-value:c}-end:d}\n{{{a:p}-value:c}-end:d}",
    );
    let snap = d.0.join("data.ogi");
    ontog::snapshot::build(&d.0, &snap).unwrap();
    let original = fs::read(&snap).unwrap();
    let before = Engine::open(&snap).unwrap();

    for dirname in ["@/a/j", "labels/a/j"] {
        let dir = d.0.join(dirname);
        fs::create_dir_all(&dir).unwrap();
        let flat = d.0.join("a-j-end.txt");
        let full = dir.join("a-j-end.txt");
        let short = dir.join("end.txt");

        // Directories never supply the missing ancestor keys.
        fs::rename(&flat, &short).unwrap();
        let sources = ontog::snapshot::sources(&d.0).unwrap();
        assert!(sources
            .iter()
            .any(|(key, file)| key == "end" && file == &short));
        let err = Engine::from_dir(&d.0).err().unwrap().to_string();
        assert!(err.contains("requires table a-j-end"), "{err}");

        // Moving the fully named file preserves both compiled bytes and sampling.
        fs::rename(&short, &full).unwrap();
        let relocated = d.0.join("moved.ogi");
        ontog::snapshot::build(&d.0, &relocated).unwrap();
        assert_eq!(fs::read(relocated).unwrap(), original);
        let after = d.open();
        let mut l = PyRandom::new(914);
        let mut r = l.clone();
        for _ in 0..128 {
            assert_eq!(
                before.traced(before.id("only").unwrap(), &mut l),
                after.traced(after.id("only").unwrap(), &mut r)
            );
        }
        assert_eq!(l.state(), r.state());
        d.put("kb/a-j-end.ontog", "另\nOther");
        let err = Engine::from_dir(&d.0).err().unwrap().to_string();
        assert!(err.contains("duplicate table a-j-end"), "{err}");
        fs::remove_file(d.0.join("kb/a-j-end.ontog")).unwrap();
        fs::rename(full, flat).unwrap();
    }
}

#[test]
fn at_directory_adds_no_implicit_aliases() {
    let d = family();
    fs::create_dir_all(d.0.join("@/a/j")).unwrap();
    d.put("@/a/j/end.txt", "末\nEnd");
    d.put("a-j-end.txt", "首\nStart");
    let e = d.open();
    let draw = |key| e.draw(e.id(key).unwrap(), &mut PyRandom::new(0));
    assert_eq!(draw("end"), ["末", "End"]);
    assert_eq!(draw("a-j-end"), ["首", "Start"]);
    d.put("kb/end.ontog", "另\nOther");
    let err = Engine::from_dir(&d.0).err().unwrap().to_string();
    assert!(err.contains("duplicate table end"), "{err}");
}
