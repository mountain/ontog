//! A logical identity belongs to a definition, never to an import. A
//! directory is consulted only during scanning, not during name lookup.
use crate::{
    invalid,
    mount::{self, valid_atom, valid_space},
    Reader, Schema, Table,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io,
    path::{Path, PathBuf},
};

pub struct Definition {
    pub space: String,
    pub kind: String,
    pub path: PathBuf,
    pub data: Table,
}

#[derive(Default)]
struct Scope {
    visible: BTreeMap<String, String>,
    ambiguous: BTreeMap<String, Vec<String>>,
}
pub struct Catalog {
    pub files: BTreeMap<String, Definition>,
    scopes: BTreeMap<String, Scope>,
}

fn qualified(id: &str) -> bool {
    let Some((s, file)) = id.rsplit_once('/') else {
        return false;
    };
    let Some((instance, kind)) = file.split_once('.') else {
        return false;
    };
    valid_space(s) && valid_atom(instance) && valid_atom(kind)
}
impl Catalog {
    pub(crate) fn open(root: &Path, work: &Path) -> io::Result<Self> {
        let sources = mount::scan(root)?;
        if sources.is_empty() {
            return Err(invalid("empty deployment"));
        }
        let mut files = BTreeMap::new();
        let mut sentences = BTreeMap::new();
        let mut scopes = BTreeMap::<String, Scope>::new();
        // First collect all definitions, even those that won't compile to text.
        // A new kind never silently takes over a previously unique short name.
        let mut stems: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        for src in sources {
            let full = src.id();
            let (head, body) = crate::table::split(&src.text)
                .map_err(|e| invalid(format!("{full} at {}: {e}", src.path.display())))?;
            let structure = Table::load(&full, &head, &[], None)?;
            let fields = structure
                .keys
                .iter()
                .map(|(k, r)| format!("{{{k}:{r}}}"))
                .collect::<Vec<_>>()
                .join("｜");
            let data = if head == fields {
                Table::load(&full, &head, &body, None)
                    .map_err(|e| invalid(format!("{full} at {}: {e}", src.path.display())))?
            } else {
                if src.kind == "schemeta" {
                    return Err(invalid(format!(
                        "{full}: declarations require field headers"
                    )));
                }
                sentences.insert(full.clone(), (head, body));
                structure
            };
            let scope = scopes.entry(src.space.clone()).or_default();
            scope
                .visible
                .insert(format!("{}.{}", src.instance, src.kind), full.clone());
            stems
                .entry((src.space.clone(), src.instance))
                .or_default()
                .push(full.clone());
            files.insert(
                full,
                Definition {
                    space: src.space,
                    kind: src.kind,
                    path: src.path,
                    data,
                },
            );
        }
        for ((s, short), items) in stems {
            let scope = scopes.get_mut(&s).unwrap();
            if items.len() == 1 {
                scope.visible.insert(short, items[0].clone());
            } else {
                scope.ambiguous.insert(short, items);
            }
        }
        // An import must name a real definition. No alias chains, shadowing,
        // wildcard expansion, ambient search path, or evaluation of the target.
        for (space, scope) in &mut scopes {
            let key = format!("{space}/imports.schemeta");
            let Some(file) = files.get(&key) else {
                continue;
            };
            let t = &file.data;
            let l = t.index("local")?;
            let s = t.index("source")?;
            if t.keys.len() != 2 || t.keys[l].0 != "name" || t.keys[s].0 != "name" {
                return Err(invalid(format!(
                    "{key}: expected {{name:local}}｜{{name:source}}"
                )));
            }
            for (j, row) in t.rows.iter().enumerate() {
                let (alias, target) = (&row[l], &row[s]);
                let bad = |why: &str| {
                    invalid(format!(
                        "{key} record {}: {alias} -> {target}: {why}",
                        j + 1
                    ))
                };
                if !valid_atom(alias) {
                    return Err(bad("invalid import alias"));
                }
                if !qualified(target) || !files.contains_key(target) {
                    return Err(bad("unknown qualified definition"));
                }
                if let Some(old) = scope.visible.get(alias) {
                    return Err(bad(&format!("conflicts with {old}")));
                }
                if scope.ambiguous.contains_key(alias) {
                    return Err(bad("would shadow local definitions"));
                }
                scope.visible.insert(alias.clone(), target.clone());
            }
        }
        let mut catalog = Self { files, scopes };
        // Only after all imports are known can a sentence header be decoded.
        for (i, (id, (head, body))) in sentences.iter().enumerate() {
            let f = catalog.get(id)?;
            for (ty, _) in &f.data.keys {
                let dependency = catalog.resolve(&f.space, ty)?;
                if sentences.contains_key(dependency) {
                    return Err(invalid(format!(
                        "{id}: {dependency} is a sentence, expected a field dictionary"
                    )));
                }
            }
            let table =
                catalog.decode_sentence(id, head, body, &work.join(format!("pattern-{i}")))?;
            catalog.files.get_mut(id).unwrap().data = table;
        }
        Ok(catalog)
    }

