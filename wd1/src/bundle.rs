//! Link a complete candidate off to the side. Physical paths are retained for
//! diagnostics only. Publication is the caller's final replacement of Bundle.
use crate::{
    catalog::Catalog, invalid, laws::Laws, math::Numbers, reading::Run, Reader, Schema, Table,
};
use ontog::{Engine, Pair, PyRandom};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

pub struct Bundle {
    pub catalog: Catalog,
    pub engine: Option<Engine>,
    readers: BTreeMap<String, Reader>,
    solvers: BTreeMap<String, Laws>,
    // Drop mappings and lazily compiled law dictionaries before their scratch directory.
    _work: Scratch,
}

fn encode(pairs: &[Pair]) -> String {
    pairs
        .iter()
        .map(|p| p.join("\n"))
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n"
}
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> io::Result<Self> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        for _ in 0..64 {
            let path = std::env::temp_dir().join(format!(
                "ontog-wd1-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "cannot allocate WD1 work directory",
        ))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Bundle {
    /// Load one stable deployment without writing into the source tree.
    pub fn load(project: impl AsRef<Path>) -> io::Result<Self> {
        let profile = Schema::embedded()?;
        let project = project.as_ref();
        let scratch = Scratch::new()?;
        let work = &scratch.0;
        let catalog = Catalog::open(project, work)?;
        let readers = catalog.readers(&profile)?;
        let mut named = Vec::new();
        let mut paired = BTreeSet::new();
        let mut dicts = BTreeMap::<String, crate::laws::Dictionaries>::new();
        for (id, file) in &catalog.files {
            let r = &readers[&file.space];
            let plan = r
                .plan(id, &file.data)
                .map_err(|e| invalid(format!("{id}: {e}")))?;
            if let Some(rows) = plan.paired()? {
                // No name from a corpus ever constructs a staging path.
                let path = work.join(format!("{}.txt", named.len()));
                fs::write(&path, encode(&rows))?;
                named.push((id.clone(), path));
                paired.insert(id.clone());
            }
            if let Some(set) = r.predicates(&file.kind) {
                let d = dicts.entry(file.space.clone()).or_default();
                for op in set {
                    if d.contains_key(op) {
                        continue;
                    }
                    let target = catalog.resolve(&file.space, op)?;
                    let pred = catalog.get(target)?;
                    if pred.kind != "predicate" || pred.data.rows.is_empty() {
                        return Err(invalid(format!(
                            "{id}: expected predicate for {op}, found {target}"
                        )));
                    }
                    let rows: Vec<Pair> = pred
                        .data
                        .column("zh")?
                        .into_iter()
                        .zip(pred.data.column("math")?)
                        .map(|(z, m)| [z.into(), m.into()])
                        .collect();
                    let primitive = target
                        .rsplit_once('/')
                        .unwrap()
                        .1
                        .split_once('.')
                        .unwrap()
                        .0;
                    if !matches!(primitive, "sum" | "product" | "range" | "ratio" | "square") {
                        return Err(invalid(format!("unsupported numeric predicate {target}")));
                    }
                    d.insert(op.clone(), (primitive.to_owned(), encode(&rows)));
                }
            }
        }
        let mut solvers = BTreeMap::new();
        for (i, (space, dict)) in dicts.into_iter().enumerate() {
            solvers.insert(
                space,
                Laws::in_space(&work.join(format!("solver-{i}")), dict)?,
            );
        }
        let engine = if named.is_empty() {
            None
        } else {
            let snapshot = work.join("tables.ogi");
            ontog::snapshot::build_named(named, &snapshot)?;
            Some(Engine::open_scoped(
                &snapshot,
                &catalog.engine_locals(&paired),
            )?)
        };
        Ok(Self {
            catalog,
            engine,
            readers,
            solvers,
            _work: scratch,
        })
    }
    pub fn engine(&self) -> io::Result<&Engine> {
        self.engine
            .as_ref()
            .ok_or_else(|| invalid("no paired templates"))
    }
    pub fn run(&self, id: &str, given: &Numbers, rng: &mut PyRandom) -> io::Result<Run> {
        self.run_rows(id, &self.catalog.get(id)?.data, given, rng)
    }
    pub fn run_rows(
        &self,
        id: &str,
        t: &Table,
        given: &Numbers,
        rng: &mut PyRandom,
    ) -> io::Result<Run> {
        let owner = &self.catalog.get(id)?.space;
        self.readers[owner].plan(id, t)?.run(rng, |part, set| {
            self.solvers
                .get(owner)
                .ok_or_else(|| invalid("missing solver"))?
                .solve(part, set, given)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inspect_digests;

    #[test]
    fn moving_a_child_preserves_its_lock_and_renaming_it_breaks_the_link() -> io::Result<()> {
        let project = Scratch::new()?;
        let root = project.0.canonicalize()?;
        let folder = root.join("@/jiangsu");
        fs::create_dir_all(&folder)?;
        let child = "jiangsu-city.vocabulary";
        fs::write(
            root.join("province.vocabulary"),
            "{word:zh}｜{word:en}\n\n江苏\nJiangsu\n",
        )?;
        fs::write(
            root.join(child),
            "{word:zh}｜{word:en}\n\n苏州\nSuzhou\n\n南京\nNanjing\n",
        )?;
        fs::write(root.join("place.article"), "{template:zh}｜{template:en}\n\n{province:p}{{p}-city:c}\n{{p}-city:c}, {province:p}\n")?;
        let digests = inspect_digests(&root)?;
        let pins = root.join("libraries.schemeta");
        fs::write(&pins, format!(
            "{{namespace:space}}｜{{library:origin}}｜{{revision:revision}}｜{{digest:digest}}\n\nmain\nexample\nr1\n{}\n", digests["main"]
        ))?;
        let before = Bundle::load(&root)?;
        fs::rename(root.join(child), folder.join(child))?;
        assert_eq!(digests, inspect_digests(&root)?);
        let after = Bundle::load(&root)?;
        assert_eq!(before.catalog.bindings(), after.catalog.bindings());
        assert_eq!(
            fs::read(before._work.0.join("tables.ogi"))?,
            fs::read(after._work.0.join("tables.ogi"))?
        );

        fs::rename(folder.join(child), folder.join("city.vocabulary"))?;
        assert_ne!(digests, inspect_digests(&root)?);
        let failure = || {
            Bundle::load(&root)
                .err()
                .expect("should reject renamed child")
                .to_string()
        };
        assert!(failure().contains("library content mismatch for main"));
        fs::remove_file(&pins)?;
        assert!(failure().contains("requires table main/jiangsu-city.vocabulary"));

        // Neither failed load should affect a published bundle.
        for bundle in [before, after] {
            let engine = bundle.engine()?;
            let id = engine.id("main/place.article")?;
            let paths = engine.reverse(id, Some("江苏苏州"), None)?;
            assert_eq!(paths.mass().to_string(), "1/2");
        }
        Ok(())
    }
}
