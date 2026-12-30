//! M0.4. Interpret compressed Metamath steps with scoped, indexed WD1 relations.
use ontog::PyRandom;
use ontog_m03::{Machine as Base, Position};
use ontog_wd1::{Bundle, Table};
use std::{
    io::{Error, ErrorKind, Result},
    ops::Deref,
    path::Path,
};

mod decode;
mod sharing;
use sharing::Plan;

fn bad(s: impl ToString) -> Error {
    Error::new(ErrorKind::InvalidData, s.to_string())
}
fn data<'a>(b: &'a Bundle, ns: &str, key: &str, kind: &str) -> Result<&'a Table> {
    let cat = &b.catalog;
    let d = cat.get(cat.resolve(ns, key)?)?;
    if d.kind != kind {
        return Err(bad(format!("wrong kind for {key}")));
    }
    Ok(&d.data)
}

pub struct Machine {
    base: Base,
    plan: Plan,
}
#[derive(Debug)]
pub struct Report {
    pub proof: ontog_m03::Report,
    /// Saved node identifiers, never a copy of a subproof.
    pub saves: Table,
    /// Distinct read occurrences including position and stack height.
    pub reads: Table,
    pub letters: usize,
    pub headers: usize,
}
impl Deref for Report {
    type Target = ontog_m03::Report;
    fn deref(&self) -> &Self::Target {
        &self.proof
    }
}

impl Machine {
    pub fn load(root: impl AsRef<Path>, ns: &str) -> Result<Self> {
        let root = root.as_ref();
        let bundle = Bundle::load(root)?;
        let cfg = data(&bundle, ns, "visibility", "schemeta")?;
        let input = |key| data(&bundle, ns, cfg.one(&[], key)?, "relation").cloned();
        let (source, steps) = (input("statements")?, input("proofs")?);
        Self::link(root, ns, bundle, source, steps)
    }
    pub fn from_mm(root: impl AsRef<Path>, ns: &str, text: &str) -> Result<Self> {
        let (source, steps) = ontog_m03::reader::read_proof_tokens(text)?;
        Self::from_tables(root, ns, source, steps)
    }
    pub fn from_tables(
        root: impl AsRef<Path>,
        ns: &str,
        source: Table,
        steps: Table,
    ) -> Result<Self> {
        let root = root.as_ref();
        Self::link(root, ns, Bundle::load(root)?, source, steps)
    }
    fn link(root: &Path, ns: &str, b: Bundle, s: Table, p: Table) -> Result<Self> {
        let base = Base::from_token_tables(root, ns, b, s, p)?;
        let plan = Plan::load(&base, ns)?;
        Ok(Self { base, plan })
    }
    fn run(&self, target: Option<&str>, script: Option<&[String]>) -> Result<Report> {
        self.run_with(target, script, &mut ontog_m03::Text)
    }
    pub fn base(&self) -> &Base {
        &self.base
    }
    pub fn run_with(
        &self,
        target: Option<&str>,
        script: Option<&[String]>,
        values: &mut impl ontog_m03::Expressions,
    ) -> Result<Report> {
        let mut reader = decode::Reader::new(&self.plan);
        let mut proof = self.base.replay_with(target, script, &mut reader, values)?;
        if !proof.valid {
            if let Some(n) = reader.failure_offset {
                proof.failure.insert("offset".into(), n.to_string());
            }
            if let Some(label) = reader.header_error {
                proof.failure.insert("header".into(), label);
            }
        }
        Ok(Report {
            proof,
            saves: reader.saves,
            reads: reader.reads,
            letters: reader.letters,
            headers: reader.headers,
        })
    }
    pub fn verify(&self, target: &str) -> Result<Report> {
        self.run(Some(target), None)
    }
    pub fn verify_all(&self) -> Result<Report> {
        self.run(None, None)
    }
    pub fn check_script(&self, target: &str, steps: &[String]) -> Result<Report> {
        self.run(Some(target), Some(steps))
    }
    pub fn scopes(&self) -> Result<Table> {
        self.base.scopes()
    }
    pub fn source(&self) -> &Table {
        self.base.source()
    }
    pub fn support(&self, r: &Report) -> Result<Table> {
        self.base.support(&r.proof)
    }
    /// A separate finite query. This never authorizes a proof step.
    pub fn history(&self, r: &Report) -> Result<Table> {
        self.base.applications().substitution().sets().evaluate(
            &self.plan.explain,
            &[("saved-results", &r.saves), ("read-events", &r.reads)],
        )
    }
    pub fn draw(&self, target: &str, rng: &mut PyRandom, limit: usize) -> Result<(Report, usize)> {
        let e = self
            .base
            .applications()
            .substitution()
            .sets()
            .bundle()
            .engine()?;
        for attempt in 1..=limit {
            let pair = e.draw(self.plan.proposal, rng);
            let steps = pair[0]
                .split_ascii_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            let r = self.check_script(target, &steps)?;
            if r.valid {
                return Ok((r, attempt));
            }
        }
        Err(bad("proposal budget exhausted"))
    }
}
