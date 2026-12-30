//! OntoG. Read-only compiled templates over a 0.3 row snapshot.
pub mod feedback;
pub use feedback::{Program, Run};
mod adaptive;
pub use adaptive::{IndexPolicy, IndexStats};
mod dependent;
mod explain;
pub use explain::Selection;
mod naming;
pub use naming::english_key;
mod forest;
mod query;
mod relation;
pub mod rng;
pub mod snapshot;
pub use forest::{Forest, Probability};
pub use rng::PyRandom;
use serde_json::Value;
use snapshot::Snapshot;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, Error, ErrorKind};
use std::path::Path;

pub fn case(s: &str, mode: u8) -> String {
    if mode == 0 {
        return s.to_owned();
    }
    if s.is_ascii() {
        let mut upper = mode == 1;
        let mut buf = s.as_bytes().to_vec();
        for b in &mut buf {
            *b = if upper {
                b.to_ascii_uppercase()
            } else {
                b.to_ascii_lowercase()
            };
            upper = *b == b' ';
        }
        return String::from_utf8(buf).unwrap();
    }
    let mut buf = String::with_capacity(s.len());
    for (i, word) in s.split(' ').enumerate() {
        if i > 0 {
            buf.push(' ')
        }
        let mut cs = word.chars();
        if let Some(first) = cs.next() {
            if i == 0 && mode == 2 {
                buf.push_str(&word.to_lowercase())
            } else {
                buf.extend(first.to_uppercase());
                buf.push_str(&cs.as_str().to_lowercase())
            }
        }
    }
    buf
}

