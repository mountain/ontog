use ontog::PyRandom;
use ontog_m06::Machine;
use ontog_wd1::Bundle;
use std::io::Result;

const ROOT: &str = "target/deployment";
const NS: &str = "examples";
fn words(s: &str) -> Vec<String> {
    s.split_ascii_whitespace().map(str::to_owned).collect()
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

fn doubled(depth: u32, save: bool) -> String {
    let branch = format!("A{}", "B".repeat(depth as usize));
    let steps = if save {
        format!("{branch}ZDC")
    } else {
        format!("{branch}{branch}C")
    };
    format!(
        "$c wff A $. $v x $. fx $f wff x $. a $a wff A $. dup $a wff x x $.
        ${{ hx $e wff x $. drop $a wff A $. $}} test $p wff A $= ( a dup drop ) {steps} $."
    )
}

#[test]
fn deep_token_paths_are_local_in_both_encodings() -> Result<()> {
    let depth = usize::BITS - 4;
    let width = 1usize << depth;
    let d = depth as usize;
    for save in [true, false] {
        let m = Machine::from_mm(ROOT, NS, &doubled(depth, save))?;
        let r = m.verify("test")?;
        assert!(r.valid);
        let n = r.nodes.rows.len() - 1;
        assert_eq!(r.value_id(d + 1)?, r.value_id(n)?);
        assert_eq!(r.len(n)?, width + 1);
        assert_eq!(r.unique_nodes(), d + 2);
        assert_eq!(r.unique_values(), d + 1);
        assert_eq!(r.render(n + 1, 2)?, "wff A");
        assert!(r.render(n, 1_000_000).is_err());
        assert!(r.token(n, width + 1).is_err());
        assert!(r.trace(0, 0).is_err());
        assert!(r.trace(n, width + 1).is_err());
        assert_eq!(r.token(n, width)?, "A");
        assert_eq!(r.token(n, 0)?, "wff");
        let left = r.trace(n, 1)?;
        let right = r.trace(n, width)?;
        for (path, slot) in [(&left, "1"), (&right, "2")] {
            assert_eq!(path.rows.len(), d + 1 + usize::from(save));
            let args = path.select(&[("via", "argument")], "slot")?;
            assert_eq!(args, vec![slot; d]);
            assert_eq!(path.rows[0][3] == "recall", save);
            assert_eq!(
                path.rows.last().unwrap()[0],
                if save {
                    "1".into()
                } else {
                    (d + 2).to_string()
                }
            );
        }
        assert_eq!(r.sites.rows.len(), 2 * d + 1);
        assert_eq!(
            m.placements(&r)?.rows.len(),
            if save { 2 * d + 1 } else { 4 * d + 1 }
        );
        let structure = m.inspect(&r)?;
        assert_eq!(
            structure.select(&[("pattern", "hx")], "length")?,
            [width.to_string()]
        );
        let (_, seq, typed) = r.relations()?;
        assert_eq!(seq.rows.len(), d + 2);
        assert_eq!(typed.rows.len(), d + 1);
        for row in &seq.rows[2..] {
            assert_eq!(row[3], row[4])
        }
    }
    Ok(())
}

#[test]
fn overflow_is_a_resource_error_not_a_failed_proof() -> Result<()> {
    let m = Machine::from_mm(ROOT, NS, &doubled(usize::BITS, true))?;
    let e = m.verify("test").unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::Other);
    assert!(e.to_string().contains("token count"));
    Ok(())
}

