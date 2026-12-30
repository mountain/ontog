//! Cascaded dictionary selection. Virtual rows are used only as index keys.
//! Sampling, traces, and probability denominators refer to physical rows.
use crate::{
    forest::Branch, invalid, relation::Step, snapshot::Snapshot, Engine, Forest, Pair, PyRandom,
    Role, Rule, Trace,
};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    io,
};

pub(crate) struct Family {
    parent: usize,
    suffix: String,
    // Indexed by physical parent row, including repeated rows.
    pub(super) children: Vec<(usize, usize)>, // table, first flat row
    // The virtual union is used for recognition only. Its rows are never sampled.
    pub(crate) index: crate::adaptive::Index,
    owners: HashMap<usize, Vec<usize>>,
    shared_sources: bool,
    pub lengths: [Vec<usize>; 2],
    cap: bool,
}
impl Family {
    pub(crate) fn source_table(&self, parent_row: usize) -> usize {
        self.children[parent_row].0
    }
    fn new(
        s: &Snapshot,
        resolved: Vec<usize>,
        parent: usize,
        suffix: &str,
        policy: crate::IndexPolicy,
    ) -> io::Result<Self> {
        let mut children = Vec::with_capacity(resolved.len());
        let mut owners = HashMap::<usize, Vec<usize>>::new();
        let mut bases = HashMap::new();
        let mut sources = vec![];
        let mut shared_sources = false;
        let mut cap = false;
        let mut lens = [BTreeSet::new(), BTreeSet::new()];
        let mut n = 0;
        for (i, id) in resolved.into_iter().enumerate() {
            let tab = &s.tables[id];
            if tab.rule {
                return Err(invalid(format!(
                    "dependent table {} must be a leaf dictionary",
                    tab.kind
                )));
            }
            owners.entry(id).or_default().push(i);
            if let Some(&base) = bases.get(&id) {
                shared_sources = true;
                children.push((id, base));
                continue;
            }
            bases.insert(id, n);
            sources.push((id, n));
            children.push((id, n));
            cap = tab.cap;
            for (l, ls) in lens.iter_mut().zip(&tab.lengths) {
                l.extend(ls.iter().copied());
            }
            n += tab.n;
        }
        let lengths = lens.map(|set| set.into_iter().collect());
        let index = crate::adaptive::Index::new(s, crate::adaptive::Layout { sources, n }, policy)?;
        Ok(Self {
            parent,
            suffix: suffix.into(),
            children,
            index,
            owners,
            shared_sources,
            lengths,
            cap,
        })
    }
    pub fn mode(&self, lane: usize, m: u8) -> u8 {
        if m == 0 && lane == 1 && self.cap {
            1
        } else {
            m
        }
    }
    fn lookup(&self, g: &Engine, lane: usize, term: &str, mode: u8) -> Vec<usize> {
        self.index.lookup(&g.snapshot, lane, term, mode)
    }
    pub fn recognize(
        &self,
        g: &Engine,
        id: usize,
        lane: usize,
        text: &str,
        mode: u8,
    ) -> Option<Forest> {
        let choices = self
            .lookup(g, lane, text, mode)
            .into_iter()
            .map(|row| Branch { row, sub: vec![] })
            .collect::<Vec<_>>();
        if choices.is_empty() {
            None
        } else {
            Some(Forest::new(id, self.index.layout.n, choices))
        }
    }
    fn hits(&self, g: &Engine, z: Option<&str>, e: Option<&str>) -> Vec<usize> {
        let (lane, text) = match (z, e) {
            (Some(z), _) => (0, z),
            (_, Some(e)) => (1, e),
            _ => return Vec::new(),
        };
        self.index.observe(g, lane);
        let mut rows = self.lookup(g, lane, text, self.mode(lane, 0));
        if let (Some(_), Some(en)) = (z, e) {
            rows.retain(|&flat| {
                let (table, row) = self.index.layout.physical(flat);
                g.leaf(table, row)[1] == en
            });
        }
        rows
    }

