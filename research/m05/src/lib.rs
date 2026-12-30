//! M0.5. Keep the proof graph, the graph of values and the occurrence
//! relation separate. All handles have exactly one replay's lifetime.
use ontog::PyRandom;
use ontog_l1::Sets;
use ontog_m02::{Binding, Expressions, SubstitutionEngine};
use ontog_wd1::Table;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    io::{Error, ErrorKind, Result},
    ops::Deref,
    path::Path,
};
mod arena;
mod store;
pub use arena::Arena;
use arena::Id;
pub use ontog_m02::Site;

/// A trusted verifier of ordered values returns the first unequal token
/// position (including type at zero), or None for exact equality.
pub trait Comparison {
    fn compare(
        &mut self,
        arena: &Arena,
        site: Site<'_>,
        expected: usize,
        received: usize,
    ) -> Result<Option<usize>>;
}
use store::{Plan, Store};

fn table(h: &str) -> Result<Table> {
    Table::parse("input.relation", h)
}
fn bad(s: impl ToString) -> Error {
    Error::new(ErrorKind::InvalidData, s.to_string())
}
fn limit(s: impl ToString) -> Error {
    Error::other(s.to_string())
}
fn num(s: &str) -> Result<usize> {
    s.parse().map_err(bad)
}
pub struct Machine {
    base: ontog_m04::Machine,
    vars: BTreeSet<String>,
    patterns: BTreeMap<String, usize>,
    plan: Plan,
}
impl Machine {
    pub fn load(root: impl AsRef<Path>, ns: &str) -> Result<Self> {
        Self::link(ontog_m04::Machine::load(root, ns)?, ns)
    }
    pub fn from_mm(root: impl AsRef<Path>, ns: &str, text: &str) -> Result<Self> {
        Self::link(ontog_m04::Machine::from_mm(root, ns, text)?, ns)
    }
    pub fn from_tables(
        root: impl AsRef<Path>,
        ns: &str,
        source: Table,
        steps: Table,
    ) -> Result<Self> {
        Self::link(
            ontog_m04::Machine::from_tables(root, ns, source, steps)?,
            ns,
        )
    }
    fn link(base: ontog_m04::Machine, ns: &str) -> Result<Self> {
        let mut vars = BTreeSet::new();
        let mut patterns = BTreeMap::new();
        for (i, r) in base.source().rows.iter().enumerate() {
            match r[0].as_str() {
                "$v" => vars.extend(r[2].split_ascii_whitespace().map(str::to_owned)),
                "$a" | "$p" | "$e" => {
                    patterns.insert(r[1].clone(), i);
                }
                _ => {}
            }
        }
        let plan = Plan::load(base.base().applications().substitution().sets(), ns)?;
        Ok(Self {
            base,
            vars,
            patterns,
            plan,
        })
    }
    pub fn sets(&self) -> &Sets {
        self.base.base().applications().substitution().sets()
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
    pub fn history(&self, r: &Report) -> Result<Table> {
        self.base.history(&r.proof)
    }
    pub fn inspect(&self, r: &Report) -> Result<Table> {
        let (_, sequences, formulas) = r.relations()?;
        self.sets().evaluate(
            &self.plan.inspect,
            &[
                ("expansions", &r.expansions),
                ("typed-values", &formulas),
                ("sequence-nodes", &sequences),
            ],
        )
    }
    pub fn placements(&self, r: &Report) -> Result<Table> {
        self.sets().evaluate(
            &self.plan.explain,
            &[
                ("expansions", &r.expansions),
                ("sites", &r.sites),
                ("local-bindings", &r.bindings),
            ],
        )
    }
    fn run(&self, target: Option<&str>, script: Option<&[String]>) -> Result<Report> {
        self.run_with(target, script, None)
    }
    pub fn run_with<'a>(
        &'a self,
        target: Option<&str>,
        script: Option<&[String]>,
        comparison: Option<&'a mut dyn Comparison>,
    ) -> Result<Report> {
        let mut values = Store::new(self, comparison);
        let mut proof = self.base.run_with(target, script, &mut values)?;
        if !proof.valid && values.has_attempt(proof.nodes.rows.len() + 1) {
            let attempt = proof.nodes.rows.len() + 1;
            proof
                .proof
                .failure
                .insert("attempted-node".into(), attempt.to_string());
        }
        Ok(values.finish(proof))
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
    pub fn proposal(&self) -> usize {
        self.plan.proposal
    }
    pub fn draw(&self, target: &str, rng: &mut PyRandom, limit: usize) -> Result<(Report, usize)> {
        let engine = self.sets().bundle().engine()?;
        for attempt in 1..=limit {
            let pair = engine.draw(self.plan.proposal, rng);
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

#[derive(Debug)]
pub struct Report {
    /// As in M0.4, except the expression cell stores a typed value ID.
    pub proof: ontog_m04::Report,
    pub instances: Table,
    pub sites: Table,
    pub expansions: Table,
    pub bindings: Table,
    arena: Arena,
}
impl Deref for Report {
    type Target = ontog_m04::Report;
    fn deref(&self) -> &Self::Target {
        &self.proof
    }
}
/// The append-only relations used for tracing are ordered by numeric ID.
/// Compare canonical decimal IDs without parsing or allocating in the search.
fn at<'a>(t: &'a Table, id: &str) -> &'a [Vec<String>] {
    let key = (id.len(), id);
    let first = t
        .rows
        .partition_point(|r| (r[0].len(), r[0].as_str()) < key);
    let group = &t.rows[first..];
    &group[..group.partition_point(|r| r[0] == id)]
}
impl Report {
    fn row(&self, node: usize) -> Result<&[String]> {
        node.checked_sub(1)
            .and_then(|i| self.nodes.rows.get(i))
            .map(Vec::as_slice)
            .ok_or_else(|| bad("unknown node"))
    }
    pub fn value_id(&self, node: usize) -> Result<usize> {
        self.arena.value(&self.row(node)?[4])
    }
    pub fn len(&self, node: usize) -> Result<usize> {
        Ok(1 + self.arena.size(self.arena.formula(self.value_id(node)?).1))
    }
    pub fn token(&self, node: usize, index: usize) -> Result<&str> {
        self.arena.token(self.value_id(node)?, index)
    }
    pub fn render(&self, node: usize, max_tokens: usize) -> Result<String> {
        self.arena.render(self.value_id(node)?, max_tokens)
    }
    pub fn unique_nodes(&self) -> usize {
        self.arena.unique()
    }
    pub fn unique_values(&self) -> usize {
        self.arena.values()
    }
    /// Export interned symbols, canonical sequence nodes and typed expressions.
    pub fn relations(&self) -> Result<(Table, Table, Table)> {
        self.arena.relations()
    }
    /// Follow one token through recalls and the actual arguments of conclusions.
    /// No replay, expansion of sibling positions, or join of the whole proof.
    pub fn trace(&self, mut node: usize, mut pos: usize) -> Result<Table> {
        let mut out=table("{integer:node}｜{integer:position}｜{name:label}｜{role:via}｜{slot:slot}｜{name:formal}｜{source:producer}｜{source:offset}")?;
        loop {
            if pos >= self.len(node)? {
                return Err(bad("token position out of range"));
            }
            let row = self.row(node)?;
            let (n, label) = (&row[0], &row[3]);
            let mut entry = vec![n.clone(), pos.to_string(), label.clone()];
            let mut next = None;
            let mut preceding = (0usize, 0usize);
            if let Some(e) = at(&self.dependencies, n).iter().find(|e| e[1] == "reuse") {
                entry.extend(["recall".into(), "-".into(), "-".into()]);
                next = Some((num(&e[3])?, pos));
            } else if let Some(x) = at(&self.expansions, n).iter().find(|x| x[1] == *label) {
                for s in at(&self.sites, &x[2]) {
                    let first = num(&s[3])?;
                    let end = num(&s[4])?;
                    if end <= pos {
                        preceding = (num(&s[1])? + 1, end);
                    }
                    if first <= pos && pos < end {
                        let b = at(&self.bindings, n)
                            .iter()
                            .find(|b| b[1] == s[2] && b[2] == s[5])
                            .ok_or_else(|| bad("missing producer"))?;
                        entry.extend(["argument".into(), s[1].clone(), s[2].clone()]);
                        next = Some((num(&b[3])?, pos - first + 1));
                        break;
                    }
                }
            }
            if let Some((producer, p)) = next {
                if producer >= node {
                    return Err(bad("invalid dependency"));
                }
                entry.extend([producer.to_string(), p.to_string()]);
                out.rows.push(entry);
                (node, pos) = (producer, p);
            } else {
                let literal = preceding
                    .0
                    .checked_add(pos - preceding.1)
                    .ok_or_else(|| limit("literal position overflow"))?;
                entry.extend([
                    "literal".into(),
                    literal.to_string(),
                    "-".into(),
                    "-".into(),
                    "-".into(),
                ]);
                out.rows.push(entry);
                return Ok(out);
            }
        }
    }
}
