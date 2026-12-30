use super::*;
use visit::range_row;

// Keep small position lists only. Large derived streams remember the count,
// then revisit the required prefix. Failed scans never publish a cache entry.
const SMALL: usize = 64;
pub(super) struct Ranks {
    len: usize,
    small: Vec<Row>,
}
impl Sets {
    pub fn sample(&self, name: &str, rng: &mut PyRandom) -> Result<Option<Row>> {
        let id = self.start(name)?;
        self.draw(id, &vec![], rng)
    }
    fn draw(&self, id: usize, filter: &Filter, rng: &mut PyRandom) -> Result<Option<Row>> {
        let node = &self.nodes[id];
        if !node.distinct && filter.is_empty() {
            match &node.op {
                Op::Facts(path) => {
                    let rows = &self.bundle.catalog.get(path)?.data.rows;
                    return Ok((!rows.is_empty()).then(|| rows[rng.below(rows.len())].clone()));
                }
                Op::Range(lo, hi, tail, _) => {
                    if hi < lo {
                        return Ok(None);
                    }
                    let offset = rng.below((*hi as i128 - *lo as i128 + 1) as usize);
                    return Ok(Some(range_row((*lo as i128 + offset as i128) as i64, tail)));
                }
                Op::Project(src, cols) => {
                    return Ok(self
                        .draw(*src, filter, rng)?
                        .map(|a| cols.iter().map(|&j| a[j].clone()).collect()))
                }
                _ => {}
            }
        }
        let mut temp = Ranks {
            len: 0,
            small: vec![],
        };
        let cacheable = filter.is_empty();
        if cacheable && self.cache.borrow().contains_key(&id) {
            let mut w = self.stats.get();
            w.cache_hits += 1;
            self.stats.set(w);
        } else {
            self.stream(id, filter, &mut |a| {
                temp.len += 1;
                if temp.len <= SMALL {
                    temp.small.push(a.clone());
                } else if temp.len == SMALL + 1 {
                    temp.small = vec![];
                }
                Ok(true)
            })?;
            if cacheable {
                self.cache.borrow_mut().insert(id, temp);
                temp = Ranks {
                    len: 0,
                    small: vec![],
                };
            }
        }
        let cache = self.cache.borrow();
        let ranks = if cacheable { &cache[&id] } else { &temp };
        if ranks.len == 0 {
            return Ok(None);
        }
        if !ranks.small.is_empty() {
            return Ok(Some(ranks.small[rng.below(ranks.len)].clone()));
        }
        // Commit the draw only after the second pass has succeeded.
        let mut trial = rng.clone();
        let mut skip = trial.below(ranks.len);
        let mut picked = None;
        self.stream(id, filter, &mut |r| {
            if skip == 0 {
                picked = Some(r.clone());
                Ok(false)
            } else {
                skip -= 1;
                Ok(true)
            }
        })?;
        if picked.is_none() {
            return Err(bad("inconsistent occurrence count"));
        }
        *rng = trial;
        Ok(picked)
    }

    /// Source proposals retain the original nested choices, including singleton
    /// draws. Check a complete proposal once, without probabilistic tie breaking.
    pub fn propose(&self, name: &str, rng: &mut PyRandom, limit: usize) -> Result<(Row, usize)> {
        self.stats.set(Work::default());
        let plan = self
            .recipes
            .get(name)
            .ok_or_else(|| bad("unknown sampling plan"))?;
        for attempt in 1..=limit {
            let mut env = BTreeMap::new();
            for &id in &plan.draws {
                let keys = &self.nodes[id].keys;
                let filter = keys
                    .iter()
                    .enumerate()
                    .filter_map(|(i, k)| env.get(k).map(|s: &String| (i, s.clone())))
                    .collect();
                let row = self
                    .draw(id, &filter, rng)?
                    .ok_or_else(|| bad("empty proposal source"))?;
                env.extend(keys.iter().cloned().zip(row));
            }
            let row: Row = self.nodes[plan.accept]
                .keys
                .iter()
                .map(|k| env[k].clone())
                .collect();
            let filter = row.iter().cloned().enumerate().collect();
            if self.any(plan.accept, &filter)? {
                return Ok((row, attempt));
            }
        }
        Err(bad("proposal budget exhausted"))
    }
}
