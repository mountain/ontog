//! Small demand-driven adapter for the existing finite evaluator.
//! Legacy inquiries are independent. A Board shares one store across scoped views.
mod scope;
use ontog::{bound::Bound, Pair, PyRandom};
use ontog_finite::{Collection, Program};
use ontog_wd1::Table;
pub use scope::Board;
use scope::Scopes;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Error, Result},
    path::Path,
    rc::Rc,
};

fn bad(s: impl ToString) -> Error {
    Error::new(std::io::ErrorKind::InvalidData, s.to_string())
}
fn file<'a>(p: &'a Program, name: &str) -> Result<&'a Table> {
    let cat = &p.bundle().catalog;
    Ok(&cat.get(cat.resolve("numbers", name)?)?.data)
}
fn pos(t: &Table, role: &str) -> Result<usize> {
    t.keys
        .iter()
        .position(|(_, k)| k == role)
        .ok_or_else(|| bad(format!("missing {role}")))
}
fn header(s: &str) -> Result<Table> {
    Table::parse("fields.relation", s)
}
fn join(a: &Table, b: &Table, without: bool) -> Result<Table> {
    let mut keys = a.keys.clone();
    let mut equals = vec![];
    let mut extra = vec![];
    for (j, (ty, role)) in b.keys.iter().enumerate() {
        if let Ok(i) = pos(a, role) {
            if &a.keys[i].0 != ty {
                return Err(bad(format!("incompatible types for {role}")));
            }
            equals.push((i, j))
        } else if !without {
            keys.push(b.keys[j].clone());
            extra.push(j)
        }
    }
    if equals.is_empty() && (without || (a.rows.len() > 1 && b.rows.len() > 1)) {
        return Err(bad("unkeyed exclusion or product"));
    }
    let mut rows = vec![];
    for left in &a.rows {
        let matches = |right: &Vec<String>| equals.iter().all(|&(i, j)| left[i] == right[j]);
        if without {
            if !b.rows.iter().any(matches) {
                rows.push(left.clone())
            }
        } else {
            for right in b.rows.iter().filter(|r| matches(r)) {
                let mut row = left.clone();
                row.extend(extra.iter().map(|&j| right[j].clone()));
                rows.push(row)
            }
        }
    }
    Ok(Table { keys, rows })
}
fn distinct(t: &Table, spec: &str) -> Result<Table> {
    let mut out = header(spec)?;
    let indices = out
        .keys
        .iter()
        .map(|key| {
            t.keys
                .iter()
                .position(|k| k == key)
                .ok_or_else(|| bad("unknown projection"))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut seen = BTreeSet::new();
    for row in &t.rows {
        let item: Vec<_> = indices.iter().map(|&i| row[i].clone()).collect();
        if seen.insert(item.clone()) {
            out.rows.push(item)
        }
    }
    Ok(out)
}

#[derive(Clone)]
struct Edge {
    reading: String,
    source: String,
    arg: String,
}
impl Edge {
    fn inputs(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.source.as_str())
            .chain(matches!(self.reading.as_str(), "join" | "without").then_some(self.arg.as_str()))
    }
}
pub struct Lab {
    program: Program,
    prompt: usize,
    inputs: Table,
    facts: Collection,
    domain: Vec<(String, Bound)>,
    base: Graph,
    scopes: Scopes,
}
struct Graph {
    edges: BTreeMap<String, Edge>,
    affected: BTreeSet<String>,
}
impl Graph {
    fn link(
        program: &Program,
        name: &str,
        input: &str,
        mut edges: BTreeMap<String, Edge>,
    ) -> Result<Self> {
        let cat = &program.bundle().catalog;
        let deps = file(program, name)?;

        for result in deps.column("result")? {
            let value = |k| deps.one(&[("result", result)], k).map(str::to_owned);
            let edge = Edge {
                reading: value("reading")?,
                source: value("source")?,
                arg: value("argument")?,
            };
            if (result == "question" || result == input) || cat.resolve("numbers", result).is_ok() {
                return Err(bad(format!("shadowed relation {result}")));
            }
            if !matches!(
                edge.reading.as_str(),
                "join" | "without" | "apply" | "reduce" | "distinct" | "unpivot"
            ) {
                return Err(bad("unknown reading"));
            }
            edges.insert(result.to_owned(), edge);
        }
        // Topological validation also covers negative dependencies. No cycles
        // through absence, and no dependency can be forgotten on deletion.
        let mut ready = BTreeSet::new();
        let mut affected = BTreeSet::from([input.to_owned()]);
        for edge in edges.values() {
            for key in edge.inputs().filter(|k| !edges.contains_key(*k)) {
                if key != "question" && key != input {
                    file(program, key)?;
                }
            }
        }
        while ready.len() < edges.len() {
            let before = ready.len();
            for (k, edge) in &edges {
                if edge
                    .inputs()
                    .all(|s| !edges.contains_key(s) || ready.contains(s))
                {
                    ready.insert(k.clone());
                    if edge.inputs().any(|s| affected.contains(s)) {
                        affected.insert(k.clone());
                    }
                }
            }
            if before == ready.len() || ready.len() > 128 {
                return Err(bad("cyclic or excessive dependency graph"));
            }
        }
        Ok(Self { edges, affected })
    }
}
impl Lab {
    pub fn load(dir: impl AsRef<Path>) -> Result<Self> {
        let program = Program::load(dir)?;
        let cat = &program.bundle().catalog;
        let spec = file(&program, "inquiry")?;
        let prompt = program
            .bundle()
            .engine()?
            .id(cat.resolve("lesson", spec.one(&[], "question")?)?)?;
        let inputs = header(spec.one(&[], "input")?)?;
        let facts = program.collection("numbers", spec.one(&[], "evidence")?)?;
        let mut domain = vec![];
        let forms = file(&program, spec.one(&[], "domain")?)?;
        for (kind, pattern) in forms
            .column("event")?
            .into_iter()
            .zip(forms.column("subject")?)
        {
            domain.push((kind.into(), Bound::new(pattern, pattern)?))
        }
        let base = Graph::link(&program, "dependencies", "evidence", BTreeMap::new())?;
        let scopes = Scopes::load(&program, &base)?;
        Ok(Self {
            program,
            prompt,
            inputs,
            facts,
            domain,
            base,
            scopes,
        })
    }
    pub fn draw(&self, rng: &mut PyRandom) -> Result<Pair> {
        Ok(self.program.bundle().engine()?.draw(self.prompt, rng))
    }
    pub fn ask(&self, scene: &str, lang: &str, text: &str) -> Result<Inquiry<'_>> {
        self.parse(scene, lang, text)?
            .ok_or_else(|| bad("distinct participants required"))
    }
    /// Consume whole proposals in native order. Only a declared mismatch or an
    /// empty conclusion can reject a proposal. Errors propagate without retry.
    pub fn generate(
        &self,
        scene: &str,
        rng: &mut PyRandom,
        limit: usize,
    ) -> Result<(Pair, usize, Inquiry<'_>)> {
        for i in 1..=limit {
            let pair = self.draw(rng)?;
            let Some(mut q) = self.parse(scene, "zh", &pair[0])? else {
                continue;
            };
            if !q.get("conclusion")?.rows.is_empty() {
                return Ok((pair, i, q));
            }
        }
        Err(bad("proposal budget exhausted"))
    }
    fn parse(&self, scene: &str, lang: &str, text: &str) -> Result<Option<Inquiry<'_>>> {
        let (zh, en) = match lang {
            "zh" => (Some(text), None),
            "en" => (None, Some(text)),
            _ => return Err(bad("expected zh or en")),
        };
        let engine = self.program.bundle().engine()?;
        let forest = engine.reverse(self.prompt, zh, en)?;
        if forest.count().to_string() != "1" {
            return Err(bad("expected exactly one question reading"));
        }
        let trace = forest.first().ok_or_else(|| bad("no question"))?;
        let mut args = BTreeMap::new();
        let mut names = BTreeMap::new();
        for (tag, [z, v]) in engine.bindings(self.prompt, &trace) {
            let (_, key) = tag.rsplit_once(':').ok_or_else(|| bad("unnamed role"))?;
            names.insert(v.clone(), z);
            if args.insert(key.to_owned(), v).is_some() {
                return Err(bad("duplicate role"));
            }
        }
        let mut question = self.inputs.clone();
        let mut row = vec![];
        for (_, k) in &question.keys {
            row.push(
                args.remove(k)
                    .ok_or_else(|| bad(format!("unknown slot {k}")))?,
            )
        }
        if !args.is_empty() || !valid(scene) {
            return Err(bad("invalid question or scope"));
        }
        let constraints = file(&self.program, "distinct")?;
        for (x, y) in constraints
            .column("left")?
            .into_iter()
            .zip(constraints.column("right")?)
        {
            if row[pos(&question, x)?] == row[pos(&question, y)?] {
                return Ok(None);
            }
        }
        question.keys.push(("scene".into(), "scene".into()));
        row.push(scene.into());
        question.rows.push(row);
        let mut cache = BTreeMap::new();
        cache.insert("question".into(), Rc::new(question));
        Ok(Some(Inquiry {
            lab: self,
            graph: &self.base,
            names,
            scene: scene.into(),
            facts: self.facts.clone(),
            cache,
            computed: vec![],
            work: 0,
        }))
    }
}
fn valid(s: &str) -> bool {
    !s.trim().is_empty() && !s.contains(['\n', '\r'])
}

