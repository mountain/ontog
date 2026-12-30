//! The M0.6 interval proof rules with theorem-local numeric rows. Events
//! are ordered by demand, proof IDs by completion. Only detail() renders
//! WD1 strings. The cache compares whole keys, never fingerprints.
use ontog_l1::Sets;
use ontog_wd1::Table;
use std::{
    collections::HashMap,
    io::{Error, ErrorKind, Result},
};
fn bad(reason: &str) -> Error {
    Error::new(ErrorKind::InvalidData, reason)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Policy {
    left: bool,
    reuse: bool,
}
impl Policy {
    /// Compile the four encounter cases and two data-independent operators.
    /// Accept only a side relation joined with the boundary input, and the
    /// exact key join or its self-difference. Thus no sample of numeric
    /// offsets is used to guess how the plan behaves on unseen spans.
    pub(crate) fn load(sets: &Sets, ns: &str) -> Result<Self> {
        let cat = &sets.bundle().catalog;
        let get = |name: &str| Ok::<_, Error>(&cat.get(cat.resolve(ns, name)?)?.data);
        let cfg = get("interval")?;
        let spec = get("sets")?;
        let readings = get(spec.one(&[], "readings")?)?;
        let mut definitions = HashMap::new();
        for plan in get(spec.one(&[], "plans")?)?.column("plan")? {
            for row in &get(plan)?.rows {
                definitions.insert(row[0].as_str(), row);
            }
        }
        let definition = |name: &str| {
            let row = definitions
                .get(name)
                .ok_or_else(|| bad("unknown interval plan"))?;
            let reading = readings.one(&[("reading", &row[1])], "operation")?;
            Ok::<_, Error>((reading, row[2].as_str(), row[3].as_str()))
        };
        let mut encounter = get("encounter")?.clone();
        for (shape, need) in [
            ("empty", "empty"),
            ("identical", "same"),
            ("symbol", "compare"),
            ("pair", "split"),
        ] {
            encounter.rows = vec![vec![shape.into()]];
            let result = sets.evaluate(cfg.one(&[], "compare")?, &[("encounter", &encounter)])?;
            match result.rows.as_slice() {
                [r] if r == &[shape, need] => {}
                [_] => return Err(bad("unsound interval action")),
                _ => return Err(bad("missing or ambiguous comparison action")),
            }
        }
        let ("join", selector, "boundaries") = definition(cfg.one(&[], "align")?)? else {
            return Err(bad("unsupported interval alignment"));
        };
        let side = get(selector)?;
        if side.keys != [("boundary".into(), "side".into())] || side.rows.len() != 1 {
            return Err(bad("ambiguous interval boundary"));
        }
        let left = match side.rows[0][0].as_str() {
            "left" => true,
            "right" => false,
            _ => return Err(bad("unknown interval boundary")),
        };
        let eq = ("join", "interval-goal", "interval-equalities");
        let reuse = match definition(cfg.one(&[], "reuse")?)? {
            x if x == eq => true,
            ("absent", a, b) if a == b && definition(a)? == eq => false,
            _ => return Err(bad("unsupported interval reuse")),
        };
        Ok(Self { left, reuse })
    }
}
type Slice = (usize, usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Goal {
    left: Slice,
    right: Slice,
    width: usize,
}
impl Goal {
    fn key(self) -> Self {
        if self.left <= self.right {
            self
        } else {
            Self {
                left: self.right,
                right: self.left,
                ..self
            }
        }
    }
    fn columns(self) -> [String; 5] {
        [
            self.left.0,
            self.left.1,
            self.right.0,
            self.right.1,
            self.width,
        ]
        .map(|n| n.to_string())
    }
}
#[derive(Debug)]
struct Event {
    goal: Goal,
    request: usize,
    parent: usize,
    offset: usize,
    method: &'static str,
    proof: usize,
}
#[derive(Debug)]
struct Proof {
    origin: usize,
    cut: usize,
    prefix: usize,
    suffix: usize,
}
#[derive(Debug)]
enum Task {
    Visit(Goal, usize, usize),
    Suffix(usize, usize),
    Finish(usize, usize, usize),
}
#[derive(Debug)]
enum Node {
    Empty,
    Atom(u32),
    Pair(usize, usize),
}

#[derive(Debug)]
pub struct Arena {
    policy: Policy,
    seq: Vec<(Node, usize)>,
    leaves: HashMap<u32, usize>,
    pairs: HashMap<(usize, usize), usize>,
    requests: usize,
    remaining: usize,
    mismatch: Option<usize>,
    events: Vec<Event>,
    proofs: Vec<Proof>,
    index: HashMap<Goal, usize>,
    work: Vec<Task>,
}
impl Arena {
    pub(crate) fn new(p: &Policy) -> Self {
        Self {
            policy: *p,
            seq: vec![(Node::Empty, 0)],
            leaves: HashMap::new(),
            pairs: HashMap::new(),
            requests: 0,
            remaining: 2_000_000,
            mismatch: None,
            events: vec![],
            proofs: vec![],
            index: HashMap::new(),
            work: vec![],
        }
    }
    pub fn atom(&mut self, s: u32) -> usize {
        *self.leaves.entry(s).or_insert_with(|| {
            self.seq.push((Node::Atom(s), 1));
            self.seq.len() - 1
        })
    }
    pub fn concat(&mut self, left: usize, right: usize) -> Result<usize> {
        if left >= self.seq.len() || right >= self.seq.len() {
            return Err(bad("unknown body"));
        }
        if left == 0 {
            return Ok(right);
        }
        if right == 0 {
            return Ok(left);
        }
        let key = (left, right);
        if let Some(&id) = self.pairs.get(&key) {
            return Ok(id);
        }
        if self.pairs.len() >= 131_072 {
            return Err(Error::other("sequence normalization budget exceeded"));
        }
        let len = self
            .len(left)
            .checked_add(self.len(right))
            .ok_or_else(|| Error::other("sequence length overflow"))?;
        let id = self.seq.len();
        self.seq.push((Node::Pair(left, right), len));
        self.pairs.insert(key, id);
        Ok(id)
    }
    pub fn symbol(&self, id: usize) -> Option<u32> {
        match self.seq.get(id)?.0 {
            Node::Atom(s) => Some(s),
            _ => None,
        }
    }
    pub fn children(&self, id: usize) -> Option<(usize, usize)> {
        match self.seq.get(id)?.0 {
            Node::Pair(l, r) => Some((l, r)),
            _ => None,
        }
    }
    pub fn len(&self, id: usize) -> usize {
        self.seq[id].1
    }
    pub fn nodes(&self) -> usize {
        self.seq.len()
    }
    pub fn events(&self) -> usize {
        self.events.len()
    }
    pub fn proofs(&self) -> usize {
        self.proofs.len()
    }
    pub fn difference(&self) -> Option<usize> {
        self.mismatch
    }

    /// Discard enclosing nodes if both endpoints fit in a single child.
    fn focus(&mut self, (mut id, mut at): Slice, width: usize) -> Result<Slice> {
        if width == 0 {
            return Ok((0, 0));
        }
        loop {
            self.remaining = self
                .remaining
                .checked_sub(1)
                .ok_or_else(|| Error::other("interval descent budget exceeded"))?;
            let Some((l, r)) = self.children(id) else {
                break;
            };
            let boundary = self.len(l);
            if at >= boundary {
                at -= boundary;
                id = r
            } else if width <= boundary - at {
                id = l
            } else {
                break;
            }
        }
        Ok((id, at))
    }
    fn commit(&mut self, origin: usize, cut: usize, prefix: usize, suffix: usize) -> usize {
        self.proofs.push(Proof {
            origin,
            cut,
            prefix,
            suffix,
        });
        let id = self.proofs.len();
        let event = &mut self.events[origin - 1];
        event.proof = id;
        if self.policy.reuse {
            self.index.insert(event.goal.key(), id);
        }
        id
    }
    /// The caller has already compared type codes. A difference at the end
    /// of a common prefix is one past the shorter body, counted from one.
    pub fn compare(&mut self, a: usize, b: usize) -> Result<bool> {
        if a >= self.nodes() || b >= self.nodes() {
            return Err(bad("unknown body"));
        }
        let width = self.len(a).min(self.len(b));
        self.solve(Goal {
            left: (a, 0),
            right: (b, 0),
            width,
        })?;
        if self.mismatch.is_none() && self.len(a) != self.len(b) {
            self.mismatch = Some(width + 1);
        }
        Ok(self.mismatch.is_none())
    }
    fn solve(&mut self, initial: Goal) -> Result<()> {
        self.requests += 1;
        self.mismatch = None;
        self.work.clear();
        self.work.push(Task::Visit(initial, 0, 0));
        let mut last = 0;
        while let Some(task) = self.work.pop() {
            match task {
                Task::Finish(id, cut, prefix) => last = self.commit(id, cut, prefix, last),
                Task::Suffix(id, cut) => {
                    let e = &self.events[id - 1];
                    let Goal {
                        left: (a, i),
                        right: (b, j),
                        width,
                    } = e.goal;
                    self.work.push(Task::Finish(id, cut, last));
                    let suffix = Goal {
                        left: (a, i + cut),
                        right: (b, j + cut),
                        width: width - cut,
                    };
                    self.work.push(Task::Visit(suffix, id, e.offset + cut));
                }
                Task::Visit(mut goal, parent, offset) => {
                    let id = self.events.len() + 1;
                    if id > 65_536 {
                        return Err(Error::other("interval event budget exceeded"));
                    }
                    goal.left = self.focus(goal.left, goal.width)?;
                    goal.right = self.focus(goal.right, goal.width)?;
                    let event = Event {
                        goal,
                        request: self.requests,
                        parent,
                        offset,
                        method: "same",
                        proof: 0,
                    };
                    if let Some(&proof) = self.index.get(&goal.key()) {
                        self.events.push(Event {
                            method: "reuse",
                            proof,
                            ..event
                        });
                        last = proof;
                    } else if goal.left == goal.right {
                        let method = if goal.width == 0 { "empty" } else { "same" };
                        self.events.push(Event { method, ..event });
                        last = self.commit(id, 0, 0, 0);
                    } else if goal.width == 1 {
                        // Both atoms are interned, so a failed identity test
                        // here is a genuine difference of symbols.
                        self.events.push(Event {
                            method: "different",
                            ..event
                        });
                        self.mismatch = Some(offset + 1);
                        return Ok(());
                    } else {
                        self.events.push(Event {
                            method: "split",
                            ..event
                        });
                        let (node, at) = if self.policy.left {
                            goal.left
                        } else {
                            goal.right
                        };
                        let (l, _) = self.children(node).ok_or_else(|| bad("missing child"))?;
                        let cut = self
                            .len(l)
                            .checked_sub(at)
                            .filter(|&n| n != 0 && n < goal.width)
                            .ok_or_else(|| bad("invalid interval boundary"))?;
                        // Schedule no suffix comparison before the prefix is proved.
                        self.work.push(Task::Suffix(id, cut));
                        self.work
                            .push(Task::Visit(Goal { width: cut, ..goal }, id, offset));
                    }
                }
            }
        }
        Ok(())
    }
    pub fn detail(&self) -> Result<(Table, Table)> {
        let mut events = Table::parse(
            "interval-uses.relation",
            include_str!("../../m06/packages/interval/data/interval-uses.relation"),
        )?;
        let mut proofs = Table::parse(
            "interval-equalities.relation",
            include_str!("../../m06/packages/interval/data/interval-equalities.relation"),
        )?;
        let opt = |n: usize| if n == 0 { "-".into() } else { n.to_string() };
        for (i, e) in self.events.iter().enumerate() {
            let mut row = vec![(i + 1).to_string()];
            row.extend(e.goal.columns());
            row.extend([
                e.method.to_owned(),
                opt(e.proof),
                e.request.to_string(),
                opt(e.parent),
                e.offset.to_string(),
            ]);
            events.rows.push(row);
        }
        for (i, p) in self.proofs.iter().enumerate() {
            let e = &self.events[p.origin - 1];
            let mut row = Vec::from(e.goal.columns());
            row.extend([
                (i + 1).to_string(),
                e.method.to_owned(),
                opt(p.cut),
                opt(p.prefix),
                opt(p.suffix),
                p.origin.to_string(),
            ]);
            proofs.rows.push(row);
        }
        Ok((events, proofs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> Policy {
        Policy {
            left: true,
            reuse: true,
        }
    }

    #[test]
    fn linked_interval_rules_select_cuts_and_reuse() -> Result<()> {
        for (align, reuse, cut, n) in [
            ("from-left", "prior-equality", "3", 5),
            ("from-right", "prior-equality", "5", 5),
            ("from-left", "prove-again", "3", 7),
        ] {
            let mut b = ontog_wd1::Bundle::load("target/deployment")?;
            let key = b.catalog.resolve("examples", "interval")?.to_string();
            let cfg = &mut b.catalog.files.get_mut(&key).unwrap().data.rows[0];
            cfg[1] = align.into();
            cfg[2] = reuse.into();
            let sets = Sets::from_bundle(b, "examples")?;
            let mut a = Arena::new(&Policy::load(&sets, "examples")?);
            let (x, y) = (a.atom(0), a.atom(1));
            let p = a.concat(x, x)?;
            let pb = a.concat(p, y)?;
            let bp = a.concat(y, p)?;
            let l = a.concat(pb, pb)?;
            let pp = a.concat(p, bp)?;
            let r = a.concat(pp, y)?;
            assert!(a.compare(l, r)?);
            let (events, equalities) = a.detail()?;
            assert_eq!(events.rows.len(), a.events());
            assert_eq!(equalities.rows.len(), n);
            assert_eq!(equalities.rows[n - 1][7], cut);
            assert_eq!(a.proofs(), n);
        }
        Ok(())
    }

    #[test]
    fn all_subintervals_match_slices_in_both_orientations() -> Result<()> {
        let mut a = Arena::new(&defaults());
        let text = [0, 1, 0, 2, 2, 0, 1, 0, 2, 2, 0];
        let atoms = text.map(|s| a.atom(s));
        let l = atoms.iter().try_fold(0, |x, &y| a.concat(x, y))?;
        let r = atoms.iter().rev().try_fold(0, |y, &x| a.concat(x, y))?;
        assert_ne!(l, r);
        let before = a.nodes();
        let mut count = 0;
        for width in 0..=text.len() {
            for i in 0..=text.len() - width {
                for j in 0..=text.len() - width {
                    let goal = Goal {
                        left: (l, i),
                        right: (r, j),
                        width,
                    };
                    let difference = text[i..i + width]
                        .iter()
                        .zip(&text[j..j + width])
                        .position(|(x, y)| x != y)
                        .map(|n| n + 1);
                    a.solve(goal)?;
                    assert_eq!(a.difference(), difference);
                    if difference.is_none() {
                        let start = a.events();
                        a.solve(Goal {
                            left: (r, j),
                            right: (l, i),
                            width,
                        })?;
                        assert_eq!(a.events(), start + 1);
                        assert_eq!(a.events[start].method, "reuse");
                    }
                    count += 1;
                }
            }
        }
        assert_eq!((count, a.nodes()), (650, before));
        assert!(!a.compare(atoms[0], l)?);
        assert_eq!(a.difference(), Some(2));
        Ok(())
    }

    #[test]
    fn failed_prefix_has_no_certificate_and_skips_the_huge_suffix() -> Result<()> {
        let mut a = Arena::new(&defaults());
        let (x, y) = (a.atom(0), a.atom(1));
        let mut tail = x;
        for _ in 0..usize::BITS - 4 {
            tail = a.concat(tail, tail)?;
        }
        let (l, r) = (a.concat(x, tail)?, a.concat(y, tail)?);
        assert!(!a.compare(l, r)?);
        let (events, proofs) = a.detail()?;
        assert_eq!(events.column("path")?, ["split", "different"]);
        assert!(proofs.rows.is_empty());
        assert!(a.index.is_empty());
        assert_eq!(a.difference(), Some(1));
        Ok(())
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn rotation_with_a_defect_at_the_last_symbol() -> Result<()> {
        for left in [true, false] {
            let mut a = Arena::new(&Policy { left, reuse: true });
            let (mut p, b, c) = (a.atom(0), a.atom(1), a.atom(2));
            for _ in 0..30 {
                p = a.concat(p, p)?;
            }
            let mut l = a.concat(p, b)?;
            let bp = a.concat(b, p)?;
            let mut r = bp;
            for _ in 0..30 {
                l = a.concat(l, l)?;
            }
            for _ in 1..30 {
                let rr = a.concat(r, r)?;
                r = a.concat(rr, bp)?;
            }
            r = a.concat(p, r)?;
            let (good, wrong) = (a.concat(r, b)?, a.concat(r, c)?);
            assert!(a.compare(l, good)?);
            assert!(!a.compare(l, wrong)?);
            assert_eq!(a.difference(), Some((1usize << 30) * ((1usize << 30) + 1)));
            assert!(a.nodes() < 150);
        }
        Ok(())
    }
}
