//! Adapt an ordinary pair of columns to the existing geometry propagator.
//! The dictionary recognizes both descriptions together, including argument order.
use crate::{
    invalid,
    math::{self, Numbers, Op},
    Table,
};
use ontog::{bound::Bound, Engine, Pair};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

type Cache = BTreeMap<(Vec<String>, Vec<Pair>), Vec<Op>>;

pub type Dictionaries = BTreeMap<String, (String, String)>;

pub struct Laws {
    dir: PathBuf,
    dictionaries: Dictionaries,
    compiled: RefCell<Cache>,
}

impl Laws {
    pub fn in_space(dir: &Path, dictionaries: Dictionaries) -> io::Result<Self> {
        fs::create_dir(dir)?;
        Ok(Self {
            dir: dir.to_owned(),
            compiled: RefCell::default(),
            dictionaries,
        })
    }

    fn compile(&self, index: usize, names: &[String], rows: &[Pair]) -> io::Result<Vec<Op>> {
        let dir = self.dir.join(index.to_string());
        // A failed parse must not leak files into a later attempt.
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        fs::create_dir(&dir)?;
        let mut vocabulary = vec![];
        for (index, op) in names.iter().enumerate() {
            // Dictionary files use generated names. Operation identity comes
            // from the definition and never from its local spelling.
            let table = format!("predicate-{index}");
            let file = dir.join(format!("{table}.txt"));
            let (primitive, body) = self
                .dictionaries
                .get(op)
                .ok_or_else(|| invalid(format!("unbound predicate {op}")))?;
            fs::write(file, body)?;
            vocabulary.push((table, primitive));
        }
        // Build a lexicon of symbols and integer literals in this table only.
        // No expansion over the domains of the unknowns is needed.
        let mut words = BTreeSet::new();
        let mut clauses = Vec::new();
        for [zh, formula] in rows {
            for token in formula.split(|c: char| !c.is_ascii_digit() && c != '-') {
                if token.parse::<i64>().is_ok() {
                    words.insert(token.to_owned());
                }
            }
            let b = Bound::new(zh, formula)?;
            clauses.push(b.expand::<io::Error>(|ty, key| {
                if ty != "n" {
                    return Err(invalid(format!("expected numeric slot, got {ty}:{key}")));
                }
                let symbol = format!("{ty}:{key}");
                words.insert(symbol.clone());
                Ok([symbol.clone(), symbol])
            })?);
        }
        let vocab = words
            .iter()
            .map(|w| format!("{w}\n{w}\n"))
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(dir.join("v.txt"), vocab)?;
        let engine = Engine::from_dir(&dir)?;
        let mut rules = Vec::new();
        for [zh, formula] in clauses {
            let mut rule = None;
            for (table, name) in &vocabulary {
                let id = engine.id(table)?;
                let forest = engine.reverse(id, Some(&zh), Some(&formula))?;
                let Some(trace) = forest.first() else {
                    continue;
                };
                if rule.is_some() || forest.count().to_string() != "1" {
                    return Err(invalid(format!("ambiguous law: {zh} / {formula}")));
                }
                let args = engine.bindings(id, &trace);
                let ordered = (1..=args.len())
                    .map(|i| {
                        args.get(&format!("v:{i}"))
                            .map(|v| v[0].clone())
                            .ok_or_else(|| invalid(format!("missing v:{i} in {name}")))
                    })
                    .collect::<io::Result<_>>()?;
                let op = Op::new(name, ordered).map_err(|e| invalid(e.to_string()))?;
                if !op.numeric() {
                    return Err(invalid(format!("expected a numeric law: {name}")));
                }
                rule = Some(op);
            }
            rules.push(rule.ok_or_else(|| invalid(format!("unknown law: {zh} / {formula}")))?);
        }
        Ok(rules)
    }

    pub fn solve(
        &self,
        t: &Table,
        predicates: &[String],
        given: &Numbers,
    ) -> io::Result<Option<Numbers>> {
        let rows: Vec<Pair> = t
            .column("zh")?
            .into_iter()
            .zip(t.column("math")?)
            .map(|(z, m)| [z.to_owned(), m.to_owned()])
            .collect();
        if rows.is_empty() {
            return Err(invalid("empty law table"));
        }
        if given.values().any(|x| *x <= 0) {
            return Err(invalid("geometry expects positive integer givens"));
        }
        // Include the predicate vocabulary, never the family or solved values.
        let mut cache = self.compiled.borrow_mut();
        let index = cache.len();
        let ops = match cache.entry((predicates.to_vec(), rows)) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let rules = self.compile(index, &e.key().0, &e.key().1)?;
                e.insert(rules)
            }
        };
        let mut values = given.clone();
        let ok = math::solve(ops, &mut values).map_err(|e| invalid(e.to_string()))?;
        Ok(ok.then_some(values))
    }
}
