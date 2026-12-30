use ontog::PyRandom;
use ontog_m07::Machine;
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
    let prior = ontog_m06::Machine::load(ROOT, NS)?;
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
            let input=format!("$c |- T $. fact $a |- T $. ${{ left $e |- T $. right $e |- T $. merge $a |- T $. $}} ${{ old $e |- T $. lemma $p |- T $= ( merge ) AZCB $. $}} ${{ fresh $e |- T $. test $p |- T $= {} $. $}}",pair[0]);
            let replay = m.stream(&input);
            assert_eq!(replay.is_ok(), slot != 0);
            if replay.is_ok() {
                accepted[slot] += 1;
                break pair;
            }
        };
        let (got, n) = m.draw("test", &mut actual, 100)?;
        let expected = prior.check_script("test", &words(&hit[0]))?;
        assert!(got.valid && expected.valid);
        assert_eq!(got.nodes, expected.nodes);
        assert_eq!(got.reads, expected.reads);
        assert_eq!(got.saves, expected.saves);
        assert_eq!(tries, n);
        assert_eq!(actual.state(), native.state());
        assert_eq!(actual.state(), oracle.state());
        attempts += tries;
    }
    assert_eq!(accepted, [0, 332, 325, 343]);
    assert_eq!(attempts, 1310);
    let mut none = PyRandom::new(4);
    assert!(m.draw("test", &mut none, 0).is_err());
    assert_eq!(none.state(), PyRandom::new(4).state());
    println!("1000 seeds, {attempts} attempts, accepted {accepted:?}");
    Ok(())
}
