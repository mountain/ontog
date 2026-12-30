//! Ordered relations. The reader has no media, domain or presentation vocabulary.
use crate::{invalid, lex};
use ontog::{bound::Bound, Engine};
use std::{collections::HashSet, io};

pub type Block = Vec<(usize, String)>;

pub fn split(source: &str) -> io::Result<(String, Vec<Block>)> {
    let mut blocks = lex::blocks(source).into_iter();
    let first = blocks.next().ok_or_else(|| invalid("empty source"))?;
    if first.len() != 1 {
        return Err(invalid(format!(
            "line {}: expected a single header and a blank line",
            first[0].0
        )));
    }
    Ok((first[0].1.clone(), blocks.collect()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub keys: Vec<(String, String)>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    pub fn parse(file: &str, source: &str) -> io::Result<Self> {
        let (head, body) = split(source)?;
        Self::load(file, &head, &body, None)
    }
    // Neither the head's origin nor the identity of this table affects decoding.
    // A closed matcher is optional for patterns with literal sentence text.
    pub fn load(
        file: &str,
        head: &str,
        body: &[Block],
        engine: Option<&Engine>,
    ) -> io::Result<Self> {
        Self::decode(file, head, body, engine, None)
    }
    pub(crate) fn decode(
        file: &str,
        head: &str,
        body: &[Block],
        engine: Option<&Engine>,
        names: Option<&std::collections::HashMap<String, String>>,
    ) -> io::Result<Self> {
        let pattern = Bound::new(head, head)?;
        let keys = &pattern.keys;
        let mut roles = HashSet::new();
        if keys.is_empty()
            || keys
                .iter()
                .any(|(ty, r)| !roles.insert(r) || !head.contains(&format!("{{{ty}:{r}}}")))
        {
            return Err(invalid(format!(
                "{file}: require unambiguous named columns"
            )));
        }
        let simple = keys
            .iter()
            .map(|(ty, r)| format!("{{{ty}:{r}}}"))
            .collect::<Vec<_>>()
            .join("｜")
            == head;
        let mut rows = vec![];
        for block in body {
            let err = |s: &str| invalid(format!("{file}:{}: {s}", block[0].0));
            let row = if simple {
                // Preserve field boundaries even when the content contains ｜ or braces.
                if block.len() != keys.len() {
                    return Err(err("record width differs from header"));
                }
                let values = block.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>();
                let mut cells = values.iter();
                let expanded = pattern.expand::<io::Error>(|_, _| {
                    let v = cells.next().ok_or_else(|| err("missing field"))?;
                    Ok([v.clone(), v.clone()])
                })?;
                if expanded[0] != values.join("｜") {
                    return Err(err("field round trip failed"));
                }
                values
            } else {
                let e = engine.ok_or_else(|| err("this pattern needs a dictionary"))?;
                let name = file
                    .rsplit_once('.')
                    .ok_or_else(|| err("expected instance.kind"))?
                    .0;
                let id = e.id(if names.is_some() { file } else { name })?;
                let text = block
                    .iter()
                    .map(|(_, v)| v.as_str())
                    .collect::<Vec<_>>()
                    .join("｜");
                let forest = e.reverse(id, Some(&text), None)?;
                if forest.count().to_string() != "1" {
                    return Err(err("ambiguous or unknown reference"));
                }
                let trace = forest.first().unwrap();
                if e.render(id, &trace)[0] != text {
                    return Err(err("sentence round trip failed"));
                }
                let b = e.bindings(id, &trace);
                keys.iter()
                    .map(|(k, r)| {
                        let tag = names.and_then(|m| m.get(k)).unwrap_or(k);
                        b.get(&format!("{tag}:{r}"))
                            .map(|p| p[1].clone())
                            .ok_or_else(|| err("missing binding"))
                    })
                    .collect::<io::Result<_>>()?
            };
            rows.push(row);
        }
        Ok(Self {
            keys: pattern.keys,
            rows,
        })
    }
    pub(crate) fn index(&self, role: &str) -> io::Result<usize> {
        self.keys
            .iter()
            .position(|(_, r)| r == role)
            .ok_or_else(|| invalid(format!("unknown role {role}")))
    }
    pub fn select(&self, filters: &[(&str, &str)], out: &str) -> io::Result<Vec<&str>> {
        let col = self.index(out)?;
        let conditions = filters
            .iter()
            .map(|(role, value)| Ok((self.index(role)?, *value)))
            .collect::<io::Result<Vec<_>>>()?;
        Ok(self
            .rows
            .iter()
            .filter(|row| conditions.iter().all(|(k, v)| row[*k] == *v))
            .map(|row| row[col].as_str())
            .collect())
    }
    pub fn column(&self, role: &str) -> io::Result<Vec<&str>> {
        self.select(&[], role)
    }
    pub fn one(&self, filters: &[(&str, &str)], out: &str) -> io::Result<&str> {
        let values = self.select(filters, out)?;
        if values.len() != 1 {
            return Err(invalid(format!(
                "expected one {out}, found {}",
                values.len()
            )));
        }
        Ok(values[0])
    }
    // Ordinary unpivot. The caller specifies the subject and the two new roles.
    // Other columns become rows. Distinct occurrences retain their order.
    pub fn unpivot(&self, key: &str, attr: &str, value: &str) -> io::Result<Self> {
        let k = self.index(key)?;
        if key == attr || key == value || attr == value {
            return Err(invalid("duplicate role"));
        }
        let mut rows = vec![];
        for row in &self.rows {
            for (j, (_, r)) in self.keys.iter().enumerate() {
                if j != k {
                    rows.push(vec![row[k].clone(), r.clone(), row[j].clone()]);
                }
            }
        }
        Ok(Self {
            keys: vec![
                self.keys[k].clone(),
                ("role".into(), attr.into()),
                ("string".into(), value.into()),
            ],
            rows,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_reserved_kinds() -> io::Result<()> {
        let a = Table::parse("x.y", "{view:c}｜{custom:code}\n\na\nA\n\na\nA")?;
        assert_eq!(a.keys.len(), 2);
        assert_eq!(a.select(&[("code", "A")], "c")?, ["a", "a"]);
        assert!(a.one(&[("code", "A")], "c").is_err());
        assert!(a.one(&[("code", "absent")], "c").is_err());
        let b = Table::parse("x.y", "{q:letter}｜{atom:other}\n\nA\na\n\nA\na")?;
        assert_eq!(a.column("c")?, b.column("other")?);
        Ok(())
    }
    #[test]
    fn structural_boundaries() {
        assert_eq!(
            Table::parse("x.y", "{data:raw}\n\n求差｜0")
                .unwrap()
                .one(&[], "raw")
                .unwrap(),
            "求差｜0"
        );
        assert!(Table::parse("x.y", "{data:x}｜{other:x}\n\n1\n2").is_err());
        let e = Table::parse("x.y", "# title\n{data:x}｜{other:y}\n\n# comment\n1").unwrap_err();
        assert!(e.to_string().contains("x.y:5:"));
    }
}
