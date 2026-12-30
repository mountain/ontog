use super::*;

fn label(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}
fn install(bundle: &mut Bundle, ns: &str, name: &str, t: Table) -> Result<()> {
    let c = &mut bundle.catalog;
    let path = c.resolve(ns, name)?.to_owned();
    let slot = c.files.get_mut(&path).ok_or_else(|| bad("missing input"))?;
    if slot.kind != "relation" || slot.data.keys != t.keys || !slot.data.rows.is_empty() {
        return Err(bad(format!("expected empty relation {name}")));
    }
    slot.data = t;
    Ok(())
}

impl Plan {
    fn load(b: &Bundle, ns: &str) -> Result<Self> {
        let cfg = get(b, ns, "visibility", "schemeta")?;
        shape(
            cfg,
            "{relation:statements}｜{relation:proofs}｜{relation:resolve}｜{relation:support}｜{vocabulary:proposal}",
        )?;
        let input = |name, h| -> Result<Table> {
            let t = get(b, ns, name, "relation")?;
            shape(t, h)?;
            if !t.rows.is_empty() {
                return Err(bad("nonempty scope input"));
            }
            Ok(t.clone())
        };
        let proposal = b
            .engine()?
            .id(b.catalog.resolve(ns, cfg.one(&[], "proposal")?)?)?;
        Ok(Self {
            resolve: cfg.one(&[], "resolve")?.into(),
            support: cfg.one(&[], "support")?.into(),
            proposal,
            candidate: input("candidate", "{name:label}｜{marker:kind}｜{integer:block}")?,
            preceding: input("preceding", "{name:label}")?,
            extent: input("extent", "{integer:block}｜{lifetime:extent}")?,
        })
    }
}

