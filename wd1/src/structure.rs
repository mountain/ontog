//! Recreate a field-only pattern from rows, without a stored copy of the pattern.
use crate::{
    invalid,
    table::{Block, Table},
};
use std::io;

fn field_head(rows: &Table) -> io::Result<String> {
    let kinds = rows.column("k")?;
    let roles = rows.column("r")?;
    if kinds.is_empty() {
        return Err(invalid("empty slot description"));
    }
    let mut slots = Vec::new();
    for (k, r) in kinds.into_iter().zip(roles) {
        for s in [k, r] {
            if s.is_empty()
                || !s
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
            {
                return Err(invalid("invalid slot identifier"));
            }
        }
        slots.push(format!("{{{k}:{r}}}"));
    }
    Ok(slots.join("｜"))
}

pub fn reproduce(head: &str, body: &[Block]) -> io::Result<Table> {
    let rows = Table::load("slots.schemeta", head, body, None)?;
    let recovered = field_head(&rows)?;
    // Only the generated pattern and the original headerless records enter here.
    let next = Table::load("slots.schemeta", &recovered, body, None)?;
    if rows != next || recovered != head || field_head(&next)? != recovered {
        return Err(invalid("structural description is not a fixed point"));
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lex::blocks;
    #[test]
    fn structural_description_is_executable() {
        let h = "{kind:k}｜{role:r}";
        let data = blocks("kind\nk\n\nrole\nr");
        assert!(reproduce(h, &data).is_ok());
        for body in [
            "role\nr\n\nkind\nk",
            "kind\nk\n\nrole\nx",
            "kind\nk",
            "kind\nk\n\nrole\nno:role",
        ] {
            assert!(reproduce(h, &blocks(body)).is_err());
        }
        // Same algorithm handles another fully self-describing declaration.
        assert!(reproduce("{sort:k}｜{key:r}", &blocks("sort\nk\n\nkey\nr")).is_ok());
    }
}