#[derive(Clone)]
pub struct Inquiry<'a> {
    graph: &'a Graph,
    lab: &'a Lab,
    names: BTreeMap<String, String>,
    scene: String,
    facts: Collection,
    cache: BTreeMap<String, Rc<Table>>,
    pub computed: Vec<String>,
    pub work: usize,
}
impl Inquiry<'_> {
    // On a revision forget only the evidence cone. Do not compute any result
    // here. A previous caller may still hold an immutable snapshot.
    fn invalidate(&mut self) {
        self.computed.clear();
        self.cache.retain(|k, _| !self.graph.affected.contains(k));
    }
    pub fn put(&mut self, id: &str, scene: &str, event: &str, person: &str) -> Result<bool> {
        if !valid(id) || !valid(scene) {
            return Err(bad("invalid id or scene"));
        }
        let q = &self.cache["question"];
        let mut ok = false;
        for (kind, expr) in &self.lab.domain {
            if kind != event {
                continue;
            }
            let [subject, _] = expr.expand::<Error>(|_, r| {
                let s = q.one(&[], r)?;
                Ok([s.into(), s.into()])
            })?;
            if subject == person {
                ok = true;
                break;
            }
        }
        if !ok {
            return Err(bad("unknown observation or subject"));
        }
        let values = [
            ("id", id),
            ("scene", scene),
            ("event", event),
            ("person", person),
        ];
        let row = self
            .facts
            .keys
            .iter()
            .map(|(_, k)| {
                values
                    .iter()
                    .find(|(role, _)| role == k)
                    .map(|(_, v)| v.to_string())
                    .ok_or_else(|| bad("unknown fact column"))
            })
            .collect::<Result<Vec<_>>>()?;
        let mut relevant = scene == self.scene;
        if let Some(old) = self.facts.find(&[id]) {
            if old == row {
                return Ok(false);
            }
            relevant |= old[pos(&self.facts, "scene")?] == self.scene;
        }
        self.facts.write(row)?;
        if relevant {
            self.invalidate()
        }
        Ok(true)
    }
    pub fn delete(&mut self, id: &str) -> Result<bool> {
        let Some(old) = self.facts.remove(&[id]) else {
            return Ok(false);
        };
        if old[pos(&self.facts, "scene")?] == self.scene {
            self.invalidate()
        }
        Ok(true)
    }
    /// Return a named snapshot. Inputs that changed since the previous call only
    /// cause work on branches needed by this goal.
    pub fn get(&mut self, name: &str) -> Result<Rc<Table>> {
        if let Some(t) = self.cache.get(name) {
            return Ok(t.clone());
        }
        let lab = self.lab;
        let t = if name == "evidence" && !self.graph.edges.contains_key(name) {
            let scene = pos(&self.facts, "scene")?;
            Table {
                keys: self.facts.keys.clone(),
                rows: self
                    .facts
                    .rows
                    .iter()
                    .filter(|r| r[scene] == self.scene)
                    .cloned()
                    .collect(),
            }
        } else if let Some(edge) = self.graph.edges.get(name) {
            let a = self.get(&edge.source)?;
            let arg = edge.arg.as_str();
            match edge.reading.as_str() {
                "without" if a.rows.is_empty() => (*a).clone(),
                "join" | "without" => join(&a, self.get(arg)?.as_ref(), edge.reading == "without")?,
                "unpivot" => {
                    let h = header(arg)?;
                    let [(_, key), (_, attr), (_, value)] = h.keys.as_slice() else {
                        return Err(bad("expected three pivot fields"));
                    };
                    a.unpivot(key, attr, value)?
                }
                "distinct" => distinct(&a, arg)?,
                "apply" | "reduce" => {
                    let answer = if edge.reading == "apply" {
                        lab.program.apply("numbers", arg, &a)?
                    } else {
                        lab.program.reduce("numbers", arg, &a)?
                    };
                    self.work += answer.stats.work;
                    answer.table
                }
                _ => return Err(bad("unknown reading")),
            }
        } else {
            file(&lab.program, name)?.clone()
        };
        let out = Rc::new(t);
        self.cache.insert(name.into(), out.clone());
        self.computed.push(name.into());
        Ok(out)
    }
}

