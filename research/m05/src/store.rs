use super::*;
pub(super) struct Plan {
    assemble: String,
    reuse: String,
    pub explain: String,
    pub inspect: String,
    sequences: Table,
    pub proposal: usize,
    terms: Table,
    fragments: Table,
    wanted: Table,
    known: Table,
    sites: Table,
    expansions: Table,
    bindings: Table,
}
impl Plan {
    pub fn load(sets: &Sets, ns: &str) -> Result<Self> {
        let b = sets.bundle();
        let get = |name: &str, kind: &str| {
            let t = b.catalog.get(b.catalog.resolve(ns, name)?)?;
            if t.kind != kind {
                return Err(bad(format!("unexpected kind for {name}")));
            }
            Ok(&t.data)
        };
        let cfg = get("expression", "schemeta")?;
        let name = |key| cfg.one(&[], key).map(str::to_owned);
        let input = |key, h: &str| -> Result<Table> {
            let t = get(key, "relation")?;
            if !t.rows.is_empty() || t.keys != table(h)?.keys {
                return Err(bad(format!("expected empty input {key}")));
            }
            Ok(t.clone())
        };
        let plan = Self {
            assemble: name("assemble")?,
            reuse: name("reuse")?,
            explain: name("explain")?,
            inspect: name("inspect")?,
            sequences: input(
                "sequence-nodes",
                include_str!("../packages/expression/data/sequence-nodes.relation"),
            )?,
            proposal: b.engine()?.id(b
                .catalog
                .resolve(ns, get("visibility", "schemeta")?.one(&[], "proposal")?)?)?,
            terms: input(
                "terms",
                include_str!("../packages/expression/data/terms.relation"),
            )?,
            fragments: input(
                "fragments",
                include_str!("../packages/expression/data/fragments.relation"),
            )?,
            wanted: input(
                "wanted",
                include_str!("../packages/expression/data/wanted.relation"),
            )?,
            known: input(
                "known",
                include_str!("../packages/expression/data/known.relation"),
            )?,
            sites: input(
                "sites",
                include_str!("../packages/expression/data/sites.relation"),
            )?,
            expansions: input(
                "expansions",
                include_str!("../packages/expression/data/expansions.relation"),
            )?,
            bindings: input(
                "local-bindings",
                include_str!("../packages/expression/data/local-bindings.relation"),
            )?,
        };
        input(
            "typed-values",
            include_str!("../packages/expression/data/typed-values.relation"),
        )?;
        input(
            "symbol-names",
            include_str!("../packages/expression/data/symbol-names.relation"),
        )?;
        sets.visit_with(&plan.inspect, &[], |_| Ok(false))?;
        let mut pieces = plan.terms.keys.clone();
        pieces.extend_from_slice(&plan.fragments.keys[2..]);
        pieces.push(plan.sequences.keys[2].clone());
        if sets.visit_with(&plan.assemble, &[], |_| Ok(false))? != pieces
            || sets.visit_with(&plan.reuse, &[], |_| Ok(false))? != plan.known.keys
        {
            return Err(bad("unexpected expression plan schema"));
        }
        sets.visit_with(&plan.explain, &[], |_| Ok(false))?;
        Ok(plan)
    }
}