    fn decode_sentence(
        &self,
        id: &str,
        head: &str,
        body: &[crate::table::Block],
        work: &Path,
    ) -> io::Result<Table> {
        let f = self.get(id)?;
        let mut entries = BTreeMap::new();
        let mut aliases = HashMap::new();
        for (key, _) in &f.data.keys {
            let owner = self.resolve(&f.space, key)?;
            let t = &self.get(owner)?.data;
            // The identity column belongs to the dictionary. The user may
            // call a city dictionary "town" without renaming its fields.
            let cols = t
                .keys
                .iter()
                .enumerate()
                .filter_map(|(i, (_, r))| (!matches!(r.as_str(), "zh" | "en")).then_some(i))
                .collect::<Vec<_>>();
            let [j] = cols.as_slice() else {
                return Err(invalid(format!(
                    "{owner}: expected one {key} identity column for {id}"
                )));
            };
            let z = t.index("zh")?;
            if t.rows.is_empty() || *j == z {
                return Err(invalid(format!(
                    "{owner}: expected a nonempty closed dictionary"
                )));
            }
            let text = t
                .rows
                .iter()
                .map(|r| format!("{}\n{}\n", r[z], r[*j]))
                .collect::<Vec<_>>()
                .join("\n");
            if text.contains('{') {
                return Err(invalid(format!(
                    "{owner}: dictionary values must be literal"
                )));
            }
            let target = format!("parser/term-{}.vocabulary", entries.len());
            let internal = aliases.entry(key.clone()).or_insert(target).clone();
            entries.insert(internal, text);
        }
        let wrapper = "decoder/pattern.article";
        entries.insert(wrapper.into(), format!("{head}\n{head}\n"));
        std::fs::create_dir(work)?;
        let mut names = vec![];
        for (n, (name, body)) in entries.into_iter().enumerate() {
            let path = work.join(format!("{n}.txt"));
            std::fs::write(&path, body)?;
            names.push((name, path));
        }
        let path = work.join("matcher.ogi");
        ontog::snapshot::build_named(names, &path)?;
        let env = HashMap::from([("decoder".to_owned(), aliases)]);
        let engine = ontog::Engine::open_scoped(path, &env)?;
        Table::decode(wrapper, head, body, Some(&engine), env.get("decoder"))
            .map_err(|e| invalid(format!("{id}: {e}")))
    }

    pub fn resolve(&self, space: &str, local: &str) -> io::Result<&str> {
        let names = self
            .scopes
            .get(space)
            .ok_or_else(|| invalid(format!("unknown namespace {space}")))?;
        if let Some(items) = names.ambiguous.get(local) {
            return Err(invalid(format!(
                "ambiguous {space}/{local}: {}",
                items.join(", ")
            )));
        }
        names
            .visible
            .get(local)
            .map(String::as_str)
            .ok_or_else(|| invalid(format!("unbound name {local} in {space}")))
    }
    pub fn get(&self, id: &str) -> io::Result<&Definition> {
        self.files
            .get(id)
            .ok_or_else(|| invalid(format!("unknown definition {id}")))
    }

    // The four declaration tables are complete units, not row overlays.
    // A local x.schemeta or a declared alias x to such a table can supply
    // a unit. The explicitly supplied host profile fills absent units.
    pub(crate) fn readers(&self, profile: &Schema) -> io::Result<BTreeMap<String, Reader>> {
        let mut result = BTreeMap::new();
        for (space, scope) in &self.scopes {
            let unit = |name: &str| -> io::Result<Table> {
                let local = format!("{name}.schemeta");
                let full = scope
                    .visible
                    .get(&local)
                    .or_else(|| scope.visible.get(name).filter(|s| s.ends_with(".schemeta")));
                match full {
                    Some(id) => Ok(self.get(id)?.data.clone()),
                    None => profile.get(&local, None),
                }
            };
            let reader = Reader::from_tables(
                &unit("parts")?,
                &unit("choices")?,
                &unit("links")?,
                &unit("predicates")?,
            )
            .map_err(|e| invalid(format!("profile of {space}: {e}")))?;
            result.insert(space.clone(), reader);
        }
        Ok(result)
    }