#[test]
fn late_difference_reports_the_first_wrong_token_without_rendering() -> Result<()> {
    let d = usize::BITS - 4;
    let text = format!(
        "$c wff A B C $. $v x $. fx $f wff x $. a $a wff A $. dup $a wff x x $.
        tail $a wff x B $. ${{ expected $e wff x C $. drop $a wff A $. $}}
        test $p wff A $= ( a dup tail drop ) A{}ZECD $.",
        "B".repeat(d as usize)
    );
    let r = Machine::from_mm(ROOT, NS, &text)?.verify("test")?;
    assert!(!r.valid);
    assert_eq!(r.reason, "essential-mismatch");
    assert_eq!(r.failure["position"], ((1usize << d) + 1).to_string());
    assert_eq!(r.failure["expected-token"], "C");
    assert_eq!(r.failure["received-token"], "B");
    assert_eq!(r.failure["height"], "2");
    assert_eq!(
        r.trace(r.nodes.rows.len(), (1usize << d) + 1)?.rows[0][4],
        "2"
    );
    assert_eq!(r.unique_nodes(), d as usize + 6);
    Ok(())
}

#[test]
fn unused_proof_does_not_allocate_values_or_decode_steps() -> Result<()> {
    let txt = doubled(usize::BITS, true) + " small $p wff A $= a $.";
    let m = Machine::from_mm(ROOT, NS, &txt)?;
    let r = m.verify("small")?;
    assert_eq!(r.entered, ["small"]);
    assert_eq!(r.unique_nodes(), 2);
    assert_eq!(r.unique_values(), 1);
    assert_eq!(r.expansions.rows.len(), 1);
    assert!(m.verify_all().is_err());
    Ok(())
}

#[test]
fn shifted_repetitions_keep_only_the_original_construction() -> Result<()> {
    let k = (usize::BITS / 2 - 2) as usize;
    let text = format!(
        "$c wff A B $. $v x $. fx $f wff x $. a $a wff A $. dup $a wff x x $.
        tail $a wff x B $. ${{ required $e wff x $. drop $a wff A $. $}}
        test $p wff A $= ( a dup tail drop ) A{0}C{0}ZED $.",
        "B".repeat(k)
    );
    let r = Machine::from_mm(ROOT, NS, &text)?.verify("test")?;
    assert!(r.valid);
    assert_eq!(r.unique_nodes(), 2 * k + 4);
    let n = 1usize << k;
    let node = r.nodes.rows.len() - 1;
    assert_eq!(r.len(node)?, (n + 1) * n + 1);
    assert_eq!(r.token(node, n + 1)?, "B");
    assert_eq!(r.token(node, (n + 1) * n)?, "B");
    assert_eq!(r.checks.rows.len(), 2);
    assert_eq!(r.comparisons.rows.len(), 2);
    Ok(())
}

#[test]
fn wide_literal_and_empty_slots_keep_original_positions() -> Result<()> {
    let row = (0..1024)
        .map(|i| format!("k{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let text = format!(
        "$c wff {row} $. $v x $. fx $f wff x $. empty $a wff $. wide $a wff x x {row} $.
        test $p wff {row} $= empty wide $."
    );
    let r = Machine::from_mm(ROOT, NS, &text)?.verify("test")?;
    assert!(r.valid);
    assert_eq!(r.token(2, 1024)?, "k1023");
    assert_eq!(r.trace(2, 1024)?.rows[0][4], "1026");
    Ok(())
}

#[test]
fn empty_slots_before_an_almost_maximal_image_do_not_overflow() -> Result<()> {
    // Derive length 2^BITS - 2 without constructing a long statement.
    let text = format!(
        "$c wff A $. $v x y $. fx $f wff x $. fy $f wff y $.
        empty $a wff $. grow $a wff x x A A $. prefix $a wff x x y $.
        ${{ required $e wff x $. drop $a wff A $. $}}
        test $p wff A $= ( empty grow prefix drop ) AA{}CZED $.",
        "B".repeat((usize::BITS - 1) as usize)
    );
    let r = Machine::from_mm(ROOT, NS, &text)?.verify("test")?;
    assert!(r.valid);
    let n = r.nodes.rows.len() - 2;
    assert_eq!(r.len(n)?, usize::MAX);
    let path = r.trace(n, usize::MAX - 1)?;
    assert_eq!(path.rows[0][4], "3");
    assert_eq!(path.rows[0][5], "y");
    assert_eq!(path.rows[1][4], "4");
    Ok(())
}
