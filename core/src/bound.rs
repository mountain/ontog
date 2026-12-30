//! Public adapter for binding external values. Both grammar and rendering
//! are the same Rule used by the standard corpus compiler.
use super::{invalid, Pair, Role, Rule};
use std::{collections::HashMap, io};
pub struct Bound {
    rule: Rule,
    pub keys: Vec<(String, String)>,
}
impl Bound {
    pub fn new(zh: &str, en: &str) -> io::Result<Self> {
        if zh.contains("{{") || en.contains("{{") {
            return Err(super::invalid("dependent slots require a loaded engine"));
        }
        let mut names = Vec::new();
        let mut ids = HashMap::new();
        for s in [zh, en] {
            for part in s.split('{').skip(1) {
                let tok = part
                    .split_once('}')
                    .ok_or_else(|| invalid("unclosed slot"))?
                    .0;
                let ty = tok.split(':').next().unwrap();
                if ty.is_empty() {
                    return Err(invalid("empty type"));
                }
                if !ids.contains_key(ty) {
                    ids.insert(ty.to_owned(), names.len());
                    names.push(ty.to_string());
                }
            }
        }
        let rule = Rule::compile(&ids, (zh, en))?;
        let keys = rule
            .slots
            .iter()
            .map(|s| {
                (
                    names[s.table].clone(),
                    match &s.role {
                        Role::Named(name) => name.clone(),
                        Role::Anonymous(idx) => idx.to_string(),
                    },
                )
            })
            .collect();
        Ok(Self { rule, keys })
    }
    pub fn expand<E>(
        &self,
        mut resolve: impl FnMut(&str, &str) -> Result<Pair, E>,
    ) -> Result<Pair, E> {
        let v = self
            .keys
            .iter()
            .map(|(t, k)| resolve(t, k))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self.rule.fill(&v))
    }
}
