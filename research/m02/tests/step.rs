use ontog::PyRandom;
use ontog_m02::Machine;
use ontog_wd1::Bundle;
use std::io::Result;

#[test]
fn matching_the_conclusion_does_not_validate_the_step() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    let good = m.verify("mp", "|- w")?;
    let bad = m.verify("mp-wrong", "|- w")?;
    assert!(good.valid);
    assert!(!bad.valid);
    assert_eq!(good.bindings, bad.bindings);
    assert_eq!(bad.bindings.rows, [["P", "wff u"], ["Q", "wff w"]]);
    assert_eq!(bad.reason, "essential-mismatch");
    assert_eq!(bad.witness["label"], "implication");
    assert_eq!(bad.witness["slot"], "4");
    assert_eq!(bad.witness["position"], "2");
    assert_eq!(bad.witness["expected-token"], "u");
    assert_eq!(bad.witness["received-token"], "v");
    assert!(bad.output.is_none());
    assert_eq!((bad.before, bad.after, bad.work.conclusions), (4, 4, 0));
    assert_eq!(m.verify("mp", "|- v")?.reason, "claim-mismatch");
    assert!(m.verify("mixed", "|- w")?.valid);
    assert_eq!(m.check("mixed-grouped")?.witness["slot"], "3");
    Ok(())
}

#[test]
fn only_the_required_suffix_is_read() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    let mut s = m.stack()?;
    for _ in 0..10_000 {
        s.push("wff T")?;
    }
    for t in ["wff u", "wff v"] {
        s.push(t)?;
    }
    let syntax = m.apply("wi", "none", &mut s)?;
    assert_eq!(s.top(), Some("wff ( u -> v )"));
    assert_eq!((syntax.after, syntax.work.premises), (10_001, 0));
    for t in ["wff w", "|- ( u -> v )", "|- ( ( u -> v ) -> w )"] {
        s.push(t)?;
    }
    let before = s.table().clone();
    assert_eq!(
        m.apply("separate", "uw", &mut s)?.reason,
        "disjoint-failure"
    );
    assert_eq!(s.table(), &before);
    let r = m.apply("separate", "uw-vw", &mut s)?;
    assert_eq!(r.work.visits, m.check("dv-ok")?.work.visits);
    assert_eq!(r.output.as_deref(), Some("|- w"));
    assert_eq!(s.top(), Some("|- w"));
    assert_eq!(&s.table().rows[..10_000], &before.rows[..10_000]);
    assert_eq!(s.table().rows.len(), 10_001);
    assert_eq!(m.apply("unit", "none", &mut s)?.after, 10_002);
    assert_eq!(s.top(), Some("|- T"));
    Ok(())
}

#[test]
fn first_counterexample_and_whole_token_equality() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    for (name, n, d) in [
        ("short", 0, 0),
        ("bad-type", 0, 0),
        ("mp-first", 1, 0),
        ("mp-wrong", 2, 0),
        ("both", 0, 1),
        ("dv-overlap", 0, 1),
    ] {
        let r = m.check(name)?;
        assert_eq!(
            (r.work.premises, r.work.obligations, r.work.conclusions),
            (n, d, 0)
        );
    }
    for (last, ok) in [
        (" |-  ( u\t -> w )  ", true),
        ("|- ( u -> w", false),
        ("|- ( u -> w ) T", false),
        ("|- ( u ->w )", false),
    ] {
        let mut s = m.stack()?;
        for t in ["wff u", "wff w", "|- u", last] {
            s.push(t)?;
        }
        let r = m.apply("mp", "none", &mut s)?;
        assert_eq!(r.valid, ok);
    }
    let mut s = m.stack()?;
    for t in ["wff u", "wff w", "|- v"] {
        s.push(t)?;
    }
    s.push(&"wff u ".repeat(100_000))?;
    let r = m.apply("mp", "none", &mut s)?;
    assert_eq!(r.work.visits, m.check("mp-first")?.work.visits);
    assert_eq!(r.witness["label"], "premise");
    for (rule, context) in [("bogus", "none"), ("mp", "bogus")] {
        assert!(m.apply(rule, context, &mut s).is_err());
        assert_eq!(s.table().rows.len(), 4);
    }
    Ok(())
}

// Compute the first hit from native occurrence indices, not the assertion reader.
#[test]
fn preserve_full_traces_multiplicity_and_following_draw() -> Result<()> {
    let m = Machine::load("target/deployment", "examples")?;
    let b = Bundle::load("target/deployment")?;
    let e = b.engine()?;
    let vocabulary = ["u", "v", "v", "w", "( u -> v )", "T", "P"];
    let mask = [1u8, 2, 2, 4, 3, 0, 8];
    for (sampler, root) in [
        ("mp", "consistent"),
        ("separate", "consistent"),
        ("guess", "independent"),
    ] {
        let id = e.id(&format!("examples/{root}.vocabulary"))?;
        let mut proposals = 0;
        for seed in 0..1000 {
            let mut native = PyRandom::new(seed);
            let mut manual = native.clone();
            let mut actual = native.clone();
            let mut attempts = 0;
            let (p, q) = loop {
                attempts += 1;
                assert!(attempts < 128);
                let (_, t) = e.traced(id, &mut native);
                manual.below(1);
                let x = manual.below(7);
                let y = manual.below(7);
                assert_eq!([t.children[0].row, t.children[1].row], [x, y]);
                let accepted = match sampler {
                    "guess" => {
                        let z = manual.below(7);
                        assert_eq!(t.children[2].row, z);
                        vocabulary[x] == vocabulary[z]
                    }
                    "separate" => {
                        let (a, b) = (mask[x], mask[y]);
                        a == 0 || b == 0 || ((a | b) & 8 == 0 && a & b == 0)
                    }
                    _ => true,
                };
                if accepted {
                    break (vocabulary[x], vocabulary[y]);
                }
            };
            let (r, n) = m.draw(sampler, &mut actual, 128)?;
            assert!(r.valid);
            assert_eq!(r.output, Some(format!("|- {q}")));
            assert_eq!(r.bindings.rows[0][1], format!("wff {p}"));
            assert_eq!(r.bindings.rows[1][1], format!("wff {q}"));
            assert_eq!(attempts, n);
            assert_eq!(actual.state(), native.state());
            assert_eq!(actual.state(), manual.state());
            assert_eq!(e.draw(id, &mut actual), e.draw(id, &mut native));
            proposals += n;
        }
        println!("{sampler}: {proposals} proposals, 1000 first hits, RNG states and following draws matched");
    }
    let mut zero = PyRandom::new(42);
    assert!(m.draw("guess", &mut zero, 0).is_err());
    assert_eq!(zero.state(), PyRandom::new(42).state());
    let mut first = zero.clone();
    e.draw(e.id("examples/independent.vocabulary")?, &mut first);
    assert!(m.draw("guess", &mut zero, 1).is_err());
    assert_eq!(zero.state(), first.state());
    Ok(())
}
