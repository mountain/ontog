//! Experimental finite readings over the unmodified WD1 loader and C7 solver.
//! Each named query streams ordered rows. The public result and the live
//! continuation are ordinary Tables. Consumers can stop producers locally.
use ontog::{bound::Bound, PyRandom};
use ontog_wd1::{Bundle, Numbers, Table};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::Path,
};

type R<T> = io::Result<T>;
type Row = BTreeMap<String, String>;
type Columns = Vec<(String, String)>;
fn bad(s: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s.to_string())
}
fn get<'a>(row: &'a Row, k: &str) -> R<&'a str> {
    row.get(k)
        .map(String::as_str)
        .ok_or_else(|| bad(format!("missing binding {k}")))
}
fn header(text: &str) -> R<Columns> {
    let t = Table::parse("projection.relation", text)?;
    let s = t
        .keys
        .iter()
        .map(|(t, k)| format!("{{{t}:{k}}}"))
        .collect::<Vec<_>>()
        .join("｜");
    if s != text {
        return Err(bad("expected a field header"));
    }
    Ok(t.keys)
}
fn slot(s: &str) -> R<(String, String)> {
    let cols = header(s)?;
    if cols.len() != 1 {
        return Err(bad("expected one role"));
    }
    Ok(cols.into_iter().next().unwrap())
}
fn field<'a>(t: &'a Table, role: &str) -> R<&'a str> {
    t.one(&[], role)
}
fn render(expr: &Bound, row: &Row) -> R<String> {
    let [v, _] = expr.expand::<io::Error>(|_, k| {
        let s = get(row, k)?.to_string();
        Ok([s.clone(), s])
    })?;
    Ok(v)
}
fn expr(s: &str) -> R<Bound> {
    Bound::new(s, s)
}
fn bind(row: &mut Row, key: &str, val: &str) -> bool {
    if let Some(old) = row.get(key) {
        old == val
    } else {
        row.insert(key.into(), val.into());
        true
    }
}
fn integer(s: &str) -> R<i64> {
    let n: i64 = s.parse().map_err(bad)?;
    if n.to_string() != s {
        return Err(bad("expected canonical integer"));
    }
    Ok(n)
}
fn positive(s: &str) -> R<i64> {
    let n = integer(s)?;
    if !(1..=1_000_000).contains(&n) {
        return Err(bad(format!("positive small integer expected, got {s}")));
    }
    Ok(n)
}

enum Action {
    Empty,
    Template(Bound),
    Law(String),
}
mod checkpoint;
mod machine;
mod operations;
pub use operations::Collection;
mod plan;
mod store;
mod structure;
use plan::*;
use store::Store;
use structure::View;
enum Op {
    Rules(Machine),
    Solve,
    Facts,
}
struct Plan {
    op: Op,
    depth: usize,
    projection: Option<Columns>,
}
pub struct Program {
    bundle: Bundle,
    plans: BTreeMap<String, Plan>,
    inputs: BTreeMap<String, Columns>,
    roles: BTreeMap<String, BTreeSet<String>>,
    pub budget: usize,
    empty: Store,
    views: BTreeMap<String, View>,
    pins: Table,
}
#[derive(Debug, Default)]
pub struct Stats {
    pub visits: BTreeMap<String, usize>,
    pub laws: BTreeMap<String, usize>,
    pub stops: BTreeMap<String, usize>,
    pub work: usize,
}
#[derive(Debug)]
pub struct Answer {
    pub table: Table,
    pub stats: Stats,
}

// Check only participating descriptors and facts, not unrelated WD1
// namespaces. A singleton probe distinguishes occurrence choice (a draw,
// even with one row) from identity without duplicating an entire table.
fn require_facts(b: &Bundle, id: &str) -> R<()> {
    let t = &b.catalog.get(id)?.data;
    let probe = Table {
        keys: t.keys.clone(),
        rows: t.rows.first().cloned().into_iter().collect(),
    };
    let observed = b.run_rows(id, &probe, &Numbers::new(), &mut PyRandom::new(0))?;
    if !observed.draws.is_empty() || observed.output.rows()? != probe {
        return Err(bad(format!("expected a WD1 facts reading for {id}")));
    }
    Ok(())
}

