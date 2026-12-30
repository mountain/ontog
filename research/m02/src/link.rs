use super::*;
use ontog_wd1::Catalog;

fn table<'a>(cat: &'a Catalog, ns: &str, name: &str, kind: &str, h: &str) -> Result<&'a Table> {
    let def = cat.get(cat.resolve(ns, name)?)?;
    if def.kind != kind || def.data.keys != header(h)?.keys {
        return Err(bad(format!("bad schema for {name}")));
    }
    Ok(&def.data)
}
fn unique<T>(map: &mut BTreeMap<String, T>, key: &str, value: T) -> Result<()> {
    if map.insert(key.to_owned(), value).is_some() {
        return Err(bad(format!("duplicate {key}")));
    }
    Ok(())
}
impl Plan {
    fn link(steps: &Table, mandatory: &str) -> Result<Self> {
        let names = steps.column("operation")?;
        let distinct_first = match names.as_slice() {
            ["bind", "match", "distinct", "conclude"] => false,
            ["bind", "distinct", "match", "conclude"] => true,
            _ => {
                return Err(bad(
                    "expected one binding, both checks and one final conclusion",
                ))
            }
        };
        let src = |op| steps.one(&[("operation", op)], "source").map(str::to_owned);
        Ok(Self {
            assign: src("bind")?,
            mismatch: src("match")?,
            restricted: src("distinct")?,
            mandatory: mandatory.into(),
            conclusion: src("conclude")?,
            distinct_first,
        })
    }
}

struct Linker<'a> {
    sub: &'a Substitution,
    vars: &'a Table,
    markers: &'a Table,
    plan: &'a Plan,
}
impl Linker<'_> {
    // Keep declaration positions across both hypothesis kinds. Only unused
    // floating hypotheses disappear. Mandatory $e rows retain multiplicity.
    fn compile(&self, hyps: &Table, conclusion: &str, groups: Vec<&str>) -> Result<Rule> {
        let mut slots = self.sub.signature(conclusion)?.clone();
        let mut floating = header("{integer:rank}｜{variable:formal}｜{type:sort}")?;
        let mut formals = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut essential = BTreeMap::new();
        for (i, r) in hyps.rows.iter().enumerate() {
            if !seen.insert(&r[1]) {
                return Err(bad("duplicate hypothesis label"));
            }
            match self.markers.one(&[("kind", &r[0])], "reading")? {
                "bind" => {
                    let words = r[2].split_ascii_whitespace().collect::<Vec<_>>();
                    let [sort, v] = words.as_slice() else {
                        return Err(bad("expected typecode and formal"));
                    };
                    if self.vars.one(&[("symbol", v)], "sort")? != *sort || !formals.insert(*v) {
                        return Err(bad("duplicate or mistyped floating variable"));
                    }
                    floating
                        .rows
                        .push(vec![i.to_string(), v.to_string(), sort.to_string()]);
                }
                "match" => {
                    for slot in &self.sub.signature(&r[2])?.rows {
                        if !formals.contains(slot[0].as_str()) {
                            return Err(bad("essential uses an inactive variable"));
                        }
                        if !slots.rows.contains(slot) {
                            slots.rows.push(slot.clone());
                        }
                    }
                    essential.insert(i, r[2].clone());
                }
                _ => return Err(bad("unknown hypothesis reading")),
            }
        }
        let sets = self.sub.sets();
        let chosen = sets.evaluate(
            &self.plan.mandatory,
            &[("floating", &floating), ("slots", &slots)],
        )?;
        if chosen.keys != floating.keys
            || chosen.rows.len() != slots.rows.len()
            || slots
                .rows
                .iter()
                .any(|s| !chosen.rows.iter().any(|r| r[1..] == s[..]))
        {
            return Err(bad("incomplete floating signature"));
        }
        let mut parameters = header("{integer:slot}｜{variable:formal}")?;
        let mut essentials = vec![];
        let mut labels = vec![];
        for (i, row) in hyps.rows.iter().enumerate() {
            let slot = labels.len();
            if let Some(pattern) = essential.remove(&i) {
                essentials.push(Essential {
                    slot,
                    label: row[1].clone(),
                    pattern,
                });
            } else if let Some(r) = chosen.rows.iter().find(|r| r[0] == i.to_string()) {
                parameters.rows.push(vec![slot.to_string(), r[1].clone()]);
            } else {
                continue;
            }
            labels.push(row[1].clone());
        }
        if parameters.rows.len() != slots.rows.len() {
            return Err(bad("bad hypothesis alignment"));
        }
        // A group denotes all its unordered pairs. Intersect its membership
        // with mandatory variables before asking for any pair.
        let mut members = header("{group:group}｜{variable:formal}")?;
        for (i, text) in groups.iter().enumerate() {
            let mut vars = BTreeSet::new();
            for v in text.split_ascii_whitespace() {
                self.vars.one(&[("symbol", v)], "sort")?;
                if !vars.insert(v) {
                    return Err(bad("repeated distinct variable"));
                }
                members.rows.push(vec![i.to_string(), v.into()]);
            }
            if vars.len() < 2 {
                return Err(bad("invalid distinct group"));
            }
        }
        let selected = sets.evaluate(
            &self.plan.restricted,
            &[("members", &members), ("slots", &slots)],
        )?;
        if selected.keys != members.keys {
            return Err(bad("wrong restriction schema"));
        }
        let mut required = vec![vec![]; groups.len()];
        for r in selected.rows {
            let i: usize = r[0].parse().map_err(bad)?;
            required
                .get_mut(i)
                .ok_or_else(|| bad("invalid group index"))?
                .push(r[1].clone());
        }
        required.retain(|r| r.len() > 1);
        Ok(Rule {
            signature: slots,
            parameters,
            labels,
            essentials,
            groups: required,
            conclusion: conclusion.into(),
        })
    }
}

