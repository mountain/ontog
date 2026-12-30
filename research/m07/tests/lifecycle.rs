use ontog_m07::Machine;
use std::io::{ErrorKind, Result};
const ROOT: &str = "target/deployment";
const TEXT: &str = include_str!("../../m06/examples/regroup.mm");
#[test]
fn replay_is_local_after_end_of_scope() -> Result<()> {
    let m = Machine::load(ROOT, "examples")?;
    let document = r#"$c wff $. $v x y $. fx $f wff x $. fy $f wff y $.
        ${ $d x y $. apart $a wff x y $. $}
        ${ $d y x $. lemma $p wff x y $= fx fy apart $. $}
        ${ $d x y $. use $p wff y x $= ( lemma ) BAC $. $}"#;
    let db = m.stream(document)?;
    assert_eq!(db.stats().theorems, 2);
    let (replayed, edges) = db.dependencies("use")?;
    assert!(!replayed);
    assert_eq!(edges.column("antecedent")?, ["lemma"]);
    let e = db.explain("use")?;
    assert!(e.replayed);
    assert_eq!(e.relations["steps"].column("label")?, ["fy", "fx", "lemma"]);
    assert_eq!(e.relations["active-distinct"].rows.len(), 1);
    assert_eq!(e.relations["required-distinct"].rows.len(), 1);
    let s = db.summary("use")?.span;
    assert_eq!(&document[s.0..s.1], "( lemma ) BAC ");
    assert!(db.explain("apart").is_err());
    assert!(db.explain("no-such-label").is_err());
    assert_eq!(db.stats().retained_graphs, 0);
    assert!(m.stream(&document.replace("$d x y $. use", "use")).is_err());
    assert!(m.stream(&document.replace("BAC", "AAC")).is_err());
    Ok(())
}
#[test]
fn a_rejected_theorem_is_never_published() -> Result<()> {
    let m = Machine::load(ROOT, "examples")?;
    let mut labels = vec![];
    let text="$c wff A B $. a $a wff A $. first $p wff A $= a $. wrong $p wff B $= first $. later $p wff B $= wrong $.";
    let err = m
        .observe(text, |s, _| {
            labels.push(s.name.to_owned());
            Ok(())
        })
        .err()
        .unwrap();
    assert!(err.to_string().contains("wrong: claim-mismatch"));
    assert_eq!(labels, ["first"]);
    assert!(m.stream("$c wff A $. first $p wff A $= first $.").is_err());
    assert!(m.stream("$c wff A $. second $p wff A $= first $.").is_err());
    Ok(())
}
#[test]
fn local_numbers_are_recycled_but_saves_never_escape() -> Result<()> {
    let m = Machine::load(ROOT, "examples")?;
    let db = m.stream(TEXT)?;
    for name in ["tiny", "test"] {
        let a = db.explain(name)?;
        assert_eq!(a, db.explain(name)?);
        let r = &a.relations;
        assert_eq!(r["steps"].rows[0][0], "1");
        assert_eq!(r["saves"].rows[0][0], "1");
        assert_eq!(r["reads"].rows[0][2], r["saves"].rows[0][2]);
        assert_eq!(r["origin"].rows[0][0], name);
        assert_eq!(r["demands"].rows.last().unwrap()[2], "claim");
        for row in &r["demands"].rows {
            let root = row[7].parse::<usize>().unwrap();
            assert!(root > 0 && root <= r["interval-equalities"].rows.len());
        }
    }
    let mut n = 0;
    db.audit(|_, _| {
        n += 1;
        Ok(())
    })?;
    assert_eq!(n, 2);
    let no_save = TEXT.replace("BBBBBBBBZC", "BBBBBBBBC");
    assert!(m.stream(&no_save).is_err());
    Ok(())
}
#[test]
fn projected_intervals_keep_m06_exact_split_order() -> Result<()> {
    let original = ontog_m06::Machine::from_mm(ROOT, "examples", TEXT)?;
    let m = Machine::load(ROOT, "examples")?;
    let db = m.stream(TEXT)?;
    for name in ["tiny", "test"] {
        let a = original.verify(name)?;
        let b = db.explain(name)?;
        assert_eq!(a.comparisons, b.relations["interval-uses"]);
        assert_eq!(a.equalities, b.relations["interval-equalities"]);
    }
    Ok(())
}
#[test]
fn compressed_exponential_values_survive_release() -> Result<()> {
    let m = Machine::load(ROOT, "examples")?;
    let example = |n| {
        format!("$c wff A $. $v x $. fx $f wff x $. a $a wff A $. dup $a wff x x $. ${{ h $e wff x $. drop $a wff A $. $}} x1 $p wff A $= ( a dup drop ) A{}ZDC $.","B".repeat(n))
    };
    let db_text = example(60);
    let db = m.stream(&db_text)?;
    assert_eq!(db.summary("x1")?.counts.nodes, 62);
    let explanation = db.explain("x1")?;
    assert!(explanation.relations["sequences"]
        .column("width")?
        .contains(&"1152921504606846976"));
    let err = m.stream(&example(usize::BITS as usize)).err().unwrap();
    assert_eq!(err.kind(), ErrorKind::Other);
    Ok(())
}