pub(super) struct Store<'a> {
    m: &'a Machine,
    comparison: Option<&'a mut dyn Comparison>,
    difference: Option<usize>,
    arena: Arena,
    index: BTreeMap<(String, String), usize>,
    node: usize,
    origins: BTreeMap<String, usize>,
    instances: Table,
    sites: Table,
    expansions: Table,
    bindings: Table,
}
impl<'a> Store<'a> {
    pub fn new(m: &'a Machine, comparison: Option<&'a mut dyn Comparison>) -> Self {
        let p = &m.plan;
        Self {
            m,
            arena: if comparison.is_some() {
                Arena::ordered()
            } else {
                Arena::new()
            },
            comparison,
            difference: None,
            index: BTreeMap::new(),
            node: 0,
            origins: BTreeMap::new(),
            instances: p.known.clone(),
            sites: p.sites.clone(),
            expansions: p.expansions.clone(),
            bindings: p.bindings.clone(),
        }
    }
    pub fn has_attempt(&self, id: usize) -> bool {
        self.expansions
            .rows
            .last()
            .is_some_and(|r| r[0] == id.to_string())
    }
    pub fn finish(mut self, proof: ontog_m04::Report) -> Report {
        self.arena.compact();
        Report {
            proof,
            arena: self.arena,
            instances: self.instances,
            sites: self.sites,
            expansions: self.expansions,
            bindings: self.bindings,
        }
    }
    fn build(&mut self, pattern: &str, images: &BTreeMap<&str, Id>, instance: usize) -> Result<Id> {
        let p = &self.m.plan;
        let i = self
            .m
            .patterns
            .get(pattern)
            .ok_or_else(|| bad("unknown pattern"))?;
        let mut words = self.m.source().rows[*i][2].split_ascii_whitespace();
        let ty = words.next().ok_or_else(|| bad("missing typecode"))?;
        let mut parts = vec![];
        let mut first = 1usize;
        // A row-wise join distributes over chunks. Keep both right inputs
        // bounded even when a pattern contains thousands of distinct tokens.
        let mut words = words.enumerate().peekable();
        while words.peek().is_some() {
            let mut terms = p.terms.clone();
            let mut fragments = p.fragments.clone();
            let mut seen = BTreeMap::new();
            let mut bodies = BTreeSet::new();
            let mut sequences = p.sequences.clone();
            for (i, t) in words.by_ref().take(64) {
                let variable = self.m.vars.contains(t);
                let kind = if variable { "variable" } else { "literal" };
                terms
                    .rows
                    .push(vec![(i + 1).to_string(), kind.into(), t.into()]);
                if let std::collections::btree_map::Entry::Vacant(entry) = seen.entry(t) {
                    let id = if variable {
                        *images.get(t).ok_or_else(|| bad("missing image"))?
                    } else {
                        self.arena.leaf(t)
                    };
                    entry.insert(id);
                    if bodies.insert(id) {
                        sequences.rows.push(self.arena.sequence_row(id))
                    }
                    fragments
                        .rows
                        .push(vec![kind.into(), t.into(), id.to_string()]);
                }
            }
            let pieces = self.m.sets().evaluate(
                &p.assemble,
                &[
                    ("terms", &terms),
                    ("fragments", &fragments),
                    ("sequence-nodes", &sequences),
                ],
            )?;
            if pieces.rows.len() != terms.rows.len() {
                return Err(bad("incomplete substitution"));
            }
            for (piece, term) in pieces.rows.iter().zip(&terms.rows) {
                if &piece[..3] != term {
                    return Err(bad("out-of-order substitution"));
                }
                let id = num(&piece[3])?;
                let width = num(&piece[4])?;
                if seen.get(term[2].as_str()) != Some(&id) || width != self.arena.size(id) {
                    return Err(bad("bad fragment"));
                }
                let end = first
                    .checked_add(width)
                    .ok_or_else(|| limit("token count exceeds the addressable range"))?;
                if piece[1] == "variable" {
                    self.sites.rows.push(vec![
                        instance.to_string(),
                        piece[0].clone(),
                        piece[2].clone(),
                        first.to_string(),
                        end.to_string(),
                        piece[3].clone(),
                    ]);
                }
                parts.push(id);
                first = end;
            }
        }
        let body = self.arena.assemble(&parts)?;
        Ok(self.arena.typed(ty, body))
    }
    fn resolve(
        &mut self,
        pattern: &str,
        key: String,
        images: &BTreeMap<&str, Id>,
    ) -> Result<(usize, Id, &'static str)> {
        let p = &self.m.plan;
        let pair = (pattern.to_owned(), key);
        if let Some(&i) = self.index.get(&pair) {
            let mut wanted = p.wanted.clone();
            wanted.rows.push(vec![pair.0.clone(), pair.1.clone()]);
            let mut known = p.known.clone();
            let offered = &self.instances.rows[i];
            known.rows.push(offered.clone());
            let matches = self
                .m
                .sets()
                .evaluate(&p.reuse, &[("wanted", &wanted), ("known", &known)])?;
            match matches.rows.as_slice() {
                [] => {}
                [row] if row == offered => return Ok((i, self.arena.value(&row[3])?, "reuse")),
                _ => return Err(bad("invalid reuse witness")),
            }
        }
        let i = self.instances.rows.len();
        let value = self.build(pattern, images, i)?;
        self.instances.rows.push(vec![
            pair.0.clone(),
            pair.1.clone(),
            i.to_string(),
            value.to_string(),
        ]);
        self.index.insert(pair, i);
        Ok((i, value, "build"))
    }
}
impl Expressions for Store<'_> {
    fn compare(&mut self, site: Site<'_>, expected: &str, received: &str) -> Result<Option<bool>> {
        let Some(c) = self.comparison.as_mut() else {
            return Ok(None);
        };
        self.difference = c.compare(
            &self.arena,
            site,
            self.arena.value(expected)?,
            self.arena.value(received)?,
        )?;
        Ok(Some(self.difference.is_none()))
    }
    fn literal(&mut self, text: &str) -> Result<String> {
        Ok(self.arena.literal(text)?.to_string())
    }
    fn start(&mut self, node: usize, origins: &[usize], parameters: &Table) -> Result<()> {
        self.node = node;
        self.origins.clear();
        for p in &parameters.rows {
            let origin = origins
                .get(num(&p[0])?)
                .ok_or_else(|| bad("missing argument origin"))?;
            self.origins.insert(p[1].clone(), *origin);
        }
        Ok(())
    }
    fn evidence<'a>(&mut self, entry: &'a str, distinct: bool) -> Result<Cow<'a, str>> {
        let v = self.arena.value(entry)?;
        Ok(Cow::Owned(if distinct {
            self.arena.evidence(v, &self.m.vars)
        } else {
            self.arena.formula(v).0.into()
        }))
    }
    fn expand(
        &mut self,
        sub: &SubstitutionEngine,
        pattern: &str,
        _binding: &Binding<'_>,
        entries: &Table,
    ) -> Result<String> {
        let mut images = BTreeMap::new();
        for row in &entries.rows {
            let body = self.arena.formula(self.arena.value(&row[1])?).1;
            images.insert(row[0].as_str(), body);
            if let Some(producer) = self.origins.remove(&row[0]) {
                self.bindings.rows.push(vec![
                    self.node.to_string(),
                    row[0].clone(),
                    body.to_string(),
                    producer.to_string(),
                ]);
            }
        }
        if !self.origins.is_empty() {
            return Err(bad("unbound argument"));
        }
        // Ordered typed signature is fixed by the pattern. Omit arguments
        // mentioned only by other premises. IDs are delimited decimal numbers.
        let slots = &sub.signature(pattern)?.rows;
        let key = if slots.is_empty() {
            "-".into()
        } else {
            slots
                .iter()
                .map(|s| {
                    images
                        .get(s[0].as_str())
                        .map(Id::to_string)
                        .ok_or_else(|| bad("missing formal"))
                })
                .collect::<Result<Vec<_>>>()?
                .join(",")
        };
        let (i, v, path) = self.resolve(pattern, key, &images)?;
        self.expansions.rows.push(vec![
            self.node.to_string(),
            pattern.into(),
            i.to_string(),
            v.to_string(),
            path.into(),
        ]);
        Ok(v.to_string())
    }
    fn mismatch(&mut self, r: &mut ontog_m02::Report, lhs: &str, rhs: &str) -> Result<()> {
        let (a, b) = (self.arena.value(lhs)?, self.arena.value(rhs)?);
        if a == b {
            return Err(bad("checker rejects identical expressions"));
        }
        let pos = match self.difference.take() {
            Some(pos) => pos,
            None => self.arena.difference(a, b)?,
        };
        r.witness.insert("position".into(), pos.to_string());
        for (k, v) in [("expected", a), ("received", b)] {
            r.witness.insert(format!("{k}-value"), v.to_string());
            if pos <= self.arena.size(self.arena.formula(v).1) {
                r.witness
                    .insert(format!("{k}-token"), self.arena.token(v, pos)?.into());
            }
        }
        Ok(())
    }
}
