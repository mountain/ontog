//! L1: typed ordered relations, read as occurrences or as finite sets.
use ontog::PyRandom;
use ontog_wd1::{Bundle, Numbers, Table};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    io::{Error, ErrorKind, Result},
    path::Path,
};

type Keys = Vec<(String, String)>;
type Row = Vec<String>;
type Filter = Vec<(usize, String)>;
type Emit<'a> = dyn FnMut(&Row) -> Result<bool> + 'a;

fn bad(s: impl ToString) -> Error {
    Error::new(ErrorKind::InvalidData, s.to_string())
}

mod link;
mod sample;
mod visit;

enum Op {
    Facts(String),
    Range(i64, i64, Row, String),
    Project(usize, Vec<usize>),
    Guard(usize, String),
    Match {
        left: usize,
        right: usize,
        shared: Vec<(usize, usize)>,
        extra: Vec<usize>,
        mode: Mode,
    },
}
#[derive(Clone, Copy)]
enum Mode {
    Join,
    Absent,
    Exists,
}
struct Node {
    keys: Keys,
    op: Op,
    distinct: bool,
    depth: usize,
}
struct Recipe {
    accept: usize,
    draws: Vec<usize>,
}
#[derive(Debug, Default, Copy, Clone)]
pub struct Work {
    pub visits: usize,
    pub guards: usize,
    pub positions: usize,
    pub cache_hits: usize,
}
/// Immutable WD1 snapshot. Memoization never contains mutable world state.
pub struct Sets {
    bundle: Bundle,
    ids: BTreeMap<String, usize>,
    nodes: Vec<Node>,
    recipes: BTreeMap<String, Recipe>,
    stats: Cell<Work>,
    law_rng: RefCell<PyRandom>,
    cache: RefCell<BTreeMap<usize, sample::Ranks>>,
    pub budget: usize,
}
impl Sets {
    pub fn bundle(&self) -> &Bundle {
        &self.bundle
    }
    pub fn work(&self) -> Work {
        self.stats.get()
    }
    pub fn forget_samples(&self) {
        self.cache.borrow_mut().clear()
    }
    fn start(&self, name: &str) -> Result<usize> {
        self.stats.set(Work::default());
        self.ids
            .get(name)
            .copied()
            .ok_or_else(|| bad(format!("unknown set {name}")))
    }
    fn bind(&self, id: usize, values: &[(&str, &str)]) -> Result<Filter> {
        let mut filter = Vec::new();
        for &(name, v) in values {
            let i = self.nodes[id]
                .keys
                .iter()
                .position(|(_, k)| k == name)
                .ok_or_else(|| bad(format!("unbound column {name}")))?;
            if filter.iter().any(|(j, _)| *j == i) {
                return Err(bad("duplicate argument"));
            }
            filter.push((i, v.to_owned()));
        }
        Ok(filter)
    }
    /// A member names every column. Use exists to request a partial match.
    pub fn member(&self, name: &str, values: &[(&str, &str)]) -> Result<bool> {
        let id = self.start(name)?;
        if values.len() != self.nodes[id].keys.len() {
            return Err(bad("membership needs a complete tuple"));
        }
        self.any(id, &self.bind(id, values)?)
    }
    pub fn exists(&self, name: &str, values: &[(&str, &str)]) -> Result<bool> {
        let id = self.start(name)?;
        self.any(id, &self.bind(id, values)?)
    }
    /// Visit in encounter order. Return false to stop the entire upstream plan.
    pub fn visit(
        &self,
        name: &str,
        values: &[(&str, &str)],
        mut emit: impl FnMut(&Row) -> Result<bool>,
    ) -> Result<()> {
        let id = self.start(name)?;
        self.stream(id, &self.bind(id, values)?, &mut emit)?;
        Ok(())
    }
    fn materialize(&self, name: &str, unique: bool) -> Result<Table> {
        let id = self.start(name)?;
        let mut rows = Vec::new();
        let mut seen = BTreeSet::new();
        self.stream(id, &vec![], &mut |row| {
            if !unique || self.nodes[id].distinct || seen.insert(row.clone()) {
                rows.push(row.clone());
            }
            Ok(true)
        })?;
        Ok(Table {
            keys: self.nodes[id].keys.clone(),
            rows,
        })
    }
    pub fn members(&self, name: &str) -> Result<Table> {
        self.materialize(name, true)
    }
    pub fn occurrences(&self, name: &str) -> Result<Table> {
        self.materialize(name, false)
    }
}
