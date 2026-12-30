use ontog_m06::Machine;
use std::io::Result;

fn load(text: &str) -> Result<Machine> {
    Machine::from_mm("target/deployment", "examples", text)
}

#[test]
fn reused_arguments_still_need_the_current_disjointness_context() -> Result<()> {
    let m = load(
        "$c wff $. $v x y $. fx $f wff x $. fy $f wff y $.
         twice $a wff x x $.
         ${ $d x y $. apart $a wff x y $. $}
         ${ $d x y $. first $p wff x x y y $= fx twice fy twice apart $. $}
         ${ $d y x $. second $p wff x x y y $= ( twice apart ) ACBCD $. $}
         later $p wff x x y y $= fx twice fy twice apart $.",
    )?;
    let r = m.verify_all()?;
    assert_eq!(r.completed.column("theorem")?, ["first", "second"]);
    assert_eq!(
        r.expansions.select(&[("pattern", "apart")], "path")?,
        ["build", "reuse"]
    );
    // Both images are available again, but the last theorem has no $d.
    assert_eq!(
        r.expansions.select(&[("pattern", "twice")], "path")?,
        ["build", "build", "reuse", "reuse", "reuse", "reuse"]
    );
    assert!(!r.valid);
    assert_eq!(r.reason, "disjoint-failure");
    assert_eq!(r.failure["theorem"], "later");
    assert_eq!(r.failure["reference"], "apart");
    assert_eq!(r.failure["height"], "2");
    Ok(())
}

#[test]
fn reused_expected_premise_is_compared_with_the_current_stack() -> Result<()> {
    let m = load(
        "$c wff A B $. $v x $. fx $f wff x $.
         a $a wff A $. alt $a wff A $. b $a wff B $.
         ${ required $e wff x $. keep $a wff x $. $}
         first $p wff A $= a alt keep $.
         second $p wff A $= ( a keep ) AZCB $.
         later $p wff A $= alt b keep $.",
    )?;
    let r = m.verify_all()?;
    assert_eq!(r.completed.column("theorem")?, ["first", "second"]);
    assert_eq!(
        r.expansions.select(&[("pattern", "keep")], "path")?,
        ["build", "reuse"]
    );
    // The claimed conclusion is still A. Only the supplied premise changed.
    assert!(!r.valid);
    assert_eq!(r.reason, "essential-mismatch");
    assert_eq!(r.failure["theorem"], "later");
    assert_eq!(r.failure["label"], "required");
    assert_eq!(r.failure["expected-token"], "A");
    assert_eq!(r.failure["received-token"], "B");
    assert_eq!(r.failure["height"], "2");
    Ok(())
}

#[test]
fn identical_images_keep_local_producers_and_repeated_positions() -> Result<()> {
    let m = load(
        "$c wff A B $. $v x y $. fx $f wff x $. fy $f wff y $.
         a $a wff A B $. alt $a wff A B $. triple $a wff x y x $.
         first $p wff A B A B A B $= a alt triple $.
         second $p wff A B A B A B $= alt a triple $.",
    )?;
    let r = m.verify_all()?;
    assert!(r.valid);
    let triple = [("pattern", "triple")];
    assert_eq!(r.expansions.select(&triple, "path")?, ["build", "reuse"]);
    let instances = r.expansions.select(&triple, "instance")?;
    assert_eq!(instances[0], instances[1]);

    let sites = m.placements(&r)?;
    let bodies = r.bindings.column("body")?;
    assert_eq!(bodies.len(), 4);
    assert!(bodies.iter().all(|b| *b == bodies[0]));
    for (node, x, y) in [("3", "1", "2"), ("6", "4", "5")] {
        let frame = [("node", node)];
        assert_eq!(r.bindings.select(&frame, "formal")?, ["x", "y"]);
        assert_eq!(r.bindings.select(&frame, "producer")?, [x, y]);
        assert_eq!(sites.select(&frame, "position")?, ["1", "2", "3"]);
        assert_eq!(sites.select(&frame, "formal")?, ["x", "y", "x"]);
        assert_eq!(sites.select(&frame, "producer")?, [x, y, x]);
        assert_eq!(sites.select(&frame, "body")?, [bodies[0]; 3]);
    }
    Ok(())
}

#[test]
fn different_bindings_can_share_a_result_without_sharing_sites() -> Result<()> {
    let m = load(
        "$c wff A B $. $v x y $. fx $f wff x $. fy $f wff y $.
         a $a wff A $. b $a wff B $. ab $a wff A B $. empty $a wff $.
         cat $a wff x y $.
         first $p wff A B $= a b cat $.
         second $p wff A B $= ab empty cat $.",
    )?;
    let r = m.verify_all()?;
    assert!(r.valid);
    let cat = [("pattern", "cat")];
    assert_eq!(r.expansions.select(&cat, "path")?, ["build", "build"]);
    let instances = r.expansions.select(&cat, "instance")?;
    let results = r.expansions.select(&cat, "value")?;
    assert_ne!(instances[0], instances[1]);
    assert_eq!(results[0], results[1]);

    let sites = m.placements(&r)?;
    let y = [("formal", "y")];
    assert_eq!(sites.select(&y, "producer")?, ["2", "5"]);
    let first = sites.select(&y, "first")?;
    let end = sites.select(&y, "end")?;
    assert_ne!(first[0], end[0]);
    assert_eq!(first[1], end[1]);
    assert_eq!(end[0], end[1]);
    Ok(())
}
