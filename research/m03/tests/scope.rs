use ontog::PyRandom;
use ontog_m03::{reader::read_mm, Machine};
use ontog_wd1::Bundle;
use std::io::Result;

const ROOT: &str = "target/deployment";
const NS: &str = "examples";
const DB: &str = "$c |- T $. fact $a |- T $. ${ old $e |- T $. lemma $p |- T $= old $. $}
${ fresh $e |- T $. test $p |- T $= fresh lemma $. $}";
fn compile(s: &str) -> Result<Machine> {
    Machine::from_mm(ROOT, NS, s)
}
fn script(s: &str) -> Vec<String> {
    s.split_ascii_whitespace().map(str::to_owned).collect()
}

#[test]
fn native_and_mm_preserve_both_sources() -> Result<()> {
    let native = Machine::load(ROOT, NS)?;
    let other = compile(DB)?;
    assert_eq!(native.source(), other.source());
    let r = native.verify("test")?;
    let q = other.verify("test")?;
    assert!(r.valid && q.valid);
    assert_eq!(r.nodes, q.nodes);
    assert_eq!(r.references, q.references);
    assert_eq!(r.dependencies, q.dependencies);
    assert_eq!(r.entered, ["test", "lemma"]);
    let support = native.support(&r)?;
    assert_eq!(support.column("consumer")?, ["3", "3"]);
    assert_eq!(support.column("role")?, ["argument", "proof"]);
    assert_eq!(support.column("formal")?, ["old", "lemma"]);
    assert_eq!(support.column("label")?, ["fresh", "old"]);
    assert_eq!(support.column("declaration")?, ["8", "4"]);
    assert_eq!(support.column("owner")?, ["2", "1"]);
    assert_eq!(
        r.nodes.rows,
        [
            ["1", "test", "1", "fresh", "|- T"],
            ["2", "lemma", "1", "old", "|- T"],
            ["3", "test", "2", "lemma", "|- T"]
        ]
    );
    assert_eq!(
        r.dependencies.rows,
        [["3", "argument", "old", "1"], ["3", "proof", "lemma", "2"]]
    );
    let failed = native.check_script("test", &script("old lemma"))?;
    assert!(!failed.valid);
    assert_eq!(failed.reason, "inactive-hypothesis");
    assert_eq!(
        failed.references.rows[0],
        [
            "test",
            "9",
            "2",
            "1",
            "old",
            "$e",
            "4",
            "1",
            "inactive-hypothesis"
        ]
    );
    assert!(failed.nodes.rows.is_empty());
    assert_eq!((failed.work.steps, failed.work.proofs), (1, 1));
    let missing = native.check_script("test", &script("lemma"))?;
    assert_eq!(missing.reason, "stack-underflow");
    assert_eq!(missing.completed.rows, [["lemma", "1"]]);
    assert_eq!(native.verify("test")?.nodes, r.nodes);
    Ok(())
}

#[test]
fn on_demand_is_not_database_certification() -> Result<()> {
    let m = compile(
        "$c A B $. ax $a A $. invalid $p B $= ax $. later $p B $= invalid $. good $p A $= ax $.",
    )?;
    let good = m.verify("good")?;
    assert!(good.valid);
    assert_eq!(good.entered, ["good"]);
    let later = m.verify("later")?;
    assert_eq!(later.entered, ["later", "invalid"]);
    assert_eq!(later.failure["theorem"], "invalid");
    assert_eq!(later.reason, "claim-mismatch");
    assert!(later.completed.rows.is_empty());
    let all = m.verify_all()?;
    assert_eq!(all.entered, ["invalid"]);
    assert!(!all.valid);
    // A later caller cannot lend its own local hypothesis to an earlier lemma.
    let m = compile(
        "$c A $. ${ h $e A $. $} lemma $p A $= h $. ${ k $e A $. goal $p A $= lemma $. $}",
    )?;
    let r = m.verify("goal")?;
    assert_eq!(r.reason, "inactive-hypothesis");
    assert_eq!(r.failure["theorem"], "lemma");
    Ok(())
}

