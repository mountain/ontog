//! Resolve dependent table names once, while compiling a directory or opening
//! its snapshot. No normalisation or file-name search in the request path.
use crate::{invalid, snapshot::Snapshot};
use std::{collections::HashMap, io};

/// Lowercase ASCII words joined by one hyphen. Keep digits; punctuation and
/// whitespace are separators. There is no transliteration or synonym rewrite.
pub fn english_key(value: &str) -> Option<String> {
    let mut out = String::with_capacity(value.len());
    let mut sep = false;
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() {
            if sep && !out.is_empty() {
                out.push('-')
            }
            out.push(b.to_ascii_lowercase() as char);
            sep = false;
        } else {
            sep = true
        }
    }
    (!out.is_empty()).then_some(out)
}

#[derive(Clone, Copy)]
struct Origin {
    table: usize,
    row: usize,
    scoped: bool,
}

#[derive(Default)]
pub(crate) struct Names {
    namespaced: bool,
    claimed: HashMap<String, Origin>,
    // A child table inherits the bound English path, excluding the type
    // suffix. Only needed while compiling; requests use table and row IDs.
    prefixes: HashMap<usize, Option<String>>,
    // Case-only aliases of the same file aren't portable to case-insensitive filesystems.
    ambiguous: HashMap<String, (usize, usize)>,
}
impl Names {
    pub fn new(snapshot: &Snapshot, namespaced: bool) -> Self {
        let mut names = Self {
            namespaced,
            ..Self::default()
        };
        let mut seen = HashMap::new();
        for (i, tab) in snapshot.tables.iter().enumerate() {
            let key = tab.kind.to_ascii_lowercase();
            if let Some(first) = seen.insert(key.clone(), i) {
                names.ambiguous.insert(key, (first, i));
            }
        }
        names
    }
    fn claim(&mut self, s: &Snapshot, key: &str, origin: Origin) -> io::Result<()> {
        let folded = key.to_ascii_lowercase();
        if let Some(&(a, b)) = self.ambiguous.get(&folded) {
            return Err(invalid(format!(
                "ambiguous dependent table {key}: {} and {} differ only in ASCII case",
                s.tables[a].kind, s.tables[b].kind
            )));
        }
        if let Some(old) = self.claimed.get(&folded) {
            let a = s.row(old.table, old.row);
            let b = s.row(origin.table, origin.row);
            // Repeated identical rows refer to one table but remain separate RNG choices.
            if a != b || old.scoped != origin.scoped || (origin.scoped && old.table != origin.table)
            {
                return Err(invalid(format!(
                  "dependent table name collision {key}: {} row {} ({} / {}) and {} row {} ({} / {})",
                  s.tables[old.table].kind,old.row+1,a.0,a.1,s.tables[origin.table].kind,origin.row+1,b.0,b.1)));
            }
        } else {
            self.claimed.insert(folded, origin);
        }
        Ok(())
    }

    pub fn resolve(
        &mut self,
        s: &Snapshot,
        ids: &HashMap<String, usize>,
        parent: usize,
        suffix: &str,
        virtual_rows: Option<&crate::adaptive::Layout>,
    ) -> io::Result<Vec<usize>> {
        let scoped = virtual_rows.is_some();
        let n = virtual_rows.map_or_else(|| s.tables[parent].n, |r| r.n);
        let mut keys = Vec::with_capacity(n);
        // Validate *all* keys before attempting to link this family. No
        // unscoped fallback at depth >= 3, including for unique leaf names.
        for flat in 0..n {
            let (table, row) = virtual_rows.map_or((parent, flat), |r| r.physical(flat));
            let (zh, en) = s.row(table, row);
            let origin = Origin { table, row, scoped };
            let mut prefix = english_key(en);
            if scoped {
                let Some(Some(base)) = self.prefixes.get(&table) else {
                    return Err(invalid(format!(
                        "{} has no English ancestor path",
                        s.tables[table].kind
                    )));
                };
                prefix = prefix.map(|local| format!("{base}-{local}"));
            }
            // The physical row supplies the defining namespace at every
            // depth. A child's qualified name participates in collision checks
            // and is looked up directly in the snapshot, never among imports.
            let current = prefix.as_ref().map(|v| {
                if self.namespaced {
                    let (space, _) = s.tables[table]
                        .kind
                        .rsplit_once('/')
                        .expect("checked in Snapshot::load");
                    format!("{space}/{v}-{suffix}.vocabulary")
                } else {
                    format!("{v}-{suffix}")
                }
            });
            if let Some(key) = &current {
                self.claim(s, key, origin)?;
            }
            let legacy =
                (!self.namespaced && !scoped && !zh.is_empty()).then(|| format!("{zh}-{suffix}"));
            keys.push((origin, prefix, current, legacy));
        }
        let mut out = Vec::with_capacity(n);
        for (origin, prefix, current, legacy) in keys {
            let name = &s.tables[origin.table].kind;
            let line = origin.row + 1;
            let find = |key: &Option<String>| key.as_ref().and_then(|k| ids.get(k)).copied();
            let id = match (find(&current), find(&legacy)) {
                (Some(a), Some(b)) if a != b => {
                    return Err(invalid(format!(
                        "{name} row {line}: conflicting English and legacy tables {} and {}",
                        s.tables[a].kind, s.tables[b].kind
                    )))
                }
                (Some(a), _) => a,
                (None, Some(b)) => {
                    self.claim(s, &s.tables[b].kind, origin)?;
                    b
                }
                (None, None) => {
                    let (zh, en) = s.row(origin.table, origin.row);
                    let expected = current
                        .as_deref()
                        .unwrap_or("<no ASCII token in English value>");
                    let extra = legacy
                        .map(|key| format!(" (legacy {key})"))
                        .unwrap_or_default();
                    return Err(invalid(format!(
                        "{name} row {line} ({zh} / {en}) requires table {expected}{extra}"
                    )));
                }
            };
            if let Some(existing) = self.prefixes.get(&id) {
                if &prefix != existing {
                    return Err(invalid(format!(
                        "conflicting paths for {}",
                        s.tables[id].kind
                    )));
                }
            } else {
                self.prefixes.insert(id, prefix);
            }
            out.push(id);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ascii_words() {
        for (value, want) in [
            ("Zhejiang", "zhejiang"),
            (" Inner  Mongolia ", "inner-mongolia"),
            (
                "China Science & Technology University",
                "china-science-technology-university",
            ),
            ("SUN Yat-sen University", "sun-yat-sen-university"),
            ("..A_12 / B--", "a-12-b"),
            ("Shanxi", "shanxi"),
            ("Shaanxi", "shaanxi"),
        ] {
            assert_eq!(english_key(value).as_deref(), Some(want));
        }
        assert!(english_key("...  — 中文").is_none());
    }
}
