use ontog_m06::Machine;
use std::io::Result;
const ROOT: &str = "target/deployment";
const EXAMPLE: &str = include_str!("../examples/regroup.mm");
#[test]
fn a_single_join_retrieves_the_current_use_and_original_evidence() -> Result<()> {
    let m = Machine::from_mm(ROOT, "examples", EXAMPLE)?;
    let r = m.verify("tiny")?;
    assert!(r.valid);
    let full = m.justifications(&r)?;
    assert_eq!(full.rows.len(), 8);
    let row = m.justification(&r, 6)?;
    assert_eq!(row.rows, [full.rows[5].clone()]);
    assert_eq!(row.column("path")?, ["reuse"]);
    assert_eq!(row.column("origin")?, ["3"]);
    assert_eq!(row.column("offset")?, ["3"]);
    assert!(m.justification(&r, 0).is_err());
    assert!(m.justification(&r, 9).is_err());
    // Each replay starts from an empty memo.
    assert_eq!(m.verify("tiny")?.equalities, r.equalities);
    Ok(())
}

#[test]
fn two_origins_can_supply_the_same_proved_interval_in_different_frames() -> Result<()> {
    let db = "$c wff A B C $. $v x y $. fx $f wff x $. fy $f wff y $.
        a $a wff A $. b $a wff B $. c $a wff C $. cat $a wff x y $.
        ${ h $e wff x $. drop $a wff A $. $}
        first $p wff A $= a b cat c cat a b c cat cat drop $.
        second $p wff A $= a b c cat cat a b cat c cat drop $.";
    let m = Machine::from_mm(ROOT, "examples", db)?;
    let r = m.verify_all()?;
    assert!(r.valid);
    let (first, second) = (&r.checks.rows[0], &r.checks.rows[2]);
    assert_eq!(first[6], second[7]);
    assert_eq!(first[7], second[6]);
    assert_ne!(first[3], second[3]);
    assert_ne!(first[5], second[5]);
    assert_eq!(first[9], second[9]);
    assert_eq!(
        r.comparisons.select(&[("request", "3")], "path")?,
        ["reuse"]
    );
    let sub = m.verify("second")?;
    assert_eq!(sub.comparisons.rows[0][6], "split");
    Ok(())
}

#[test]
fn true_rotation_with_a_single_wrong_final_token() -> Result<()> {
    let k = (usize::BITS / 2 - 2) as usize;
    let n = 1usize << k;
    let script = format!("A{0}ZC{0}HHDZ{1}EGF", "B".repeat(k), "BIE".repeat(k - 1));
    let text=format!("$c wff A B C $. $v x y $. fx $f wff x $. fy $f wff y $.
        a $a wff A $. dup $a wff x x $. tail $a wff x B $. head $a wff B x $. cat $a wff x y $. wrong $a wff x C $.
        ${{ hx $e wff x $. drop $a wff A $. $}}
        test $p wff A $= ( a dup tail head cat drop wrong ) {script} $.");
    let m = Machine::from_mm(ROOT, "examples", &text)?;
    let r = m.verify("test")?;
    assert!(!r.valid);
    assert_eq!(r.failure["position"], (n * (n + 1)).to_string());
    assert_eq!(r.failure["expected-token"], "B");
    assert_eq!(r.failure["received-token"], "C");
    assert_eq!(r.failure["height"], "2");
    assert_eq!(r.checks.rows[0][9], "-");
    assert!(m.justification(&r, 1)?.rows.is_empty());
    assert!(r.comparisons.rows.len() < 10_000);
    // H is the saved P. I is the saved BP. Recalling H instead of I
    // moves the first error forward, before even reaching the final C.
    let earlier = text.replace("BIE", "BHE");
    let r = Machine::from_mm(ROOT, "examples", &earlier)?.verify("test")?;
    assert_eq!(r.reason, "essential-mismatch");
    assert_eq!(r.failure["position"], (3 * n + 3).to_string());
    assert_eq!(r.failure["expected-token"], "B");
    assert_eq!(r.failure["received-token"], "A");
    Ok(())
}
