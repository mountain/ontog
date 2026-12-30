use ontog_finite::{encode, Program};
use ontog_wd1::Table;
type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn a_session_exposes_ordinary_tables_and_reclaims_the_suffix() -> Test {
    let p = Program::load(".")?;
    let mut query = p.start("numbers", "divisors", &[("n", "360")])?;
    assert!(!query.advance(0)?);
    assert_eq!(query.relation("tasks")?.rows.len(), 1);
    assert!(!query.advance(413)?);
    for n in ["tasks", "bindings", "registers", "returns", "results"] {
        let table = query.relation(n)?;
        assert_eq!(Table::parse("state.relation", &encode(table)?)?, *table);
    }
    assert_eq!(query.relation("results")?.rows.len(), 18);
    assert_eq!(
        query
            .relation("registers")?
            .one(&[("owner", "1"), ("role", "current")], "value")?,
        "45"
    );
    assert_eq!(
        query
            .relation("returns")?
            .one(&[("child", "3")], "reader")?,
        "2"
    );
    assert!(query.advance(usize::MAX)?);
    for n in ["tasks", "bindings", "registers", "returns"] {
        assert!(query.relation(n)?.rows.is_empty());
    }
    assert_eq!(query.finish()?.table.rows.len(), 24);
    Ok(())
}

#[test]
fn a_failed_step_cannot_publish_partial_results() -> Test {
    let mut p = Program::load(".")?;
    p.budget = 398;
    let mut q = p.start("numbers", "divisors", &[("n", "360")])?;
    assert!(q.advance(usize::MAX).is_err());
    assert_eq!(q.relation("results")?.rows.len(), 18);
    assert_eq!(q.relation("tasks")?.rows.last().unwrap()[3], "fail");
    let path = std::env::temp_dir().join(format!("ontog-failed-{}", std::process::id()));
    assert!(q.save(&path).is_err());
    assert!(!path.exists());
    assert!(q.advance(1).is_err());
    assert!(q.finish().is_err());
    Ok(())
}

#[test]
fn stopping_after_one_hit_never_requests_a_successor() -> Test {
    let mut p = Program::load(".")?;
    p.budget = 19;
    for n in ["1", "360", "1000000"] {
        let mut s = p.start("numbers", "has-divisor", &[("n", n)])?;
        while !s.advance(1)? {
            assert!(s.relation("results")?.rows.len() <= 1);
        }
        let a = s.finish()?;
        assert_eq!(a.stats.laws.len(), 1);
        assert_eq!(a.stats.laws["math/positive/divides.law"], 1);
        assert_eq!(a.stats.work, 19);
        assert_eq!(a.table.rows, [["true"]]);
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_link_cannot_bypass_the_wd1_deployment_check() -> Test {
    let path = std::env::temp_dir().join(format!("ontog-link-{}", std::process::id()));
    std::os::unix::fs::symlink(std::env::current_dir()?, &path)?;
    let failed = Program::load(&path).is_err();
    std::fs::remove_file(path)?;
    assert!(failed);
    Ok(())
}