impl Inquiry<'_> {
    /// A presentation over ordinary proof rows. Source ids, negative guards
    /// and alternative witnesses stay inspectable as separate relations.
    pub fn explain(&mut self) -> Result<Table> {
        self.render_reasons("reasons")
    }
    fn render_reasons(&mut self, spec_name: &str) -> Result<Table> {
        let mut out =
            header("{relation:premise}｜{text:claim}｜{text:basis}｜{text:zh}｜{text:en}")?;
        let spec = file(&self.lab.program, spec_name)?;
        let labels = file(&self.lab.program, "labels")?;
        let q = self.cache["question"].clone();
        for row in &spec.rows {
            let name = &row[pos(spec, "premise")?];
            let premises = self.get(name)?;
            if premises.rows.is_empty() {
                continue;
            }
            let format = |x: &str, y: &str| Bound::new(&row[pos(spec, x)?], &row[pos(spec, y)?]);
            let claim_fmt = format("claim", "claim")?;
            let basis_fmt = format("basis", "basis")?;
            let text = format("zh", "en")?;
            for record in &premises.rows {
                let resolve = |_: &str, r: &str| -> Result<Pair> {
                    let v = &record[pos(&premises, r)?];
                    Ok([v.clone(), v.clone()])
                };
                let [claim, _] = claim_fmt.expand(resolve)?;
                let [basis, _] = basis_fmt.expand(resolve)?;
                let [zh, en] = text.expand::<Error>(|ty, r| {
                    let [z, v] = resolve(ty, r)?;
                    if ty == "role" || ty == "string" {
                        let key = if ty == "role" { q.one(&[], &v)? } else { &v };
                        if let Some(name) = self.names.get(key) {
                            return Ok([name.clone(), key.to_owned()]);
                        }
                    }
                    let filters = [("kind", ty), ("value", &v)];
                    if !labels.select(&filters, "zh")?.is_empty() {
                        return Ok([
                            labels.one(&filters, "zh")?.into(),
                            labels.one(&filters, "en")?.into(),
                        ]);
                    }
                    Ok([z, v])
                })?;
                out.rows.push(vec![name.clone(), claim, basis, zh, en]);
            }
        }
        Ok(out)
    }
}
