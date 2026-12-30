//! A module is a relation of definitions. An invocation owns a single
//! WD1 choice witness and deterministic, independently demanded projections.
pub mod flow;
mod module;
pub mod source;

pub use module::Module;
use ontog::{bound::Bound, PyRandom};
use ontog_wd1::{Numbers, Output, Table};
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    rc::Rc,
};

pub type Args = BTreeMap<String, String>;
fn bad(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    pub media: String,
    pub bytes: Rc<[u8]>,
}
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Trace {
    pub calls: usize,
    pub draws: Vec<(usize, usize)>,
    pub solved: Vec<String>,
    pub rendered: Vec<String>,
    pub hits: usize,
}

// Modules are immutable within a deployment. No invocation state is global.
pub struct Library {
    dir: PathBuf,
    modules: BTreeMap<String, Rc<Module>>,
    plans: BTreeMap<String, Rc<flow::Plan>>,
    assets: BTreeMap<String, Value>,
}
impl Library {
    pub fn new(dir: impl AsRef<Path>) -> Self {
        Self {
            dir: dir.as_ref().to_owned(),
            modules: BTreeMap::new(),
            plans: BTreeMap::new(),
            assets: BTreeMap::new(),
        }
    }
    pub fn load(&mut self, name: &str) -> io::Result<Rc<Module>> {
        if let Some(m) = self.modules.get(name) {
            return Ok(m.clone());
        }
        let m = Rc::new(Module::load(&self.dir, name)?);
        self.modules.insert(name.into(), m.clone());
        Ok(m)
    }
    pub fn asset(&mut self, name: &str, media: &str, bytes: &[u8]) {
        self.assets.insert(
            name.into(),
            Value {
                media: media.into(),
                bytes: Rc::from(bytes),
            },
        );
    }
    pub fn page(&self, name: &str, member: &str) -> io::Result<Table> {
        Module::load(&self.dir, name)?.facts(member)
    }
    pub fn session(&mut self, seed: u64) -> Session<'_> {
        Session {
            library: self,
            rng: PyRandom::new(seed),
            calls: BTreeMap::new(),
            bindings: BTreeMap::new(),
            trace: Trace::default(),
            failed: false,
        }
    }
}

struct Invocation {
    module: Rc<Module>,
    args: Args,
    row: Table,
    solutions: BTreeMap<String, Numbers>,
    cache: BTreeMap<String, Value>,
}
impl Invocation {
    fn bind(&mut self, ty: &str, role: &str, trace: &mut Trace) -> io::Result<String> {
        if let Some(j) = self.row.keys.iter().position(|(t, r)| t == ty && r == role) {
            return Ok(self.row.rows[0][j].clone());
        }
        let rules = self
            .module
            .contract()?
            .providers
            .get(ty)
            .ok_or_else(|| bad(format!("missing binding {ty}:{role}")))?;
        if !self.solutions.contains_key(ty) {
            let mut given = Numbers::new();
            for ((t, r), s) in self.row.keys.iter().zip(&self.row.rows[0]) {
                if t == ty {
                    given.insert(
                        r.clone(),
                        s.parse().map_err(|_| bad(format!("invalid {ty}:{r}")))?,
                    );
                }
            }
            trace.solved.push(rules.clone());
            self.solutions.insert(
                ty.into(),
                self.module
                    .apply(rules, &given)?
                    .solution()?
                    .ok_or_else(|| bad("constraint conflict"))?,
            );
        }
        self.solutions
            .get(ty)
            .and_then(|n| n.get(role))
            .map(ToString::to_string)
            .ok_or_else(|| bad(format!("law did not yield {ty}:{role}")))
    }
    fn render(&mut self, output: &str, trace: &mut Trace) -> io::Result<Value> {
        if let Some(v) = self.cache.get(output) {
            trace.hits += 1;
            return Ok(v.clone());
        }
        let module = self.module.clone();
        let port = &module.contract()?.outputs[output];
        let source = module.apply(&port.source, &Numbers::new())?;
        let template = match &source {
            Output::Rows(t) => t.one(&[], &port.column)?.to_owned(),
            Output::Sequence(_, sep) => source
                .fragments(&port.column)?
                .join(port.layout.unwrap_or(sep)),
            Output::Solved(_) => return Err(bad("expected a template projection")),
        };
        let rule = Bound::new(&template, &template)?;
        let [rendered, _] = rule.expand::<io::Error>(|ty, role| {
            let v = self.bind(ty, role, trace)?;
            Ok([v.clone(), v])
        })?;
        let value = Value {
            media: port.media.clone(),
            bytes: Rc::from(rendered.into_bytes()),
        };
        trace.rendered.push(output.to_owned());
        self.cache.insert(output.into(), value.clone());
        Ok(value)
    }
}

