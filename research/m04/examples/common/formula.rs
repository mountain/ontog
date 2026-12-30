//! Counterexample to treating compressed proof length as the entire cost.
use super::measure;
use ontog_m04::Machine;
use serde_json::json;
use std::io::Result;

pub fn run() -> Result<()> {
    for round in 0..=7 {
        for depth in [0usize, 4, 8, 12] {
            for i in 0..=1 {
                let shared = (round + i) % 2 == 0;
                let side = format!("A{}", "B".repeat(depth));
                let code = if shared {
                    format!("{side}ZDC")
                } else {
                    format!("{side}{side}C")
                };
                let text=format!("$c wff A $. $v x $. fx $f wff x $. a $a wff A $. dup $a wff x x $. \
                    ${{ hx $e wff x $. drop $a wff A $. $}} test $p wff A $= ( a dup drop ) {code} $.");
                let machine = Machine::from_mm("target/deployment", "examples", &text)?;
                assert!(machine.verify("test")?.valid);
                let (r, sample) = measure(|| machine.verify("test"))?;
                assert!(r.valid);
                let rows = &r.nodes.rows;
                let width = 3 + (2usize << depth);
                assert_eq!(rows[rows.len() - 1][4], "wff A");
                assert_eq!(rows[rows.len() - 2][4].len(), width);
                assert_eq!(r.reads.rows.len(), usize::from(shared));
                assert_eq!(rows.len(), if shared { depth + 3 } else { 2 * depth + 3 });
                if round != 0 {
                    println!(
                        "{}",
                        json!({"round":round,"depth":depth,"shared":shared,"sample":sample,
                        "nodes":rows.len(),"width":width,"output":5,"letters":r.letters})
                    );
                }
            }
        }
    }
    Ok(())
}