// A lexical block saves lengths, not a copy of every active declaration.
struct Mark {
    id: usize,
    variables: usize,
    hypotheses: usize,
    groups: usize,
}
#[derive(Default)]
struct Environment<'a> {
    active: BTreeSet<&'a str>,
    declared: BTreeSet<&'a str>,
    constants: BTreeSet<&'a str>,
    floats: BTreeSet<&'a str>,
    sorts: BTreeMap<&'a str, &'a str>,
    variables: Vec<&'a str>,
    hypotheses: Vec<&'a [String]>,
    groups: Vec<Vec<&'a str>>,
}
impl<'a> Environment<'a> {
    fn mark(&self, id: usize) -> Mark {
        Mark {
            id,
            variables: self.variables.len(),
            hypotheses: self.hypotheses.len(),
            groups: self.groups.len(),
        }
    }
    fn leave(&mut self, m: Mark) {
        for v in self.variables.drain(m.variables..) {
            self.active.remove(v);
        }
        for h in self.hypotheses.drain(m.hypotheses..) {
            if h[0] == "$f" {
                self.floats.remove(h[2].split_once(' ').unwrap().1);
            }
        }
        self.groups.truncate(m.groups);
    }
    fn declaration(
        &mut self,
        kind: &str,
        words: Vec<&'a str>,
        block: usize,
        labels: &BTreeMap<String, Label>,
    ) -> Result<()> {
        if kind == "$d" {
            if words.len() < 2
                || words.iter().copied().collect::<BTreeSet<_>>().len() != words.len()
            {
                return Err(bad("invalid-distinct"));
            }
            if words.iter().any(|v| !self.active.contains(v)) {
                return Err(bad("inactive-variable"));
            }
            self.groups.push(words);
            return Ok(());
        }
        for w in words {
            if labels.contains_key(w) {
                return Err(bad("label-symbol-collision"));
            }
            if self.constants.contains(w) || self.active.contains(w) {
                return Err(bad("duplicate-symbol"));
            }
            if kind == "$c" {
                if block != 0 || self.declared.contains(w) {
                    return Err(bad("invalid-constant"));
                }
                self.constants.insert(w);
            } else {
                self.declared.insert(w);
                self.active.insert(w);
                self.variables.push(w);
            }
        }
        Ok(())
    }
    fn statement(&mut self, r: &'a [String], words: &[&'a str]) -> Result<()> {
        let (kind, name) = (r[0].as_str(), r[1].as_str());
        if !label(name) {
            return Err(bad("invalid-label"));
        }
        if self.constants.contains(name) || self.declared.contains(name) {
            return Err(bad("label-symbol-collision"));
        }
        let ty = words[0];
        if !self.constants.contains(ty) {
            return Err(bad("unknown-typecode"));
        }
        if kind == "$f" {
            if words.len() != 2 || !self.active.contains(words[1]) {
                return Err(bad("inactive-variable"));
            }
            let v = words[1];
            if !self.floats.insert(v) {
                return Err(bad("duplicate-floating"));
            }
            if self.sorts.insert(v, ty).is_some_and(|s| s != ty) {
                return Err(bad("inconsistent-type"));
            }
        } else {
            for &w in &words[1..] {
                if self.constants.contains(w) {
                    continue;
                }
                if !self.active.contains(w) {
                    return Err(bad("inactive-variable"));
                }
                if !self.floats.contains(w) {
                    return Err(bad("untyped-variable"));
                }
            }
        }
        if matches!(kind, "$f" | "$e") {
            self.hypotheses.push(r)
        }
        Ok(())
    }
    fn frame(&self, t: &mut Table) {
        for h in &self.hypotheses {
            t.rows.push(row([
                &h[0],
                &h[1],
                if h[0] == "$f" { &h[2] } else { &h[1] },
            ]));
        }
    }
}
impl Machine {
    pub(super) fn link(
        root: &Path,
        ns: &str,
        mut b: Bundle,
        source: Table,
        proofs: Table,
        encoded: bool,
    ) -> Result<Self> {
        shape(&source, "{marker:kind}｜{name:label}｜{sequence:body}")?;
        shape(&proofs, "{name:theorem}｜{name:label}")?;
        let plan = Plan::load(&b, ns)?;
        let mut env = Environment::default();
        let mut labels = BTreeMap::new();
        let mut order = vec![];
        let mut types = table("{type:sort}")?;
        let mut vars = table("{symbol:symbol}｜{type:sort}")?;
        let mut patterns = table("{pattern:name}｜{reading:reading}｜{template:expression}")?;
        let mut contexts = table("{context:context}")?;
        let mut active = table("{context:context}｜{sequence:distinct}")?;
        let mut rules = table("{assertion:name}｜{relation:hypotheses}｜{pattern:conclusion}")?;
        let mut distinct = table("{assertion:assertion}｜{sequence:distinct}")?;
        let hyps = table("{marker:kind}｜{label:label}｜{expression:body}")?;
        let mut frames = BTreeMap::new();
        let mut blocks = vec![Scope {
            parent: 0,
            open: 0,
            end: source.rows.len() + 1,
        }];
        let mut marks = vec![env.mark(0)];
        // Rows are numbered from 1. The synthetic root spans (0, len+1).
        for (index, r) in source.rows.iter().enumerate() {
            let at = index + 1;
            let block = marks.last().unwrap().id;
            let (kind, name, body) = (r[0].as_str(), r[1].as_str(), r[2].as_str());
            let words = body.split_ascii_whitespace().collect::<Vec<_>>();
            if words.is_empty()
                || words.join(" ") != body
                || !body
                    .bytes()
                    .all(|b| b == b' ' || (b.is_ascii_graphic() && b != b'$'))
            {
                return Err(bad("invalid-body"));
            }
            match kind {
                "${" | "$}" => {
                    if name != "-" || body != "-" {
                        return Err(bad("invalid-delimiter"));
                    }
                    if kind == "${" {
                        marks.push(env.mark(blocks.len()));
                        blocks.push(Scope {
                            parent: block,
                            open: at,
                            end: 0,
                        });
                    } else {
                        if block == 0 {
                            return Err(bad("unexpected-close"));
                        }
                        blocks[block].end = at;
                        env.leave(marks.pop().unwrap());
                    }
                    continue;
                }
                "$c" | "$v" | "$d" => {
                    if name != "-" {
                        return Err(bad("unexpected-label"));
                    }
                    env.declaration(kind, words, block, &labels)?;
                    continue;
                }
                "$a" | "$p" | "$e" | "$f" => {}
                _ => return Err(bad("unknown-statement")),
            }
            if labels
                .insert(
                    name.into(),
                    Label {
                        at,
                        block,
                        script: vec![],
                    },
                )
                .is_some()
            {
                return Err(bad("duplicate-label"));
            }
            env.statement(r, &words)?;
            if kind == "$f" {
                continue;
            }
            patterns.rows.push(row([name, "tokens", body]));
            if kind == "$e" {
                continue;
            }
            let mut h = hyps.clone();
            env.frame(&mut h);
            frames.insert(name.into(), h);
            rules.rows.push(row([name, name, name]));
            if kind == "$p" {
                contexts.rows.push(row([name]));
                order.push(name.to_owned());
            }
            for g in &env.groups {
                // No typed expression can mention a variable lacking an active $f.
                let live = g
                    .iter()
                    .copied()
                    .filter(|v| env.floats.contains(v))
                    .collect::<Vec<_>>();
                if live.len() < 2 {
                    continue;
                }
                let restriction = row([name, &live.join(" ")]);
                if kind == "$p" {
                    active.rows.push(restriction.clone())
                }
                distinct.rows.push(restriction);
            }
        }
        if marks.len() != 1 {
            return Err(bad("unclosed-block"));
        }
        for v in env.constants {
            types.rows.push(row([v]))
        }
        for (v, s) in env.sorts {
            vars.rows.push(row([v, s]))
        }
        for r in proofs.rows {
            let dest = labels
                .get_mut(&r[0])
                .ok_or_else(|| bad("unknown-theorem"))?;
            let packed = encoded
                && dest
                    .script
                    .first()
                    .map_or(r[1] == "(", |first| first == "(");
            let valid_token = if packed {
                !r[1].is_empty() && r[1].bytes().all(|b| b.is_ascii_graphic() && b != b'$')
            } else {
                label(&r[1])
            };
            if source.rows[dest.at - 1][0] != "$p" || !valid_token {
                return Err(bad("invalid-proof-line"));
            }
            dest.script.push(r[1].clone());
        }
        if order.iter().any(|t| labels[t].script.is_empty()) {
            return Err(bad("empty-proof"));
        }
        for (n, t) in [
            ("types", types),
            ("declarations", vars),
            ("patterns", patterns),
            ("contexts", contexts),
            ("active", active),
            ("assertions", rules),
            ("distinctness", distinct),
        ] {
            install(&mut b, ns, n, t)?;
        }
        let app = Applications::from_bundle(root, ns, b, &frames)?;
        let keys = app
            .substitution()
            .sets()
            .visit_with(&plan.resolve, &[], |_| Ok(false))?;
        if keys!=table("{name:label}｜{marker:kind}｜{integer:block}｜{lifetime:extent}｜{operation:operation}")?.keys{
            return Err(bad("invalid resolution plan"))
        }
        Ok(Self {
            app,
            plan,
            source,
            blocks,
            labels,
            order,
        })
    }
}