    fn neighbors(
        &self,
        g: &Engine,
        forward: bool,
        z: Option<&str>,
        e: Option<&str>,
    ) -> io::Result<Vec<Pair>> {
        if z.is_none() && e.is_none() {
            return Err(invalid("supply a Chinese or English value"));
        }
        let parent = g.family(self.parent);
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let mut emit = |table, row| {
            if seen.insert(g.snapshot.row(table, row)) {
                out.push(g.leaf(table, row))
            }
        };
        if forward {
            let parents = if let Some(p) = parent {
                p.hits(g, z, e)
            } else {
                g.reverse(self.parent, z, e)?.leaf_rows().collect()
            };
            for row in parents {
                let (table, _) = self.children[row];
                for local in 0..g.snapshot.tables[table].n {
                    emit(table, local)
                }
            }
        } else {
            let mut owners = BTreeSet::new();
            for flat in self.hits(g, z, e) {
                owners.extend(
                    self.owners[&self.index.layout.physical(flat).0]
                        .iter()
                        .copied(),
                );
            }
            for row in owners {
                let (table, local) =
                    parent.map_or((self.parent, row), |p| p.index.layout.physical(row));
                emit(table, local);
            }
        }
        Ok(out)
    }
}

/// One dependency tree per regular root. A slot may select more than one
/// child. Each component runs once at its first textual occurrence.
#[derive(Default, Debug)]
pub(crate) struct Plan {
    pub(super) children: Vec<Vec<usize>>,
    steps: Vec<Option<(usize, bool)>>,
    order: Vec<usize>,
}
impl Plan {
    fn new(r: &Rule, s: &Snapshot) -> io::Result<Self> {
        let n = r.slots.len();
        let mut result = Self {
            children: vec![Vec::new(); n],
            steps: vec![None; n],
            order: Vec::new(),
        };
        let mut used = HashSet::new();
        let mut roles: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, v) in r.slots.iter().enumerate() {
            if let Role::Named(name) = &v.role {
                let ty = v
                    .selector
                    .as_ref()
                    .map(|p| &p.1)
                    .unwrap_or_else(|| &s.tables[v.table].kind);
                if !used.insert((ty, name)) {
                    return Err(invalid("ambiguous slot label"));
                }
                roles.entry(name).or_default().push(i);
            }
        }
        for (i, v) in r.slots.iter().enumerate() {
            if let Some((key, _)) = &v.selector {
                let mut possible = roles
                    .get(key.as_str())
                    .into_iter()
                    .flatten()
                    .copied()
                    .filter(|&j| i != j);
                let (Some(j), None) = (possible.next(), possible.next()) else {
                    return Err(invalid(format!(
                        "selector {key} needs exactly one named parent in this rule"
                    )));
                };
                result.children[j].push(i);
            }
        }
        // Topological walk also handles child-first and reversed word order.
        // The number of edges in a cascade is unrelated to brace depth.
        for (root, slot) in r.slots.iter().enumerate() {
            if slot.selector.is_some() || result.children[root].is_empty() {
                continue;
            }
            if s.tables[slot.table].rule {
                return Err(invalid("selector must be a leaf dictionary"));
            }
            let begin = result.order.len();
            result.order.push(root);
            let mut next = begin;
            let mut first = root;
            while next < result.order.len() {
                let node = result.order[next];
                first = first.min(node);
                result.order.extend_from_slice(&result.children[node]);
                next += 1;
            }
            for &node in &result.order[begin..] {
                result.steps[node] = Some((root, node == first));
            }
        }
        if r.slots
            .iter()
            .enumerate()
            .any(|(i, slot)| slot.selector.is_some() && result.steps[i].is_none())
        {
            return Err(invalid("cycle in dependent selectors"));
        }
        Ok(result)
    }
}

