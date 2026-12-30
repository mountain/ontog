//! Link a selector and two outcomes from ordinary WD1 rows. Nothing in this
//! module dispatches on a container kind, user query, or operation name.
use self::Effect::*;
use super::*;
use std::sync::Arc;
use Selector::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Selector {
    First,
    Last,
    Key,
    Whole,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Effect {
    Yield,
    Empty,
    Append,
    Replace,
    Keep,
    Remove,
    Reject,
}

#[derive(Clone, Copy)]
pub(super) struct Rule {
    pub by: Selector,
    pub hit: Effect,
    pub miss: Effect,
}
impl Rule {
    pub fn decide(self, found: bool) -> Effect {
        if found {
            self.hit
        } else {
            self.miss
        }
    }
    pub fn at(self, len: usize, n: usize) -> Option<usize> {
        if n >= len {
            return None;
        }
        Some(if self.by == Last { len - 1 - n } else { n })
    }
    fn parse(t: &Table, name: &str) -> R<Self> {
        let col = |k| t.one(&[("name", name)], k);
        let by = match col("select")? {
            "first" => First,
            "last" => Last,
            "key" => Key,
            "row" => Whole,
            s => return Err(bad(format!("unknown selector {s}"))),
        };
        let effect = |v: &str| {
            Ok(match v {
                "yield" => Yield,
                "none" => Empty,
                "append" => Append,
                "replace" => Replace,
                "keep" => Keep,
                "remove" => Remove,
                "reject" => Reject,
                _ => return Err(bad(format!("unknown effect {v}"))),
            })
        };
        let rule = Self {
            by,
            hit: effect(col("hit")?)?,
            miss: effect(col("miss")?)?,
        };
        if !matches!(
            (rule.hit, rule.miss),
            (Yield | Remove, Empty) | (Append | Keep | Replace | Reject, Append | Reject)
        ) {
            return Err(bad("invalid operation outcomes"));
        }
        Ok(rule)
    }
}

pub(super) struct Rules<'a>(Vec<(&'a str, Rule)>);
impl<'a> Rules<'a> {
    pub fn link(b: &'a Bundle, space: &str) -> R<Self> {
        let id = b.catalog.resolve(space, "operations")?;
        require_facts(b, id)?;
        let file = b.catalog.get(id)?;
        if file.kind != "relation" {
            return Err(bad("expected operations relation"));
        }
        let t = &file.data;
        // WD1 one() enforces a single definition per name, even for unused rules.
        let mut defs = vec![];
        for n in t.column("name")? {
            defs.push((n, Rule::parse(t, n)?));
        }
        Ok(Self(defs))
    }
    pub fn bind(&self, t: &Table, cols: &Columns, mut keys: Vec<usize>) -> R<Arc<Shape>> {
        let get = |k| {
            let name = field(t, k)?;
            self.0
                .iter()
                .find_map(|&(n, r)| (n == name).then_some(r))
                .ok_or_else(|| bad(format!("unknown operation {name}")))
        };
        let (load, scan, find, write, remove) = (
            get("load")?,
            get("scan")?,
            get("find")?,
            get("write")?,
            get("remove")?,
        );
        if load.by == Key && keys.is_empty() {
            keys.extend(cols.iter().position(|(_, role)| role == "key"))
        }
        let consistent =
            |by| by == load.by || (matches!(by, First | Last) && matches!(load.by, First | Last));
        if (load.by == Key) == keys.is_empty()
            || scan.hit != Yield
            || !matches!(scan.by, First | Last)
            || find.hit != Yield
            || remove.hit != Remove
            || load.miss != Append
            || matches!(write.hit, Yield | Remove)
            || ![find.by, write.by, remove.by].into_iter().all(consistent)
            || (load.by == Key && !matches!(load.hit, Reject | Keep))
            || (load.by == Key && write.hit == Append)
            || load.hit == Replace
        {
            return Err(bad("incompatible structure or key declaration"));
        }
        // Whole-row identity is just the tuple of all roles. Endpoints use
        // the empty tuple. Every path below uses the same projection.
        if load.by == Whole {
            keys.extend(0..cols.len());
        }
        Ok(Arc::new(Shape {
            load,
            scan,
            find,
            write,
            remove,
            keys,
        }))
    }
}

