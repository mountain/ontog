//! Assert demand boundaries with many declared shifts and very few open ones.
//! Counts exclude both WD1 loading and presentation work.
use ontog_w1::Lab;
use serde_json::json;
use std::{io::Result, rc::Rc};

fn main() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let mut b = lab.board(
        "zh",
        "小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。",
    )?;
    assert_eq!(b.opened(), 0);
    b.put("early", "night-5000", "cover", "Xiao Zhang")?;
    assert!(b.touched().is_empty() && b.opened() == 0);
    // Looking only at feasibility does not consume the register.
    let w = b.get("day-4999", "worlds")?;
    b.put("late", "day-4999", "cover", "Xiao Li")?;
    assert!(b.touched().is_empty());
    assert!(Rc::ptr_eq(&w, &b.get("day-4999", "worlds")?));
    let mut saved = vec![];
    let mut results = vec![];
    for n in [1usize, 8, 64, 256] {
        while saved.len() < n {
            let k = format!("day-{}", saved.len() + 1);
            saved.push((k.clone(), b.get(&k, "conclusion")?));
        }
        let sum = |b: &ontog_w1::Board<'_>| saved.iter().map(|(s, _)| b.work(s)).sum::<usize>();
        let base = sum(&b);
        b.put("local", "day-1", "cover", "Xiao Li")?;
        assert_eq!(b.touched(), ["day-1"]);
        assert_eq!(sum(&b), base);
        for (s, prior) in saved.iter().skip(1) {
            assert!(Rc::ptr_eq(prior, &b.get(s, "conclusion")?));
        }
        assert_eq!(sum(&b), base);
        assert_eq!(
            b.get("day-1", "conclusion")?.one(&[], "answer")?,
            "Xiao Zhang"
        );
        let changed = sum(&b);
        b.delete("local")?;
        assert_eq!(b.touched(), ["day-1"]);
        assert_eq!(sum(&b), changed);
        let original = b.get("day-1", "conclusion")?;
        assert_eq!(original, saved[0].1);
        let restored = sum(&b);
        b.put("wide", "days", "rotation", "team")?;
        assert_eq!(b.touched().len(), n);
        assert_eq!(sum(&b), restored);
        let touched = b.touched().len();
        assert!(b.get("day-1", "conclusion")?.rows.is_empty());
        let partial = sum(&b);
        results.push(
            json!({"cached":n,"local_work":changed-base,"undo_work":restored-changed,
            "wide_invalidated":touched,"wide_read_one_work":partial-restored,"opened":b.opened()}),
        );
        b.delete("wide")?;
        for (s, prior) in &mut saved {
            let new = b.get(s, "conclusion")?;
            assert_eq!(new, *prior);
            *prior = new;
        }
        assert_eq!(b.opened(), n + 1);
    }
    assert_eq!(
        b.get("day-4999", "conclusion")?.one(&[], "answer")?,
        "Xiao Zhang"
    );
    assert_eq!(
        b.get("night-5000", "conclusion")?.one(&[], "answer")?,
        "Xiao Li"
    );
    assert_eq!(b.opened(), 258);
    println!("{}", json!({"windows":results,"opened_at_end":b.opened()}));
    Ok(())
}
