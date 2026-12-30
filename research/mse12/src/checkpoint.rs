//! A checkpoint is a set of ordinary WD1 relations. The files are trusted
//! research data. Validate their structure and plan references before use.
//! Nothing here invokes the scheduler or recomputes a prefix.
use super::*;
use std::fs;
use store::*;

const CONTROL:&str="{profile:format}｜{relation:root}｜{integer:steps}｜{integer:work}｜{integer:budget}｜{bool:complete}";
const COUNTS: &str = "{name:counter}｜{relation:query}｜{integer:value}";
const TABLES: [&str; 5] = ["tasks", "bindings", "registers", "returns", "results"];

fn number(v: &str) -> R<usize> {
    let x = v.parse::<usize>().map_err(bad)?;
    if x.to_string() != v {
        return Err(bad("noncanonical index"));
    }
    Ok(x)
}
fn check(ok: bool, msg: &str) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(bad(msg))
    }
}
// Bind to the loaded program. A later edit on disk must not relabel an old session.
// Bundle::load already validates all entries of a present WD1 lock.
pub(super) fn pins(root: &Path) -> R<Table> {
    let mut t = table("{namespace:space}｜{digest:source}")?;
    let path = root.join("libraries.schemeta");
    if path.try_exists()? {
        let lock = Table::parse("libraries.schemeta", &fs::read_to_string(path)?)?;
        t.rows = lock
            .column("space")?
            .into_iter()
            .zip(lock.column("digest")?)
            .map(|(k, v)| vec![k.into(), v.into()])
            .collect();
        t.rows.sort();
    } else {
        t.rows = ontog_wd1::inspect_digests(root)?
            .into_iter()
            .map(|(k, v)| vec![k, v])
            .collect();
    }
    Ok(t)
}
impl Program {
    // Take the file kind from the mounted prototype. The three transport
    // records are ordinary relations and stay outside the primitive package.
    fn state_file(&self, name: &str) -> R<String> {
        if TABLES.contains(&name) {
            let id = self.bundle.catalog.resolve("primitives", name)?;
            Ok(format!("{name}.{}", self.bundle.catalog.get(id)?.kind))
        } else {
            Ok(format!("{name}.relation"))
        }
    }
}
impl Session<'_> {
    /// Borrow the very table used by step(), with no tracing or conversion.
    pub fn relation(&self, name: &str) -> R<&Table> {
        match name {
            "tasks" => Ok(&self.store.tasks),
            "bindings" => Ok(&self.store.bindings),
            "registers" => Ok(&self.store.registers),
            "returns" => Ok(&self.store.returns),
            "results" => Ok(&self.store.results),
            _ => Err(bad("unknown live relation")),
        }
    }
    pub fn save(&self, dir: impl AsRef<Path>) -> R<()> {
        check(
            self.external.is_none(),
            "external input cannot be checkpointed",
        )?;
        check(
            !self
                .store
                .tasks
                .rows
                .last()
                .is_some_and(|t| t[PC] == "fail"),
            "cannot save failed task",
        )?;
        let mut ctrl = table(CONTROL)?;
        ctrl.rows.push(vec![
            "wd1-execution-2".into(),
            self.root.clone(),
            self.steps.to_string(),
            self.stats.work.to_string(),
            self.budget.to_string(),
            self.store.tasks.rows.is_empty().to_string(),
        ]);
        let mut counts = table(COUNTS)?;
        for (key, values) in [
            ("visits", &self.stats.visits),
            ("laws", &self.stats.laws),
            ("stops", &self.stats.stops),
        ] {
            for (id, n) in values {
                counts
                    .rows
                    .push(vec![key.into(), id.clone(), n.to_string()])
            }
        }
        let dir = dir.as_ref();

        fs::create_dir(dir)?;
        let write =
            |name: &str, t: &Table| fs::write(dir.join(self.program.state_file(name)?), encode(t)?);
        for name in TABLES {
            write(name, self.relation(name)?)?;
        }
        write("sources", &self.program.pins)?;
        write("counts", &counts)?;
        // Write the completion record last. Reject any incomplete export.
        write("control", &ctrl)
    }
}
impl Program {
    pub fn restore(&self, dir: impl AsRef<Path>) -> R<Session<'_>> {
        let read = |name: &str, expected: &Table| -> R<Table> {
            let file = self.state_file(name)?;
            let t = Table::parse(&file, &fs::read_to_string(dir.as_ref().join(&file))?)?;
            check(t.keys == expected.keys, "state header mismatch")?;
            Ok(t)
        };
        let ctrl = read("control", &table(CONTROL)?)?;
        let field = |key| ctrl.one(&[], key);
        check(
            field("format")? == "wd1-execution-2",
            "unsupported checkpoint",
        )?;

