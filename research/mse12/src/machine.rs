//! One transition consumes the last task. No host recursion, saved closures,
//! or replay from the original query. A C7 invocation is atomic here.
use super::*;
use store::*;

const EXTERNAL: &str = "external";
pub(super) fn entry(op: &Op) -> &str {
    match op {
        Op::Facts => "scan",
        Op::Solve => "solve",
        Op::Rules(_) => "start",
    }
}
impl Session<'_> {
    pub(super) fn enter(&mut self, id: &str, row: Row) -> R<()> {
        self.charge()?;
        let p = self.program;
        let scope = match p.inputs.get(id) {
            Some(cols) => arguments(&row, cols)?,
            None => row,
        };
        self.store.push(id, entry(&p.plans[id].op), None, scope)
    }

    // Both normal exhaustion and local cancellation follow the end edge.
    fn unwind(&mut self, child: usize) -> R<()> {
        let link = self.store.link(child)?;
        let reader = link[1].parse::<usize>().map_err(bad)?;
        let end = link[3].clone();
        self.store.trim(reader + 1);
        self.store.jump(reader, &end);
        Ok(())
    }

    fn publish(&mut self, owner: usize, id: &str, mut row: Row) -> R<()> {
        if id != EXTERNAL && !(owner == 0 && self.external.is_some()) {
            tick(&mut self.stats.visits, id)
        }
        if owner == 0 {
            self.store
                .results
                .write(project(&row, &self.store.results.keys)?)?;
            return Ok(());
        }
        let link = self.store.link(owner)?;
        let reader = link[1].parse::<usize>().map_err(bad)?;
        if id != EXTERNAL {
            if let Some(schema) = &self.program.plans[id].projection {
                let mut visible = self.store.env(reader);
                for (_, k) in schema {
                    if !bind(&mut visible, k, get(&row, k)?) {
                        return Ok(());
                    }
                }
                row = visible;
            }
        }
        let parent = &self.store.tasks.rows[reader];
        let next = parent[AT].parse::<usize>().map_err(bad)? + 1;
        let call = parent[OWNER].parse::<usize>().map_err(bad)?;
        let name = parent[QUERY].clone();
        let pc = link[2].clone();
        self.store.push(&name, &pc, Some((call, next, owner)), row)
    }

    pub(super) fn step(&mut self) -> R<()> {
        let p = self.program;
        let task = self
            .store
            .tasks
            .find(&[])
            .ok_or_else(|| bad("empty work stack"))?;
        let i = self.store.tasks.rows.len() - 1;
        let owner = task[OWNER].parse::<usize>().map_err(bad)?;
        let at = task[AT].parse::<usize>().map_err(bad)?;
        let pc = task[PC].as_str();
        match pc {
            "done" if i == 0 || owner != i => {
                self.store.trim(i);
                return Ok(());
            }
            "done" => return self.unwind(i),
            "cut" if owner != i => {
                let child = task[SOURCE].parse().map_err(bad)?;
                tick(&mut self.stats.stops, &task[QUERY]);
                return self.unwind(child);
            }
            "cut" | "fail" => return Err(bad("transition failed")),
            _ => {}
        }
        if task[QUERY] == EXTERNAL {
            return self.scan(
                i,
                at,
                EXTERNAL,
                self.external.ok_or_else(|| bad("no external input"))?,
            );
        }
        let (id, plan) = p
            .plans
            .get_key_value(&task[QUERY])
            .ok_or_else(|| bad("unknown query"))?;
        let m = match &plan.op {
            Op::Facts => return self.scan(i, at, id, &p.bundle.catalog.get(id)?.data),
            Op::Solve => {
                let args = self.given(id, |k| self.store.lookup(i, k))?;
                let solved = self.solve(id, args)?;
                self.store.jump(i, "done");
                if let Some(values) = solved {
                    let mut r = self.store.env(i);
                    for (k, v) in values {
                        if !bind(&mut r, &k, &v.to_string()) {
                            return Ok(());
                        }
                    }
                    self.publish(i, id, r)?;
                }
                return Ok(());
            }
            Op::Rules(m) => m,
        };
        let Edge(action, yes, no) = m.edge(pc)?;
        self.charge()?;
        match action {
            Effect::Read => {
                let source = m.sources.get(at).ok_or_else(|| bad("no input at cursor"))?;
                let args = self.store.env(i);
                if owner == 0 && self.external.is_some() {
                    self.store.push(EXTERNAL, "scan", None, args)?
                } else {
                    self.enter(source, args)?
                }
                self.store.returns.insert_fresh(vec![
                    (i + 1).to_string(),
                    i.to_string(),
                    yes.into(),
                    no.into(),
                ])?;
            }
            Effect::Emit => {
                self.store.jump(i, yes);
                let row = if let Some(key) = &m.output {
                    let mut r = self.store.env(owner);
                    let v = self
                        .store
                        .value(owner, "current")
                        .ok_or_else(|| bad("unbound result"))?;
                    if !bind(&mut r, key, v) {
                        return Ok(());
                    }
                    r
                } else {
                    let mut row = self.store.env(i);
                    if let Some(state) = &m.state {
                        for key in state.seed.keys() {
                            let value = self
                                .store
                                .value(owner, key)
                                .ok_or_else(|| bad("uninitialized scan"))?;
                            if !bind(&mut row, key, value) {
                                return Ok(());
                            }
                        }
                    }
                    row
                };
                self.publish(owner, id, row)?;
            }
            op => {
                let pass = self.test(m, op, i, owner, at)?;
                self.store.jump(i, if pass { yes } else { no });
            }
        }
        Ok(())
    }

    fn scan(&mut self, i: usize, at: usize, id: &str, t: &Table) -> R<()> {
        let offset = match self.program.views.get(id) {
            Some(view) => view.index(t, at, |k| self.store.lookup(i, k)),
            None => (at < t.rows.len()).then_some(at),
        };
        let Some(offset) = offset else {
            self.store.jump(i, "done");
            return Ok(());
        };
        self.charge()?;
        let values = &t.rows[offset];
        self.store.tasks.data.rows[i][AT] = (at + 1).to_string();
        let mut r = self.store.env(i);
        if t.keys
            .iter()
            .zip(values)
            .all(|((_, k), v)| bind(&mut r, k, v))
        {
            self.publish(i, id, r)?
        }
        Ok(())
    }

    fn test(&mut self, m: &Machine, op: &Effect, i: usize, owner: usize, at: usize) -> R<bool> {
        let value = |k: &str| {
            self.store
                .value(owner, k)
                .ok_or_else(|| bad(format!("missing register {k}")))
        };
        let next = match op {
            Effect::Read | Effect::Emit => unreachable!(),
            Effect::Advance => {
                let state = m.state.as_ref().ok_or_else(|| bad("missing scan state"))?;
                let old = state.seed.keys().next().ok_or_else(|| bad("empty state"))?;
                let next = if self.store.value(owner, old).is_none() {
                    state.seed.clone()
                } else {
                    let args = self.given(&state.law, |k| {
                        self.store
                            .value(owner, k)
                            .or_else(|| self.store.lookup(i, k))
                    })?;
                    let Some(solved) = self.solve(&state.law, args)? else {
                        return Ok(false);
                    };
                    state
                        .carry
                        .iter()
                        .map(|(key, from)| {
                            let v = solved
                                .get(from)
                                .ok_or_else(|| bad(format!("missing next field {from}")))?;
                            Ok((key.clone(), v.to_string()))
                        })
                        .collect::<R<Row>>()?
                };
                for v in next.values() {
                    positive(v)?;
                }
                for (k, v) in next {
                    self.store.set(owner, &k, v)?;
                }
                return Ok(true);
            }
            Effect::Remaining => return Ok(at < m.sources.len()),
            Effect::Bound => return Ok(self.store.value(owner, "current").is_some()),
            Effect::Test(v) => return Ok(*v),
            Effect::Last => return Ok(value("current")? == value("last")?),
            Effect::Bounds(spec) => {
                let (start, end, stride) = spec.as_ref();
                let row = self.store.env(i);
                let first = render(start, &row)?;
                let stop = render(end, &row)?;
                let (x, y) = (integer(&first)?, integer(&stop)?);
                if (*stride == 1 && x > y) || (*stride == -1 && x < y) {
                    return Ok(false);
                }
                positive(&first)?;
                positive(&stop)?;
                self.store.set(owner, "last", stop)?;
                self.store.set(owner, "stride", stride.to_string())?;
                first
            }
            Effect::Step(law) => {
                let old = positive(value("current")?)?;
                let end = positive(value("last")?)?;
                let stride = integer(value("stride")?)?;
                let mut args = Numbers::new();
                if self.program.roles[law].contains("x") {
                    args.insert("x".into(), old);
                }
                let n = self
                    .solve(law, args)?
                    .and_then(|v| v.get("y").copied())
                    .ok_or_else(|| bad("incomplete interval: step failed"))?;
                if old == end || Some(n) != old.checked_add(stride) {
                    return Err(bad("incomplete interval: gap or wrong direction"));
                }
                n.to_string()
            }
            Effect::Compute(rule) => {
                let mut args = Row::new();
                if let Some(v) = self.store.value(owner, "current") {
                    args.insert("state".into(), v.into());
                }
                if let (Some((_, item)), true) = (&m.item, at > 0) {
                    args.insert(
                        "item".into(),
                        self.store
                            .lookup(i, item)
                            .ok_or_else(|| bad(format!("missing binding {item}")))?
                            .into(),
                    );
                }
                match rule.as_ref() {
                    Action::Empty => return Ok(false),
                    Action::Template(t) => render(t, &args)?,
                    Action::Law(id) => {
                        let given = self.given(id, |k| args.get(k).map(String::as_str))?;
                        let Some(v) = self.solve(id, given)? else {
                            return Ok(false);
                        };
                        v.get("next")
                            .ok_or_else(|| bad("no next state"))?
                            .to_string()
                    }
                }
            }
        };
        self.store.set(owner, "current", next)?;
        Ok(true)
    }
}
