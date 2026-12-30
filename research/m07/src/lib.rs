//! M0.7. The sampling front end stays on M0.6. A database replay has its
//! own committed prefix, with proof-local handles that never cross a commit.
use ontog_l1::Sets;
use ontog_wd1::Table;
use std::{
    io::{Error, ErrorKind, Result},
    path::Path,
};
mod interval;
mod lifecycle;
use lifecycle::Lifetime;
fn bad(s: impl ToString) -> Error {
    Error::new(ErrorKind::InvalidData, s.to_string())
}
fn table(h: &str) -> Result<Table> {
    Table::parse("input.relation", h)
}
pub struct Machine {
    example: ontog_m06::Machine,
    policy: interval::Policy,
    lifetime: Lifetime,
}
impl Machine {
    pub fn load(root: impl AsRef<Path>, ns: &str) -> Result<Self> {
        let example = ontog_m06::Machine::load(root, ns)?;
        let sets = example.sets();
        let policy = interval::Policy::load(sets, ns)?;
        let lifetime = Lifetime::load(sets, ns)?;
        Ok(Self {
            example,
            policy,
            lifetime,
        })
    }
    pub fn verify(&self, name: &str) -> Result<ontog_m06::Report> {
        self.example.verify(name)
    }
    pub fn draw(
        &self,
        name: &str,
        rng: &mut ontog::PyRandom,
        limit: usize,
    ) -> Result<(ontog_m06::Report, usize)> {
        self.example.draw(name, rng, limit)
    }
}

mod proof;
mod source;
use proof::Graph;
use source::{Id, Pair, Source, Sym};
fn context(name: &str, e: Error) -> Error {
    Error::new(e.kind(), format!("{name}: {e}"))
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub steps: usize,
    pub saves: usize,
    pub reads: usize,
    pub dependencies: usize,
    pub checks: usize,
    pub events: usize,
    pub proofs: usize,
    pub nodes: usize,
}
impl Counts {
    fn of(g: &Graph, deps: &[Id]) -> Self {
        Self {
            steps: g.steps.len(),
            saves: g.saves.len(),
            reads: g.reads,
            dependencies: deps.len(),
            checks: g.checks.len(),
            events: g.arena.events(),
            proofs: g.arena.proofs(),
            nodes: g.arena.nodes(),
        }
    }
    fn accumulate(&mut self, c: &Counts) {
        self.steps += c.steps;
        self.saves += c.saves;
        self.reads += c.reads;
        self.dependencies += c.dependencies;
        self.checks += c.checks;
        self.events += c.events;
        self.proofs += c.proofs;
        self.nodes += c.nodes;
    }
}
#[derive(Debug)]
pub struct Summary<'a> {
    pub name: &'a str,
    pub ordinal: usize,
    pub span: (usize, usize),
    pub counts: Counts,
    pub retained: lifecycle::Disposition,
}
#[derive(Default, Debug)]
pub struct Stats<'a> {
    pub axioms: usize,
    pub theorems: usize,
    pub totals: Counts,
    pub retained_graphs: usize,
    pub retained_edges: usize,
    pub most_events: (&'a str, usize),
    pub most_nodes: (&'a str, usize),
}
struct Commit<'a> {
    summary: Summary<'a>,
    active: Box<[Pair]>,
    deps: Option<Vec<Id>>,
    graph: Option<Graph>,
}
pub struct Database<'a> {
    machine: &'a Machine,
    text: &'a str,
    src: Source<'a>,
    stats: Stats<'a>,
}
impl Machine {
    pub fn stream<'a>(&'a self, text: &'a str) -> Result<Database<'a>> {
        self.observe(text, |_, _| Ok(()))
    }
    /// A callback sees only successfully checked statements. A bad suffix
    /// returns Err, never a partially verified Database.
    pub fn observe<'a>(
        &'a self,
        text: &'a str,
        mut emit: impl FnMut(&Summary, &[&str]) -> Result<()>,
    ) -> Result<Database<'a>> {
        let mut db = Database {
            machine: self,
            text,
            src: Source::default(),
            stats: Stats::default(),
        };
        db.read(&mut emit)?;
        Ok(db)
    }
}
impl<'a> Database<'a> {
    pub fn stats(&self) -> &Stats<'a> {
        &self.stats
    }
    fn verify_next(
        &mut self,
        id: Id,
        span: (usize, usize),
        active: &[Pair],
        emit: &mut impl FnMut(&Summary, &[&str]) -> Result<()>,
    ) -> Result<()> {
        let m = self.machine;
        let name = self.src.statements[id].name;
        let (graph, deps) =
            proof::prove(&self.src, &m.policy, id, &self.text[span.0..span.1], active)?;
        let retained = m.lifetime.decide(m.example.sets(), name)?;
        let counts = Counts::of(&graph, &deps);
        let stats = &mut self.stats;
        let summary = Summary {
            name,
            ordinal: stats.theorems + 1,
            span,
            counts,
            retained,
        };
        let refs: Vec<_> = deps.iter().map(|&d| self.src.statements[d].name).collect();
        emit(&summary, &refs)?;
        stats.theorems += 1;
        if summary.counts.events > stats.most_events.1 {
            stats.most_events = (name, summary.counts.events)
        }
        if summary.counts.nodes > stats.most_nodes.1 {
            stats.most_nodes = (name, summary.counts.nodes)
        }
        stats.totals.accumulate(&summary.counts);
        stats.retained_graphs += retained.graph as usize;
        if retained.dependencies {
            stats.retained_edges += deps.len()
        }
        self.src.statements[id].commit = Some(Box::new(Commit {
            summary,
            active: active.into(),
            deps: retained.dependencies.then_some(deps),
            graph: retained.graph.then_some(graph),
        }));
        Ok(())
    }
    fn lookup(&self, name: &str) -> Result<(Id, &Commit<'a>)> {
        let &id = self
            .src
            .labels
            .get(name)
            .ok_or_else(|| bad("unknown label"))?;
        let commit = self.src.statements[id]
            .commit
            .as_deref()
            .ok_or_else(|| bad("not an established theorem"))?;
        Ok((id, commit))
    }
    pub fn summary(&self, name: &str) -> Result<&Summary<'a>> {
        Ok(&self.lookup(name)?.1.summary)
    }
    fn recover(&self, id: Id, c: &Commit) -> Result<(Graph, Vec<Id>)> {
        let span = c.summary.span;
        let (g, deps) = proof::prove(
            &self.src,
            &self.machine.policy,
            id,
            &self.text[span.0..span.1],
            &c.active,
        )?;
        if Counts::of(&g, &deps) != c.summary.counts || c.deps.as_ref().is_some_and(|d| d != &deps)
        {
            return Err(bad("replay disagrees with original verification"));
        }
        Ok((g, deps))
    }
}

mod restore;
pub use restore::Explanation;