fn invalid(msg: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidData, msg.into())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    pub row: usize,
    pub children: Vec<Trace>,
}
impl Trace {
    pub fn json(&self) -> Value {
        let mut items = vec![Value::from(self.row)];
        items.extend(self.children.iter().map(Self::json));
        Value::Array(items)
    }
}
#[derive(Hash, Eq, PartialEq, Debug, Clone)]
enum Role {
    Named(String),
    Anonymous(usize),
}
#[derive(Debug)]
struct Slot {
    table: usize,
    role: Role,
    selector: Option<(String, String)>,
}
#[derive(Debug)]
enum Part {
    Literal([String; 3]),
    Ref(usize),
}
#[derive(Debug)]
struct Rule {
    slots: Vec<Slot>,
    plan: Vec<relation::Step>,
    cascade: dependent::Plan,
    parts: [Vec<Part>; 2],
    anchors: [String; 2],
}
fn literal(out: &mut Vec<Part>, s: &str) -> io::Result<()> {
    if s.contains('}') {
        return Err(invalid(format!("Unbalanced brace in {s}")));
    }
    if !s.is_empty() {
        out.push(Part::Literal([s.to_owned(), case(s, 1), case(s, 2)]))
    }
    Ok(())
}
impl Rule {
    fn compile(ids: &HashMap<String, usize>, (z, e): (&str, &str)) -> io::Result<Self> {
        let mut slots = Vec::<Slot>::new();
        let mut parts = [Vec::new(), Vec::new()];
        for (lane, mut text) in [z, e].into_iter().enumerate() {
            let mut seq = HashMap::<usize, usize>::new();
            let mut touched = HashSet::new();
            while let Some((before, tail)) = text.split_once('{') {
                literal(&mut parts[lane], before)?;
                // A cascade consists of adjacent expressions. Only braces *inside*
                // one expression count towards its depth. Compile from inside out,
                // interning each typed binding once; only the outermost is printed.
                let depth = 1 + tail.bytes().take_while(|&b| b == b'{').count();
                if depth > 3 {
                    return Err(invalid("expression nesting exceeds three brace levels"));
                }
                let mut rest = &tail[depth - 1..];
                let mut selector_key: Option<String> = None;
                for level in 0..depth {
                    if level > 0 {
                        rest = rest
                            .strip_prefix('-')
                            .ok_or_else(|| invalid("expected '-' after selector"))?;
                    }
                    let (tok, after) = rest
                        .split_once('}')
                        .ok_or_else(|| invalid("Missing closing brace"))?;
                    rest = after;
                    if tok.contains('{') {
                        return Err(invalid("misplaced opening brace"));
                    }
                    if level == 0 && depth > 1 && !tok.contains(':') {
                        if tok.is_empty()
                            || !tok
                                .chars()
                                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
                        {
                            return Err(invalid("bad selector role"));
                        }
                        selector_key = Some(tok.to_owned());
                        continue;
                    }
                    let (ty, name) = match tok.split_once(':') {
                        Some((k, r)) => (k, Some(r)),
                        None => (tok, None),
                    };
                    let selector = selector_key.take().map(|key| (key, ty.to_owned()));
                    let id = if selector.is_some() {
                        if name.is_none()
                            || ty.is_empty()
                            || !ty
                                .chars()
                                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
                        {
                            return Err(invalid(
                                "expected a named dependent slot {{role}-type:name}",
                            ));
                        }
                        usize::MAX
                    } else {
                        *ids.get(ty)
                            .ok_or_else(|| invalid(format!("Unknown class {ty}")))?
                    };
                    let role = if let Some(r) = name {
                        if r.is_empty()
                            || !r
                                .chars()
                                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
                        {
                            return Err(invalid(format!("Invalid role {r}")));
                        }
                        Role::Named(r.to_string())
                    } else {
                        let n = seq.entry(id).or_default();
                        *n += 1;
                        Role::Anonymous(*n)
                    };
                    let idx = match slots
                        .iter()
                        .position(|v| v.table == id && v.role == role && v.selector == selector)
                    {
                        Some(i) => i,
                        None if lane == 0 => {
                            slots.push(Slot {
                                table: id,
                                role,
                                selector,
                            });
                            slots.len() - 1
                        }
                        _ => return Err(invalid(format!("English-only slot {tok}"))),
                    };

                    touched.insert(idx);
                    if level + 1 == depth {
                        parts[lane].push(Part::Ref(idx));
                    } else if let Role::Named(label) = &slots[idx].role {
                        selector_key = Some(label.clone());
                    } else {
                        return Err(invalid("nested binding requires a role"));
                    }
                }
                text = rest;
            }
            literal(&mut parts[lane], text)?;
            if touched.len() != slots.len() {
                return Err(invalid(format!("Unpaired slots in {z} / {e}")));
            }
        }
        let anchors = std::array::from_fn(|i| {
            parts[i]
                .iter()
                .filter_map(|p| {
                    if let Part::Literal(v) = p {
                        Some(&v[0])
                    } else {
                        None
                    }
                })
                .max_by_key(|s| s.len())
                .cloned()
                .unwrap_or_default()
        });
        Ok(Rule {
            slots,
            plan: vec![],
            cascade: dependent::Plan::default(),
            parts,
            anchors,
        })
    }
    fn fill(&self, vals: &[Pair]) -> Pair {
        let one = |i: usize| {
            let mut s = String::with_capacity(
                self.parts[i]
                    .iter()
                    .map(|part| match part {
                        Part::Literal(lit) => lit[0].len(),
                        Part::Ref(j) => vals[*j][i].len(),
                    })
                    .sum(),
            );
            for p in &self.parts[i] {
                s.push_str(match p {
                    Part::Literal(lit) => &lit[0],
                    Part::Ref(j) => &vals[*j][i],
                })
            }
            s
        };
        [one(0), one(1)]
    }
}

