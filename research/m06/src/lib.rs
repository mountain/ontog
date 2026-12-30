//! M0.6. Replay on an immutable construction DAG and ask for equality only
//! where a Metamath premise or final claim requires it.
use ontog::PyRandom;
use ontog_l1::Sets;
use ontog_m05::{Arena, Comparison, Site};
use ontog_wd1::Table;
use std::{
    collections::BTreeMap,
    io::{Error, ErrorKind, Result},
    ops::Deref,
    path::Path,
};

mod interval;
mod plan;
use interval::Solver;
use plan::Plan;
fn bad(s: impl ToString) -> Error {
    Error::new(ErrorKind::InvalidData, s.to_string())
}
fn table(h: &str) -> Result<Table> {
    Table::parse("input.relation", h)
}
fn indexed(t: &Table, n: usize) -> Result<&Vec<String>> {
    n.checked_sub(1)
        .and_then(|i| t.rows.get(i))
        .ok_or_else(|| bad("unknown evidence row"))
}
pub struct Machine {
    base: ontog_m05::Machine,
    plan: Plan,
}
impl Deref for Machine {
    type Target = ontog_m05::Machine;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
#[derive(Debug)]
pub struct Report {
    pub execution: ontog_m05::Report,
    /// One row per premise/claim, with its own producer and outcome.
    pub checks: Table,
    /// One row per demand for a span, including failures and cache hits.
    pub comparisons: Table,
    /// Successful proofs only, in topological order.
    pub equalities: Table,
}
impl Deref for Report {
    type Target = ontog_m05::Report;
    fn deref(&self) -> &Self::Target {
        &self.execution
    }
}
impl Machine {
    pub fn load(root: impl AsRef<Path>, ns: &str) -> Result<Self> {
        Self::link(ontog_m05::Machine::load(root, ns)?, ns)
    }
    pub fn from_mm(root: impl AsRef<Path>, ns: &str, text: &str) -> Result<Self> {
        Self::link(ontog_m05::Machine::from_mm(root, ns, text)?, ns)
    }
    pub fn from_tables(
        root: impl AsRef<Path>,
        ns: &str,
        source: Table,
        steps: Table,
    ) -> Result<Self> {
        Self::link(
            ontog_m05::Machine::from_tables(root, ns, source, steps)?,
            ns,
        )
    }
    fn link(base: ontog_m05::Machine, ns: &str) -> Result<Self> {
        let plan = Plan::load(base.sets(), ns)?;
        Ok(Self { base, plan })
    }
    /// Query one occurrence. An unsuccessful interval has no equality proof.
    pub fn justification(&self, r: &Report, event: usize) -> Result<Table> {
        self.explain_events(r, std::slice::from_ref(indexed(&r.comparisons, event)?))
    }
    /// Feed indexed rows to the same join. The full explanation is linear in
    /// uses rather than a nested scan of the three complete input tables.
    pub fn justifications(&self, r: &Report) -> Result<Table> {
        self.explain_events(r, &r.comparisons.rows)
    }
    fn explain_events(&self, r: &Report, events: &[Vec<String>]) -> Result<Table> {
        let mut uses = self.plan.uses.clone();
        let mut proofs = self.plan.proofs.clone();
        let mut demands = self.plan.demands.clone();
        let mut rows = vec![];
        let root = &self.plan.explain;
        let keys = self.sets().visit_with(root, &[], |_| Ok(false))?;
        for event in events {
            let [_, _, _, _, _, _, _, proof, request, _, _] = event.as_slice() else {
                return Err(bad("invalid interval event"));
            };
            if proof == "-" {
                continue;
            }
            uses.rows.push(event.clone());
            proofs
                .rows
                .push(indexed(&r.equalities, proof.parse().map_err(bad)?)?.clone());
            demands
                .rows
                .push(indexed(&r.checks, request.parse().map_err(bad)?)?.clone());
            self.sets().visit_with(
                root,
                &[
                    ("interval-uses", &uses),
                    ("interval-equalities", &proofs),
                    ("demands", &demands),
                ],
                |row| {
                    rows.push(row.clone());
                    Ok(true)
                },
            )?;
            uses.rows.clear();
            proofs.rows.clear();
            demands.rows.clear();
        }
        Ok(Table { keys, rows })
    }
    fn run(&self, target: Option<&str>, script: Option<&[String]>) -> Result<Report> {
        let mut solver = Solver::new(self.sets(), &self.plan);
        let mut execution = self.base.run_with(target, script, Some(&mut solver))?;
        if execution.reason == "claim-mismatch" {
            execution.proof.proof.failure.extend(solver.failure);
        }
        Ok(Report {
            execution,
            checks: solver.checks,
            comparisons: solver.comparisons,
            equalities: solver.equalities,
        })
    }
    pub fn verify(&self, target: &str) -> Result<Report> {
        self.run(Some(target), None)
    }
    pub fn verify_all(&self) -> Result<Report> {
        self.run(None, None)
    }
    pub fn check_script(&self, target: &str, script: &[String]) -> Result<Report> {
        self.run(Some(target), Some(script))
    }
    pub fn draw(&self, target: &str, rng: &mut PyRandom, limit: usize) -> Result<(Report, usize)> {
        let engine = self.sets().bundle().engine()?;
        for attempt in 1..=limit {
            let pair = engine.draw(self.proposal(), rng);
            let steps = pair[0]
                .split_ascii_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            let report = self.check_script(target, &steps)?;
            if report.valid {
                return Ok((report, attempt));
            }
        }
        Err(bad("proposal budget exhausted"))
    }
}
