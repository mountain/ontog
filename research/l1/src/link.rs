use super::*;
use ontog_wd1::Catalog;

fn fields(s: &str) -> Result<Keys> {
    let h = Table::parse("header.relation", s)?;
    let text = h
        .keys
        .iter()
        .map(|(t, k)| format!("{{{t}:{k}}}"))
        .collect::<Vec<_>>()
        .join("｜");
    if s != text {
        return Err(bad("expected a WD1 field header"));
    }
    Ok(h.keys)
}
fn table<'a>(cat: &'a Catalog, ns: &str, name: &str, kind: &str) -> Result<&'a Table> {
    let file = cat.get(cat.resolve(ns, name)?)?;
    if file.kind != kind {
        return Err(bad(format!("{name} must be a {kind}")));
    }
    Ok(&file.data)
}
fn columns(t: &Table, s: &str) -> Result<()> {
    if t.keys != fields(s)? {
        return Err(bad(format!("expected {s}")));
    }
    Ok(())
}
fn index(keys: &Keys, key: &(String, String)) -> Result<Option<usize>> {
    let i = keys.iter().position(|(_, name)| *name == key.1);
    if i.is_some_and(|n| keys[n].0 != key.0) {
        return Err(bad(format!("type mismatch for {}", key.1)));
    }
    Ok(i)
}
fn number(s: &str) -> Result<i64> {
    s.parse::<i64>()
        .ok()
        .filter(|v| v.to_string() == s)
        .ok_or_else(|| bad("invalid integer endpoint"))
}
struct Builder<'a> {
    cat: &'a Catalog,
    ns: &'a str,
    readings: &'a Table,
    edges: BTreeMap<String, &'a Row>,
    ids: BTreeMap<String, usize>,
    nodes: Vec<Node>,
    pending: BTreeSet<String>,
}
impl Builder<'_> {
    fn id(&mut self, name: &str) -> Result<usize> {
        if let Some(id) = self.ids.get(name) {
            return Ok(*id);
        }
        if self.pending.len() >= 64 || !self.pending.insert(name.into()) {
            return Err(bad(format!("recursive or excessive plan at {name}")));
        }
        let node = if let Some(&r) = self.edges.get(name) {
            let (reading, src, arg) = (&r[1], &r[2], &r[3]);
            let setting = |k| {
                self.readings
                    .one(&[("reading", reading)], k)
                    .map(str::to_owned)
            };
            let op = setting("operation")?;
            let columns = setting("columns")?;
            let binary = matches!(op.as_str(), "join" | "exists" | "absent");
            if (binary && !matches!(columns.as_str(), "shared" | "same"))
                || (!binary && columns != "source")
            {
                return Err(bad("invalid reading schema"));
            }
            let distinct = match setting("keep")?.as_str() {
                "all" => false,
                "first" => true,
                _ => return Err(bad("unknown multiplicity")),
            };
            let a = self.id(src)?;
            let mut depth = self.nodes[a].depth + 1;
            let (keys, op) = match op.as_str() {
                "range" => {
                    let Op::Facts(path) = &self.nodes[a].op else {
                        return Err(bad("expected an interval declaration"));
                    };
                    let t = &self.cat.get(path)?.data;
                    if !t
                        .keys
                        .starts_with(&fields("{integer:lower}｜{integer:upper}")?)
                        || t.rows.len() != 1
                    {
                        return Err(bad(
                            "expected exactly one pair of bounds and optional carried fields",
                        ));
                    }
                    let mut k = fields(arg)?;
                    if k.len() != 1 || k[0].0 != "integer" || index(&t.keys, &k[0])?.is_some() {
                        return Err(bad("expected a fresh integer column"));
                    }
                    k.extend_from_slice(&t.keys[2..]);
                    let row = &t.rows[0];
                    let (lo, hi) = (number(&row[0])?, number(&row[1])?);
                    if lo <= hi && (hi as i128 - lo as i128 + 1) > usize::MAX as i128 {
                        return Err(bad("unaddressable range"));
                    }
                    (k, Op::Range(lo, hi, row[2..].to_vec(), path.clone()))
                }
                "project" => {
                    let k = fields(arg)?;
                    let pick = k
                        .iter()
                        .map(|c| {
                            index(&self.nodes[a].keys, c)?
                                .ok_or_else(|| bad("missing projection column"))
                        })
                        .collect::<Result<Vec<_>>>()?;
                    (k, Op::Project(a, pick))
                }
                "guard" => {
                    let law = self.cat.resolve(self.ns, arg)?;
                    table(self.cat, self.ns, arg, "law")?;
                    let k = self.nodes[a].keys.clone();
                    if k.iter().any(|(t, _)| t != "integer") {
                        return Err(bad("WD1 numeric guards require integer inputs"));
                    }
                    (k, Op::Guard(a, law.into()))
                }
                "join" | "exists" | "absent" => {
                    let b = self.id(arg)?;
                    depth = depth.max(self.nodes[b].depth + 1);
                    let left = &self.nodes[a].keys;
                    let mut k = left.clone();
                    let mut shared = vec![];
                    let mut extra = vec![];
                    for (j, c) in self.nodes[b].keys.iter().enumerate() {
                        if let Some(i) = index(left, c)? {
                            shared.push((i, j))
                        } else if op == "join" {
                            extra.push(j);
                            k.push(c.clone());
                        }
                    }
                    if shared.is_empty() {
                        return Err(bad("unkeyed product or exclusion"));
                    }
                    if columns == "same"
                        && (shared.len() != left.len() || shared.len() != self.nodes[b].keys.len())
                    {
                        return Err(bad("reading requires equal typed columns"));
                    }
                    let mode = match op.as_str() {
                        "join" => Mode::Join,
                        "exists" => Mode::Exists,
                        _ => Mode::Absent,
                    };
                    (
                        k,
                        Op::Match {
                            left: a,
                            right: b,
                            shared,
                            extra,
                            mode,
                        },
                    )
                }
                _ => return Err(bad(format!("unknown operation {op}"))),
            };
            if depth > 64 {
                return Err(bad("excessive linked depth"));
            }
            Node {
                keys,
                op,
                distinct,
                depth,
            }
        } else {
            let path = self.cat.resolve(self.ns, name)?;
            let t = table(self.cat, self.ns, name, "relation")?;
            Node {
                keys: t.keys.clone(),
                op: Op::Facts(path.into()),
                distinct: false,
                depth: 1,
            }
        };
        let i = self.nodes.len();
        self.nodes.push(node);
        self.ids.insert(name.into(), i);
        self.pending.remove(name);
        Ok(i)
    }
}
impl Sets {
    pub fn load(root: impl AsRef<Path>, ns: &str) -> Result<Self> {
        Self::from_bundle(Bundle::load(root)?, ns)
    }
    /// Link ordinary inputs prepared in memory without rescanning the deployment.
    pub fn from_bundle(bundle: Bundle, ns: &str) -> Result<Self> {
        let cat = &bundle.catalog;
        let config = table(cat, ns, "sets", "schemeta")?;
        columns(
            config,
            "{schemeta:readings}｜{schemeta:plans}｜{schemeta:sampling}",
        )?;
        let get = |r| table(cat, ns, config.one(&[], r)?, "schemeta");
        let readings = get("readings")?;
        columns(
            readings,
            "{relation:reading}｜{operation:operation}｜{schema:columns}｜{multiplicity:keep}",
        )?;
        let mut b = Builder {
            cat,
            ns,
            readings,
            edges: BTreeMap::new(),
            ids: BTreeMap::new(),
            nodes: vec![],
            pending: BTreeSet::new(),
        };
        for plan in get("plans")?.column("plan")? {
            let t = table(cat, ns, plan, "schemeta")?;
            columns(
                t,
                "{relation:result}｜{relation:reading}｜{relation:source}｜{template:argument}",
            )?;
            for r in &t.rows {
                let s = r[0].clone();
                if cat.resolve(ns, &s).is_ok() || b.edges.insert(s.clone(), r).is_some() {
                    return Err(bad(format!("duplicate definition {s}")));
                }
            }
        }
        for k in b.edges.keys().cloned().collect::<Vec<_>>() {
            b.id(&k)?;
        }
        for (path, f) in &cat.files {
            if f.space == ns && f.kind == "relation" {
                b.id(path
                    .rsplit_once('/')
                    .unwrap()
                    .1
                    .strip_suffix(".relation")
                    .unwrap())?;
            }
        }
        let sampling = get("sampling")?;
        columns(
            sampling,
            "{sampler:name}｜{relation:accept}｜{relation:steps}",
        )?;
        let mut recipes = BTreeMap::new();
        for r in &sampling.rows {
            let accept = b.id(&r[1])?;
            let mut scope = vec![];
            let mut draws = vec![];
            for s in table(cat, ns, &r[2], "relation")?.column("source")? {
                let id = b.id(s)?;
                for key in &b.nodes[id].keys {
                    if index(&scope, key)?.is_none() {
                        scope.push(key.clone())
                    }
                }
                draws.push(id);
            }
            for key in &b.nodes[accept].keys {
                if index(&scope, key)?.is_none() {
                    return Err(bad("incomplete proposal"));
                }
            }
            if recipes
                .insert(r[0].clone(), Recipe { accept, draws })
                .is_some()
            {
                return Err(bad("duplicate sampling plan"));
            }
        }
        let Builder { nodes, ids, .. } = b;
        Ok(Self {
            bundle,
            ids,
            nodes,
            recipes,
            cache: RefCell::default(),
            law_rng: RefCell::new(PyRandom::new(0)),
            stats: Cell::default(),
            budget: 2_000_000,
        })
    }
}