pub struct Session<'a> {
    library: &'a mut Library,
    rng: PyRandom,
    calls: BTreeMap<(String, String), Invocation>,
    bindings: BTreeMap<String, flow::Values>,
    pub trace: Trace,
    failed: bool,
}
impl Session<'_> {
    pub fn rng(&self) -> &PyRandom {
        &self.rng
    }
    /// One host record is one template unit. Only the requested column is read.
    pub fn project(&mut self, page: &Table, output: &str, args: &Args) -> io::Result<Value> {
        if self.failed {
            return Err(bad("previous demand failed, start a new session"));
        }
        let result = self.cell(page, output, args);
        if result.is_err() {
            self.failed = true;
        }
        result
    }
    fn cell(&mut self, page: &Table, output: &str, args: &Args) -> io::Result<Value> {
        let cell = page.one(&[], output)?;
        let (reading, _) = page.keys.iter().find(|(_, k)| k == output).unwrap();
        let (open, close) = match reading.as_str() {
            "text" => ('{', '}'),
            "bytes" => ('[', ']'),
            _ => return Err(bad("expected a text or bytes cell")),
        };
        let expr = cell
            .strip_prefix(open)
            .and_then(|s| s.strip_suffix(close))
            .ok_or_else(|| bad("wrong call delimiters"))?;
        if reading == "bytes" && !expr.starts_with('(') {
            return self
                .library
                .assets
                .get(expr)
                .cloned()
                .ok_or_else(|| bad("unknown host asset"));
        }
        let (name, suffix) = expr
            .strip_prefix('(')
            .and_then(|s| s.split_once(')'))
            .ok_or_else(|| bad("expected an evaluated module"))?;
        if !module::module_name(name) {
            return Err(bad("expected local module name"));
        }
        // One occurrence per column. Never collide with an explicit numeric role.
        let role = if suffix.is_empty() {
            "#1"
        } else {
            suffix
                .strip_prefix(':')
                .filter(|s| {
                    !s.is_empty()
                        && s.chars()
                            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
                })
                .ok_or_else(|| bad("invalid role"))?
        };
        self.invoke(name, &format!("{name}:{role}"), output, reading, args)
    }
    fn invoke(
        &mut self,
        name: &str,
        scope: &str,
        output: &str,
        reading: &str,
        args: &Args,
    ) -> io::Result<Value> {
        let module = self.library.load(name)?;
        if module.contains("flow.schemeta")? {
            let plan = self.library.plan(name)?;
            return plan.project(self, scope, output, reading, args);
        }
        let port = module
            .contract()?
            .outputs
            .get(output)
            .ok_or_else(|| bad(format!("unknown output {output}")))?;
        if port.reading != reading {
            return Err(bad("incompatible representation"));
        }
        let call = match self.calls.entry((name.into(), scope.into())) {
            std::collections::btree_map::Entry::Occupied(e) => {
                if e.get().args != *args {
                    return Err(bad(format!("conflicting inputs for {scope}")));
                }
                e.into_mut()
            }
            std::collections::btree_map::Entry::Vacant(e) => {
                let run = module.select(args, &mut self.rng)?;
                self.trace.draws.extend(run.draws);
                self.trace.calls += 1;
                let row = run.output.rows()?;
                e.insert(Invocation {
                    module,
                    args: args.clone(),
                    row,
                    solutions: BTreeMap::new(),
                    cache: BTreeMap::new(),
                })
            }
        };
        call.render(output, &mut self.trace)
    }
}
