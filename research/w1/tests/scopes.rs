//! Compare a live board with both an independent answer oracle and the
//! opposite-language replay of just the facts still present. Keep prior Rc
//! snapshots alive to detect cache eviction even when answers agree.
use ontog_w1::{Board, Lab};
use ontog_wd1::Table;
use std::{io::Result, rc::Rc};

const SCENES: [&str; 7] = [
    "day-1",
    "night-1",
    "day-2",
    "night-2",
    "day-3",
    "night-3",
    "other-day",
];
const ZH: &str = "小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。";
const EN: &str =
    "Xiao Zhang is a much better surgeon than Xiao Li, so _ always gets the easier cases.";

type View = [Rc<Table>; 5];
fn read(board: &mut Board<'_>, s: &str) -> Result<View> {
    Ok([
        board.get(s, "status")?,
        board.get(s, "answers")?,
        board.get(s, "conclusion")?,
        board.get(s, "worlds")?,
        board.explain(s)?,
    ])
}

fn expect(v: &View, names: &[&str]) -> Result<()> {
    let reading = ["infeasible", "unique", "ambiguous"][names.len()];
    assert_eq!(v[0].one(&[], "reading")?, reading);
    let mut got = v[1].column("answer")?;
    let mut wanted = names.to_vec();
    got.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(got, wanted);
    let unique = if names.len() == 1 { names } else { &[] };
    assert_eq!(v[2].column("answer")?, unique);
    Ok(())
}

fn reused(old: &View, new: &View) {
    for (a, b) in old.iter().zip(new) {
        assert!(
            Rc::ptr_eq(a, b),
            "unaffected table was rebuilt: {:?}",
            a.keys
        );
    }
}

fn touched(board: &Board<'_>, scenes: &[&str]) {
    let mut got: Vec<_> = board.touched().iter().map(String::as_str).collect();
    let mut expected = scenes.to_vec();
    got.sort_unstable();
    expected.sort_unstable();
    assert_eq!(got, expected);
}

#[test]
fn every_subset_of_overlapping_duties() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let mut checks = 0;
    let mut untouched = 0;
    for (zh, en, high, low, easy) in [
        (ZH, EN, "Xiao Zhang", "Xiao Li", true),
        (
            "玛丽亚是比莎拉更差的外科医生，所以 _ 总是得到更困难处理的医疗案例。",
            "Maria is a much worse surgeon than Sarah, so _ always gets the harder cases.",
            "Sarah",
            "Maria",
            false,
        ),
    ] {
        // Each record specifies the holder of the HARD case.
        let facts = [
            ("base", "central", "regular", high, &SCENES[..6]),
            ("date", "date-2", "cover", low, &SCENES[2..4]),
            ("night", "night-2", "cover", high, &SCENES[3..4]),
            ("day", "day-2", "cover", low, &SCENES[2..3]),
        ];
        let (normal, flipped) = if easy { (low, high) } else { (high, low) };
        for (lang, prompt, other, translation) in [("zh", zh, "en", en), ("en", en, "zh", zh)] {
            let mut live = lab.board(lang, prompt)?;
            let mut previous = Vec::<View>::new();
            let mut initial = Vec::new();
            let mut order = Vec::<usize>::new();
            let mut last = 0usize;
            // Each edge of this Gray cycle changes exactly one input.
            for step in 0..=16usize {
                let before = SCENES.map(|s| live.work(s));
                let n = step % 16;
                let mask = n ^ (n >> 1);
                let mut scope = &SCENES[..];
                if step != 0 {
                    let changed = mask ^ last;
                    let index = changed.trailing_zeros() as usize;
                    let (id, key, kind, who, extent) = facts[index];
                    scope = extent;
                    if mask & changed != 0 {
                        assert!(live.put(id, key, kind, who)?);
                        order.push(index);
                    } else {
                        assert!(live.delete(id)?);
                        order.retain(|&i| i != index);
                    }
                    touched(&live, scope);
                    assert_eq!(SCENES.map(|s| live.work(s)), before, "eager solve on edit");
                }
                let mut fresh = lab.board(other, translation)?;
                for &i in &order {
                    let (id, key, kind, who, _) = facts[i];
                    fresh.put(id, key, kind, who)?;
                }
                let mut current = vec![];
                for (i, s) in SCENES.iter().enumerate() {
                    let row = read(&mut live, s)?;
                    // Explicit truth conditions, independent of the scope tables.
                    let low_cover =
                        (i == 2 && mask & 8 != 0) || ((i == 2 || i == 3) && mask & 2 != 0);
                    let high_cover = i == 3 && mask & 4 != 0;
                    let usual = matches!(i, 0 | 2 | 4) || (i < 6 && mask & 1 != 0);
                    match (low_cover, high_cover) {
                        (true, true) => expect(&row, &[])?,
                        (true, false) => expect(&row, &[flipped])?,
                        _ if high_cover || usual => expect(&row, &[normal])?,
                        _ => expect(&row, &[high, low])?,
                    }
                    assert_eq!(row, read(&mut fresh, s)?, "{lang} {s} mask {mask}");
                    if step != 0 {
                        assert!(
                            Rc::ptr_eq(&previous[i][3], &row[3]),
                            "recomputed static worlds"
                        );
                    }
                    if !scope.contains(s) {
                        assert_eq!(live.work(s), before[i]);
                        untouched += 1;
                        reused(&previous[i], &row)
                    }
                    current.push(row);
                    checks += 1;
                }
                if step == 0 {
                    initial = current.clone()
                }
                previous = current;
                last = mask;
            }
            assert_eq!(initial, previous);
        }
    }
    assert_eq!(checks, 476);
    assert_eq!(untouched, 4 * (16 * 7 - 8 * 6 - 4 * 2 - 2 - 2));
    println!("Verified {checks} scoped snapshots; {untouched} unaffected views reused all five tables without solving.");
    Ok(())
}

