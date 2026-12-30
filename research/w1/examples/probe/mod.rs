//! Only measure the operation. Check answers, read RSS and print between samples.
use crate::measure;
use ontog_w1::{Inquiry, Lab};
use ontog_wd1::Table;
use serde_json::json;
use std::{io, rc::Rc};

const TEXT: &str = "小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。";
const EVENTS: [&str; 4] = ["rotation", "roster", "remove-roster", "remove-rotation"];
type Reply = (Rc<Table>, Rc<Table>);

fn read(q: &mut Inquiry<'_>) -> io::Result<Reply> {
    Ok((q.get("status")?, q.get("answers")?))
}

fn edit(q: &mut Inquiry<'_>, n: usize) -> io::Result<bool> {
    match n {
        0 => q.put("r1", "ward", "rotation", "team"),
        1 => q.put("d1", "ward", "hard-duty", "Xiao Li"),
        2 => q.delete("d1"),
        3 => q.delete("r1"),
        _ => unreachable!(),
    }
}

fn prepare(lab: &Lab, active: usize) -> io::Result<Inquiry<'_>> {
    let mut q = lab.ask("ward", "zh", TEXT)?;
    for n in 0..active {
        assert!(edit(&mut q, n)?);
    }
    Ok(q)
}

fn fresh(lab: &Lab, active: usize) -> io::Result<(Inquiry<'_>, Reply)> {
    let mut q = prepare(lab, active)?;
    let result = read(&mut q)?;
    Ok((q, result))
}

fn check((status, answers): &Reply, active: usize) -> io::Result<()> {
    let expected = match active {
        0 => vec!["Xiao Li"],
        1 => vec!["Xiao Li", "Xiao Zhang"],
        2 => vec!["Xiao Zhang"],
        _ => unreachable!(),
    };
    let mut got = answers.column("answer")?;
    got.sort();
    assert_eq!(expected, got);
    let kind = if active == 1 { "ambiguous" } else { "unique" };
    assert_eq!(status.one(&[], "reading")?, kind);
    Ok(())
}

fn rss() -> io::Result<[usize; 2]> {
    let stat = std::fs::read_to_string("/proc/self/status")?;
    Ok(["VmRSS:", "VmHWM:"].map(|key| {
        stat.lines()
            .find(|line| line.starts_with(key))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap()
    }))
}

pub fn run() -> io::Result<()> {
    let count = std::env::args().nth(1).unwrap().parse::<usize>().unwrap();
    let (lab, load) = measure(|| Lab::load("target/scene"))?;
    let loaded = rss()?;
    let (initial, first) = measure(|| fresh(&lab, 0))?;
    check(&initial.1, 0)?;
    let after = rss()?;
    drop(initial);
    println!(
        "{}",
        json!({"load":load, "first":first, "loaded":loaded, "after":after})
    );
    if count == 0 {
        return Ok(());
    }
    for i in 0..=count {
        let ((mut q, answer), fresh_cost) = measure(|| fresh(&lab, 0))?;
        let (cached, cached_cost) = measure(|| read(&mut q))?;
        check(&answer, 0)?;
        assert_eq!(answer, cached);
        drop((answer, cached));
        // A separate chain for edit-only probes avoids nesting clocks and meters.
        let mut shadow = fresh(&lab, 0)?.0;
        let mut row = json!({"i":i, "fresh":fresh_cost, "cached":cached_cost});
        for (n, active) in [1, 2, 1, 0].into_iter().enumerate() {
            let (changed, edit_cost) = measure(|| edit(&mut shadow, n))?;
            assert!(changed);
            let (updated, total) = measure(|| {
                assert!(edit(&mut q, n)?);
                read(&mut q)
            })?;
            let ((mut replica, rebuilt), rebuild) = measure(|| fresh(&lab, active))?;
            let mut pending = prepare(&lab, active)?;
            let (full, solve) = measure(|| read(&mut pending))?;
            assert_eq!(full, updated);
            let (explanation, explain) = measure(|| pending.explain())?;

            let (why, justify) = measure(|| replica.get("justification"))?;
            assert_eq!(why.rows.is_empty(), active == 1);
            assert_eq!(explanation, replica.explain()?);
            check(&updated, active)?;
            assert_eq!(updated, rebuilt);
            assert_eq!(updated, read(&mut shadow)?);
            row[EVENTS[n]] = json!({"edit":edit_cost, "total":total, "rebuild":rebuild, "justify":justify,"solve":solve,"explain":explain});
        }
        row["after"] = json!(rss()?);
        println!("{row}");
    }
    Ok(())
}
