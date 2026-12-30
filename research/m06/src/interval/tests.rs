use super::*;

fn machine() -> Result<Machine> {
    Machine::load("target/deployment", "examples")
}

#[test]
fn all_subintervals_of_two_different_trees_agree_with_a_flat_slice() -> Result<()> {
    let m = machine()?;
    let mut arena = Arena::ordered();
    let names = ["A", "AB", "A", "B", "B", "A", "AB", "A", "B", "B", "A"];
    let parts = names.map(|name| arena.leaf(name));
    let l = parts.iter().try_fold(0, |x, &y| arena.join(x, y))?;
    let r = parts.iter().rev().try_fold(0, |y, &x| arena.join(x, y))?;
    assert_ne!(l, r);
    let before = arena.unique();
    let mut solver = Solver::new(m.sets(), &m.plan);
    let mut count = 0;
    for width in 0..=names.len() {
        for i in 0..=names.len() - width {
            for j in 0..=names.len() - width {
                let target = Goal {
                    left: (l, i),
                    right: (r, j),
                    width,
                };
                let mismatch = names[i..i + width]
                    .iter()
                    .zip(&names[j..j + width])
                    .position(|(x, y)| x != y);
                let result = solver.solve(&arena, target)?;
                assert_eq!(result.err(), mismatch, "{target:?}");
                if let Ok(id) = result {
                    let reverse = Goal {
                        left: (r, j),
                        right: (l, i),
                        width,
                    };
                    assert_eq!(solver.solve(&arena, reverse)?, Ok(id));
                    assert_eq!(solver.comparisons.rows.last().unwrap()[6], "reuse");
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 650);
    assert_eq!(before, arena.unique());
    Ok(())
}

#[test]
fn a_failed_prefix_never_asks_for_the_exponential_suffix() -> Result<()> {
    let m = machine()?;
    let mut a = Arena::ordered();
    let (x, y) = (a.leaf("x"), a.leaf("y"));
    let mut tail = x;
    for _ in 0..usize::BITS - 4 {
        tail = a.join(tail, tail)?
    }
    let l = a.join(x, tail)?;
    let r = a.join(y, tail)?;
    let mut solver = Solver::new(m.sets(), &m.plan);
    let goal = Goal {
        left: (l, 0),
        right: (r, 0),
        width: a.size(l),
    };
    assert_eq!(solver.solve(&a, goal)?, Err(0));
    assert_eq!(solver.comparisons.column("path")?, ["split", "different"]);
    assert!(solver.proved.is_empty());
    assert!(solver.equalities.rows.is_empty());
    // A type mismatch precedes even a root interval request.
    let (u, v) = (a.typed("wff", l), a.typed("class", l));
    assert_eq!(
        solver.compare(
            &a,
            Site::Claim {
                label: "goal",
                producer: 1
            },
            u,
            v
        )?,
        Some(0)
    );
    assert_eq!(solver.comparisons.rows.len(), 2);
    Ok(())
}

#[test]
fn failed_suffix_keeps_only_the_proven_prefix() -> Result<()> {
    let m = machine()?;
    let mut a = Arena::ordered();
    let (x, y) = (a.leaf("x"), a.leaf("y"));
    let (l, r) = (a.join(x, x)?, a.join(x, y)?);
    let mut solver = Solver::new(m.sets(), &m.plan);
    let goal = Goal {
        left: (l, 0),
        right: (r, 0),
        width: 2,
    };
    assert_eq!(solver.solve(&a, goal)?, Err(1));
    assert_eq!(solver.equalities.rows.len(), 1);
    assert_eq!(solver.comparisons.column("proof")?, ["-", "1", "-"]);
    assert_eq!(solver.solve(&a, goal)?, Err(1));
    assert_eq!(
        solver.comparisons.column("path")?,
        ["split", "same", "different", "split", "reuse", "different"]
    );
    assert_eq!(solver.equalities.rows.len(), 1);
    assert!(!solver.proved.contains_key(&goal.key()));
    Ok(())
}
#[test]
fn descent_exhaustion_never_certifies_a_parent() -> Result<()> {
    let m = machine()?;
    let mut a = Arena::ordered();
    let (x, y) = (a.leaf("x"), a.leaf("y"));
    let (l, r) = (a.join(x, x)?, a.join(x, y)?);
    let mut solver = Solver::new(m.sets(), &m.plan);
    solver.remaining = 3;
    let g = Goal {
        left: (l, 0),
        right: (r, 0),
        width: 2,
    };
    let err = solver.solve(&a, g).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Other);
    assert!(err.to_string().contains("budget"));
    assert!(solver.equalities.rows.is_empty() && solver.proved.is_empty());
    Ok(())
}