#[test]
fn moving_replacing_and_retracting_a_source() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let mut board = lab.board("zh", ZH)?;
    let original = SCENES
        .iter()
        .map(|s| read(&mut board, s))
        .collect::<Result<Vec<_>>>()?;
    board.put("move", "day-2", "cover", "Xiao Li")?;
    touched(&board, &["day-2"]);
    let old = read(&mut board, "day-2")?;
    expect(&old, &["Xiao Zhang"])?;
    assert!(!board.put("move", "day-2", "cover", "Xiao Li")?);
    touched(&board, &[]);
    assert!(!board.delete("unknown")?);
    touched(&board, &[]);
    assert!(board.put("move", "day-1", "cover", "Unknown").is_err());
    reused(&old, &read(&mut board, "day-2")?);

    board.put("move", "night-3", "cover", "Xiao Li")?;
    touched(&board, &["day-2", "night-3"]);
    assert_eq!(read(&mut board, "day-2")?, original[2]);
    expect(&read(&mut board, "night-3")?, &["Xiao Zhang"])?;
    board.put("move", "night-3", "cover", "Xiao Zhang")?;
    touched(&board, &["night-3"]);
    expect(&read(&mut board, "night-3")?, &["Xiao Li"])?;
    board.delete("move")?;
    touched(&board, &["night-3"]);
    for (i, s) in SCENES.iter().enumerate() {
        let v = read(&mut board, s)?;
        assert_eq!(v, original[i]);
        if i != 2 && i != 5 {
            reused(&original[i], &v)
        }
    }
    expect(&old, &["Xiao Zhang"])?;
    Ok(())
}

#[test]
fn rule_scope_and_late_materialization() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let mut b = lab.board("en", EN)?;
    assert!(b.get("unknown", "status").is_err());
    b.put("r1", "days", "rotation", "team")?;
    assert_eq!(b.opened(), 0);
    touched(&b, &[]);
    let static_view = b.get("day-1", "worlds")?;
    let d = read(&mut b, "day-3")?;
    expect(&d, &["Xiao Zhang", "Xiao Li"])?;
    let foreign = read(&mut b, "other-day")?;
    b.put("r2", "days", "rotation", "team")?;
    touched(&b, &["day-3"]);
    let both = read(&mut b, "day-3")?;
    b.delete("r2")?;
    touched(&b, &["day-3"]);
    assert_ne!(both[4], d[4]);
    assert_eq!(read(&mut b, "day-3")?, d);
    b.delete("r1")?;
    touched(&b, &["day-3"]);
    let normal = read(&mut b, "day-3")?;
    expect(&normal, &["Xiao Li"])?;
    assert_eq!(b.opened(), 3);
    assert!(Rc::ptr_eq(&static_view, &b.get("day-1", "worlds")?));
    expect(&read(&mut b, "day-1")?, &["Xiao Li"])?;
    b.put("order", "central", "skill", "team")?;
    expect(&read(&mut b, "night-2")?, &["Xiao Zhang", "Xiao Li"])?;
    reused(&foreign, &read(&mut b, "other-day")?);
    Ok(())
}

#[test]
fn policy_records_use_the_same_revision_path() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let mut b = lab.board("zh", ZH)?;
    let day = read(&mut b, "day-2")?;
    let night = read(&mut b, "night-2")?;
    let foreign = read(&mut b, "other-day")?;
    assert!(b.delete("day-policy")?);
    touched(&b, &["day-2"]);
    expect(&read(&mut b, "day-2")?, &["Xiao Zhang", "Xiao Li"])?;
    reused(&night, &read(&mut b, "night-2")?);
    assert!(b.put("day-policy", "days", "skill", "team")?);
    assert_eq!(read(&mut b, "day-2")?, day);
    assert!(b.delete("night-policy")?);
    touched(&b, &["night-2"]);
    expect(&read(&mut b, "night-2")?, &["Xiao Zhang", "Xiao Li"])?;
    assert!(b.put("night-policy", "nights", "skill", "team")?);
    touched(&b, &["night-2"]);
    expect(&read(&mut b, "night-2")?, &["Xiao Li"])?;
    assert!(b.put("night-policy", "nights", "rotation", "team")?);
    assert_eq!(read(&mut b, "night-2")?, night);
    reused(&foreign, &read(&mut b, "other-day")?);
    Ok(())
}

#[test]
fn empty_scope_subscription_and_live_access() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let mut b = lab.board("zh", ZH)?;
    let prior = b.explain("other-day")?;
    assert_eq!(
        prior.select(&[("premise", "no-rule")], "basis")?,
        ["local-register"]
    );
    assert!(b.get("other-day", "schedule").is_err());
    assert!(b.get("other-day", "schedule.map").is_err());
    assert!(b.get("other-day", "claims")?.rows.is_empty());
    b.put("new", "west", "skill", "team")?;
    touched(&b, &["other-day"]);
    assert_eq!(b.get("other-day", "claims")?.column("id")?, ["new"]);
    assert_eq!(
        b.get("other-day", "conclusion")?.column("answer")?,
        ["Xiao Li"]
    );
    b.delete("new")?;
    assert_eq!(b.explain("other-day")?, prior);
    assert!(b.put("x", "unknown-scene", "skill", "team").is_err());
    assert!(b.get("unknown-scene", "worlds").is_err());
    Ok(())
}
