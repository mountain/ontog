//! A second timing control. Keep each stack live between measurements.
//! Accepted conclusions stay in the prefix, failed applications preserve the suffix.
use ontog_m02::Machine;
use serde_json::json;
use std::{io::Result, time::Instant};
fn main() -> Result<()> {
    let m = Machine::load(std::env::args().nth(1).unwrap(), "examples")?;
    let mut controls = Vec::new();
    for base in [0, 16384] {
        for pass in [true, false] {
            let mut stack = m.stack()?;
            for _ in 0..base {
                stack.push("wff T")?;
            }
            controls.push((base, pass, stack));
        }
    }
    for i in 0..=256 {
        for (base, pass, s) in &mut controls {
            if *pass || i == 0 {
                for expr in [
                    "wff u",
                    "wff w",
                    "|- u",
                    if *pass { "|- u" } else { "|- v" },
                ] {
                    s.push(expr)?;
                }
            }
            let start = Instant::now();
            let r = m.apply("many", "none", s)?;
            let ns = start.elapsed().as_nanos();
            assert_eq!(r.valid, *pass);
            assert_eq!(r.before, *base + 4 + if *pass { i } else { 0 });
            assert_eq!(r.after, if *pass { r.before - 3 } else { r.before });
            if i > 0 {
                println!(
                    "{}",
                    json!({"base":base,"pass":pass,"ns":ns,"visits":r.work.visits,"index":i})
                );
            }
        }
        controls.rotate_left(1);
    }
    Ok(())
}