pub type Pair = [String; 2];
pub struct Engine {
    namespaced: bool,
    program: Option<Program>,
    pub snapshot: Snapshot,
    ids: HashMap<String, usize>,
    rules: Vec<Vec<Rule>>,
    relations: Vec<relation::Relation>,
    families: Vec<dependent::Family>,
    scheduler: adaptive::Scheduler,
}
impl Engine {
    /// Compile a complete tree without writing any files into the supplied corpus.
    pub fn from_dir(dir: impl AsRef<Path>) -> io::Result<Self> {
        Self::from_dir_with_policy(dir, IndexPolicy::Auto)
    }
    pub fn from_dir_with_policy(dir: impl AsRef<Path>, policy: IndexPolicy) -> io::Result<Self> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static ID: AtomicU64 = AtomicU64::new(0);
        let dir = dir.as_ref();
        let base = std::env::temp_dir().join(format!(
            "ontog-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&base)?;
        let target = base.join("corpus.ogi");
        let result =
            snapshot::build(dir, &target).and_then(|_| Self::open_with_policy(&target, policy));
        // On Linux the mapping remains valid after unlink, including for read-only input directories.
        let cleanup = std::fs::remove_dir_all(&base);
        result.and_then(|eng| cleanup.map(|_| eng))
    }
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        Self::open_with_policy(path, IndexPolicy::Auto)
    }
    pub fn open_with_policy(path: impl AsRef<Path>, policy: IndexPolicy) -> io::Result<Self> {
        Self::load(path.as_ref(), policy, None)
    }

    /// Link a snapshot with qualified names and an explicit lexical environment
    /// per defining namespace. Only these bindings are visible to static slots.
    /// An import alias is not an alternate physical owner of a child table.
    pub fn open_scoped(
        path: impl AsRef<Path>,
        locals: &HashMap<String, HashMap<String, String>>,
    ) -> io::Result<Self> {
        Self::load(path.as_ref(), IndexPolicy::Auto, Some(locals))
    }

