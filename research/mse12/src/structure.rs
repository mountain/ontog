//! Immutable indexed sources and mutable collections share a linked rule set.
//! Indexes store physical positions, never copies of facts.
use super::*;
use operations::{Collection, Effect::*, Rules, Selector::*, Shape};
use std::sync::Arc;
pub(super) struct View {
    pub shape: Arc<Shape>,
    order: Option<Vec<usize>>,
    sorted: Vec<usize>,
}
impl View {
    fn compile(t: &Table, shape: Arc<Shape>) -> R<Self> {
        let mut order = None;
        let mut sorted = vec![];
        let op = shape.load;
        if op.hit != Append {
            let mut seen = BTreeMap::new();
            let mut keep = vec![];
            for (i, row) in t.rows.iter().enumerate() {
                let k: Vec<_> = shape.identity(row).collect();
                match op.decide(seen.contains_key(&k)) {
                    Append => {
                        seen.insert(k, i);
                        keep.push(i)
                    }
                    Keep => (),
                    Reject => return Err(bad("duplicate map key or row")),
                    _ => unreachable!(),
                }
            }
            if op.by == Key {
                sorted = seen.into_values().collect()
            }
            if keep.len() != t.rows.len() {
                order = Some(keep)
            }
        }
        Ok(Self {
            shape,
            order,
            sorted,
        })
    }
    pub fn len(&self, t: &Table) -> usize {
        self.order.as_ref().map_or(t.rows.len(), Vec::len)
    }
    pub fn index<'s>(
        &self,
        t: &Table,
        at: usize,
        binding: impl Fn(&str) -> Option<&'s str>,
    ) -> Option<usize> {
        let i = self.shape.scan.at(self.len(t), at)?;
        if self.shape.find.by == Key {
            let keys = &self.shape.keys;
            if let Some(key) = keys
                .iter()
                .map(|&i| binding(&t.keys[i].1))
                .collect::<Option<Vec<_>>>()
            {
                if at != 0 {
                    return None;
                }
                return self
                    .sorted
                    .binary_search_by(|&i| self.shape.identity(&t.rows[i]).cmp(key.iter().copied()))
                    .ok()
                    .map(|j| self.sorted[j]);
            }
        }
        Some(self.order.as_ref().map_or(i, |v| v[i]))
    }
    pub fn instance(&self, t: &Table) -> Collection {
        let data = if let Some(v) = &self.order {
            Table {
                keys: t.keys.clone(),
                rows: v.iter().map(|&i| t.rows[i].clone()).collect(),
            }
        } else {
            t.clone()
        };
        Collection {
            data,
            shape: self.shape.clone(),
        }
    }
}
impl Program {
    /// Open an independent working copy, preserving source storage order.
    pub fn collection(&self, space: &str, name: &str) -> R<Collection> {
        let c = &self.bundle.catalog;
        let id = c.resolve(space, name)?;
        let view = self
            .views
            .get(id)
            .ok_or_else(|| bad("expected a structured source"))?;
        Ok(view.instance(&c.get(id)?.data))
    }
}
pub(super) fn link(b: &Bundle) -> R<BTreeMap<String, View>> {
    let c = &b.catalog;
    let mut keys = BTreeMap::<&str, Vec<usize>>::new();
    for (file, decl) in &c.files {
        if !file.ends_with("/keys.schemeta") {
            continue;
        }
        require_facts(b, file)?;
        for (name, role) in decl
            .data
            .column("name")?
            .into_iter()
            .zip(decl.data.column("key")?)
        {
            let id = c.resolve(&decl.space, name)?;
            let f = c.get(id)?;
            if f.space != decl.space {
                return Err(bad("foreign key declaration"));
            }
            let k = f
                .data
                .keys
                .iter()
                .position(|(_, r)| r == role)
                .ok_or_else(|| bad(format!("{id}: missing key role {role}")))?;
            let fields = keys.entry(id).or_default();
            if fields.contains(&k) {
                return Err(bad(format!("repeated key role {role}")));
            }
            fields.push(k);
        }
    }
    let mut views = BTreeMap::new();
    let mut libraries = BTreeMap::new();
    for (id, f) in &c.files {
        if matches!(
            f.kind.as_str(),
            "relation" | "schemeta" | "vocabulary" | "article" | "law"
        ) {
            continue;
        }
        let Some(policy) = reading(b, id)? else {
            continue;
        };
        let spec = c.get(policy)?;
        if !spec.data.keys.iter().any(|(_, k)| k == "load") {
            continue;
        }
        require_facts(b, id)?;
        require_facts(b, policy)?;
        if spec.kind != "relation" {
            return Err(bad("expected structure relation"));
        }
        let space = &spec.space;
        if !libraries.contains_key(space) {
            libraries.insert(space, Rules::link(b, space)?);
        }
        let shape = libraries[space].bind(
            &spec.data,
            &f.data.keys,
            keys.remove(id.as_str()).unwrap_or_default(),
        )?;
        views.insert(id.clone(), View::compile(&f.data, shape)?);
    }
    if let Some((id, _)) = keys.first_key_value() {
        return Err(bad(format!("{id}: key without structure")));
    }
    Ok(views)
}
