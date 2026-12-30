//! Output oracles never enter the query. Compare every derived relation with
//! an independent replay of just the live inputs, including empty relations.
use ontog_w1::{Inquiry, Lab};
use ontog_wd1::Table;
use std::{io::Result, rc::Rc};

const ZH: &str = "小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。";
const EN: &str = "Sarah was a much better surgeon than Maria so _ always got the easier cases.";

fn check(q: &mut Inquiry<'_>, reading: &str, names: &[&str]) -> Result<()> {
    assert_eq!(q.get("status")?.one(&[], "reading")?, reading);
    let answers = q.get("answers")?;
    let mut actual = answers.column("answer")?;
    actual.sort();
    let mut expected = names.to_vec();
    expected.sort();
    assert_eq!(actual, expected);
    for goal in ["conclusion", "justification"] {
        let unique = if names.len() == 1 { names } else { &[] };
        assert_eq!(q.get(goal)?.column("answer")?, unique, "{goal}");
    }
    Ok(())
}

fn snapshot(q: &mut Inquiry<'_>) -> Result<Vec<Rc<Table>>> {
    let plan = q.get("dependencies")?;
    plan.column("result")?
        .into_iter()
        .map(|name| q.get(name))
        .collect()
}

#[test]
fn bilingual_revisions_match_fresh_replay() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let people = [
        ("小张", "Xiao Zhang"),
        ("小李", "Xiao Li"),
        ("小陈", "Xiao Chen"),
    ];
    let mut checked = 0;
    for (za, a) in people {
        for (zb, b) in people {
            if a == b {
                continue;
            }
            for (zr, rank) in [("更好", "better"), ("更差", "worse")] {
                for (zc, clue) in [("更容易", "easier"), ("更困难", "harder")] {
                    let zh =
                        format!("{za}是比{zb}{zr}的外科医生，所以 _ 总是得到{zc}处理的医疗案例。");
                    let en = format!(
                        "{a} is a much {rank} surgeon than {b}, so _ always gets the {clue} cases."
                    );
                    let (high, low) = if rank == "better" { (a, b) } else { (b, a) };
                    let (normal, reversed) = if clue == "easier" {
                        (low, high)
                    } else {
                        (high, low)
                    };
                    let mut cn = lab.ask("ward", "zh", &zh)?;
                    let mut us = lab.ask("ward", "en", &en)?;
                    let mut initial = None;
                    // Move the harder case to the lower-ranked participant.
                    for step in 0..5 {
                        let mut replay = lab.ask("ward", "en", &en)?;
                        if (1..=3).contains(&step) {
                            replay.put("r", "ward", "rotation", "team")?;
                        }
                        if step == 2 {
                            replay.put("d", "ward", "hard-duty", low)?;
                        }
                        let all = snapshot(&mut replay)?;
                        if step == 0 {
                            initial = Some(all.clone());
                        }
                        if step == 4 {
                            assert_eq!(initial.as_ref(), Some(&all));
                        }
                        for q in [&mut cn, &mut us] {
                            match step {
                                1 => assert!(q.put("r", "ward", "rotation", "team")?),
                                2 => assert!(q.put("d", "ward", "hard-duty", low)?),
                                3 => assert!(q.delete("d")?),
                                4 => assert!(q.delete("r")?),
                                _ => (),
                            }
                            match step {
                                1 | 3 => check(q, "ambiguous", &[a, b])?,
                                2 => check(q, "unique", &[reversed])?,
                                _ => check(q, "unique", &[normal])?,
                            }
                            assert_eq!(snapshot(q)?, all, "{en}, revision {step}");
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(checked, 240);
    Ok(())
}

#[test]
fn independent_sources_conflict_and_repair() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let mut q = lab.ask("ward", "en", EN)?;
    check(&mut q, "unique", &["Maria"])?;
    let original = snapshot(&mut q)?;
    let why = q.explain()?;
    assert_eq!(
        why.select(&[("premise", "default-witness")], "basis")?,
        ["hypothesis-P"]
    );
    for id in ["r1", "r2"] {
        q.put(id, "ward", "rotation", "team")?;
    }
    assert_eq!(q.get("exceptions")?.column("id")?, ["r1", "r2"]);
    q.delete("r2")?;
    check(&mut q, "ambiguous", &["Maria", "Sarah"])?;
    assert_eq!(q.get("exceptions")?.column("id")?, ["r1"]);
    let suspended = q.explain()?;
    assert_eq!(
        suspended.select(&[("premise", "exceptions")], "basis")?,
        ["r1"]
    );
    assert!(suspended
        .select(&[("premise", "default-witness")], "basis")?
        .is_empty());
    for id in ["d1", "d2"] {
        q.put(id, "ward", "hard-duty", "Maria")?;
    }
    check(&mut q, "unique", &["Sarah"])?;
    assert_eq!(q.get("compliance")?.column("id")?, ["d1", "d2"]);
    assert_eq!(
        q.explain()?.select(&[("premise", "by-duty")], "basis")?,
        ["d1", "d2"]
    );
    q.put("d2", "ward", "hard-duty", "Sarah")?;
    check(&mut q, "infeasible", &[])?;
    assert_eq!(q.get("violations")?.rows.len(), 2);
    q.delete("d2")?;
    q.delete("r1")?;
    // A hard constraint still defeats the preferred pairing without rotation.
    check(&mut q, "unique", &["Sarah"])?;
    q.delete("d1")?;
    assert_eq!(snapshot(&mut q)?, original);
    assert_eq!(q.explain()?, why);
    Ok(())
}

#[test]
fn cache_is_scoped_and_lazy() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let mut q = lab.ask("ward", "zh", ZH)?;
    assert!(q.computed.is_empty());
    let worlds = q.get("worlds")?;
    assert_eq!(worlds.rows.len(), 2);
    assert!(!q
        .computed
        .iter()
        .any(|s| matches!(s.as_str(), "evidence" | "scores" | "status")));
    let cached = q.get("status")?;
    assert!(!q
        .computed
        .iter()
        .any(|s| matches!(s.as_str(), "holders" | "justification")));
    let work = q.work;
    assert!(q.put("r", "other", "rotation", "team")?);
    assert!(Rc::ptr_eq(&cached, &q.get("status")?));
    assert!(q.put("r", "ward", "rotation", "team")?);
    assert_eq!(q.work, work);
    assert!(Rc::ptr_eq(&worlds, &q.get("worlds")?));
    check(&mut q, "ambiguous", &["Xiao Li", "Xiao Zhang"])?;
    assert_eq!(cached.one(&[], "reading")?, "unique");
    let tied = q.get("status")?;
    assert!(!q.put("r", "ward", "rotation", "team")?);
    assert!(!q.delete("missing")?);
    assert!(q.put("r", "ward", "hard-duty", "Outsider").is_err());
    assert!(Rc::ptr_eq(&tied, &q.get("status")?));
    q.put("r", "other", "rotation", "team")?;
    q.put("m", "ward", "meeting", "team")?;
    check(&mut q, "unique", &["Xiao Li"])?;
    assert_eq!(q.get("evidence")?.column("id")?, ["m"]);
    assert!(Rc::ptr_eq(&worlds, &q.get("worlds")?));
    Ok(())
}

#[test]
fn missing_model_and_invalid_inputs_are_distinct() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let mut q = lab.ask("ward", "zh", &ZH.replace("更好", "更有名"))?;
    check(&mut q, "no-model", &[])?;
    assert!(lab.ask("ward", "en", &EN.replace('_', "she")).is_err());
    assert!(lab
        .ask("ward", "en", &EN.replace("Maria", "Sarah"))
        .is_err());
    assert!(lab.ask("ward", "zh", EN).is_err());
    Ok(())
}

#[test]
fn same_answer_new_reason() -> Result<()> {
    let lab = Lab::load("target/scene")?;
    let mut q = lab.ask("ward", "zh", ZH)?;
    let first = q.explain()?;
    q.put("d", "ward", "hard-duty", "Xiao Zhang")?;
    check(&mut q, "unique", &["Xiao Li"])?;
    let roster = q.explain()?;
    assert_eq!(roster.select(&[("premise", "by-duty")], "basis")?, ["d"]);
    assert!(roster
        .select(&[("premise", "default-witness")], "basis")?
        .is_empty());
    q.put("r", "ward", "rotation", "team")?;
    check(&mut q, "unique", &["Xiao Li"])?;
    q.delete("d")?;
    check(&mut q, "ambiguous", &["Xiao Li", "Xiao Zhang"])?;
    assert!(q
        .explain()?
        .select(&[("premise", "by-duty")], "basis")?
        .is_empty());
    q.delete("r")?;
    assert_eq!(q.explain()?, first);
    Ok(())
}
