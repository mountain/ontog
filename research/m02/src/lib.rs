//! M0.2. Apply one already-resolved Metamath assertion to an OntoG stack.
use ontog::PyRandom;
use ontog_finite::{Collection, Program};
use ontog_m01::Machine as Substitution;
use ontog_wd1::Table;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Error, ErrorKind, Result},
    path::Path,
};

mod link;
mod step;
pub use ontog_m01::{Binding, Machine as SubstitutionEngine};
pub use step::{Expressions, Site, Text};

fn bad(s: impl ToString) -> Error {
    Error::new(ErrorKind::InvalidData, s.to_string())
}
fn get<'a, T>(map: &'a BTreeMap<String, T>, key: &str) -> Result<&'a T> {
    map.get(key)
        .ok_or_else(|| bad(format!("undefined name {key}")))
}
fn canonical(s: &str) -> String {
    s.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}
fn header(h: &str) -> Result<Table> {
    Table::parse("input.relation", h)
}

/// One mutable WD1 stack. Its shape is linked by the existing structure package.
#[derive(Clone)]
pub struct Stack(Collection);
impl Stack {
    pub fn table(&self) -> &Table {
        &self.0
    }
    pub fn push(&mut self, expression: &str) -> Result<()> {
        if !self.0.write(vec![expression.to_owned()])? {
            return Err(bad("push failed"));
        }
        Ok(())
    }
    pub fn top(&self) -> Option<&str> {
        self.0.find(&[]).map(|r| r[0].as_str())
    }
}
#[derive(Default, Debug)]
pub struct Work {
    pub entries: usize,
    pub premises: usize,
    pub obligations: usize,
    pub tokens: usize,
    pub conclusions: usize,
    pub visits: usize,
}
#[derive(Debug)]
pub struct Report {
    pub valid: bool,
    pub output: Option<String>,
    pub reason: String,
    pub witness: BTreeMap<String, String>,
    pub bindings: Table,
    pub before: usize,
    pub after: usize,
    pub work: Work,
}
struct Essential {
    label: String,
    slot: usize,
    pattern: String,
}
struct Rule {
    signature: Table,
    parameters: Table,
    labels: Vec<String>,
    essentials: Vec<Essential>,
    groups: Vec<Vec<String>>,
    conclusion: String,
}
struct Case {
    rule: String,
    context: String,
    stack: Stack,
}
struct Draw {
    rule: String,
    context: String,
    root: usize,
}
struct Plan {
    assign: String,
    mismatch: String,
    distinct_first: bool,
    mandatory: String,
    restricted: String,
    conclusion: String,
}
pub struct Machine {
    sub: Substitution,
    stack: Stack,
    prototype: Collection,
    rules: BTreeMap<String, Rule>,
    cases: BTreeMap<String, Case>,
    draws: BTreeMap<String, Draw>,
    plan: Plan,
    entries: Table,
    sequence: Table,
}
impl Machine {
    pub fn stack(&self) -> Result<Stack> {
        Ok(self.stack.clone())
    }
    pub fn check(&self, name: &str) -> Result<Report> {
        let c = get(&self.cases, name)?;
        self.apply(&c.rule, &c.context, &mut c.stack.clone())
    }
    /// Verify a final claim in a private copy. Ordinary application permits a prefix.
    pub fn verify(&self, name: &str, claim: &str) -> Result<Report> {
        let mut r = self.check(name)?;
        if r.valid && (r.after != 1 || r.output.as_ref() != Some(&canonical(claim))) {
            r.valid = false;
            r.reason = if r.after != 1 {
                "residual-stack"
            } else {
                "claim-mismatch"
            }
            .into();
            r.witness.insert("derived".into(), r.output.take().unwrap());
        }
        Ok(r)
    }
    /// Each native trace provides an entire stack. Never redraw individual slots.
    pub fn draw(&self, name: &str, rng: &mut PyRandom, limit: usize) -> Result<(Report, usize)> {
        let d = get(&self.draws, name)?;
        let e = self.sub.sets().bundle().engine()?;
        for attempt in 1..=limit {
            let pair = e.draw(d.root, rng);
            let mut s = self.stack()?;
            for v in pair[0].split('｜') {
                s.push(v)?;
            }
            let report = self.apply(&d.rule, &d.context, &mut s)?;
            if report.valid && report.after == 1 {
                return Ok((report, attempt));
            }
        }
        Err(bad("proposal budget exhausted"))
    }
}

impl Machine {
    pub fn substitution(&self) -> &Substitution {
        &self.sub
    }

    /// Formal labels for the consumed stack suffix, in declaration order.
    pub fn mandatory(&self, assertion: &str) -> Result<&[String]> {
        Ok(&get(&self.rules, assertion)?.labels)
    }
}
