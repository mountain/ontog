//! Compile bilingual facts with the original reverse engine, before installing any joins.
//! A declaration is just a named two-slot rule. No domain types occur in this module.
use crate::{forest::Branch, invalid, Engine, Forest, Pair, PyRandom, Role, Rule, Trace};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io,
    sync::Arc,
};

#[derive(Debug, Clone, Copy)]
pub(crate) enum Step {
    Free(usize),
    Dependent(usize),
    Link {
        left: usize,
        right: usize,
        relation: usize,
    },
}

type Index = HashMap<usize, Arc<Vec<usize>>>;
pub(crate) struct Relation {
    a: usize,
    b: usize,
    drivers: Vec<usize>,
    forward: Index,
    backward: Index,
}

// Repeated *physical* rows stay distinct. Equal source strings share a neighbor list.
// Each bilingual fact is one edge between two groups of equal physical rows.
fn make_index(groups: BTreeMap<usize, (Vec<usize>, Vec<usize>)>) -> Index {
    let mut index = HashMap::new();
    for (_, (keys, mut vals)) in groups {
        vals.sort_unstable();
        let shared = Arc::new(vals);
        for row in keys {
            index.insert(row, Arc::clone(&shared));
        }
    }
    index
}

impl Relation {
    fn compile(g: &Engine, schema: usize, facts: usize) -> io::Result<Self> {
        let decl = &g.snapshot.tables[schema];
        let data = &g.snapshot.tables[facts];
        let bad = |why: &str| invalid(format!("{} / {}: {why}", decl.kind, data.kind));
        if !decl.rule || decl.n != 1 || data.rule {
            return Err(bad("expected a single rule and a leaf fact table"));
        }
        let slots = &g.rules[schema][0].slots;
        if slots.len() != 2
            || slots[0].table == slots[1].table
            || slots.iter().any(|s| g.snapshot.tables[s.table].rule)
            || !matches!((&slots[0].role,&slots[1].role),(Role::Named(a),Role::Named(b)) if a==b)
        {
            return Err(bad(
                "need two distinct leaf types sharing one explicit role",
            ));
        }
        let (a, b) = (slots[0].table, slots[1].table);
        let mut forward = BTreeMap::new();
        let mut backward = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for row in 0..data.n {
            let (z, e) = g.snapshot.row(facts, row);
            let parsed = g.reverse(schema, Some(z), Some(e))?;
            let err = |msg: &str| bad(&format!("pair {}: {msg} ({z} / {e})", row + 1));
            let cols = parsed
                .single_product()
                .ok_or_else(|| err("unmatched or ambiguous bilingual fact"))?;
            let leaves = |i: usize, ty: usize| -> io::Result<Vec<usize>> {
                let mut rows = cols[i].leaf_rows().collect::<Vec<_>>();
                rows.sort_unstable();
                rows.dedup();
                let first = *rows.first().ok_or_else(|| err("missing binding"))?;
                if rows
                    .iter()
                    .any(|&r| g.snapshot.row(ty, r) != g.snapshot.row(ty, first))
                {
                    return Err(err("ambiguous endpoint"));
                }
                Ok(rows)
            };
            let left = leaves(0, a)?;
            let right = leaves(1, b)?;
            if !seen.insert((left[0], right[0])) {
                return Err(err("duplicate fact"));
            }
            forward
                .entry(left[0])
                .or_insert_with(|| (left.clone(), Vec::new()))
                .1
                .extend_from_slice(&right);
            backward
                .entry(right[0])
                .or_insert_with(|| (right, Vec::new()))
                .1
                .extend_from_slice(&left);
        }
        let forward = make_index(forward);
        let mut drivers = forward.keys().copied().collect::<Vec<_>>();
        drivers.sort_unstable();
        Ok(Self {
            a,
            b,
            drivers,
            forward,
            backward: make_index(backward),
        })
    }
    fn choose(&self, rng: &mut PyRandom) -> (usize, usize) {
        let a = self.drivers[rng.below(self.drivers.len())];
        let options = &self.forward[&a];
        (a, options[rng.below(options.len())])
    }
    // Keep the two projections as ONE factor. The exact denominator at the
    // second level is the degree before filtering by the observed target.
    fn join(&self, left: &Forest, right: &Forest) -> Forest {
        let mut alts = Vec::new();
        for a in left.leaf_rows() {
            let Some(neighbors) = self.forward.get(&a) else {
                continue;
            };
            let matching = right
                .leaf_rows()
                .filter(|v| neighbors.binary_search(v).is_ok())
                .map(|row| Branch {
                    row,
                    sub: Vec::new(),
                })
                .collect::<Vec<_>>();
            if !matching.is_empty() {
                alts.push(Branch {
                    row: a,
                    sub: vec![Forest::new(self.b, neighbors.len(), matching)],
                })
            }
        }
        Forest::new(self.a, self.drivers.len(), alts)
    }
}

