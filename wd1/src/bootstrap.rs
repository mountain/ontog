//! The only distinguished input is a seed file and the two roles to query.
//! After framing, decoding receives bodies and patterns, never a fallback header.
use crate::{
    invalid,
    table::{split, Block, Table},
};
use ontog::Engine;
use std::{collections::BTreeMap, io};

const ROOT: &str = "schemeta.schemeta";
pub struct Schema {
    pub catalog: Table,
    bodies: BTreeMap<String, Vec<Block>>,
}
fn lookup<'a>(c: &'a Table, name: &str) -> io::Result<&'a str> {
    c.one(&[("source", name)], "pattern")
}
fn bootstrap(name: &str, seed: &str, body: &[Block]) -> io::Result<Table> {
    let initial = Table::load(name, seed, body, None)?;
    let recovered = lookup(&initial, name)?;
    // The seed and the full source file are deliberately absent from this call.
    let second = Table::load(name, recovered, body, None)?;
    let next = lookup(&second, name)?;
    if initial != second || next != recovered || recovered != seed {
        return Err(invalid("the catalog failed to reproduce itself"));
    }
    Ok(second)
}
impl Schema {
    pub fn embedded() -> io::Result<Self> {
        let mut physical = BTreeMap::new();
        let mut bodies = BTreeMap::new();
        macro_rules! sources {
            ($($file:literal),+) => {
                [$(($file, include_str!(concat!("../profile/", $file)))),+]
            };
        }
        for (name, raw) in sources!(
            "schemeta.schemeta",
            "slots.schemeta",
            "parts.schemeta",
            "choices.schemeta",
            "predicates.schemeta",
            "links.schemeta"
        ) {
            let name = name.to_owned();
            let (header, body) = split(raw)?;
            physical.insert(name.clone(), header);
            bodies.insert(name, body);
        }
        let seed = physical.get(ROOT).ok_or_else(|| invalid("missing seed"))?;
        let seed_table = bootstrap(ROOT, seed, &bodies[ROOT])?;
        if seed_table.rows.len() != 1 || seed_table.keys.len() != 2 {
            return Err(invalid("the on-disk seed contains just its own record"));
        }
        // The index is derived, so edits to a template never require a second edit.
        // Keep the two-column order read from the bootstrap relation.
        let index = bodies.get_mut(ROOT).unwrap();
        for (name, head) in &physical {
            if name == ROOT {
                continue;
            }
            let fields = seed_table
                .keys
                .iter()
                .map(|(_, r)| {
                    (
                        1,
                        if r == "source" {
                            name.clone()
                        } else {
                            head.clone()
                        },
                    )
                })
                .collect();
            index.push(fields);
        }
        let catalog = bootstrap(ROOT, lookup(&seed_table, ROOT)?, index)?;
        for (name, head) in &physical {
            if lookup(&catalog, name)? != head {
                return Err(invalid(format!("stale header for {name}")));
            }
        }
        crate::structure::reproduce(&physical["slots.schemeta"], &bodies["slots.schemeta"])?;
        Ok(Self { catalog, bodies })
    }
    pub fn head(&self, name: &str) -> io::Result<&str> {
        lookup(&self.catalog, name)
    }
    pub fn get(&self, name: &str, engine: Option<&Engine>) -> io::Result<Table> {
        Table::load(
            name,
            self.head(name)?,
            self.bodies
                .get(name)
                .ok_or_else(|| invalid("unlisted file"))?,
            engine,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check(s: &str) -> io::Result<Table> {
        let (head, body) = split(s)?;
        bootstrap("self.spec", &head, &body)
    }
    #[test]
    fn self_can_move_and_reorder() {
        let p = "{rule:pattern}｜{file:source}";
        let data = format!("{p}\n\n{{city:c}}\nelse.where\n\n{p}\nself.spec");
        let c = check(&data).unwrap();
        assert_eq!(lookup(&c, "else.where").unwrap(), "{city:c}");
    }
    #[test]
    fn no_guessing_or_header_fallback() {
        let h = "{file:source}｜{text:pattern}";
        let reversed = "{text:pattern}｜{file:source}";
        let wrong_type = "{file:source}｜{other:pattern}";
        for body in [
            "missing\n{c:x}".to_owned(),
            format!("self.spec\n{h}\n\nself.spec\n{h}"),
            format!("self.spec\n{reversed}"),
            format!("self.spec\n{wrong_type}"),
        ] {
            assert!(check(&format!("{h}\n\n{body}")).is_err());
        }
    }
}