impl Engine {
    /// Snapshot of the index states. Reading it does not increment demand.
    pub fn index_stats(&self) -> Vec<crate::IndexStats> {
        let mut out = Vec::with_capacity(self.families.len() * 2);
        for f in &self.families {
            let parent = self
                .family(f.parent)
                .map(|p| &p.suffix)
                .unwrap_or_else(|| &self.snapshot.tables[f.parent].kind);
            for lane in 0..2 {
                out.push(f.index.stats(parent, &f.suffix, lane));
            }
        }
        out
    }

    pub(crate) fn family(&self, id: usize) -> Option<&Family> {
        self.families
            .get(id.checked_sub(self.snapshot.tables.len())?)
    }
    pub(crate) fn dependent_related(
        &self,
        from: &str,
        z: Option<&str>,
        e: Option<&str>,
        to: &str,
    ) -> Option<io::Result<Vec<Pair>>> {
        let mut result: Option<Vec<Pair>> = None;
        for f in &self.families {
            let name = self
                .family(f.parent)
                .map(|p| &p.suffix)
                .unwrap_or_else(|| &self.snapshot.tables[f.parent].kind);
            let forward = from == name && to == f.suffix;
            if !forward && !(to == name && from == f.suffix) {
                continue;
            }
            // Bare virtual suffixes have no defining namespace. Never union
            // unrelated families when asked about two such labels.
            if self.namespaced && self.family(f.parent).is_some() {
                return Some(Err(invalid("related requires a qualified physical parent")));
            }
            match f.neighbors(self, forward, z, e) {
                Err(err) => return Some(Err(err)),
                Ok(rows) => {
                    if let Some(ref mut out) = result {
                        let mut seen = out.iter().cloned().collect::<HashSet<_>>();
                        out.extend(rows.into_iter().filter(|p| seen.insert(p.clone())));
                    } else {
                        result = Some(rows)
                    }
                }
            }
        }
        result.map(Ok)
    }

    pub(crate) fn dependent(&mut self) -> io::Result<()> {
        let base = self.snapshot.tables.len();
        let mut cache = HashMap::new();
        let mut names = crate::naming::Names::new(&self.snapshot, self.namespaced);
        for (id, rs) in self.rules.iter_mut().enumerate() {
            for (row, r) in rs.iter_mut().enumerate() {
                if r.slots.iter().all(|s| s.selector.is_none()) {
                    continue;
                }
                let bad = |m: &str| {
                    invalid(format!(
                        "{} row {}: {m}",
                        self.snapshot.tables[id].kind,
                        row + 1
                    ))
                };
                if !self.namespaced && self.snapshot.tables[id].kind.starts_with("rel-") {
                    return Err(bad("dependent names cannot be used in a rel- declaration"));
                }
                let plan = Plan::new(r, &self.snapshot).map_err(|e| bad(&e.to_string()))?;
                for &head in &plan.order {
                    let parent = r.slots[head].table;
                    for &i in &plan.children[head] {
                        let suffix = &r.slots[i].selector.as_ref().unwrap().1;
                        let key = (parent, suffix.clone());
                        let index = if let Some(&ix) = cache.get(&key) {
                            ix
                        } else {
                            let virtual_rows = parent
                                .checked_sub(base)
                                .map(|ix| self.families[ix].index.layout.as_ref());
                            let children = names
                                .resolve(&self.snapshot, &self.ids, parent, suffix, virtual_rows)
                                .map_err(|e| bad(&e.to_string()))?;
                            let f = Family::new(
                                &self.snapshot,
                                children,
                                parent,
                                suffix,
                                self.scheduler.policy,
                            )
                            .map_err(|e| bad(&e.to_string()))?;
                            let ix = self.families.len();
                            self.families.push(f);
                            cache.insert(key, ix);
                            ix
                        };
                        r.slots[i].table = base + index;
                    }
                }
                r.cascade = plan;
            }
        }
        Ok(())
    }

