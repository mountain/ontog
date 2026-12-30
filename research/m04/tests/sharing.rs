use ontog::PyRandom;
use ontog_m04::Machine;
use ontog_wd1::Bundle;
use std::io::Result;

const ROOT: &str = "target/deployment";
const NS: &str = "examples";
const NATIVE: &str = "$c |- T $. fact $a |- T $.
${ left $e |- T $. right $e |- T $. merge $a |- T $. $}
${ old $e |- T $. lemma $p |- T $= ( merge ) AZCB $. $}
${ fresh $e |- T $. test $p |- T $= ( lemma merge ) AZBDCDC $. $}";
const PAIR: &str = "$c A $. fact $a A $. ${ x $e A $. y $e A $. join $a A $. $}
test $p A $= ( fact join ) AZCB $.";
fn words(s: &str) -> Vec<String> {
    s.split_ascii_whitespace().map(str::to_owned).collect()
}
fn load(s: &str) -> Result<Machine> {
    Machine::from_mm(ROOT, NS, s)
}

#[test]
fn same_slot_in_suspended_caller_and_callee() -> Result<()> {
    let m = Machine::load(ROOT, NS)?;
    let other = load(NATIVE)?;
    assert_eq!(m.source(), other.source());
    let r = m.verify("test")?;
    let q = other.verify("test")?;
    assert!(r.valid && q.valid);
    assert_eq!(r.nodes, q.nodes);
    assert_eq!(r.saves, q.saves);
    assert_eq!(r.reads, q.reads);
    assert_eq!(r.dependencies, q.dependencies);
    assert_eq!(r.entered, ["test", "lemma"]);
    assert_eq!((r.letters, r.headers, r.work.steps), (11, 3, 9));
    assert_eq!(
        r.saves.rows,
        [
            ["test", "3", "1", "2", "1", "1"],
            ["lemma", "2", "1", "2", "2", "2"]
        ]
    );
    assert_eq!(
        r.reads.rows,
        [
            ["lemma", "2", "1", "2", "3", "3", "1"],
            ["test", "3", "1", "3", "4", "6", "1"],
            ["test", "3", "1", "5", "6", "8", "1"]
        ]
    );
    let history = m.history(&r)?;
    assert_eq!(history.column("source")?, ["2", "1", "1"]);
    assert_eq!(history.column("node")?, ["3", "6", "8"]);
    let support = m.support(&r)?;
    assert_eq!(
        support.select(&[("role", "reuse")], "label")?,
        ["old", "fresh", "fresh"]
    );
    assert_eq!(support.select(&[("consumer", "9")], "node")?, ["7", "8"]);
    let all = m.verify_all()?;
    assert!(all.valid);
    assert_eq!(all.entered, ["lemma", "test"]);
    assert_eq!(all.work.hits, 1);
    assert_eq!(m.history(&all)?.column("source")?, ["1", "4", "4"]);
    // No slot survives the request or leaks from the already checked lemma.
    let bad = m.check_script("test", &words("( lemma merge ) ABDC"))?;
    assert_eq!(bad.reason, "unknown-index");
    assert_eq!(bad.entered, ["test", "lemma"]);
    assert_eq!(bad.saves.column("theorem")?, ["lemma"]);
    assert_eq!(bad.failure["offset"], "3");
    assert_eq!(m.verify("test")?.saves, r.saves);
    Ok(())
}

#[test]
fn read_twice_before_consuming_and_save_a_read() -> Result<()> {
    let m = load(PAIR)?;
    let r = m.check_script("test", &words("( fact join ) AZCCBB"))?;
    assert!(r.valid);
    assert_eq!(r.reads.column("before")?, ["1", "2"]);
    assert_eq!(r.reads.column("node")?, ["2", "3"]);
    assert_eq!(m.history(&r)?.column("source")?, ["1", "1"]);
    assert_eq!(
        r.dependencies.select(&[("consumer", "4")], "node")?,
        ["2", "3"]
    );
    assert_eq!(
        r.dependencies.select(&[("consumer", "5")], "node")?,
        ["1", "4"]
    );
    let alias = m.check_script("test", &words("( fact join ) AZCZBDB"))?;
    assert!(alias.valid);
    assert_eq!(alias.saves.column("source")?, ["1", "2"]);
    assert_eq!(alias.saves.column("root")?, ["1", "1"]);
    assert_eq!(
        alias.dependencies.select(&[("role", "reuse")], "node")?,
        ["1", "2"]
    );
    assert_eq!(alias.work.steps, 5);
    let failure = m.check_script("test", &words("( fact join ) AZB"))?;
    assert_eq!(failure.reason, "stack-underflow");
    assert_eq!(failure.failure["height"], "1");
    assert_eq!(failure.nodes.rows.len(), 1);
    assert_eq!(failure.saves.rows.len(), 1);
    assert!(failure.completed.rows.is_empty());
    Ok(())
}

