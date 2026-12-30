//! Deterministic feedback over an existing two-slot dependent template.
//! No number, digit, tape or application-specific action occurs in the evaluator.
use crate::{invalid, Engine, Part, Role};
use std::{
    collections::{HashMap, VecDeque},
    io,
    mem::size_of,
};

pub const DONE: &str = "结果";
const SEP: char = '｜';
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub relation: String,
    pub queue: String,
    pub steps: usize,
}
#[derive(Clone, Copy)]
struct Edge {
    read: char,
    to: usize,
    write: [Option<char>; 2],
}
pub struct Program {
    ids: HashMap<String, usize>,
    labels: Vec<String>,
    rows: Vec<Vec<Edge>>,
    dispatch: usize,
}
impl Engine {
    /// Only the explicitly shaped dispatch template activates feedback.
    /// Other table names or uses of "dispatch" retain their old meaning.
    pub(super) fn build_program(&self) -> io::Result<Option<Program>> {
        let (Some(&dispatch), Some(&vocab)) = (self.ids.get("dispatch"), self.ids.get("relation"))
        else {
            return Ok(None);
        };
        let [rule] = self.rules[dispatch].as_slice() else {
            return Ok(None);
        };
        let [root, child] = rule.slots.as_slice() else {
            return Ok(None);
        };
        let expected = |parts: &[Part]| matches!(parts,[Part::Ref(0),Part::Literal(sep),Part::Ref(1)] if sep[0]=="｜");
        if root.table != vocab
            || root.selector.is_some()
            || !matches!(&root.role,Role::Named(n) if n=="r")
            || !matches!(&child.role,Role::Named(n) if n=="t")
            || !matches!(&child.selector,Some((key,s)) if key=="r" && s=="rule")
            || !rule.parts.iter().all(|parts| expected(parts))
        {
            return Ok(None);
        }
        let family = self
            .family(child.table)
            .ok_or_else(|| invalid("missing rule family"))?;
        let n = self.snapshot.tables[vocab].n;
        let mut ids = HashMap::with_capacity(n);
        let mut labels = Vec::with_capacity(n + 1);
        for i in 0..n {
            let (label, en) = self.snapshot.row(vocab, i);
            if label.is_empty()
                || label == DONE
                || label.contains(SEP)
                || en.contains(SEP)
                || crate::english_key(en).is_none()
            {
                return Err(invalid(format!(
                    "relation row {}: invalid name {label} / {en}",
                    i + 1
                )));
            }
            if ids.insert(label.to_owned(), i).is_some() {
                return Err(invalid(format!("duplicate relation {label}")));
            }
            labels.push(label.to_owned());
        }
        labels.push(DONE.into());
        let mut p = Program {
            ids,
            labels,
            rows: Vec::with_capacity(n),
            dispatch,
        };
        for parent in 0..n {
            // Reuse the binding made by the regular {{r}-rule:t} resolver,
            // including its name, ownership and collision checks.
            let tab = family.source_table(parent);
            let table = &self.snapshot.tables[tab];
            let mut edges = Vec::with_capacity(table.n);
            for i in 0..table.n {
                let (key, value) = self.snapshot.row(tab, i);
                let bad = |msg: &str| {
                    invalid(format!(
                        "{} row {}: {msg} ({key} / {value})",
                        table.kind,
                        i + 1
                    ))
                };
                let mut chars = key.chars();
                let read = chars.next().ok_or_else(|| bad("empty input"))?;
                if chars.next().is_some() {
                    return Err(bad("expected one input symbol"));
                }
                edges.push(p.parse(read, value).map_err(|e| bad(&e.to_string()))?);
            }
            edges.sort_unstable_by_key(|e| e.read);
            if let Some(pair) = edges.windows(2).find(|pair| pair[0].read == pair[1].read) {
                return Err(invalid(format!(
                    "{}: ambiguous transition on {}",
                    table.kind, pair[0].read
                )));
            }
            p.rows.push(edges);
        }
        Ok(Some(p))
    }
    pub fn program(&self) -> io::Result<&Program> {
        self.program
            .as_ref()
            .ok_or_else(|| invalid("no feedback dispatch template in this corpus"))
    }
}
impl Program {
    pub fn relations(&self) -> usize {
        self.rows.len()
    }
    pub fn transitions(&self) -> usize {
        self.rows.iter().map(|r| r.len()).sum()
    }
    /// Storage of transition vectors and their row descriptors only. Labels,
    /// allocator overhead, reverse maps and the ordinary engine are excluded.
    pub fn table_bytes(&self) -> usize {
        self.rows.capacity() * size_of::<Vec<Edge>>()
            + self
                .rows
                .iter()
                .map(|r| r.capacity() * size_of::<Edge>())
                .sum::<usize>()
    }
    fn parse(&self, read: char, text: &str) -> io::Result<Edge> {
        let (name, word) = text
            .split_once(SEP)
            .ok_or_else(|| invalid("expected relation｜word"))?;
        let to = if name == DONE {
            self.ids.len()
        } else {
            *self
                .ids
                .get(name)
                .ok_or_else(|| invalid(format!("unknown next relation {name}")))?
        };
        let mut w = word.chars();
        let write = [w.next(), w.next()];
        if w.next().is_some() {
            return Err(invalid("at most two output symbols"));
        }
        Ok(Edge { read, to, write })
    }
    #[inline]
    fn edge(&self, id: usize, read: char) -> io::Result<Edge> {
        let r = &self.rows[id];
        r.binary_search_by_key(&read, |e| e.read)
            .map(|i| r[i])
            .map_err(|_| invalid(format!("{} has no rule for {read:?}", self.labels[id])))
    }
    fn text(&self, e: Edge) -> String {
        let mut v = self.labels[e.to].clone();
        v.push(SEP);
        v.extend(e.write.into_iter().flatten());
        v
    }
    fn ordinary(&self, g: &Engine, id: usize, read: char) -> io::Result<Edge> {
        let key = format!("{}｜{read}", self.labels[id]);
        let f = g.reverse(self.dispatch, Some(&key), None)?;
        if f.count() != &1u32.into() {
            return Err(invalid(format!("not exactly one dispatch for {key}")));
        }
        let v = g.render(self.dispatch, &f.first().unwrap());
        let (_, target) = v[1]
            .split_once(SEP)
            .ok_or_else(|| invalid("missing dispatch output"))?;
        self.parse(read, target)
    }
    /// Verify every compiled transition via an ordinary reverse + render.
    pub fn verify(&self, g: &Engine) -> io::Result<usize> {
        self.same(g)?;
        let mut n = 0;
        for (id, edges) in self.rows.iter().enumerate() {
            for e in edges {
                let other = self.ordinary(g, id, e.read)?;
                if other.to != e.to || other.write != e.write {
                    return Err(invalid(format!(
                        "dispatch mismatch {} {}",
                        self.labels[id], e.read
                    )));
                }
                n += 1;
            }
        }
        Ok(n)
    }
    fn same(&self, g: &Engine) -> io::Result<()> {
        if !std::ptr::eq(self, g.program()?) {
            return Err(invalid("program belongs to another engine"));
        }
        Ok(())
    }
    fn execute<F, L>(
        &self,
        entry: &str,
        word: &str,
        budget: usize,
        mut lookup: F,
        mut log: L,
    ) -> io::Result<Run>
    where
        F: FnMut(usize, char) -> io::Result<Edge>,
        L: FnMut(usize, Edge) -> io::Result<()>,
    {
        let mut id = *self
            .ids
            .get(entry)
            .ok_or_else(|| invalid(format!("unknown relation {entry}")))?;
        let mut q: VecDeque<_> = word.chars().collect();
        let mut steps = 0;
        while id < self.rows.len() && steps < budget {
            let c = q
                .pop_front()
                .ok_or_else(|| invalid(format!("empty queue at {}", self.labels[id])))?;
            let edge = lookup(id, c)?;
            log(id, edge)?;
            if let Some(a) = edge.write[0] {
                q.push_back(a);
            }
            if let Some(b) = edge.write[1] {
                q.push_back(b);
            }
            id = edge.to;
            steps += 1;
        }
        Ok(Run {
            relation: self.labels[id].clone(),
            queue: q.into_iter().collect(),
            steps,
        })
    }
    pub fn run(&self, entry: &str, word: &str, budget: usize) -> io::Result<Run> {
        self.execute(entry, word, budget, |q, c| self.edge(q, c), |_, _| Ok(()))
    }
    pub fn trace(
        &self,
        entry: &str,
        word: &str,
        budget: usize,
        mut log: impl FnMut(&str, char, &str) -> io::Result<()>,
    ) -> io::Result<Run> {
        self.execute(
            entry,
            word,
            budget,
            |q, c| self.edge(q, c),
            |id, e| log(&self.labels[id], e.read, &self.text(e)),
        )
    }
    pub fn interpret(&self, g: &Engine, entry: &str, word: &str, budget: usize) -> io::Result<Run> {
        self.same(g)?;
        self.execute(
            entry,
            word,
            budget,
            |q, c| self.ordinary(g, q, c),
            |_, _| Ok(()),
        )
    }
}

/// Reference execution with the previous experiment's per-edge memoization.
/// This separate, caller-owned cache never participates in draw or reverse.
pub struct Memo<'a> {
    engine: &'a Engine,
    program: &'a Program,
    cache: HashMap<(usize, char), Edge>,
}
impl Engine {
    pub fn memoized_feedback(&self) -> io::Result<Memo<'_>> {
        Ok(Memo {
            engine: self,
            program: self.program()?,
            cache: HashMap::new(),
        })
    }
}
impl Memo<'_> {
    pub fn entries(&self) -> usize {
        self.cache.len()
    }
    pub fn run(&mut self, entry: &str, word: &str, budget: usize) -> io::Result<Run> {
        let p = self.program;
        p.execute(
            entry,
            word,
            budget,
            |q, c| {
                use std::collections::hash_map::Entry;
                match self.cache.entry((q, c)) {
                    Entry::Occupied(v) => Ok(*v.get()),
                    Entry::Vacant(v) => Ok(*v.insert(p.ordinary(self.engine, q, c)?)),
                }
            },
            |_, _| Ok(()),
        )
    }
}