#[test]
fn occurrences_survive_memoization() -> Result<()> {
    let m = compile(
        "$c A $. ax $a A $. ${ x $e A $. y $e A $. join $a A $. $}
        shared $p A $= ax $. goal $p A $= shared shared join $.",
    )?;
    let r = m.verify("goal")?;
    assert!(r.valid);
    assert_eq!((r.work.proofs, r.work.steps, r.work.hits), (2, 4, 1));
    assert_eq!(
        r.dependencies.rows,
        [
            ["2", "proof", "shared", "1"],
            ["3", "proof", "shared", "1"],
            ["4", "argument", "x", "2"],
            ["4", "argument", "y", "3"]
        ]
    );
    assert_eq!(
        m.check_script("goal", &script("shared join"))?.reason,
        "stack-underflow"
    );
    assert_eq!(m.verify("goal")?.work.proofs, 2);
    Ok(())
}

#[test]
fn disjointness_uses_the_actual_proof_location() -> Result<()> {
    let s = "$c wff |- $. $v x y $. fx $f wff x $. fy $f wff y $.
        ${ $d x y $. pair $a |- x y $. $}
        bad $p |- x y $= fx fy pair $. $d x y $. later $p |- x y $= fx fy bad $.";
    let r = compile(s)?.verify("later")?;
    assert_eq!(r.reason, "disjoint-failure");
    assert_eq!(r.failure["theorem"], "bad");
    assert_eq!(r.failure["height"], "2");
    // The suspended caller and the failing callee each produced two entries.
    assert_eq!(r.nodes.column("theorem")?, ["later", "later", "bad", "bad"]);
    assert!(r.completed.rows.is_empty());
    let s = "$c wff |- $. $v a b c u $. wa $f wff a $. wb $f wff b $. wc $f wff c $.
        ${ $d a b c u $. tri $a |- a b c $. $}
        $d b c $. $d a b $. ${ $d a c $. valid $p |- c b a $= wc wb wa tri $. $}
        invalid $p |- c b a $= wc wb wa tri $.";
    let m = compile(s)?;
    assert!(m.verify("valid")?.valid);
    assert_eq!(m.verify("invalid")?.reason, "disjoint-failure");
    Ok(())
}

#[test]
fn syntax_declarations_and_table_boundaries() -> Result<()> {
    for (s, why) in [
        ("$}", "unexpected-close"),
        ("${", "unclosed-block"),
        ("${ $c A $. $}", "invalid-constant"),
        ("$v x $. ${ $v x $. $}", "duplicate-symbol"),
        ("$c A $. A $a A $.", "label-symbol-collision"),
        ("$c A $. p $a A $. $v p $.", "label-symbol-collision"),
        (
            "$c A B $. $v x $. ${ a $f A x $. $} b $f B x $.",
            "inconsistent-type",
        ),
        ("$c A $. $v x y $. $d x y x $.", "invalid-distinct"),
        (
            "$c A $. $v x $. ${ f $f A x $. $} h $e A x $.",
            "untyped-variable",
        ),
    ] {
        assert_eq!(compile(s).err().unwrap().to_string(), why, "{s}");
    }
    let (s, mut p) = read_mm(DB)?;
    p.rows.push(vec!["fact".into(), "fact".into()]);
    assert_eq!(
        Machine::from_tables(ROOT, NS, s, p)
            .err()
            .unwrap()
            .to_string(),
        "invalid-proof-line"
    );
    let (mut s, p) = read_mm(DB)?;
    s.rows[0].clear();
    assert!(Machine::from_tables(ROOT, NS, s, p).is_err());
    Ok(())
}

#[test]
fn typecode_is_a_literal_even_when_it_looks_like_a_slot() -> Result<()> {
    let s = "$c {slot:v0} wff A $. $v x $. fx $f wff x $. ax $a {slot:v0} x $. a $a wff A $.
        good $p {slot:v0} A $= a ax $. bad $p A A $= a ax $.";
    let m = compile(s)?;
    assert!(m.verify("good")?.valid);
    let bad = m.verify("bad")?;
    assert_eq!(bad.reason, "claim-mismatch");
    assert_eq!(bad.failure["derived"], "{slot:v0} A");
    Ok(())
}

