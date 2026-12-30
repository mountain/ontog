//! A replay addresses a single original proof and checks it in its original
//! scope. Every emitted numeric handle is local to this explanation.
use super::*;
use proof::Effect;
use std::collections::{BTreeMap, HashSet};
#[derive(Debug, PartialEq, Eq)]
pub struct Explanation {
    pub replayed: bool,
    pub relations: BTreeMap<&'static str, Table>,
}
impl Graph {
    fn dependencies(&self, src: &Source) -> Vec<Id> {
        let mut seen = HashSet::new();
        self.steps
            .iter()
            .filter_map(|s| match s.source {
                Effect::Label(i) if src.statements[i].rule.is_some() && seen.insert(i) => Some(i),
                _ => None,
            })
            .collect()
    }
    fn export(
        &self,
        src: &Source,
        goal: Id,
        active: &[Pair],
    ) -> Result<BTreeMap<&'static str, Table>> {
        let sym = |v: Sym| src.symbols[v as usize].to_string();
        let label = |id: Id| src.statements[id].name.to_owned();
        let mut nodes=table("{integer:step}｜{integer:position}｜{marker:kind}｜{name:label}｜{type:sort}｜{integer:body}")?;
        let mut args =
            table("{integer:consumer}｜{integer:slot}｜{name:hypothesis}｜{integer:producer}")?;
        let mut saves = table("{integer:slot}｜{integer:position}｜{integer:producer}")?;
        let mut reads = table("{integer:step}｜{integer:slot}｜{integer:producer}")?;
        let mut bindings =
            table("{integer:consumer}｜{symbol:variable}｜{integer:body}｜{integer:producer}")?;
        let mut requirements = table("{integer:consumer}｜{symbol:left}｜{symbol:right}")?;
        let mut distinct = table("{symbol:left}｜{symbol:right}")?;
        let mut declarations =
            table("{name:label}｜{marker:kind}｜{integer:declaration}｜{sequence:formula}")?;
        let mut emitted = HashSet::new();
        let mut declare = |id: Id| {
            if emitted.insert(id) {
                let s = &src.statements[id];
                declarations.rows.push(vec![
                    label(id),
                    s.kind.into(),
                    (id + 1).to_string(),
                    s.formula
                        .iter()
                        .map(|&v| src.symbols[v as usize])
                        .collect::<Vec<_>>()
                        .join(" "),
                ]);
            }
        };
        declare(goal);
        for &(l, r) in active {
            distinct.rows.push(vec![sym(l), sym(r)]);
        }
        for (i, &(producer, pos)) in self.saves.iter().enumerate() {
            saves.rows.push(vec![
                (i + 1).to_string(),
                pos.to_string(),
                (producer + 1).to_string(),
            ]);
        }
        for (i, s) in self.steps.iter().enumerate() {
            let step = (i + 1).to_string();
            let (kind, name) = match s.source {
                Effect::Read(slot) => {
                    reads.rows.push(vec![
                        step.clone(),
                        (slot + 1).to_string(),
                        (self.saves[slot].0 + 1).to_string(),
                    ]);
                    ("read", "-".to_owned())
                }
                Effect::Label(idx) => {
                    declare(idx);
                    let d = &src.statements[idx];
                    if let Some(rule) = &d.rule {
                        for (k, &h) in rule.mandatory.iter().enumerate() {
                            declare(h);
                            let p = self.arguments[s.first + k];
                            let hyp = &src.statements[h];
                            args.rows.push(vec![
                                step.clone(),
                                (k + 1).to_string(),
                                label(h),
                                (p + 1).to_string(),
                            ]);
                            if hyp.kind == "$f" {
                                bindings.rows.push(vec![
                                    step.clone(),
                                    sym(hyp.formula[1]),
                                    self.steps[p].value.body.to_string(),
                                    (p + 1).to_string(),
                                ]);
                            }
                        }
                        for &(l, r) in &rule.required {
                            requirements.rows.push(vec![step.clone(), sym(l), sym(r)]);
                        }
                    }
                    (d.kind, label(idx))
                }
            };
            nodes.rows.push(vec![
                step,
                s.offset.to_string(),
                kind.into(),
                name,
                sym(s.value.ty),
                s.value.body.to_string(),
            ]);
        }
        let mut sequences=table("{integer:body}｜{integer:width}｜{kind:kind}｜{symbol:atom}｜{offset:left}｜{offset:right}")?;
        for id in 0..self.arena.nodes() {
            let (kind, atom, left, right) = if let Some(v) = self.arena.symbol(id) {
                ("atom", sym(v), "-".to_owned(), "-".to_owned())
            } else if let Some((l, r)) = self.arena.children(id) {
                ("pair", "-".to_owned(), l.to_string(), r.to_string())
            } else {
                ("empty", "-".to_owned(), "-".to_owned(), "-".to_owned())
            };
            sequences.rows.push(vec![
                id.to_string(),
                self.arena.len(id).to_string(),
                kind.into(),
                atom,
                left,
                right,
            ]);
        }
        let (uses, equalities) = self.arena.detail()?;
        let mut demands=table("{integer:request}｜{name:label}｜{source:consumer}｜{integer:producer}｜{type:sort}｜{integer:expected}｜{integer:received}｜{integer:root}")?;
        for ((i, c), event) in self
            .checks
            .iter()
            .enumerate()
            .zip(uses.rows.iter().filter(|r| r[9] == "-"))
        {
            demands.rows.push(vec![
                (i + 1).to_string(),
                label(c.label),
                c.consumer
                    .map(|n| (n + 1).to_string())
                    .unwrap_or_else(|| "claim".into()),
                (c.producer + 1).to_string(),
                sym(c.expected.ty),
                c.expected.body.to_string(),
                self.steps[c.producer].value.body.to_string(),
                event[7].clone(),
            ]);
        }
        if demands.rows.len() != self.checks.len() {
            return Err(bad("missing interval proof"));
        }
        Ok(BTreeMap::from([
            ("declarations", declarations),
            ("steps", nodes),
            ("arguments", args),
            ("bindings", bindings),
            ("active-distinct", distinct),
            ("required-distinct", requirements),
            ("saves", saves),
            ("reads", reads),
            ("sequences", sequences),
            ("demands", demands),
            ("interval-uses", uses),
            ("interval-equalities", equalities),
        ]))
    }
}
impl<'a> Database<'a> {
    fn origin(&self, c: &Commit) -> Result<Table> {
        let s = &c.summary;
        self.machine
            .lifetime
            .origin(self.machine.example.sets(), s.name, s.ordinal, s.span)
    }
    /// The dependency query uses a retained index, then a retained graph,
    /// then a single replay. It never reopens the antecedents' proofs.
    pub fn dependencies(&self, name: &str) -> Result<(bool, Table)> {
        let (id, c) = self.lookup(name)?;
        let mut replayed = false;
        let recovered;
        let deps = if let Some(d) = &c.deps {
            d
        } else {
            recovered = if let Some(g) = &c.graph {
                g.dependencies(&self.src)
            } else {
                self.origin(c)?;
                replayed = true;
                self.recover(id, c)?.1
            };
            &recovered
        };
        let mut requests = table(include_str!(
            "../packages/lifecycle/data/requests-for-proof.relation"
        ))?;
        let mut established = table(include_str!(
            "../packages/lifecycle/data/established.relation"
        ))?;
        let mut edges = table(include_str!(
            "../packages/lifecycle/data/depends-on.relation"
        ))?;
        requests.rows.push(vec![name.into()]);
        established
            .rows
            .push(vec![name.into(), c.summary.ordinal.to_string()]);
        for &d in deps {
            edges
                .rows
                .push(vec![name.into(), self.src.statements[d].name.into()]);
        }
        let support = self.machine.example.sets().evaluate(
            "direct-support",
            &[
                ("requests-for-proof", &requests),
                ("established", &established),
                ("depends-on", &edges),
            ],
        )?;
        if support.rows.len() != deps.len()
            || support.rows.iter().zip(&edges.rows).any(|(r, e)| {
                r.len() != 3 || r[0] != e[0] || r[1] != established.rows[0][1] || r[2] != e[1]
            })
        {
            return Err(bad("incorrect dependency projection"));
        }
        Ok((replayed, support))
    }
    pub fn explain(&self, name: &str) -> Result<Explanation> {
        let (id, c) = self.lookup(name)?;
        let origin = self.origin(c)?;
        let recovered;
        let graph = if let Some(g) = &c.graph {
            g
        } else {
            recovered = self.recover(id, c)?.0;
            &recovered
        };
        let mut relations = graph.export(&self.src, id, &c.active)?;
        relations.insert("origin", origin);
        Ok(Explanation {
            replayed: c.graph.is_none(),
            relations,
        })
    }
    /// Audit path: explicitly replay each committed proof from the immutable
    /// input, including any pinned graphs. Only one transient graph is live.
    pub fn audit(&self, mut emit: impl FnMut(&Summary, &[&str]) -> Result<()>) -> Result<()> {
        for (id, s) in self.src.statements.iter().enumerate() {
            if let Some(c) = &s.commit {
                self.origin(c)?;
                let (g, dependencies) = self.recover(id, c).map_err(|e| context(s.name, e))?;
                let refs = dependencies
                    .iter()
                    .map(|&i| self.src.statements[i].name)
                    .collect::<Vec<_>>();
                let checked = Summary {
                    name: s.name,
                    ordinal: c.summary.ordinal,
                    span: c.summary.span,
                    counts: Counts::of(&g, &dependencies),
                    retained: c.summary.retained,
                };
                emit(&checked, &refs)?;
            }
        }
        Ok(())
    }
}