    pub(crate) fn family_step(rule: &Rule, slot: usize) -> Option<(Step, bool)> {
        rule.cascade
            .steps
            .get(slot)
            .copied()
            .flatten()
            .map(|(root, first)| (Step::Dependent(root), first))
    }

    /// If a nested expression only prints a descendant, project its matched
    /// physical table IDs back to possible parent rows. No global scan or
    /// Cartesian expansion. Other children are checked by the regular join.
    pub(crate) fn hidden_ancestors(&self, rule: &Rule, bound: &mut [Option<Forest>]) {
        if bound.iter().all(Option::is_some) {
            return;
        }
        for &i in rule.cascade.order.iter().rev() {
            if bound[i].is_some() {
                continue;
            }
            let j = rule.cascade.children[i][0];
            let f = self.family(rule.slots[j].table).unwrap();
            let mut owners = BTreeSet::new();
            for row in bound[j].as_ref().unwrap().leaf_rows() {
                owners.extend(f.owners[&f.index.layout.physical(row).0].iter().copied());
            }
            let alts = owners
                .into_iter()
                .map(|row| Branch { row, sub: vec![] })
                .collect();
            bound[i] = Some(Forest::new(f.parent, f.children.len(), alts));
        }
    }

    pub(crate) fn pack_tree(
        &self,
        r: &Rule,
        bound: &[Option<Forest>],
        slot: usize,
        (table, base): (usize, usize),
    ) -> Option<Forest> {
        let n = self.snapshot.tables[table].n;
        let columns = &r.cascade.children[slot];
        // A single chart binding and a fixed physical parent table. The same
        // child slot and child table imply the same candidate slice and base.
        // Keep the original physical alternatives, including repeated rows.
        let mut reuse = HashMap::new();
        let mut alts = vec![];
        'row: for flat in bound[slot].as_ref().unwrap().range_rows(base, n) {
            if !(base..base + n).contains(&flat) {
                continue;
            }
            let mut sub = Vec::with_capacity(columns.len());
            for &child in columns {
                let f = self.family(r.slots[child].table).unwrap();
                let next = f.children[flat];
                let branch = if f.shared_sources && f.owners[&next.0].len() > 1 {
                    reuse
                        .entry((child, next.0))
                        .or_insert_with(|| self.pack_tree(r, bound, child, next))
                        .clone()
                } else {
                    self.pack_tree(r, bound, child, next)
                };
                let Some(branch) = branch else {
                    continue 'row;
                };
                sub.push(branch);
            }
            alts.push(Branch {
                row: flat - base,
                sub,
            });
        }
        if alts.is_empty() {
            None
        } else {
            Some(Forest::new(table, n, alts))
        }
    }

    // For a chosen local row j, base+j is its identity as parent in the
    // next virtual family. Only j appears in the trace. No names at runtime.
    pub(crate) fn draw_tree<const TRACE: bool>(
        &self,
        r: &Rule,
        values: &mut [Pair],
        rng: &mut PyRandom,
        slot: usize,
        (table, base): (usize, usize),
    ) -> Trace {
        let row = rng.below(self.snapshot.tables[table].n);
        values[slot] = self.leaf(table, row);
        let mut children = vec![];
        for &child in &r.cascade.children[slot] {
            let f = self.family(r.slots[child].table).unwrap();
            let trace = self.draw_tree::<TRACE>(r, values, rng, child, f.children[base + row]);
            if TRACE {
                children.push(trace)
            }
        }
        Trace { row, children }
    }
    pub(crate) fn replay_tree(
        &self,
        r: &Rule,
        values: &mut [Pair],
        t: &Trace,
        slot: usize,
        (table, base): (usize, usize),
    ) {
        values[slot] = self.leaf(table, t.row);
        let cols = &r.cascade.children[slot];
        assert_eq!(cols.len(), t.children.len());
        for (&child, branch) in cols.iter().zip(&t.children) {
            let f = self.family(r.slots[child].table).unwrap();
            self.replay_tree(r, values, branch, child, f.children[base + t.row]);
        }
    }
}
