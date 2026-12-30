//! These five WD1 tables are the live data, not an event log or a rendering
//! of a second stack. Task position is the dense primary key. Only the last
//! task runs. Reclaim an entire suffix on local cut.
use super::*;
pub(super) const ID: usize = 0;
pub(super) const OWNER: usize = 1;
pub(super) const QUERY: usize = 2;
pub(super) const PC: usize = 3;
pub(super) const AT: usize = 4;
pub(super) const SOURCE: usize = 5;
#[derive(Clone)]
pub(super) struct Store {
    pub tasks: Collection,
    pub bindings: Collection,
    pub registers: Collection,
    pub returns: Collection,
    pub results: Collection,
}
pub(super) fn table(s: &str) -> R<Table> {
    Table::parse("state.relation", s)
}
impl Store {
    // Only the role contract and the scheduler discipline belong to Rust.
    // Types and table headers are supplied by the deployment.
    pub fn load(b: &Bundle, views: &BTreeMap<String, View>) -> R<(Self, Bound)> {
        let definition = |name: &str, roles: &[&str], keys: &[usize]| -> R<Collection> {
            let id = b.catalog.resolve("primitives", name)?;
            let t = &b.catalog.get(id)?.data;
            let view = views
                .get(id)
                .ok_or_else(|| bad(format!("missing structure for {name}")))?;
            use operations::{Effect::Append, Selector::*};
            let shape = &view.shape;
            let valid = match shape.find.by {
                Last => {
                    name == "tasks"
                        && shape.scan.by == Last
                        && shape.remove.by == Last
                        && shape.write.hit == Append
                        && shape.write.miss == Append
                }
                First => name == "results" && shape.scan.by == First,
                Key => shape.keys == keys,
                _ => false,
            };
            if !valid
                || !t.rows.is_empty()
                || !t
                    .keys
                    .iter()
                    .map(|(_, r)| r.as_str())
                    .eq(roles.iter().copied())
            {
                return Err(bad(format!("invalid primitive {name}")));
            }
            Ok(view.instance(t))
        };
        let output = definition("results", &["columns"], &[])?;
        let columns = expr(encode(&output)?.trim_end())?;
        let store = Self {
            results: output,
            tasks: definition(
                "tasks",
                &["id", "owner", "query", "pc", "cursor", "source"],
                &[],
            )?,
            bindings: definition("bindings", &["id", "role", "value"], &[0, 1])?,
            registers: definition("registers", &["owner", "role", "value"], &[0, 1])?,
            returns: definition("returns", &["child", "reader", "each", "end"], &[0])?,
        };
        Ok((store, columns))
    }
    pub fn push(
        &mut self,
        name: &str,
        pc: &str,
        branch: Option<(usize, usize, usize)>,
        row: Row,
    ) -> R<()> {
        let id = self.tasks.rows.len().to_string();
        let (owner, at, src) = match branch {
            Some((o, i, c)) => (o.to_string(), i.to_string(), c.to_string()),
            None => (id.clone(), "0".into(), "call".into()),
        };
        for (k, v) in row {
            self.bindings.insert_fresh(vec![id.clone(), k, v])?;
        }
        self.tasks
            .write(vec![id, owner, name.into(), pc.into(), at, src])?;
        Ok(())
    }
    pub fn env(&self, i: usize) -> Row {
        self.bindings
            .scope(&self.tasks.rows[i][ID])
            .map(|r| (r[1].clone(), r[2].clone()))
            .collect()
    }
    pub fn lookup(&self, i: usize, k: &str) -> Option<&str> {
        self.bindings
            .find(&[&self.tasks.rows[i][ID], k])
            .map(|r| r[2].as_str())
    }
    pub fn value(&self, owner: usize, k: &str) -> Option<&str> {
        self.registers
            .find(&[&self.tasks.rows[owner][ID], k])
            .map(|r| r[2].as_str())
    }
    pub fn set(&mut self, owner: usize, k: &str, v: String) -> R<()> {
        if !self
            .registers
            .write(vec![self.tasks.rows[owner][ID].clone(), k.into(), v])?
        {
            return Err(bad("register update suppressed"));
        }
        Ok(())
    }
    pub fn jump(&mut self, i: usize, pc: &str) {
        let v = &mut self.tasks.data.rows[i][PC];
        v.clear();
        v.push_str(pc)
    }
    pub fn link(&self, child: usize) -> R<&[String]> {
        self.returns
            .find(&[&self.tasks.rows[child][ID]])
            .ok_or_else(|| bad("missing return"))
    }
    pub fn trim(&mut self, len: usize) {
        while self.tasks.rows.len() > len {
            let task = self.tasks.remove(&[]).unwrap();
            let id = &task[ID];
            self.bindings.forget(id);
            if id == &task[OWNER] {
                self.registers.forget(id);
                self.returns.remove(&[id]);
            }
        }
    }
}
