//! Measure only the in-place transition, with an already populated stack.
use super::measure;
use ontog_m02::Machine;
use serde_json::json;
use std::io::Result;
pub fn run() -> Result<()> {
    let mut argv = std::env::args().skip(1);
    let m = Machine::load(argv.next().unwrap(), "examples")?;
    let n = argv.next().unwrap().parse::<usize>().unwrap();
    let mut order = [("early", 0), ("late", n - 1), ("pass", n)];
    let mut depths = vec![0];
    if n == 2 {
        depths.push(16384);
    }
    for prefix in depths {
        for repetition in 0..=31 {
            for (mode, bad) in order {
                let mut stack = m.stack()?;
                for _ in 0..prefix {
                    stack.push("wff T")?;
                }
                stack.push("wff u")?;
                stack.push("wff w")?;
                for j in 0..n {
                    stack.push(if j == bad { "|- v" } else { "|- u" })?;
                }
                let (r, cost) = measure(|| m.apply("many", "none", &mut stack))?;
                assert_eq!(r.valid, bad == n);
                assert_eq!(r.work.premises, (bad + 1).min(n));
                assert_eq!(r.after, if bad == n { prefix + 1 } else { prefix + n + 2 });
                if r.valid {
                    assert_eq!(stack.top(), Some("|- w"));
                } else {
                    assert_eq!(r.witness["label"], format!("need{bad}"));
                }
                if repetition != 0 {
                    println!(
                        "{}",
                        json!({"mode":mode,"count":n,"prefix":prefix,"visits":r.work.visits,
                         "inspected":r.work.premises,"cost":cost})
                    );
                }
            }
            order.rotate_left(1);
        }
    }
    Ok(())
}
