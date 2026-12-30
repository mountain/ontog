//! Recover the physical source of each selection without drawing again.
use crate::{relation::Step, Engine, Role, Rule, Slot, Trace};

/// A single physical pair in a trace. Row indices are zero-based, source lines
/// are one-based. The pair is the original bilingual text, before substitution.
#[derive(Debug, PartialEq, Eq)]
pub struct Selection<'a> {
    pub depth: usize,
    pub slot: Option<String>,
    pub table: &'a str,
    pub row: usize,
    pub source: (&'a str, &'a str),
}

impl Selection<'_> {
    pub fn line(&self) -> usize {
        1 + 3 * self.row
    }
}

struct Walk<'a> {
    engine: &'a Engine,
    rows: Vec<Selection<'a>>,
}

impl Engine {
    /// Explain a trace returned by `traced` or a reverse lookup on this same
    /// engine and table. As for `render`, only pass a trace from this table.
    pub fn explain(&self, id: usize, path: &Trace) -> Vec<Selection<'_>> {
        let mut w = Walk {
            engine: self,
            rows: Vec::new(),
        };
        w.visit(id, path, None, 0);
        w.rows
    }
}

impl Walk<'_> {
    fn record(&mut self, id: usize, row: usize, slot: Option<&Slot>, depth: usize) {
        let s = &self.engine.snapshot;
        let slot = slot.map(|v| {
            let head = match &v.selector {
                Some((parent, kind)) => format!("{{{parent}}}-{kind}"),
                None => s.tables[id].kind.clone(),
            };
            match &v.role {
                Role::Named(role) => format!("{{{head}:{role}}}"),
                Role::Anonymous(_) => format!("{{{head}}}"),
            }
        });
        self.rows.push(Selection {
            depth,
            slot,
            table: &s.tables[id].kind,
            row,
            source: s.row(id, row),
        });
    }
    fn visit(&mut self, id: usize, t: &Trace, slot: Option<&Slot>, depth: usize) {
        self.record(id, t.row, slot, depth);
        let Some(rule) = self.engine.rules[id].get(t.row) else {
            return;
        };
        if rule.plan.is_empty() {
            for (field, child) in rule.slots.iter().zip(&t.children) {
                self.visit(field.table, child, Some(field), depth + 1);
            }
            return;
        }
        for (step, child) in rule.plan.iter().zip(&t.children) {
            match *step {
                Step::Free(i) => {
                    self.visit(rule.slots[i].table, child, Some(&rule.slots[i]), depth + 1)
                }
                Step::Link { left, right, .. } => {
                    let (a, b) = (&rule.slots[left], &rule.slots[right]);
                    self.record(a.table, child.row, Some(a), depth + 1);
                    self.record(b.table, child.children[0].row, Some(b), depth + 2);
                }
                Step::Dependent(i) => {
                    self.cascade(rule, child, i, (rule.slots[i].table, 0), depth + 1)
                }
            }
        }
    }
    fn cascade(
        &mut self,
        rule: &Rule,
        t: &Trace,
        i: usize,
        (id, base): (usize, usize),
        depth: usize,
    ) {
        self.record(id, t.row, Some(&rule.slots[i]), depth);
        for (&next, child) in rule.cascade.children[i].iter().zip(&t.children) {
            // The trace stores local rows. Select the physical child with the
            // parent's flattened row, including the offset of its own branch.
            let family = self.engine.family(rule.slots[next].table).unwrap();
            self.cascade(rule, child, next, family.children[base + t.row], depth + 1);
        }
    }
}