impl Engine {
    pub(crate) fn link(&mut self) -> io::Result<()> {
        let mut pairs = HashMap::new();
        // Historic rel-/facts- declarations apply only to a flat corpus.
        // A namespace such as rel-demo must not activate this shortcut.
        let declarations = if self.namespaced {
            &[][..]
        } else {
            self.snapshot.tables.as_slice()
        };
        for (id, table) in declarations.iter().enumerate() {
            if let Some(suffix) = table.kind.strip_prefix("facts-") {
                if !self.ids.contains_key(&format!("rel-{suffix}")) {
                    return Err(invalid(format!("{} missing rel-{suffix}", table.kind)));
                }
            }
            if let Some(suffix) = table.kind.strip_prefix("rel-") {
                if suffix.is_empty() {
                    return Err(invalid("empty relation name"));
                }
                let f = self.id(&format!("facts-{suffix}"))?;
                let r = Relation::compile(self, id, f)?;
                if pairs.contains_key(&(r.a, r.b)) {
                    return Err(invalid(format!(
                        "{} redeclares a relation between these types",
                        table.kind
                    )));
                }
                let i = self.relations.len();
                pairs.insert((r.a, r.b), (i, false));
                pairs.insert((r.b, r.a), (i, true));
                self.relations.push(r);
            }
        }
        if self.relations.is_empty() && self.families.is_empty() {
            return Ok(());
        }
        for (id, rules) in self.rules.iter_mut().enumerate() {
            for (n, rule) in rules.iter_mut().enumerate() {
                let mut taken = vec![false; rule.slots.len()];
                let mut steps = Vec::new();
                for (i, a) in rule.slots.iter().enumerate() {
                    if let Some((step, first)) = Self::family_step(rule, i) {
                        if taken[i] {
                            return Err(invalid("overlapping explicit and dependent relations"));
                        }
                        if first {
                            steps.push(step);
                        }
                        taken[i] = true;
                        continue;
                    }
                    if let Role::Named(name) = &a.role {
                        for (j, b) in rule.slots.iter().enumerate().skip(i + 1) {
                            if b.role != a.role {
                                continue;
                            }
                            if let Some(&(relation, swap)) = pairs.get(&(a.table, b.table)) {
                                if taken[i] || taken[j] || Self::family_step(rule, j).is_some() {
                                    return Err(invalid(format!(
                                        "{} pair {}: overlapping relations in role {name}",
                                        self.snapshot.tables[id].kind,
                                        n + 1
                                    )));
                                }
                                taken[i] = true;
                                taken[j] = true;
                                let (left, right) = if swap { (j, i) } else { (i, j) };
                                steps.push(Step::Link {
                                    left,
                                    right,
                                    relation,
                                })
                            }
                        }
                    }
                    if !taken[i] {
                        steps.push(Step::Free(i))
                    }
                }
                if steps.len() != rule.slots.len() {
                    rule.plan = steps
                }
            }
        }
        Ok(())
    }
    /// All distinct bilingual neighbor labels, in target dictionary order.
    pub fn related(
        &self,
        from: &str,
        zh: Option<&str>,
        en: Option<&str>,
        to: &str,
    ) -> io::Result<Vec<Pair>> {
        if let Some(found) = self.dependent_related(from, zh, en, to) {
            return found;
        }
        let a = self.id(from)?;
        let b = self.id(to)?;
        let index = self
            .relations
            .iter()
            .find_map(|r| {
                if (r.a, r.b) == (a, b) {
                    Some(&r.forward)
                } else if (r.a, r.b) == (b, a) {
                    Some(&r.backward)
                } else {
                    None
                }
            })
            .ok_or_else(|| invalid(format!("undeclared relation {from} / {to}")))?;
        let src = self.reverse(a, zh, en)?;
        let mut rows = BTreeSet::new();
        for i in src.leaf_rows() {
            if let Some(v) = index.get(&i) {
                rows.extend(v.iter().copied());
            }
        }
        let mut seen = BTreeSet::new();
        Ok(rows
            .into_iter()
            .filter(|&r| seen.insert(self.snapshot.row(b, r)))
            .map(|row| self.leaf(b, row))
            .collect())
    }
    pub fn relation_count(&self) -> usize {
        self.relations.len() + self.families.len()
    }
    pub(crate) fn pack(&self, rule: &Rule, mut bound: Vec<Option<Forest>>) -> Option<Vec<Forest>> {
        if rule.plan.is_empty() {
            return Some(bound.into_iter().map(Option::unwrap).collect());
        }
        self.hidden_ancestors(rule, &mut bound);
        let mut sub = Vec::with_capacity(rule.plan.len());
        for &step in &rule.plan {
            match step {
                Step::Free(i) => sub.push(bound[i].take().unwrap()),
                Step::Dependent(root) => {
                    sub.push(self.pack_tree(rule, &bound, root, (rule.slots[root].table, 0))?);
                }
                Step::Link {
                    left,
                    right,
                    relation,
                } => {
                    let joint = self.relations[relation].join(
                        bound[left].as_ref().unwrap(),
                        bound[right].as_ref().unwrap(),
                    );
                    if joint.is_empty() {
                        return None;
                    }
                    sub.push(joint);
                }
            }
        }
        Some(sub)
    }
    pub(crate) fn choose_linked<const TRACE: bool>(
        &self,
        r: &Rule,
        rng: &mut PyRandom,
        path: &mut Trace,
    ) -> Vec<Pair> {
        let mut values = vec![[String::new(), String::new()]; r.slots.len()];
        for &step in &r.plan {
            match step {
                Step::Dependent(root) => {
                    let t = self.draw_tree::<TRACE>(
                        r,
                        &mut values,
                        rng,
                        root,
                        (r.slots[root].table, 0),
                    );
                    if TRACE {
                        path.children.push(t)
                    }
                }
                Step::Free(i) => {
                    let (v, t) = self.choose::<TRACE>(r.slots[i].table, rng);
                    values[i] = v;
                    if TRACE {
                        path.children.push(t)
                    }
                }
                Step::Link {
                    left,
                    right,
                    relation,
                } => {
                    let rel = &self.relations[relation];
                    let (a, b) = rel.choose(rng);
                    values[left] = self.leaf(rel.a, a);
                    values[right] = self.leaf(rel.b, b);
                    if TRACE {
                        path.children.push(Trace {
                            row: a,
                            children: vec![Trace {
                                row: b,
                                children: vec![],
                            }],
                        })
                    }
                }
            }
        }
        values
    }
    pub(crate) fn values(&self, r: &Rule, p: &Trace) -> Vec<Pair> {
        if r.plan.is_empty() {
            assert_eq!(r.slots.len(), p.children.len());
            return r
                .slots
                .iter()
                .zip(&p.children)
                .map(|(s, t)| self.render(s.table, t))
                .collect();
        }
        assert_eq!(r.plan.len(), p.children.len());
        let mut values = vec![[String::new(), String::new()]; r.slots.len()];
        for (&step, t) in r.plan.iter().zip(&p.children) {
            match step {
                Step::Free(i) => values[i] = self.render(r.slots[i].table, t),
                Step::Dependent(root) => {
                    self.replay_tree(r, &mut values, t, root, (r.slots[root].table, 0));
                }
                Step::Link {
                    left,
                    right,
                    relation,
                } => {
                    let rel = &self.relations[relation];
                    let (a, b) = (t.row, t.children[0].row);
                    assert!(
                        rel.forward[&a].binary_search(&b).is_ok(),
                        "invalid relation trace"
                    );
                    values[left] = self.leaf(rel.a, a);
                    values[right] = self.leaf(rel.b, b)
                }
            }
        }
        values
    }
}
