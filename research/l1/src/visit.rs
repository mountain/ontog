use super::*;

pub(super) fn matches(row: &Row, f: &Filter) -> bool {
    f.iter().all(|(i, v)| row[*i] == *v)
}
pub(super) fn range_row(x: i64, tail: &Row) -> Row {
    let mut row = Vec::with_capacity(tail.len() + 1);
    row.push(x.to_string());
    row.extend_from_slice(tail);
    row
}
impl Sets {
    fn tick(&self, position: bool, guard: bool) -> Result<()> {
        let mut w = self.stats.get();
        w.visits += 1;
        w.positions += position as usize;
        w.guards += guard as usize;
        self.stats.set(w);
        if w.visits > self.budget {
            return Err(bad("work budget exceeded"));
        }
        Ok(())
    }
    pub(super) fn any(&self, id: usize, f: &Filter) -> Result<bool> {
        // false means the first witness stopped the producer.
        Ok(!self.stream(id, f, &mut |_| Ok(false))?)
    }
    pub(super) fn stream(&self, id: usize, f: &Filter, emit: &mut Emit<'_>) -> Result<bool> {
        self.read(id, f, &BTreeMap::new(), emit)
    }

    /// Run a plan over borrowed input tables for this call only. No mutation
    /// of the deployment, no use of its cached occurrence counts.
    pub fn evaluate(&self, name: &str, inputs: &[(&str, &Table)]) -> Result<Table> {
        let mut rows = vec![];
        let keys = self.visit_with(name, inputs, |r| {
            rows.push(r.clone());
            Ok(true)
        })?;
        Ok(Table { keys, rows })
    }

    /// Like evaluate, but a consumer may stop at the first counterexample.
    pub fn visit_with(
        &self,
        name: &str,
        inputs: &[(&str, &Table)],
        mut emit: impl FnMut(&Vec<String>) -> Result<bool>,
    ) -> Result<Vec<(String, String)>> {
        let id = self.start(name)?;
        let mut tables = BTreeMap::new();
        for &(input, t) in inputs {
            let n = &self.nodes[*self.ids.get(input).ok_or_else(|| bad("unknown input"))?];
            let Op::Facts(path) = &n.op else {
                return Err(bad("can only supply base relations"));
            };
            if self
                .nodes
                .iter()
                .any(|node| matches!(&node.op,Op::Range(_,_,_,p) if p==path))
            {
                return Err(bad("range descriptors are static"));
            }
            if t.keys != n.keys
                || t.rows.iter().any(|row| row.len() != t.keys.len())
                || tables.insert(path.as_str(), t).is_some()
            {
                return Err(bad(format!("bad or duplicate input {input}")));
            }
        }
        self.read(id, &vec![], &tables, &mut emit)?;
        Ok(self.nodes[id].keys.clone())
    }
    /// Pushing an equality through stable distinct is sound because all
    /// occurrences of an identical projected tuple pass or fail together.
    fn read(
        &self,
        id: usize,
        f: &Filter,
        tables: &BTreeMap<&str, &Table>,
        emit: &mut Emit<'_>,
    ) -> Result<bool> {
        self.tick(false, false)?;
        let node = &self.nodes[id];
        if node.distinct {
            let mut seen = BTreeSet::new();
            self.produce(&node.op, f, tables, &mut |row| {
                if seen.insert(row.clone()) {
                    emit(row)
                } else {
                    Ok(true)
                }
            })
        } else {
            self.produce(&node.op, f, tables, emit)
        }
    }
    fn produce(
        &self,
        op: &Op,
        f: &Filter,
        tables: &BTreeMap<&str, &Table>,
        emit: &mut Emit<'_>,
    ) -> Result<bool> {
        match op {
            Op::Facts(path) => {
                let data = match tables.get(path.as_str()) {
                    Some(t) => *t,
                    None => &self.bundle.catalog.get(path)?.data,
                };
                for row in &data.rows {
                    self.tick(true, false)?;
                    if matches(row, f) && !emit(row)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Op::Range(lo, hi, tail, _) => {
                if f.iter().any(|(i, v)| *i != 0 && tail[i - 1] != *v) {
                    return Ok(true);
                }
                let mut range = *lo..=*hi;
                if let Some((_, value)) = f.iter().find(|(i, _)| *i == 0) {
                    let Ok(x) = value.parse::<i64>() else {
                        return Ok(true);
                    };
                    if x.to_string() != *value || !range.contains(&x) {
                        return Ok(true);
                    }
                    range = x..=x;
                }
                for x in range {
                    self.tick(true, false)?;
                    if !emit(&range_row(x, tail))? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Op::Project(src, cols) => {
                let bound = f.iter().map(|(i, v)| (cols[*i], v.clone())).collect();
                self.read(*src, &bound, tables, &mut |a| {
                    emit(&cols.iter().map(|&i| a[i].clone()).collect())
                })
            }
            Op::Guard(src, path) => self.read(*src, f, tables, &mut |a| {
                self.tick(false, true)?;
                let n = self.nodes[*src]
                    .keys
                    .iter()
                    .zip(a)
                    .map(|((_, k), v)| {
                        let x = v.parse::<i64>().map_err(bad)?;
                        if x.to_string() != *v || x <= 0 {
                            return Err(bad("C7 requires canonical positive inputs"));
                        }
                        Ok((k.clone(), x))
                    })
                    .collect::<Result<Numbers>>()?;
                let check = self.bundle.run(path, &n, &mut self.law_rng.borrow_mut())?;
                if !check.draws.is_empty() {
                    return Err(bad("non-deterministic guard"));
                }
                if check.output.solution()?.is_some() {
                    emit(a)
                } else {
                    Ok(true)
                }
            }),
            Op::Match {
                left,
                right,
                shared,
                extra,
                mode,
            } => {
                let width = self.nodes[*left].keys.len();
                let left_filter = f.iter().filter(|(i, _)| *i < width).cloned().collect();
                self.read(*left, &left_filter, tables, &mut |a| {
                    let mut right_filter: Filter =
                        shared.iter().map(|&(i, j)| (j, a[i].clone())).collect();
                    right_filter.extend(
                        f.iter()
                            .filter(|(i, _)| *i >= width)
                            .map(|(i, v)| (extra[i - width], v.clone())),
                    );
                    match mode {
                        Mode::Join => self.read(*right, &right_filter, tables, &mut |b| {
                            let mut row = a.clone();
                            row.extend(extra.iter().map(|&j| b[j].clone()));
                            emit(&row)
                        }),
                        Mode::Absent | Mode::Exists => {
                            if !self.read(*right, &right_filter, tables, &mut |_| Ok(false))?
                                == matches!(mode, Mode::Exists)
                            {
                                emit(a)
                            } else {
                                Ok(true)
                            }
                        }
                    }
                })
            }
        }
    }
}