    fn load(
        path: &Path,
        policy: IndexPolicy,
        locals: Option<&HashMap<String, HashMap<String, String>>>,
    ) -> io::Result<Self> {
        let namespaced = locals.is_some();
        let snapshot = Snapshot::load(path, namespaced)?;
        let ids: HashMap<_, _> = snapshot
            .tables
            .iter()
            .enumerate()
            .map(|(i, t)| (t.kind.clone(), i))
            .collect();
        let mut scopes = HashMap::new();
        if let Some(locals) = locals {
            for (space, names) in locals {
                let mut scope = HashMap::with_capacity(names.len());
                for (name, target) in names {
                    if name.is_empty() || name.contains('/') {
                        return Err(invalid(format!("{space}: invalid local name {name}")));
                    }
                    let id = ids.get(target).ok_or_else(|| {
                        invalid(format!("{space}: unknown binding {name} = {target}"))
                    })?;
                    scope.insert(name.clone(), *id);
                }
                scopes.insert(space.as_str(), scope);
            }
        }
        let mut rules = Vec::with_capacity(ids.len());
        for (i, table) in snapshot.tables.iter().enumerate() {
            let mut rows = vec![];
            if table.rule {
                let visible = if namespaced {
                    let (space, _) = table
                        .kind
                        .rsplit_once('/')
                        .expect("checked in Snapshot::load");
                    scopes
                        .get(space)
                        .ok_or_else(|| invalid(format!("{}: missing bindings", table.kind)))?
                } else {
                    &ids
                };
                for j in 0..table.n {
                    rows.push(
                        Rule::compile(visible, snapshot.row(i, j))
                            .map_err(|e| invalid(format!("{} row {}: {e}", table.kind, j + 1)))?,
                    );
                }
            }
            rules.push(rows);
        }
        let mut eng = Self {
            namespaced,
            program: None,
            snapshot,
            ids,
            rules,
            relations: vec![],
            families: vec![],
            scheduler: adaptive::Scheduler::new(policy),
        };
        eng.dependent()?;
        for i in 0..eng.rules.len() {
            eng.validate(i, 0)?;
        }
        eng.link()?;
        eng.program = eng.build_program()?;
        Ok(eng)
    }
    fn validate(&self, id: usize, d: usize) -> io::Result<HashSet<(usize, String)>> {
        if d > 4 {
            return Err(invalid("Reference cycle or nesting exceeds four edges"));
        }
        let mut names = HashSet::new();
        for r in &self.rules[id] {
            let mut local = HashSet::new();
            for s in &r.slots {
                if let Role::Named(x) = &s.role {
                    local.insert((s.table, x.clone()));
                }
            }
            for s in &r.slots {
                if s.selector.is_some() {
                    continue;
                }
                let more = self.validate(s.table, d + 1)?;
                if !local.is_disjoint(&more) {
                    return Err(invalid("Cross-level slot capture"));
                }
                local.extend(more);
            }
            names.extend(local);
        }
        Ok(names)
    }
    pub fn id(&self, kind: &str) -> io::Result<usize> {
        self.ids
            .get(kind)
            .copied()
            .ok_or_else(|| invalid(format!("Unknown class {kind}")))
    }
    fn leaf(&self, id: usize, rid: usize) -> Pair {
        let (z, e) = self.snapshot.row(id, rid);
        [
            z.to_owned(),
            if self.snapshot.tables[id].cap {
                case(e, 1)
            } else {
                e.to_owned()
            },
        ]
    }
    fn fill(&self, id: usize, r: &Rule, values: &[Pair]) -> Pair {
        let mut v = r.fill(values);
        if self.snapshot.tables[id].cap {
            v[1] = case(&v[1], 1)
        }
        v
    }
    fn choose<const TRACE: bool>(&self, id: usize, rng: &mut PyRandom) -> (Pair, Trace) {
        let rid = rng.below(self.snapshot.tables[id].n);
        let mut path = Trace {
            row: rid,
            children: vec![],
        };
        if self.rules[id].is_empty() {
            return (self.leaf(id, rid), path);
        }
        let rule = &self.rules[id][rid];
        if !rule.plan.is_empty() {
            let vals = self.choose_linked::<TRACE>(rule, rng, &mut path);
            return (self.fill(id, rule, &vals), path);
        }
        let mut vals = Vec::with_capacity(rule.slots.len());
        if TRACE {
            path.children.reserve(rule.slots.len())
        }
        for s in &rule.slots {
            let (value, p) = self.choose::<TRACE>(s.table, rng);
            vals.push(value);
            if TRACE {
                path.children.push(p)
            }
        }
        (self.fill(id, rule, &vals), path)
    }
    pub fn draw(&self, id: usize, rng: &mut PyRandom) -> Pair {
        self.choose::<false>(id, rng).0
    }
    pub fn traced(&self, id: usize, rng: &mut PyRandom) -> (Pair, Trace) {
        self.choose::<true>(id, rng)
    }
    /// Replay a trace from this engine and table.
    pub fn render(&self, id: usize, path: &Trace) -> Pair {
        if self.rules[id].is_empty() {
            return self.leaf(id, path.row);
        }
        let rule = &self.rules[id][path.row];
        let vals = self.values(rule, path);
        self.fill(id, rule, &vals)
    }
    pub fn bindings(&self, id: usize, path: &Trace) -> BTreeMap<String, Pair> {
        let mut o = BTreeMap::new();
        if !self.rules[id].is_empty() {
            let r = &self.rules[id][path.row];
            for (s, value) in r.slots.iter().zip(self.values(r, path)) {
                let label = match &s.role {
                    Role::Anonymous(i) => i.to_string(),
                    Role::Named(name) => name.clone(),
                };
                let kind = if let Some((_, suffix)) = &s.selector {
                    suffix
                } else {
                    &self.snapshot.tables[s.table].kind
                };
                o.insert(format!("{kind}:{label}"), value);
            }
        }
        o
    }
    pub fn reverse(&self, id: usize, zh: Option<&str>, en: Option<&str>) -> io::Result<Forest> {
        let parse = |s: &str, lane| query::Query::new(self, s, lane).full(id);
        Ok(match (zh, en) {
            (None, None) => return Err(invalid("Supply a complete Chinese or English text")),
            (Some(z), None) => parse(z, 0),
            (None, Some(e)) => parse(e, 1),
            (Some(z), Some(e)) => {
                let f = parse(z, 0);
                if f.is_empty() {
                    f
                } else {
                    f.meet(&parse(e, 1))
                }
            }
        })
    }
}

pub mod bound;
