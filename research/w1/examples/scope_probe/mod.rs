//! Pair one local revision with a fresh board carrying exactly the live facts.
//! Sample wall time and heap separately. Keep verification and I/O outside both.
use crate::measure;
use ontog_w1::{Board, Lab};
use ontog_wd1::Table;
use serde_json::json;
use std::{io, rc::Rc};

const TEXT: &str = "小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。";
const TARGET: &str = "day-2";
type Reply = [Rc<Table>; 3];
type Six = [Reply; 6];

fn read(b: &mut Board<'_>, scene: &str) -> io::Result<Reply> {
    Ok([
        b.get(scene, "status")?,
        b.get(scene, "answers")?,
        b.get(scene, "conclusion")?,
    ])
}

fn all(b: &mut Board<'_>) -> io::Result<Six> {
    // An array avoids a result-vector allocation in the cached path.
    Ok([
        read(b, "day-1")?,
        read(b, "night-1")?,
        read(b, TARGET)?,
        read(b, "night-2")?,
        read(b, "day-3")?,
        read(b, "night-3")?,
    ])
}

fn edit(b: &mut Board<'_>, active: bool) -> io::Result<bool> {
    if active {
        b.put("s1", TARGET, "cover", "Xiao Li")
    } else {
        b.delete("s1")
    }
}

fn fresh(lab: &Lab, active: bool) -> io::Result<(Board<'_>, Six)> {
    let mut b = lab.board("zh", TEXT)?;
    if active {
        assert!(edit(&mut b, true)?);
    }
    let answers = all(&mut b)?;
    Ok((b, answers))
}

fn check(six: &Six, active: bool) -> io::Result<()> {
    for (i, [status, answers, conclusion]) in six.iter().enumerate() {
        let mut got = answers.column("answer")?;
        got.sort();
        if i % 2 == 1 {
            assert_eq!(status.one(&[], "reading")?, "ambiguous");
            assert_eq!(got, ["Xiao Li", "Xiao Zhang"]);
            assert!(conclusion.rows.is_empty());
        } else {
            let expected = if i == 2 && active {
                "Xiao Zhang"
            } else {
                "Xiao Li"
            };
            assert_eq!(status.one(&[], "reading")?, "unique");
            assert_eq!(got, [expected]);
            assert_eq!(conclusion.one(&[], "answer")?, expected);
        }
    }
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
    let (initial, first) = measure(|| fresh(&lab, false))?;
    let after = rss()?;
    check(&initial.1, false)?;
    drop(initial);
    println!(
        "{}",
        json!({"load":load,"first":first,"loaded":loaded,"after":after})
    );
    if count == 0 {
        return Ok(());
    }

    for i in 0..=count {
        let ((mut board, initial), fresh_cost) = measure(|| fresh(&lab, false))?;
        let (cached, cached_cost) = measure(|| all(&mut board))?;
        check(&initial, false)?;
        assert_eq!(initial, cached);
        drop((initial, cached));
        let mut row = json!({"i":i,"fresh":fresh_cost,"cached":cached_cost});
        for (event, active) in [("put", true), ("delete", false)] {
            // Alternate execution order between repetitions. No previous result
            // references are held outside the board during the measured edit.
            let mut revise = || {
                measure(|| {
                    assert!(edit(&mut board, active)?);
                    all(&mut board)
                })
            };
            let rebuild = || measure(|| fresh(&lab, active));
            let ((updated, total), ((mut replica, rebuilt), rebuild_cost)) = if i % 2 == 0 {
                (revise()?, rebuild()?)
            } else {
                let reference = rebuild()?;
                (revise()?, reference)
            };
            check(&updated, active)?;
            assert_eq!(updated, rebuilt);
            // The isolated edit and first explanation run on another warm board.
            // This keeps explanation caches out of the subsequent total.
            let mut shadow = fresh(&lab, !active)?.0;
            let (changed, edit_cost) = measure(|| edit(&mut shadow, active))?;
            assert!(changed);
            assert_eq!(updated, all(&mut shadow)?);
            let (why, explain) = measure(|| shadow.explain(TARGET))?;
            assert_eq!(why, replica.explain(TARGET)?);
            assert!(!why.rows.is_empty());
            for lang in ["zh", "en"] {
                assert!(why.column(lang)?.iter().all(|v| !v.trim().is_empty()));
            }
            row[event] =
                json!({"edit":edit_cost,"total":total,"rebuild":rebuild_cost,"explain":explain});
        }
        row["after"] = json!(rss()?);
        println!("{row}");
    }
    Ok(())
}
