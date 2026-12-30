//! Mounted member relations for an explicitly selected .ontog source.
//! This adapter uses the unmodified WD1 loader and its static diagnostics.
use crate::{bad, source, Args};
use ontog::{bound::Bound, PyRandom};
use ontog_wd1::{Bundle, Numbers, Output, Table};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Stage(PathBuf);
impl Stage {
    fn new() -> io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        loop {
            let dir = std::env::temp_dir().join(format!(
                "ontog-kind-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match builder.create(&dir) {
                Ok(()) => return Ok(Self(dir)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn module_name(s: &str) -> bool {
    s.strip_suffix(".ontog").is_some_and(source::valid_atom)
}

pub(crate) fn read(dir: &Path, name: &str) -> io::Result<source::Source> {
    if !module_name(name) {
        return Err(bad(format!("invalid module name {name}")));
    }
    let path = dir.join(name);
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err(bad("expected regular module file"));
    }
    source::parse(&fs::read_to_string(path)?).map_err(|e| bad(format!("{name}: {e}")))
}

#[derive(Default)]
struct Closure {
    // Definition name -> declaring module and body. No import-order shadowing.
    definitions: BTreeMap<String, (String, String)>,
    seen: BTreeSet<String>,
    active: BTreeSet<String>,
}
impl Closure {
    fn visit(&mut self, dir: &Path, name: &str) -> io::Result<()> {
        if self.seen.contains(name) {
            return Ok(());
        }
        if !self.active.insert(name.into()) {
            return Err(bad(format!("cyclic import of {name}")));
        }
        if self.active.len() > 128 {
            return Err(bad("module depth exceeds 128"));
        }
        let src = read(dir, name)?;
        for child in src.imports {
            self.visit(dir, &child)?;
        }
        for (key, body) in src.definitions {
            // Container definitions cannot install external bindings or locks.
            if matches!(
                key.as_str(),
                "mounts.schemeta" | "libraries.schemeta" | "imports.schemeta"
            ) {
                return Err(bad(format!(
                    "deployment directive {key} outside this profile"
                )));
            }
            if let Some((other, _)) = self.definitions.insert(key.clone(), (name.into(), body)) {
                return Err(bad(format!("duplicate {key} in {other} and {name}")));
            }
        }
        self.active.remove(name);
        self.seen.insert(name.into());
        Ok(())
    }
}

fn col(t: &Table, role: &str) -> io::Result<usize> {
    t.keys
        .iter()
        .position(|(_, r)| r == role)
        .ok_or_else(|| bad(format!("missing column {role}")))
}

#[derive(Debug)]
pub(crate) struct Port {
    pub source: String,
    pub column: String,
    pub reading: String,
    pub media: String,
    pub layout: Option<&'static str>,
}
#[derive(Debug)]
pub(crate) enum Input {
    Match(usize),
    Bind(String, String),
}
#[derive(Debug)]
pub(crate) struct Contract {
    pub root: String,
    pub providers: BTreeMap<String, String>,
    pub inputs: BTreeMap<String, Input>,
    pub outputs: BTreeMap<String, Port>,
}

pub struct Module {
    bundle: Bundle,
    members: Table,
    contract: Option<Contract>,
}

/// Run the declared WD1 reading without touching the caller's stream.
/// Effects beyond those of the entry relation are rejected.
fn deterministic(bundle: &Bundle, name: &str, given: &Numbers) -> io::Result<Output> {
    let id = bundle.catalog.resolve("main", name)?;
    let run = bundle.run(id, given, &mut PyRandom::new(0))?;
    if !run.draws.is_empty() {
        return Err(bad(format!("unexpected choice outside entry: {name}")));
    }
    Ok(run.output)
}

impl Module {
    pub fn load(dir: &Path, name: &str) -> io::Result<Self> {
        let mut closure = Closure::default();
        closure.visit(dir, name)?;
        let stage = Stage::new()?;
        let mut membership = String::from("{name:member}｜{name:origin}｜{kind:kind}\n");
        for (member, (origin, body)) in &closure.definitions {
            fs::write(stage.0.join(member), body)?;
            let (_, kind) = member.split_once('.').unwrap();
            membership.push_str(&format!("\n{member}\n{origin}\n{kind}\n"));
        }
        if !closure.definitions.contains_key("parts.schemeta") {
            fs::write(
                stage.0.join("parts.schemeta"),
                concat!(
                    include_str!("../../../wd1/profile/parts.schemeta"),
                    "\n\nontog\nfacts\n"
                ),
            )?;
        }
        fs::write(stage.0.join(name), membership)?;
        let bundle = Bundle::load(&stage.0)?;
        let members = deterministic(&bundle, name, &Numbers::new())?.rows()?;
        let mut module = Self {
            bundle,
            members,
            contract: None,
        };
        let kind = &module
            .bundle
            .catalog
            .get(module.bundle.catalog.resolve("main", name)?)?
            .kind;
        if module.contains("evaluation.schemeta")? {
            let policy = module.facts("evaluation.schemeta")?;
            let select = |field| policy.one(&[("kind", kind)], field);
            let entry = select("entry")?;
            // A vocabulary collection can expose the profile without an entry.
            if module.contains(entry)? {
                module.contract = Some(module.compile(
                    entry,
                    select("inputs")?,
                    select("outputs")?,
                    select("forms")?,
                    select("providers")?,
                )?);
            }
        }
        Ok(module)
    }
    pub fn members(&self) -> &Table {
        &self.members
    }
    pub(crate) fn contains(&self, name: &str) -> io::Result<bool> {
        Ok(self.members.select(&[("member", name)], "origin")?.len() == 1)
    }
    fn table(&self, name: &str) -> io::Result<&Table> {
        if !self.contains(name)? {
            return Err(bad(format!("not a visible member: {name}")));
        }
        Ok(&self
            .bundle
            .catalog
            .get(self.bundle.catalog.resolve("main", name)?)?
            .data)
    }
    pub fn facts(&self, name: &str) -> io::Result<Table> {
        self.table(name)?;
        deterministic(&self.bundle, name, &Numbers::new())?.rows()
    }
    pub(crate) fn contract(&self) -> io::Result<&Contract> {
        self.contract
            .as_ref()
            .ok_or_else(|| bad("data-only module has no declared entry"))
    }
    fn compile(
        &self,
        entry: &str,
        inp: &str,
        out: &str,
        forms: &str,
        providers: &str,
    ) -> io::Result<Contract> {
        let e = self.facts(entry)?;
        let root = e.one(&[], "root")?.to_owned();
        let t = self.table(&root)?;
        let declarations = self.facts(providers)?;
        let mut providers = BTreeMap::new();
        for ty in declarations.column("binding")? {
            let role = declarations.one(&[("binding", ty)], "provider")?;
            if e.keys.iter().any(|(_, r)| r == role) {
                let name = e.one(&[], role)?;
                self.table(name)?;
                providers.insert(ty.to_owned(), name.to_owned());
            }
        }
        let it = self.facts(inp)?;
        let mut inputs = BTreeMap::new();
        let mut claimed = BTreeSet::new();
        for key in it.column("input")? {
            let spec = it.one(&[("input", key)], "binding")?;
            let slot = Bound::new(spec, spec)?;
            let [(ty, role)] = slot.keys.as_slice() else {
                return Err(bad("expected one input slot"));
            };
            if spec != format!("{{{ty}:{role}}}") || !claimed.insert(role.clone()) {
                return Err(bad(format!("invalid or duplicate input {spec}")));
            }
            let input = match it.one(&[("input", key)], "reading")? {
                "match" => {
                    let j = col(t, role)?;
                    if t.keys[j].0 != *ty {
                        return Err(bad(format!("type mismatch {spec}")));
                    }
                    Input::Match(j)
                }
                "bind" if col(t, role).is_err() => Input::Bind(ty.clone(), role.clone()),
                _ => return Err(bad(format!("invalid reading or shadowed input {key}"))),
            };
            inputs.insert(key.to_owned(), input);
        }
        let ot = self.facts(out)?;
        let ft = self.facts(forms)?;
        let mut outputs = BTreeMap::new();
        for key in ot.column("output")? {
            let get = |r| ot.one(&[("output", key)], r);
            let source = get("source")?;
            let column = get("column")?;
            col(self.table(source)?, column)?;
            let form = get("form")?;
            let reading = ft.one(&[("form", form)], "reading")?;
            let media = ft.one(&[("form", form)], "media")?;
            let layout = match ft.one(&[("form", form)], "layout")? {
                "paragraphs" => Some("\n\n"),
                "lines" => Some("\n"),
                "source" => None,
                other => return Err(bad(format!("unknown layout {other}"))),
            };
            if !matches!(reading, "text" | "bytes") {
                return Err(bad(format!("unknown representation {reading}")));
            }
            outputs.insert(
                key.to_owned(),
                Port {
                    source: source.into(),
                    column: column.into(),
                    reading: reading.into(),
                    media: media.into(),
                    layout,
                },
            );
        }
        if outputs.is_empty() {
            return Err(bad("no declared outputs"));
        }
        Ok(Contract {
            root,
            providers,
            inputs,
            outputs,
        })
    }
    pub(crate) fn select(&self, args: &Args, rng: &mut PyRandom) -> io::Result<ontog_wd1::Run> {
        let spec = self.contract()?;
        let data = self.table(&spec.root)?;
        if let Some(k) = args.keys().find(|k| !spec.inputs.contains_key(*k)) {
            return Err(bad(format!("unknown input {k}")));
        }
        let mut conditions = Vec::new();
        let mut parameters = Vec::new();
        for (key, mode) in &spec.inputs {
            match mode {
                Input::Match(j) => {
                    if let Some(value) = args.get(key) {
                        conditions.push((*j, value))
                    }
                }
                Input::Bind(ty, role) => {
                    let v = args
                        .get(key)
                        .ok_or_else(|| bad(format!("missing input {key}")))?;
                    if spec.providers.contains_key(ty)
                        && !v.parse::<i64>().is_ok_and(|n| n > 0 && n.to_string() == *v)
                    {
                        return Err(bad(format!("expected positive integer {key}")));
                    }
                    parameters.push(((ty.clone(), role.clone()), v.clone()));
                }
            }
        }
        let id = self.bundle.catalog.resolve("main", &spec.root)?;
        let mut run = if conditions.is_empty() {
            self.bundle.run(id, &Numbers::new(), rng)?
        } else {
            let rows = data
                .rows
                .iter()
                .filter(|row| conditions.iter().all(|(j, v)| &row[*j] == *v))
                .cloned()
                .collect::<Vec<_>>();
            if rows.is_empty() {
                return Err(bad("no matching input"));
            }
            self.bundle.run_rows(
                id,
                &Table {
                    keys: data.keys.clone(),
                    rows,
                },
                &Numbers::new(),
                rng,
            )?
        };
        // Add supplied cells to one selected row only, never to the candidate pool.
        let Output::Rows(row) = &mut run.output else {
            return Err(bad("entry did not produce rows"));
        };
        if row.rows.len() != 1 {
            return Err(bad("entry must yield a single row"));
        }
        for (slot, value) in parameters {
            row.keys.push(slot);
            row.rows[0].push(value);
        }
        Ok(run)
    }
    pub(crate) fn apply(&self, name: &str, given: &Numbers) -> io::Result<Output> {
        deterministic(&self.bundle, name, given)
    }
}