impl Program {
    /// The source is immutable while a linked program uses its row positions.
    pub fn bundle(&self) -> &Bundle {
        &self.bundle
    }
    pub fn load(root: impl AsRef<Path>) -> R<Self> {
        let root = root.as_ref();
        let bundle = Bundle::load(root)?;
        let views = structure::link(&bundle)?;
        let (empty, columns) = Store::load(&bundle, &views)?;
        let cat = &bundle.catalog;
        let mut exposed = BTreeMap::new();
        let mut inputs = BTreeMap::new();
        for (id, file) in &cat.files {
            if id.ends_with("/outputs.schemeta") {
                require_facts(&bundle, id)?;
                let outputs = &file.data;
                for name in outputs.column("name")? {
                    let q = cat.resolve(&file.space, name)?.to_owned();
                    let declared = outputs.one(&[("name", name)], "columns")?;
                    let cols = header(&render(
                        &columns,
                        &Row::from([("columns".into(), declared.into())]),
                    )?)?;
                    inputs.insert(
                        q.clone(),
                        header(outputs.one(&[("name", name)], "inputs")?)?,
                    );
                    if exposed.insert(q, cols).is_some() {
                        return Err(bad("duplicate public query"));
                    }
                }
            }
        }
        let mut plans = BTreeMap::new();
        for id in exposed.keys() {
            Self::compile(
                &bundle,
                id,
                &views,
                &exposed,
                &mut plans,
                &mut BTreeSet::new(),
            )?;
        }
        let mut roles = BTreeMap::new();
        for (name, law) in &cat.files {
            if law.kind == "law" {
                let mut keys = BTreeSet::new();
                for formula in law.data.column("math")? {
                    keys.extend(expr(formula)?.keys.into_iter().map(|(_, name)| name));
                }
                roles.insert(name.clone(), keys);
            }
        }
        for (id, plan) in &plans {
            if let Op::Rules(m) = &plan.op {
                if let Some(state) = &m.state {
                    for (_, role) in &state.carry {
                        if !roles[&state.law].contains(role) {
                            return Err(bad(format!("{id}: undeclared next field {role}")));
                        }
                    }
                }
            }
        }
        Ok(Self {
            roles,
            bundle,
            plans,
            inputs,
            budget: 5_000_000,
            empty,
            views,
            pins: checkpoint::pins(root)?,
        })
    }
    fn compile(
        b: &Bundle,
        id: &str,
        views: &BTreeMap<String, View>,
        public: &BTreeMap<String, Columns>,
        plans: &mut BTreeMap<String, Plan>,
        stack: &mut BTreeSet<String>,
    ) -> R<()> {
        if plans.contains_key(id) {
            return Ok(());
        }
        if stack.len() >= 48 || !stack.insert(id.into()) {
            return Err(bad(format!("cycle or excessive depth at {id}")));
        }
        let c = &b.catalog;
        let f = c.get(id)?;
        let op = match f.kind.as_str() {
            "law" => Op::Solve,
            "article" | "vocabulary" | "schemeta" => {
                return Err(bad(format!("not a deterministic stage {id}")))
            }
            other => {
                require_facts(b, id)?;
                if other == "relation" || views.contains_key(id) {
                    Op::Facts
                } else {
                    Op::Rules(Machine::link(b, id, views)?)
                }
            }
        };
        let deps = match &op {
            Op::Rules(m) => m.sources.as_slice(),
            _ => &[],
        };
        // Include cached dependencies in the bound on live calls.
        let mut depth = 1;
        for next in deps {
            Self::compile(b, next, views, public, plans, stack)?;
            depth += plans[next].depth;
            if depth > 48 {
                return Err(bad(format!("excessive expanded plan at {id}")));
            }
        }
        plans.insert(
            id.to_owned(),
            Plan {
                op,
                depth,
                projection: public.get(id).cloned(),
            },
        );
        stack.remove(id);
        Ok(())
    }
    fn public(&self, space: &str, name: &str) -> R<(&str, &Columns)> {
        let id = self.bundle.catalog.resolve(space, name)?;
        let columns = self
            .plans
            .get(id)
            .and_then(|p| p.projection.as_ref())
            .ok_or_else(|| bad("no declared output"))?;
        Ok((id, columns))
    }
    /// Begin a resumable, deterministic query with no generator attached.
    pub fn start(&self, space: &str, name: &str, input: &[(&str, &str)]) -> R<Session<'_>> {
        let (id, cols) = self.public(space, name)?;
        let row: Row = input.iter().map(|&(k, v)| (k.into(), v.into())).collect();
        if row.len() != input.len() || row.len() != self.inputs[id].len() {
            return Err(bad("duplicate or missing argument"));
        }
        let mut session = Session::new(self, id, cols, None);
        session.enter(id, row)?;
        Ok(session)
    }
    pub fn run(&self, space: &str, name: &str, input: &[(&str, &str)]) -> R<Answer> {
        self.start(space, name, input)?.finish()
    }
    pub fn apply(&self, space: &str, name: &str, input: &Table) -> R<Answer> {
        validate(input)?;
        let (id, cols) = self.public(space, name)?;
        let positions = self.inputs[id]
            .iter()
            .map(|(_, k)| {
                input
                    .keys
                    .iter()
                    .position(|(_, r)| k == r)
                    .ok_or_else(|| bad("missing argument column"))
            })
            .collect::<R<Vec<_>>>()?;
        let mut session = Session::new(self, id, cols, None);
        for row in &input.rows {
            let args = self.inputs[id]
                .iter()
                .zip(&positions)
                .map(|((_, k), j)| (k.clone(), row[*j].clone()))
                .collect();
            session.enter(id, args)?;
            session.advance(usize::MAX)?;
        }
        session.finish()
    }
    pub fn reduce(&self, space: &str, name: &str, rows: &Table) -> R<Answer> {
        validate(rows)?;
        let (id, cols) = self.public(space, name)?;
        let Op::Rules(m) = &self.plans[id].op else {
            return Err(bad("expected state transitions"));
        };
        if !m.item.as_ref().is_some_and(|k| rows.keys.contains(k)) {
            return Err(bad("missing item column"));
        }
        let mut s = Session::new(self, id, cols, Some(rows));
        s.store.push(id, "start", None, Row::new())?;
        s.finish()
    }
}
fn validate(t: &Table) -> R<()> {
    let roles: BTreeSet<_> = t.keys.iter().map(|(_, k)| k).collect();
    if roles.len() != t.keys.len() || t.rows.iter().any(|r| r.len() != t.keys.len()) {
        return Err(bad("malformed relation"));
    }
    Ok(())
}
fn project(row: &Row, keys: &Columns) -> R<Vec<String>> {
    keys.iter()
        .map(|(_, k)| get(row, k).map(str::to_owned))
        .collect()
}
fn arguments(row: &Row, schema: &Columns) -> R<Row> {
    schema
        .iter()
        .map(|(ty, k)| {
            let v = get(row, k)?;
            match ty.as_str() {
                "positive" => positive(v).map(drop)?,
                "integer" => integer(v).map(drop)?,
                "bool" => v.parse::<bool>().map(drop).map_err(bad)?,
                _ => {}
            }
            Ok((k.clone(), v.into()))
        })
        .collect()
}
/// An ordered, finite evaluation. Control and data live in WD1 relations.
/// On an error, discard the session. A failed task cannot be resumed.
pub struct Session<'a> {
    program: &'a Program,
    store: Store,
    root: String,
    external: Option<&'a Table>,
    stats: Stats,
    budget: usize,
    steps: usize,
    rng: PyRandom,
}
fn tick(map: &mut BTreeMap<String, usize>, id: &str) {
    if let Some(n) = map.get_mut(id) {
        *n += 1
    } else {
        map.insert(id.into(), 1);
    }
}
impl<'a> Session<'a> {
    fn new(program: &'a Program, id: &str, cols: &Columns, external: Option<&'a Table>) -> Self {
        let mut store = program.empty.clone();
        store.results.data.keys = cols.clone();
        Self {
            program,
            store,
            root: id.into(),
            external,
            stats: Stats::default(),
            budget: program.budget,
            steps: 0,
            rng: PyRandom::new(0),
        }
    }
    /// Advance at most n complete transitions. A true result is terminal.
    pub fn advance(&mut self, n: usize) -> R<bool> {
        for _ in 0..n {
            if self.store.tasks.rows.is_empty() {
                return Ok(true);
            }
            if let Err(error) = self.step() {
                // A failed transition may already have changed a cursor.
                // Leave a terminal task, never a resumable partial result.
                if let Some(t) = self.store.tasks.data.rows.last_mut() {
                    t[store::PC] = "fail".into();
                }
                return Err(error);
            }
            self.steps += 1;
        }
        Ok(self.store.tasks.rows.is_empty())
    }
    pub fn finish(mut self) -> R<Answer> {
        self.advance(usize::MAX)?;
        Ok(Answer {
            table: self.store.results.data,
            stats: self.stats,
        })
    }
    fn charge(&mut self) -> R<()> {
        if self.stats.work >= self.budget {
            return Err(bad("incomplete evaluation: budget exhausted"));
        }
        self.stats.work += 1;
        Ok(())
    }
    fn given<'b>(&self, id: &str, get: impl Fn(&str) -> Option<&'b str>) -> R<Numbers> {
        let mut given = Numbers::new();
        for key in &self.program.roles[id] {
            if let Some(v) = get(key) {
                given.insert(key.clone(), positive(v)?);
            }
        }
        Ok(given)
    }
    fn solve(&mut self, id: &str, given: Numbers) -> R<Option<Numbers>> {
        self.charge()?;
        tick(&mut self.stats.laws, id);
        let b = &self.program.bundle;
        let r = b.run(id, &given, &mut self.rng)?;
        if !r.draws.is_empty() {
            return Err(bad("deterministic law attempted to draw"));
        }
        r.output.solution()
    }
}

/// Serialize ordered field records for standalone WD1 reload. Reject cells
/// that WD1 cannot represent instead of silently changing their meaning.
pub fn encode(t: &Table) -> R<String> {
    validate(t)?;
    let mut text = t
        .keys
        .iter()
        .map(|(ty, k)| format!("{{{ty}:{k}}}"))
        .collect::<Vec<_>>()
        .join("｜")
        + "\n";
    for r in &t.rows {
        text.push('\n');
        for s in r {
            if s.trim().is_empty() || s.contains(['\n', '\r']) {
                return Err(bad("unrepresentable WD1 field"));
            }
            let rest = s.trim_start_matches([' ', '\t']);
            let offset = s.len() - rest.len();
            text.push_str(&s[..offset]);
            if rest.trim_start_matches('\\').starts_with('#') {
                text.push('\\')
            }
            text.push_str(rest);
            text.push('\n');
        }
    }
    if Table::parse("result.relation", &text)? != *t {
        return Err(bad("lossy result encoding"));
    }
    Ok(text)
}