#[test]
fn unused_header_checked_but_no_unneeded_proofs_or_suffix() -> Result<()> {
    let db = "$c A B $. ax $a A $. ${ h $e A $. $} bad $p B $= ( ax ) A $.
        target $p A $= ( ax bad ) A $.";
    let m = load(db)?;
    let r = m.verify("target")?;
    assert!(r.valid);
    assert_eq!((r.work.proofs, r.headers, r.letters), (1, 2, 1));
    assert_eq!(m.verify_all()?.reason, "claim-mismatch");
    let bad = m.check_script("target", &words("( ax h ) A"))?;
    assert_eq!(bad.reason, "inactive-hypothesis");
    assert_eq!(bad.failure["header"], "h");
    assert_eq!((bad.letters, bad.work.steps), (0, 0));
    let m = load(PAIR)?;
    let early = m.check_script(
        "test",
        &words(&format!("( join ) A{}", "Y".repeat(100_000))),
    )?;
    assert_eq!(early.reason, "stack-underflow");
    assert_eq!(early.letters, 1);
    let huge = m.check_script(
        "test",
        &words(&format!("( fact ) {}A", "Y".repeat(100_000))),
    )?;
    assert_eq!(huge.reason, "unknown-index");
    assert_eq!(huge.letters, 1);
    let plain = m.check_script("test", &words("fact @1 join"))?;
    assert_eq!(plain.reason, "unknown-label");
    assert!(m.check_script("test", &words("( fact ) AZ"))?.valid);
    Ok(())
}

#[test]
fn all_short_codes_against_a_height_model() -> Result<()> {
    // Only A (push), B (consume two and produce one), C (read the first
    // save), and Z. Every formula is A. No verifier data is used by this model.
    fn valid(code: &str) -> bool {
        let (mut height, mut saved, mut after_digit) = (0usize, false, false);
        for ch in code.bytes() {
            match ch {
                b'A' => height += 1,
                b'B' if height >= 2 => height -= 1,
                b'C' if saved => height += 1,
                b'Z' if after_digit => saved = true,
                _ => return false,
            }
            after_digit = ch != b'Z';
        }
        height == 1
    }
    let m = load(PAIR)?;
    let mut script = words("( fact join ) A");
    let (mut count, mut yes) = (0, 0);
    for n in 1..=6 {
        for number in 0..4usize.pow(n) {
            let s = (0..n)
                .map(|k| b"ABCZ"[(number >> (2 * k)) & 3] as char)
                .collect::<String>();
            let wanted = valid(&s);
            script[4] = s;
            let got = m.check_script("test", &script)?;
            assert_eq!(got.valid, wanted, "{script:?}: {}", got.reason);
            count += 1;
            yes += usize::from(wanted);
        }
    }
    assert_eq!(count, 5460);
    println!("{count} short codes, {yes} accepted");
    Ok(())
}

#[test]
fn sampling_preserves_the_native_occurrences() -> Result<()> {
    let m = Machine::load(ROOT, NS)?;
    let bundle = Bundle::load(ROOT)?;
    let e = bundle.engine()?;
    let id = e.id("examples/proposal.vocabulary")?;
    let mut accepted = [0; 4];
    let mut attempts = 0;
    for seed in 0..1000 {
        let mut actual = PyRandom::new(seed);
        let mut native = actual.clone();
        let mut oracle = actual.clone();
        let mut tries = 0;
        let hit = loop {
            let (pair, trace) = e.traced(id, &mut native);
            oracle.below(1);
            let slot = oracle.below(4);
            assert_eq!(slot, trace.children[0].row);
            tries += 1;
            if slot != 0 {
                accepted[slot] += 1;
                break pair;
            }
        };
        let (got, n) = m.draw("test", &mut actual, 100)?;
        let expected = m.check_script("test", &words(&hit[0]))?;
        assert!(got.valid && expected.valid);
        assert_eq!(got.nodes, expected.nodes);
        assert_eq!(got.reads, expected.reads);
        assert_eq!(got.saves, expected.saves);
        assert_eq!(tries, n);
        assert_eq!(actual.state(), native.state());
        assert_eq!(actual.state(), oracle.state());
        attempts += tries;
    }
    assert!(accepted[1..].iter().all(|&c| c > 0));
    let mut none = PyRandom::new(4);
    assert!(m.draw("test", &mut none, 0).is_err());
    assert_eq!(none.state(), PyRandom::new(4).state());
    println!("1000 seeds, {attempts} attempts, accepted {accepted:?}");
    Ok(())
}
