//! Equality demands are ordered by use. Proofs are appended only after all
//! their premises have succeeded. Neither normalization nor a split creates
//! a new expression node.
use super::*;
type Id = usize;
type Slice = (Id, usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct Goal {
    left: Slice,
    right: Slice,
    width: usize,
}
impl Goal {
    fn key(self) -> Self {
        if self.left <= self.right {
            self
        } else {
            Self {
                left: self.right,
                right: self.left,
                ..self
            }
        }
    }
    fn suffix(self, cut: usize) -> Self {
        Self {
            left: (self.left.0, self.left.1 + cut),
            right: (self.right.0, self.right.1 + cut),
            width: self.width - cut,
        }
    }
    fn kind(self) -> &'static str {
        if self.width == 0 {
            "empty"
        } else if self.left == self.right {
            "identical"
        } else if self.width == 1 {
            "symbol"
        } else {
            "pair"
        }
    }
    fn columns(self) -> [String; 5] {
        [
            self.left.0,
            self.left.1,
            self.right.0,
            self.right.1,
            self.width,
        ]
        .map(|v| v.to_string())
    }
}
#[derive(Clone, Copy)]
struct Split {
    event: Id,
    goal: Goal,
    cut: usize,
    offset: usize,
}
enum Work {
    Visit {
        goal: Goal,
        parent: Option<Id>,
        offset: usize,
    },
    Prefix(Split),
    Suffix(Split, Id),
}
fn opt(x: Option<usize>) -> String {
    x.map(|v| v.to_string()).unwrap_or_else(|| "-".into())
}
pub(super) struct Solver<'a> {
    sets: &'a Sets,
    plan: &'a Plan,
    proved: BTreeMap<Goal, Id>,
    pub checks: Table,
    pub comparisons: Table,
    pub equalities: Table,
    pub failure: BTreeMap<String, String>,
    remaining: usize,
}
impl<'a> Solver<'a> {
    pub fn new(sets: &'a Sets, plan: &'a Plan) -> Self {
        Self {
            sets,
            plan,
            proved: BTreeMap::new(),
            checks: plan.demands.clone(),
            comparisons: plan.uses.clone(),
            equalities: plan.proofs.clone(),
            failure: BTreeMap::new(),
            remaining: 2_000_000,
        }
    }
    /// Find the smallest existing subtree covering the entire requested span.
    fn focus(&mut self, a: &Arena, (mut id, mut start): Slice, len: usize) -> Result<Slice> {
        if len == 0 {
            return Ok((0, 0));
        }
        loop {
            self.remaining = self
                .remaining
                .checked_sub(1)
                .ok_or_else(|| Error::other("interval descent budget exceeded"))?;
            if start > a.size(id) || len > a.size(id) - start {
                return Err(bad("invalid interval"));
            }
            let Some((l, r)) = a.children(id) else { break };
            let pivot = a.size(l);
            if start >= pivot {
                start -= pivot;
                id = r
            } else if len <= pivot - start {
                id = l
            } else {
                break;
            }
        }
        Ok((id, start))
    }
    fn record(
        &mut self,
        goal: Goal,
        event: Id,
        rule: &str,
        children: Option<(usize, Id, Id)>,
    ) -> Id {
        let proof = self.equalities.rows.len() + 1;
        let mut row = Vec::from(goal.columns());
        row.extend([
            proof.to_string(),
            rule.into(),
            opt(children.map(|c| c.0)),
            opt(children.map(|c| c.1)),
            opt(children.map(|c| c.2)),
            event.to_string(),
        ]);
        self.equalities.rows.push(row);
        self.proved.insert(goal.key(), proof);
        self.comparisons.rows[event - 1][7] = proof.to_string();
        proof
    }
    /// Return a proof ID or the first differing body offset. Prefix failure
    /// leaves all suffixes unvisited, including their index lookups.
    fn solve(&mut self, a: &Arena, initial: Goal) -> Result<std::result::Result<Id, usize>> {
        let mut tasks = vec![Work::Visit {
            goal: initial,
            parent: None,
            offset: 0,
        }];
        let mut last = 0;
        let request = self.checks.rows.len() + 1;
        while let Some(task) = tasks.pop() {
            match task {
                Work::Prefix(s) => {
                    tasks.push(Work::Suffix(s, last));
                    tasks.push(Work::Visit {
                        goal: s.goal.suffix(s.cut),
                        parent: Some(s.event),
                        offset: s.offset + s.cut,
                    });
                }
                Work::Suffix(s, prefix) => {
                    last = self.record(s.goal, s.event, "split", Some((s.cut, prefix, last)));
                }
                Work::Visit {
                    mut goal,
                    parent,
                    offset,
                } => {
                    let event = self.comparisons.rows.len() + 1;
                    if event > 65_536 {
                        return Err(Error::other("interval event budget exceeded"));
                    }
                    goal.left = self.focus(a, goal.left, goal.width)?;
                    goal.right = self.focus(a, goal.right, goal.width)?;
                    let mut row = vec![event.to_string()];
                    row.extend(goal.columns());
                    row.extend([
                        "-".into(),
                        "-".into(),
                        request.to_string(),
                        opt(parent),
                        offset.to_string(),
                    ]);
                    if let Some(&p) = self.proved.get(&goal.key()) {
                        if self.plan.reuse(
                            self.sets,
                            goal.columns(),
                            &self.equalities.rows[p - 1],
                        )? {
                            row[6] = "reuse".into();
                            row[7] = p.to_string();
                            self.comparisons.rows.push(row);
                            last = p;
                            continue;
                        }
                    }
                    let action = self.plan.action(self.sets, goal.kind())?;
                    row[6] = action.clone();
                    self.comparisons.rows.push(row);
                    // The plan schedules a proof rule. Only the kernel may
                    // discharge its side conditions or commit new evidence.
                    match action.as_str() {
                        "empty" if goal.width == 0 => {
                            last = self.record(goal, event, "empty", None)
                        }
                        "same" if goal.left == goal.right => {
                            last = self.record(goal, event, "same", None)
                        }
                        "compare" if goal.width == 1 => {
                            // Single-token spans have descended to interned
                            // symbol nodes. Token equality is exact.
                            if goal.left != goal.right {
                                self.comparisons.rows[event - 1][6] = "different".into();
                                return Ok(Err(offset));
                            }
                            self.comparisons.rows[event - 1][6] = "same".into();
                            last = self.record(goal, event, "same", None);
                        }
                        "split" if goal.width > 1 => {
                            let boundary = |(id, at): Slice| -> Result<usize> {
                                let (l, _) = a.children(id).ok_or_else(|| bad("missing child"))?;
                                a.size(l)
                                    .checked_sub(at)
                                    .filter(|&n| n > 0 && n < goal.width)
                                    .ok_or_else(|| bad("invalid child boundary"))
                            };
                            let cut = self.plan.cut(
                                self.sets,
                                boundary(goal.left)?,
                                boundary(goal.right)?,
                            )?;
                            tasks.push(Work::Prefix(Split {
                                event,
                                goal,
                                cut,
                                offset,
                            }));
                            tasks.push(Work::Visit {
                                goal: Goal { width: cut, ..goal },
                                parent: Some(event),
                                offset,
                            });
                        }
                        _ => return Err(bad("unsound interval action")),
                    }
                }
            }
        }
        Ok(Ok(last))
    }
}
impl Comparison for Solver<'_> {
    fn compare(
        &mut self,
        a: &Arena,
        site: Site<'_>,
        expected: Id,
        received: Id,
    ) -> Result<Option<usize>> {
        let (ty, x) = a.formula(expected);
        let (other, y) = a.formula(received);
        let (role, label, consumer, slot, producer) = match site {
            Site::Premise {
                label,
                consumer,
                slot,
                producer,
            } => ("premise", label, Some(consumer), Some(slot), producer),
            Site::Claim { label, producer } => ("claim", label, None, None, producer),
        };
        let width = a.size(x).min(a.size(y));
        let (root, position) = if ty != other {
            (None, Some(0))
        } else {
            match self.solve(
                a,
                Goal {
                    left: (x, 0),
                    right: (y, 0),
                    width,
                },
            )? {
                Ok(id) if a.size(x) == a.size(y) => (Some(id), None),
                // Evidence for the common prefix remains in the graph.
                Ok(_) => (None, Some(width + 1)),
                Err(index) => (None, Some(index + 1)),
            }
        };
        if let (Site::Claim { .. }, Some(pos)) = (site, position) {
            self.failure.insert("position".into(), pos.to_string());
            for (k, v) in [("expected", expected), ("received", received)] {
                if pos <= a.size(a.formula(v).1) {
                    self.failure
                        .insert(format!("{k}-token"), a.token(v, pos)?.into());
                }
            }
        }
        self.checks.rows.push(vec![
            (self.checks.rows.len() + 1).to_string(),
            role.into(),
            label.into(),
            opt(consumer),
            opt(slot),
            producer.to_string(),
            expected.to_string(),
            received.to_string(),
            if position.is_none() {
                "equal"
            } else {
                "different"
            }
            .into(),
            opt(root),
            opt(position),
        ]);
        Ok(position)
    }
}

#[cfg(test)]
mod tests;