impl Machine {
    pub fn load(root: impl AsRef<Path>, ns: &str) -> Result<Self> {
        let root = root.as_ref();
        Self::from_bundle(root, ns, ontog_wd1::Bundle::load(root)?, &BTreeMap::new())
    }
    /// A source reader can supply the active hypothesis frames as ordered tables.
    pub fn from_bundle(
        root: &Path,
        ns: &str,
        bundle: ontog_wd1::Bundle,
        frames: &BTreeMap<String, Table>,
    ) -> Result<Self> {
        let sub = Substitution::from_bundle(bundle, ns)?;
        let sets = sub.sets();
        let cat = &sets.bundle().catalog;
        let profile = &cat.get(cat.resolve(ns, "application")?)?.data;
        let name = |k| profile.one(&[], k);
        let facts = |key, h| table(cat, ns, name(key)?, "relation", h);
        let desc = |key, h| table(cat, ns, name(key)?, "schemeta", h);
        let markers = desc("markers", "{marker:kind}｜{operation:reading}")?;
        let plan = Plan::link(
            desc("steps", "{operation:operation}｜{relation:source}")?,
            name("mandatory")?,
        )?;
        let defs = facts(
            "rules",
            "{assertion:name}｜{relation:hypotheses}｜{pattern:conclusion}",
        )?;
        let distinct = facts("distinct", "{assertion:assertion}｜{sequence:distinct}")?;
        let sub_cfg = &cat.get(cat.resolve(ns, "substitution")?)?.data;
        let vars = table(
            cat,
            ns,
            sub_cfg.one(&[], "variables")?,
            "relation",
            "{symbol:symbol}｜{type:sort}",
        )?;
        let linker = Linker {
            sub: &sub,
            vars,
            markers,
            plan: &plan,
        };
        let mut rules = BTreeMap::new();
        let schema = "{marker:kind}｜{label:label}｜{expression:body}";
        let shape = header(schema)?.keys;
        let column = defs
            .keys
            .iter()
            .position(|(_, key)| key == &plan.conclusion)
            .ok_or_else(|| bad("missing conclusion field"))?;
        for r in &defs.rows {
            let h = match frames.get(&r[1]) {
                Some(t) if t.keys == shape && t.rows.iter().all(|row| row.len() == shape.len()) => {
                    t
                }
                Some(_) => return Err(bad("bad hypothesis frame")),
                None => table(cat, ns, &r[1], "relation", schema)?,
            };
            let conclusion = &r[column];
            let groups = distinct.select(&[("assertion", &r[0])], "distinct")?;
            unique(&mut rules, &r[0], linker.compile(h, conclusion, groups)?)?;
        }
        for r in &distinct.rows {
            get(&rules, &r[0])?;
        }
        // Reuse the linked .stack/.map readers unchanged. Keep only their
        // lightweight instances after loading the finite Program.
        let program = Program::load(root)?;
        let space = name("space")?;
        let sequence = header("{sequence:expression}")?;
        let stack_for = |id: &str| -> Result<Stack> {
            let t = table(cat, space, id, "stack", "{sequence:expression}")?;
            let s = program.collection(space, id)?;
            if &*s != t {
                return Err(bad("stack load changed the source"));
            }
            Ok(Stack(s))
        };
        let stack = stack_for(name("stack")?)?;
        if !stack.table().rows.is_empty() {
            return Err(bad("stack prototype must be empty"));
        }
        let mut sample = stack.clone();
        for v in ["a", "b", "b"] {
            sample.push(v)?;
        }
        for v in ["b", "b", "a"] {
            if sample.top() != Some(v) || sample.0.remove(&[]) != Some(vec![v.to_owned()]) {
                return Err(bad("stack must preserve occurrences in LIFO order"));
            }
        }
        let prototype = program.collection(space, name("map")?)?;
        let map = table(
            cat,
            space,
            name("map")?,
            "map",
            "{variable:formal}｜{sequence:image}",
        )?;
        if !prototype.rows.is_empty() || &*prototype != map {
            return Err(bad("expected an empty map"));
        }
        let entries = header("{integer:slot}｜{sequence:image}")?;
        if sets.visit_with(&plan.assign, &[], |_| Ok(false))? != map.keys
            || sets.visit_with(&plan.mismatch, &[], |_| Ok(false))? != sequence.keys
        {
            return Err(bad("invalid check plan columns"));
        }
        let mut cases = BTreeMap::new();
        let mut draws = BTreeMap::new();
        let require = |r: &[String]| -> Result<()> {
            get(&rules, &r[1])?;
            if !sub.has_context(&r[2]) {
                return Err(bad("unknown active context"));
            }
            Ok(())
        };
        for r in &facts(
            "cases",
            "{case:name}｜{assertion:assertion}｜{context:context}｜{stack:input}",
        )?
        .rows
        {
            require(r)?;
            unique(
                &mut cases,
                &r[0],
                Case {
                    rule: r[1].clone(),
                    context: r[2].clone(),
                    stack: stack_for(&r[3])?,
                },
            )?;
        }
        for r in &facts(
            "draws",
            "{sampler:name}｜{assertion:assertion}｜{context:context}｜{vocabulary:root}",
        )?
        .rows
        {
            require(r)?;
            let root = sets.bundle().engine()?.id(cat.resolve(ns, &r[3])?)?;
            unique(
                &mut draws,
                &r[0],
                Draw {
                    rule: r[1].clone(),
                    context: r[2].clone(),
                    root,
                },
            )?;
        }
        Ok(Self {
            sub,
            stack,
            prototype,
            rules,
            cases,
            draws,
            plan,
            entries,
            sequence,
        })
    }
}