#[test]
fn deep_stack_and_first_failure() -> Result<()> {
    use std::fmt::Write;
    let mut text = String::from("$c A $. t0 $a A $. ");
    for i in 1..=2048 {
        write!(&mut text, "t{i} $p A $= t{} $. ", i - 1).unwrap();
    }
    let m = compile(&text)?;
    let report = m.verify("t2048")?;
    assert!(report.valid);
    assert_eq!((report.work.steps, report.work.proofs), (2048, 2048));
    let r = m.check_script("t2048", &script("t2048 t2047"))?;
    assert_eq!(r.reason, "self-reference");
    assert_eq!((r.work.steps, r.work.proofs), (1, 1));
    Ok(())
}

#[test]
fn sampling_preserves_occurrences_and_complete_rng_state() -> Result<()> {
    let m = Machine::load(ROOT, NS)?;
    let b = Bundle::load(ROOT)?;
    let e = b.engine()?;
    let root = e.id("examples/proposal.vocabulary")?;
    let mut total = 0;
    let mut first = [0; 4];
    let mut accepted = [0; 4];
    for seed in 0..1000 {
        let mut actual = PyRandom::new(seed);
        let mut native = actual.clone();
        let mut reference = actual.clone();
        let mut tries = 0;
        let expected = loop {
            let (pair, trace) = e.traced(root, &mut native);
            reference.below(1);
            let i = reference.below(4);
            assert_eq!(trace.children[0].row, i);
            if tries == 0 {
                first[i] += 1
            }
            tries += 1;
            if i != 0 {
                accepted[i] += 1;
                break pair;
            }
        };
        let (r, n) = m.draw("test", &mut actual, 100)?;
        assert_eq!(n, tries);
        assert_eq!(r.nodes.rows[0][3], expected[0].split_once(' ').unwrap().0);
        assert_eq!(actual.state(), native.state());
        assert_eq!(actual.state(), reference.state());
        total += n;
    }
    assert!(first.iter().all(|&c| c > 0));
    assert_eq!(accepted[0], 0);
    assert!(accepted[1..].iter().all(|&c| c > 0));
    let mut none = PyRandom::new(42);
    assert!(m.draw("test", &mut none, 0).is_err());
    assert_eq!(none.state(), PyRandom::new(42).state());
    println!("1000 seeds, {total} proposals, first {first:?}, accepted {accepted:?}");
    Ok(())
}

#[test]
fn all_pairs_in_a_tree_of_equal_hypotheses() -> Result<()> {
    // Independent oracle: ancestry is a path prefix, with no block intervals.
    use std::fmt::Write;
    fn branch(db: &mut String, paths: &mut Vec<String>, path: String, depth: usize) {
        writeln!(db, "${{ h{path} $e A $. t{path} $p A $= h{path} $.").unwrap();
        paths.push(path.clone());
        if depth > 0 {
            for child in ["l", "r"] {
                branch(db, paths, format!("{path}{child}"), depth - 1);
            }
        }
        db.push_str("$}\n");
    }
    let mut db = String::from("$c A $.\n");
    let mut paths = vec![];
    branch(&mut db, &mut paths, "s".into(), 4);
    let machine = compile(&db)?;
    assert!(machine.verify_all()?.valid);
    let mut counts = [0; 3];
    for (i, caller) in paths.iter().enumerate() {
        for (j, owner) in paths.iter().enumerate() {
            let report = machine.check_script(&format!("t{caller}"), &[format!("h{owner}")])?;
            let index = if caller.starts_with(owner) {
                0
            } else if j > i {
                1
            } else {
                2
            };
            assert_eq!(
                report.reason,
                ["ok", "forward-reference", "inactive-hypothesis"][index],
                "{caller} / {owner}"
            );
            assert_eq!(report.valid, index == 0);
            assert_eq!(report.nodes.rows.len(), usize::from(index == 0));
            counts[index] += 1;
        }
    }
    assert_eq!(counts, [129, 465, 367]);
    println!(
        "31 x 31 references, {} valid, {} forward, {} expired",
        counts[0], counts[1], counts[2]
    );
    Ok(())
}