    pub(crate) fn engine_locals(
        &self,
        paired: &BTreeSet<String>,
    ) -> HashMap<String, HashMap<String, String>> {
        self.scopes
            .iter()
            .map(|(space, scope)| {
                let names = scope
                    .visible
                    .iter()
                    .filter(|(_, id)| paired.contains(*id))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                (space.clone(), names)
            })
            .collect()
    }
    pub fn bindings(&self) -> Table {
        let rows = self
            .scopes
            .iter()
            .flat_map(|(space, s)| {
                s.visible
                    .iter()
                    .map(move |(k, v)| vec![space.clone(), k.clone(), v.clone()])
            })
            .collect();
        Table {
            keys: vec![
                ("namespace".into(), "space".into()),
                ("name".into(), "local".into()),
                ("name".into(), "source".into()),
            ],
            rows,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Trial(PathBuf);
    impl Trial {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let tmp = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "namespace-catalog-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&tmp).unwrap();
            let t = Self(tmp);
            t.put(
                "mounts.schemeta",
                "{namespace:space}｜{directory:root}\n\nalpha\nA\n\nalpha/sub\nB",
            );
            t.put("A/x.vocabulary", "{word:zh}｜{word:en}\n\n甲\nfirst");
            t.put("B/y.vocabulary", "{word:zh}｜{word:en}\n\n乙\nsecond");
            t
        }
        fn put(&self, path: &str, text: &str) {
            let file = self.0.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap()
        }
        fn imports(&self, body: &str) {
            self.put(
                "B/imports.schemeta",
                &format!("{{name:local}}｜{{name:source}}\n\n{body}"),
            )
        }
        fn open(&self) -> io::Result<Catalog> {
            Catalog::open(&self.0, &self.0)
        }
    }
    impl Drop for Trial {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn no_parent_fallback_and_no_transitive_alias() -> io::Result<()> {
        let t = Trial::new();
        assert!(t.open()?.resolve("alpha/sub", "x").is_err());
        t.imports("value\nalpha/x.vocabulary");
        let catalog = t.open()?;
        assert_eq!(catalog.resolve("alpha/sub", "value")?, "alpha/x.vocabulary");
        assert!(catalog.resolve("alpha/sub", "alpha/x.vocabulary").is_err());
        t.put(
            "A/imports.schemeta",
            "{name:local}｜{name:source}\n\nnext\nalpha/sub/value.vocabulary",
        );
        assert!(t.open().is_err());
        Ok(())
    }
    #[test]
    fn invalid_imports_are_all_errors_even_if_unused() {
        let t = Trial::new();
        for s in [
            "x\nalpha/missing.vocabulary",
            "x\nalpha/x",
            "x\n../A/x.vocabulary",
            "x\n/alpha/x.vocabulary",
            "x\nalpha/x.vocabulary\n\nx\nalpha/x.vocabulary",
            "y\nalpha/x.vocabulary",
            "X\nalpha/x.vocabulary",
            "x/y\nalpha/x.vocabulary",
            "x\nalpha\\x.vocabulary",
        ] {
            t.imports(s);
            assert!(t.open().is_err(), "{s}")
        }
    }
    #[test]
    fn competing_kinds_require_local_qualification() -> io::Result<()> {
        let t = Trial::new();
        t.put("B/y.article", "{template:zh}｜{template:en}\n\n你好\nHello");
        let c = t.open()?;
        let err = c.resolve("alpha/sub", "y").unwrap_err().to_string();
        assert!(err.contains("y.article") && err.contains("y.vocabulary"));
        assert_eq!(c.resolve("alpha/sub", "y.article")?, "alpha/sub/y.article");
        t.imports("y\nalpha/x.vocabulary");
        assert!(t.open().is_err());
        Ok(())
    }
    #[test]
    fn extending_a_profile_requires_an_explicit_binding() -> io::Result<()> {
        let t = Trial::new();
        t.put("A/layout.schemeta","{relation:whole}｜{relation:part}\n\nschemeta\nfacts\n\nvocabulary\nalternatives\n\ncolumn\ninline");
        t.imports("parts\nalpha/layout.schemeta");
        t.put(
            "B/lead.column",
            "{template:zh}｜{template:en}\n\n第一\nFirst\n\n第二\nSecond",
        );
        let c = t.open()?;
        let profile = Schema::embedded()?;
        let readers = c.readers(&profile)?;
        let data = &c.get("alpha/sub/lead.column")?.data;
        assert_eq!(
            readers["alpha/sub"]
                .plan("lead.column", data)?
                .paired()?
                .unwrap()[0],
            ["第一 · 第二", "First · Second"]
        );
        assert!(readers["alpha"].plan("lead.column", data).is_err());
        Ok(())
    }
}
