//! Local prefix chart. All start and end offsets count Unicode scalar values.
//! The order of alternatives is observable in sampling and rank queries.
use crate::{forest::Branch, Engine, Forest, Part};
use std::{collections::HashMap, rc::Rc};

type Ends = Rc<Vec<(usize, Forest)>>;
type Key = (usize, usize, u8, bool);
pub(crate) struct Query<'a> {
    g: &'a Engine,
    t: &'a str,
    lane: usize,
    byte: Vec<usize>,
    cache: HashMap<Key, Ends>,
    observed: Vec<usize>,
}
impl<'a> Query<'a> {
    pub(crate) fn new(g: &'a Engine, t: &'a str, lane: usize) -> Self {
        let byte = t.char_indices().map(|(i, _)| i).chain([t.len()]).collect();
        Self {
            g,
            t,
            lane,
            byte,
            cache: HashMap::new(),
            observed: Vec::new(),
        }
    }
    fn parse(&mut self, id: usize, start: usize, inherited: u8, last: bool) -> Ends {
        let g = self.g;
        let lane = self.lane;
        if let Some(family) = g.family(id) {
            let mode = family.mode(lane, inherited);
            let key = (id, start, mode, last);
            if let Some(cached) = self.cache.get(&key) {
                return cached.clone();
            }
            if family.index.tracking(lane) && !self.observed.contains(&id) {
                self.observed.push(id);
                family.index.observe(g, lane);
            }
            let remaining = self.byte.len() - 1 - start;
            let lengths = if last {
                std::slice::from_ref(&remaining)
            } else {
                &family.lengths[lane][..]
            };
            let mut result = Vec::new();
            for &n in lengths {
                if n > remaining {
                    break;
                }
                let text = &self.t[self.byte[start]..self.byte[start + n]];
                if let Some(f) = family.recognize(g, id, lane, text, mode) {
                    result.push((start + n, f))
                }
            }
            let ans = Rc::new(result);
            self.cache.insert(key, ans.clone());
            return ans;
        }
        let tab = &g.snapshot.tables[id];
        let mode = if inherited == 0 && lane == 1 && tab.cap {
            1
        } else {
            inherited
        };
        let key = (id, start, mode, last);
        if let Some(value) = self.cache.get(&key) {
            return value.clone();
        }
        let mut results = Vec::new();
        let total = self.byte.len() - 1;
        let from = self.byte[start];
        if !tab.rule {
            let remaining = total - start;
            let lengths = if last {
                std::slice::from_ref(&remaining)
            } else {
                &tab.lengths[lane][..]
            };
            for &n in lengths {
                if n > remaining {
                    break;
                }
                let end = start + n;
                let rows = g
                    .snapshot
                    .lookup(id, lane, &self.t[from..self.byte[end]], mode);
                if !rows.is_empty() {
                    let choices = rows
                        .into_iter()
                        .map(|row| Branch {
                            row,
                            sub: Vec::new(),
                        })
                        .collect();
                    results.push((end, Forest::new(id, tab.n, choices)));
                }
            }
        } else {
            let mut grouped: Vec<(usize, Vec<Branch>)> = vec![];
            for (row, rule) in g.rules[id].iter().enumerate() {
                let anchor = &rule.anchors[lane];
                if mode == 0 && !anchor.is_empty() && !self.t[from..].contains(anchor) {
                    continue;
                }
                let parts = &rule.parts[lane];
                let mut pending = vec![(start, vec![None::<Forest>; rule.slots.len()])];
                for (j, part) in parts.iter().enumerate() {
                    let mut next = Vec::new();
                    for (pos, bound) in pending {
                        let offset = self.byte[pos];
                        let cm = if mode == 0 || pos == start {
                            mode
                        } else if self.t.as_bytes()[offset - 1] == b' ' {
                            1
                        } else {
                            2
                        };
                        match part {
                            Part::Literal(literals) => {
                                let s = &literals[cm as usize];
                                if self.t[offset..].starts_with(s) {
                                    next.push((pos + s.chars().count(), bound))
                                }
                            }
                            Part::Ref(k) => {
                                let ends = self.parse(
                                    rule.slots[*k].table,
                                    pos,
                                    cm,
                                    last && j + 1 == parts.len(),
                                );
                                if let [(end, f)] = ends.as_slice() {
                                    let mut b = bound;
                                    let hit = match &b[*k] {
                                        Some(old) => old.meet(f),
                                        None => f.clone(),
                                    };
                                    if !hit.is_empty() {
                                        b[*k] = Some(hit);
                                        next.push((*end, b));
                                    }
                                    continue;
                                }
                                for (end, f) in ends.iter() {
                                    let chosen = if let Some(old) = &bound[*k] {
                                        old.meet(f)
                                    } else {
                                        f.clone()
                                    };
                                    if !chosen.is_empty() {
                                        let mut copy = bound.clone();
                                        copy[*k] = Some(chosen);
                                        next.push((*end, copy))
                                    }
                                }
                            }
                        }
                    }
                    pending = next;
                    if pending.is_empty() {
                        break;
                    }
                }
                for (end, bound) in pending {
                    if last && end != total {
                        continue;
                    }
                    let Some(sub) = g.pack(rule, bound) else {
                        continue;
                    };
                    let branch = Branch { row, sub };
                    match grouped.iter_mut().find(|(i, _)| *i == end) {
                        Some((_, v)) => v.push(branch),
                        None => grouped.push((end, vec![branch])),
                    }
                }
            }
            results.extend(
                grouped
                    .into_iter()
                    .map(|(end, v)| (end, Forest::new(id, tab.n, v))),
            );
        }
        let ans = Rc::new(results);
        self.cache.insert(key, ans.clone());
        ans
    }
    pub(crate) fn full(mut self, id: usize) -> Forest {
        self.parse(id, 0, 0, true)
            .iter()
            .find(|(i, _)| *i + 1 == self.byte.len())
            .map(|(_, f)| f.clone())
            .unwrap_or_else(|| Forest::new(id, self.g.snapshot.tables[id].n, vec![]))
    }
}
