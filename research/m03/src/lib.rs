//! M0.3. Resolve proof instructions against a lexical environment, then replay
//! them with M0.2. Public inputs are ordered declarations and labels, never a stack.
use ontog::PyRandom;
use ontog_m02::{Machine as Applications, Stack};
use ontog_wd1::{Bundle, Table};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Error, ErrorKind, Result},
    path::Path,
};

mod link;
pub mod reader;
mod verify;
pub use ontog_m02::{Expressions, Text};
pub use verify::{Instruction, Instructions, Position};

fn bad(s: impl ToString) -> Error {
    Error::new(ErrorKind::InvalidData, s.to_string())
}
fn table(h: &str) -> Result<Table> {
    Table::parse("input.relation", h)
}
fn get<'a>(b: &'a Bundle, ns: &str, name: &str, kind: &str) -> Result<&'a Table> {
    let c = &b.catalog;
    let entry = c.get(c.resolve(ns, name)?)?;
    if entry.kind != kind {
        return Err(bad(format!("expected {name}.{kind}")));
    }
    Ok(&entry.data)
}
fn shape(t: &Table, h: &str) -> Result<()> {
    if t.keys != table(h)?.keys || t.rows.iter().any(|r| r.len() != t.keys.len()) {
        return Err(bad(format!("expected {h}")));
    }
    Ok(())
}
fn row<const N: usize>(xs: [&str; N]) -> Vec<String> {
    xs.map(str::to_owned).into()
}

#[derive(Debug, Default)]
pub struct Work {
    pub proofs: usize,
    pub steps: usize,
    pub hits: usize,
}

#[derive(Debug)]
pub struct Report {
    pub valid: bool,
    pub reason: String,
    pub entered: Vec<String>,
    pub work: Work,
    /// One row per attempted instruction, before any descent into a lemma.
    pub references: Table,
    /// One row per successful instruction, after its dependencies.
    pub nodes: Table,
    /// Distinguish actual arguments from the proof of the called assertion.
    pub dependencies: Table,
    pub completed: Table,
    pub failure: BTreeMap<String, String>,
}

struct Scope {
    parent: usize,
    open: usize,
    end: usize,
}
struct Label {
    at: usize,
    block: usize,
    script: Vec<String>,
}
struct Plan {
    resolve: String,
    support: String,
    proposal: usize,
    candidate: Table,
    preceding: Table,
    extent: Table,
}
pub struct Machine {
    app: Applications,
    plan: Plan,
    source: Table,
    blocks: Vec<Scope>,
    labels: BTreeMap<String, Label>,
    order: Vec<String>,
}
impl Machine {
    pub fn load(root: impl AsRef<Path>, ns: &str) -> Result<Self> {
        let root = root.as_ref();
        let bundle = Bundle::load(root)?;
        let config = get(&bundle, ns, "visibility", "schemeta")?;
        let input = |key| get(&bundle, ns, config.one(&[], key)?, "relation").cloned();
        let (s, p) = (input("statements")?, input("proofs")?);
        Self::link(root, ns, bundle, s, p, false)
    }
    pub fn from_mm(root: impl AsRef<Path>, ns: &str, text: &str) -> Result<Self> {
        let (s, p) = reader::read_mm(text)?;
        Self::from_tables(root, ns, s, p)
    }
    pub fn from_tables(root: impl AsRef<Path>, ns: &str, s: Table, p: Table) -> Result<Self> {
        let root = root.as_ref();
        Self::link(root, ns, Bundle::load(root)?, s, p, false)
    }

    pub fn source(&self) -> &Table {
        &self.source
    }
    pub fn scopes(&self) -> Result<Table> {
        let mut t = table("{integer:block}｜{integer:parent}｜{integer:open}｜{integer:end}")?;
        for (i, b) in self.blocks.iter().enumerate() {
            t.rows
                .push([i, b.parent, b.open, b.end].map(|n| n.to_string()).into());
        }
        Ok(t)
    }

    pub fn verify(&self, target: &str) -> Result<Report> {
        self.run(&[target], None)
    }
    pub fn verify_all(&self) -> Result<Report> {
        self.run(
            &self.order.iter().map(String::as_str).collect::<Vec<_>>(),
            None,
        )
    }
    /// Replace just the target's instructions, for this request only.
    pub fn check_script(&self, target: &str, steps: &[String]) -> Result<Report> {
        self.run(&[target], Some(steps))
    }
    pub fn draw(&self, target: &str, rng: &mut PyRandom, limit: usize) -> Result<(Report, usize)> {
        let e = self.app.substitution().sets().bundle().engine()?;
        for i in 1..=limit {
            let script = e.draw(self.plan.proposal, rng);
            let steps = script[0]
                .split_ascii_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            let r = self.check_script(target, &steps)?;
            if r.valid {
                return Ok((r, i));
            }
        }
        Err(bad("proposal budget exhausted"))
    }
}

impl Machine {
    /// Join a returned trace on demand. Explanations are data, never proof inputs.
    pub fn support(&self, report: &Report) -> Result<Table> {
        self.app.substitution().sets().evaluate(
            &self.plan.support,
            &[
                ("proof-nodes", &report.nodes),
                ("dependency-edges", &report.dependencies),
                ("reference-log", &report.references),
            ],
        )
    }
}

impl Machine {
    /// Extension point for a trusted proof reader. Ordinary verify() still
    /// accepts label instructions only. Token tables preserve script order.
    pub fn from_token_tables(
        root: &Path,
        ns: &str,
        bundle: Bundle,
        s: Table,
        p: Table,
    ) -> Result<Self> {
        Self::link(root, ns, bundle, s, p, true)
    }
    pub fn applications(&self) -> &Applications {
        &self.app
    }
    pub fn replay<I: Instructions>(
        &self,
        target: Option<&str>,
        script: Option<&[String]>,
        reader: &mut I,
    ) -> Result<Report> {
        self.replay_with(target, script, reader, &mut Text)
    }
    pub fn replay_with<I: Instructions>(
        &self,
        target: Option<&str>,
        script: Option<&[String]>,
        reader: &mut I,
        values: &mut impl Expressions,
    ) -> Result<Report> {
        match target {
            Some(name) => self.execute(&[name], script, reader, values),
            None if script.is_none() => self.execute(
                &self.order.iter().map(String::as_str).collect::<Vec<_>>(),
                None,
                reader,
                values,
            ),
            None => Err(bad("script requires a target")),
        }
    }
}