pub(super) struct Shape {
    pub load: Rule,
    pub scan: Rule,
    pub find: Rule,
    pub write: Rule,
    pub remove: Rule,
    pub keys: Vec<usize>,
}
impl Shape {
    pub fn identity<'a>(
        &'a self,
        row: &'a [String],
    ) -> impl ExactSizeIterator<Item = &'a str> + Clone {
        self.keys.iter().map(move |&i| row[i].as_str())
    }
    fn in_scope(&self, row: &[String], id: &str) -> bool {
        self.identity(row).next() == Some(id)
    }
}

/// A private, mutable instance with the same linked rules as its source.
#[derive(Clone)]
pub struct Collection {
    pub(super) data: Table,
    pub(super) shape: Arc<Shape>,
}
impl std::ops::Deref for Collection {
    type Target = Table;
    fn deref(&self) -> &Table {
        &self.data
    }
}
impl Collection {
    fn locate<'a>(
        &self,
        rule: Rule,
        key: impl ExactSizeIterator<Item = &'a str> + Clone,
    ) -> Option<usize> {
        if key.len() != self.shape.keys.len() {
            return None;
        }
        match rule.by {
            First | Last => rule.at(self.rows.len(), 0),
            _ => self
                .rows
                .iter()
                .rposition(|r| self.shape.identity(r).eq(key.clone())),
        }
    }
    /// Key tuple, whole row, or an empty slice for an endpoint.
    pub fn find(&self, key: &[&str]) -> Option<&[String]> {
        self.locate(self.shape.find, key.iter().copied())
            .map(|i| self.rows[i].as_slice())
    }
    pub fn remove(&mut self, key: &[&str]) -> Option<Vec<String>> {
        let i = self.locate(self.shape.remove, key.iter().copied())?;
        Some(self.data.rows.remove(i))
    }
    /// Apply the input rule, e.g. insert a fact with duplicate-key checking.
    pub fn insert(&mut self, row: Vec<String>) -> R<bool> {
        self.apply(self.shape.load, row)
    }
    /// Apply the declared write operation. True means a write was performed.
    pub fn write(&mut self, row: Vec<String>) -> R<bool> {
        self.apply(self.shape.write, row)
    }
    fn apply(&mut self, op: Rule, row: Vec<String>) -> R<bool> {
        if row.len() != self.keys.len() {
            return Err(bad("wrong row width"));
        }
        let at = if op.hit == op.miss {
            None
        } else {
            self.locate(op, self.shape.identity(&row))
        };
        self.commit(row, op, at)
    }
    // A new task ID and a unique role in its environment prove a miss.
    // Reuse the load rule while skipping a scan of all the outer bindings.
    pub(super) fn insert_fresh(&mut self, row: Vec<String>) -> R<bool> {
        debug_assert_eq!(row.len(), self.keys.len());
        debug_assert!(self
            .locate(self.shape.load, self.shape.identity(&row))
            .is_none());
        self.commit(row, self.shape.load, None)
    }
    fn commit(&mut self, row: Vec<String>, op: Rule, at: Option<usize>) -> R<bool> {
        match op.decide(at.is_some()) {
            Append => self.data.rows.push(row),
            Replace => self.data.rows[at.unwrap()] = row,
            Keep => return Ok(false),
            _ => return Err(bad("write rejected")),
        }
        Ok(true)
    }
    // Queries and removals over a prefix of the projected key. The linker
    // verifies that these slots use keyed read and delete rules.
    pub(super) fn scope<'a>(
        &'a self,
        id: &'a str,
    ) -> impl DoubleEndedIterator<Item = &'a Vec<String>> {
        self.rows.iter().filter(move |r| self.shape.in_scope(r, id))
    }
    pub(super) fn forget(&mut self, id: &str) {
        let shape = &self.shape;
        debug_assert!(shape.remove.by == Key && shape.remove.hit == Remove);
        self.data.rows.retain(|r| !shape.in_scope(r, id));
    }
}