        check(
            read("sources", &self.pins)? == self.pins,
            "different deployment",
        )?;
        let root = field("root")?;
        let cols = self
            .plans
            .get(root)
            .and_then(|p| p.projection.as_ref())
            .ok_or_else(|| bad("unknown root"))?;
        let mut s = Session::new(self, root, cols, None);
        s.steps = number(field("steps")?)?;
        s.stats.work = number(field("work")?)?;
        s.budget = number(field("budget")?)?.min(self.budget);
        check(
            s.stats.work <= s.budget && s.steps <= s.stats.work.saturating_mul(5),
            "invalid work budget",
        )?;
        s.store.tasks.data = read("tasks", &self.empty.tasks)?;
        s.store.bindings.data = read("bindings", &self.empty.bindings)?;
        s.store.registers.data = read("registers", &self.empty.registers)?;
        s.store.returns.data = read("returns", &self.empty.returns)?;
        s.store.results.data = read("results", &s.store.results)?;
        check(
            field("complete")? == s.store.tasks.rows.is_empty().to_string(),
            "incomplete checkpoint",
        )?;
        for r in read("counts", &table(COUNTS)?)?.rows {
            let map = match r[0].as_str() {
                "laws" => &mut s.stats.laws,
                "visits" => &mut s.stats.visits,
                "stops" => &mut s.stats.stops,
                _ => return Err(bad("unknown counter")),
            };
            let n = number(&r[2])?;
            check(
                n <= s.stats.work && map.insert(r[1].clone(), n).is_none(),
                "invalid counter",
            )?;
        }
        s.store.validate_links(self, root)?;
        Ok(s)
    }
}

impl Store {
    fn validate_links(&self, p: &Program, root: &str) -> R<()> {
        let tasks = &self.tasks.rows;
        let mut links = self.returns.rows.iter();
        for (i, r) in tasks.iter().enumerate() {
            let (owner, at) = (number(&r[OWNER])?, number(&r[AT])?);
            check(
                number(&r[ID])? == i
                    && owner <= i
                    && tasks[owner][QUERY] == r[QUERY]
                    && tasks[owner][SOURCE] == "call",
                "broken task key",
            )?;
            let op = &p
                .plans
                .get(&r[QUERY])
                .ok_or_else(|| bad("unknown query"))?
                .op;
            let pc = r[PC].as_str();
            match op {
                Op::Rules(m) => {
                    check(at <= m.sources.len(), "cursor out of range")?;
                    if !matches!(pc, "done" | "cut" | "fail") {
                        m.edge(pc)?;
                    }
                }
                Op::Solve => check(
                    at == 0 && matches!(pc, "solve" | "done"),
                    "bad solver cursor",
                )?,
                Op::Facts => check(
                    at <= p
                        .views
                        .get(&r[QUERY])
                        .map_or(p.bundle.catalog.get(&r[QUERY])?.data.rows.len(), |v| {
                            v.len(&p.bundle.catalog.files[&r[QUERY]].data)
                        })
                        && matches!(pc, "scan" | "done"),
                    "bad fact cursor",
                )?,
            }
            if i == owner {
                check(r[SOURCE] == "call", "bad call")?;
                if i == 0 {
                    check(r[QUERY] == root, "root mismatch")?;
                    continue;
                }
                let link = links.next().ok_or_else(|| bad("missing return"))?;
                check(
                    number(&link[0])? == i && number(&link[1])? == i - 1,
                    "broken return",
                )?;
                let reader = &tasks[i - 1];
                let Op::Rules(m) = &p.plans[&reader[QUERY]].op else {
                    return Err(bad("not a reader"));
                };
                let Edge(Effect::Read, y, n) = m.edge(&reader[PC])? else {
                    return Err(bad("reader not suspended"));
                };
                check(
                    m.sources.get(number(&reader[AT])?) == Some(&r[QUERY])
                        && *y == link[2]
                        && *n == link[3],
                    "return disagrees with read",
                )?;
            } else {
                let child = number(&r[SOURCE])?;
                check(
                    child > 0
                        && child < i
                        && tasks[child][SOURCE] == "call"
                        && tasks[child - 1][OWNER] == r[OWNER]
                        && number(&tasks[child - 1][AT])?.checked_add(1) == Some(at),
                    "orphan row",
                )?;
            }
        }
        check(links.next().is_none(), "extra return")?;
        for t in [&self.bindings, &self.registers] {
            let mut seen = BTreeSet::new();
            let mut last = 0;
            for r in &t.rows {
                let i = number(&r[0])?;
                check(
                    i < tasks.len() && seen.insert((i, &r[1])),
                    "invalid or duplicate state key",
                )?;
                if std::ptr::eq(t, &self.bindings) {
                    check(i >= last, "unordered bindings")?;
                    last = i
                } else {
                    let state = match &p.plans[&tasks[i][QUERY]].op {
                        Op::Rules(m) => m.state.as_ref(),
                        _ => return Err(bad("register outside machine")),
                    };
                    let valid = if let Some(state) = state {
                        state.seed.contains_key(&r[1]) && positive(&r[2]).is_ok()
                    } else {
                        matches!(r[1].as_str(), "current" | "last" | "stride")
                    };
                    check(tasks[i][SOURCE] == "call" && valid, "bad register")?;
                }
            }
        }
        for t in tasks.iter().filter(|t| t[SOURCE] == "call") {
            if let Op::Rules(m) = &p.plans[&t[QUERY]].op {
                if let Some(state) = &m.state {
                    let live = self.registers.scope(&t[ID]).count();
                    check(live == 0 || live == state.seed.len(), "partial scan state")?;
                }
            }
        }
        Ok(())
    }
}
