//! Load the family directories and turn each bilingual constraint into one
//! unambiguous operation by applying the ordinary OntoG reverse solver.
use crate::{
    math::{Numbers, Op},
    Result,
};
use ontog::{bound::Bound, Engine, Pair};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub type Texts = BTreeMap<String, String>;
pub struct Model {
    pub key: String,
    pub order: i64,
    pub title: Pair,
    pub target: String,
    pub result: String,
    pub given: Vec<String>,
    pub domain: Vec<(i64, i64)>,
    pub samples: Vec<Vec<i64>>,
    pub question: Bound,
    pub read: Bound,
    pub steps: Vec<Bound>,
    pub ops: Vec<Op>,
    pub layers: Vec<(usize, Bound)>,
    pub defaults: Numbers,
    pub alternates: BTreeMap<Vec<i64>, Numbers>,
    pub source: Texts,
    pub qid: usize,
}
pub struct Catalog {
    pub book: Vec<Model>,
    pub g: Engine,
    pub page: Bound,
}
fn scan(dir: &Path, base: &Path, src: &mut Texts) -> Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        let path = e.path();
        if e.file_type()?.is_dir() {
            scan(&path, base, src)?
        } else if e.file_type()?.is_file() && path.extension().is_some_and(|s| s == "txt") {
            let name = path
                .strip_prefix(base)?
                .to_str()
                .ok_or("non UTF-8 filename")?
                .replace('\\', "/");
            let s = fs::read_to_string(&path)?.replace("\r\n", "\n");
            rows(&s).map_err(|e| format!("{name}: {e}"))?;
            src.insert(name, s);
        }
    }
    Ok(())
}
fn rows(raw: &str) -> Result<Vec<Pair>> {
    raw.trim_end_matches('\n')
        .split("\n\n")
        .map(|p| {
            let a = p.split('\n').collect::<Vec<_>>();
            if a.len() != 2 || a.iter().any(|x| x.trim().is_empty()) {
                return Err(format!("expected two lines per pair: {p}").into());
            }
            Bound::new(a[0], a[1])?;
            Ok([a[0].to_owned(), a[1].to_owned()])
        })
        .collect()
}
fn single(s: &str) -> Result<Pair> {
    let mut a = rows(s)?;
    if a.len() != 1 {
        return Err("expected exactly one pair".into());
    }
    Ok(a.remove(0))
}
fn one(s: &str) -> Result<Bound> {
    let p = single(s)?;
    Ok(Bound::new(&p[0], &p[1])?)
}
fn many(s: &str) -> Result<Vec<Bound>> {
    rows(s)?
        .into_iter()
        .map(|p| Ok(Bound::new(&p[0], &p[1])?))
        .collect()
}
fn facts(s: &str) -> Result<Vec<Vec<i64>>> {
    rows(s)?
        .into_iter()
        .map(|p| {
            if p[0] != p[1] {
                return Err("numerical facts disagree between languages".into());
            }
            p[0].split_whitespace().map(|v| Ok(v.parse()?)).collect()
        })
        .collect()
}
fn constant(s: &str) -> Result<i64> {
    let a = facts(s)?;
    if a.len() != 1 || a[0].len() != 1 {
        return Err("expected a single constant".into());
    }
    Ok(a[0][0])
}
// Replace slots by typed symbols only temporarily. The interpreter never parses
// arithmetic strings. OntoG in reverse reads the actual two-sided conditions.
fn symbolic(b: &Bound) -> Result<Pair> {
    b.expand(|ty, key| {
        let s = format!("{ty}:{key}");
        Ok([s.clone(), s])
    })
}
fn translate(g: &Engine, dict: &[String], b: &Bound) -> Result<Op> {
    let [z, e] = symbolic(b)?;
    let mut matched = None;
    for op in dict {
        let id = g.id(op)?;
        let f = g.reverse(id, Some(&z), Some(&e))?;
        if let Some(trace) = f.first() {
            if matched.is_some() || f.count().to_string() != "1" {
                return Err(format!("ambiguous operation: {z}").into());
            }
            let map = g.bindings(id, &trace);
            let args = (1..=map.len())
                .map(|i| {
                    map.get(&format!("v:{i}"))
                        .map(|a| a[0].clone())
                        .ok_or("dictionary slots must be v:1, v:2 ...")
                })
                .collect::<std::result::Result<_, _>>()?;
            matched = Some(Op::new(op, args)?)
        }
    }
    matched.ok_or_else(|| format!("no two-sided operation for {z} / {e}").into())
}
fn model(g: &Engine, dict: &[String], key: &str, source: Texts) -> Result<Model> {
    let get = |s: &str| -> Result<&str> {
        source
            .get(s)
            .map(String::as_str)
            .ok_or_else(|| format!("missing {s}").into())
    };
    let order = source
        .get("order.txt")
        .map(|s| constant(s))
        .transpose()?
        .unwrap_or(i64::MAX);
    let title = single(get("title.txt")?)?;
    let question = one(get("q.txt")?)?;
    let read = one(get("read.txt")?)?;
    let steps = many(get("steps.txt")?)?;
    let target_row = single(get("target.txt")?)?;
    let spec = one(get("target.txt")?)?;
    if spec.keys.len() != 1 || spec.keys[0].0 != "n" || target_row[0] != target_row[1] {
        return Err("bad target".into());
    }
    let result = spec.keys[0].1.clone();
    let target = target_row[0]
        .strip_suffix(&format!(" = {{n:{result}}}"))
        .ok_or("target syntax: segment = {n:slot}")?
        .to_string();
    if target.is_empty() {
        return Err("empty target".into());
    }
    let mut given = vec![];
    for (ty, k) in &question.keys {
        if ty != "n" || *k == result || given.contains(k) {
            return Err("question expects unique, named numerical givens".into());
        }
        given.push(k.clone());
    }
    if given.is_empty() {
        return Err("missing given".into());
    }
    if read
        .keys
        .iter()
        .any(|(ty, k)| ty != "n" || !given.contains(k))
    {
        return Err("read.txt may only refer to given numbers".into());
    }
    let mut ops = vec![];
    for file in ["law.txt", "construction.txt"] {
        for b in many(get(file)?)? {
            ops.push(translate(g, dict, &b).map_err(|e| format!("{file}: {e}"))?)
        }
    }
    let mut domain = vec![];
    for k in &given {
        let mut range = (1, 99);
        for o in &ops {
            if o.name == "range" && o.args[1] == format!("n:{k}") {
                if let (Ok(l), Ok(h)) = (o.args[0].parse::<i64>(), o.args[2].parse::<i64>()) {
                    range.0 = range.0.max(l);
                    range.1 = range.1.min(h)
                }
            }
        }
        if range.0 > range.1 {
            return Err("empty range".into());
        }
        domain.push(range)
    }
    let samples = facts(get("samples.txt")?)?;
    if samples.iter().any(|v| v.len() != given.len()) {
        return Err("sample has wrong arity".into());
    }
    let mut layers = vec![];
    let mut defaults = Numbers::new();
    let mut alternates = BTreeMap::new();
    for (filename, s) in &source {
        if let Some(file) = filename.strip_prefix("figure/") {
            let stage = file
                .strip_suffix(".txt")
                .unwrap()
                .split_once('-')
                .ok_or("layer file needs ORDER-STAGE.txt")?
                .1
                .parse::<usize>()?;
            if stage > steps.len() {
                return Err(format!("layer stage exceeds solution: {filename}").into());
            }
            for b in many(s)? {
                for (ty, k) in &b.keys {
                    if (ty == "n" && stage == 0 && !given.contains(k))
                        || (ty == "n" && *k == result && stage < steps.len())
                        || (ty == "answer" && *k != result)
                    {
                        return Err(format!("invalid answer visibility in {filename}").into());
                    }
                }
                layers.push((stage, b));
            }
        } else if let Some(k) = filename.strip_prefix("defaults/") {
            defaults.insert(k.trim_end_matches(".txt").into(), constant(s)?);
        } else if let Some(k) = filename.strip_prefix("alternates/") {
            for mut v in facts(s)? {
                if v.len() != given.len() + 1 {
                    return Err("bad alternate arity".into());
                }
                let val = v.pop().unwrap();
                alternates
                    .entry(v)
                    .or_insert_with(Numbers::new)
                    .insert(k.trim_end_matches(".txt").into(), val);
            }
        }
    }
    if layers.is_empty()
        || defaults.keys().any(|k| given.contains(k) || *k == result)
        || alternates
            .values()
            .any(|n| n.keys().any(|k| !defaults.contains_key(k)))
    {
        return Err("empty drawing or invalid default/alternate".into());
    }
    let qid = g.id(&format!("q-{key}"))?;
    Ok(Model {
        key: key.into(),
        order,
        title,
        target,
        result,
        given,
        domain,
        samples,
        question,
        read,
        steps,
        ops,
        layers,
        defaults,
        alternates,
        source,
        qid,
    })
}
pub fn load(dir: &Path, assets: &Path) -> Result<Catalog> {
    let mut all = Vec::new();
    let mut vocabulary: BTreeSet<String> = BTreeSet::new();
    let mut tables = Texts::new();
    for entry in fs::read_dir(dir)? {
        let e = entry?;
        if !e.file_type()?.is_dir() {
            continue;
        }
        let key = e
            .file_name()
            .into_string()
            .map_err(|_| "non UTF-8 family")?;
        if !key
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
        {
            return Err(format!("invalid family directory {key}").into());
        }
        let mut src = Texts::new();
        scan(&e.path(), &e.path(), &mut src)?;
        for name in ["law.txt", "construction.txt"] {
            let raw = src
                .get(name)
                .ok_or_else(|| format!("{key}: missing {name}"))?;
            for b in many(raw)? {
                for (k, v) in b.keys {
                    vocabulary.insert(format!("{k}:{v}"));
                }
            }
            for lit in raw.split(|c: char| !c.is_ascii_digit() && c != '-') {
                if lit.parse::<i64>().is_ok() {
                    vocabulary.insert(lit.into());
                }
            }
        }
        tables.insert(
            format!("q-{key}"),
            src.get("q.txt").ok_or("missing q.txt")?.clone(),
        );
        all.push((key, src));
    }
    if all.is_empty() {
        return Err("empty template directory".into());
    }
    let mut dict = vec![];
    for f in fs::read_dir(assets.join("dictionary"))? {
        let path = f?.path();
        if path.extension().is_some_and(|x| x == "txt") {
            let name = path
                .file_stem()
                .unwrap()
                .to_str()
                .ok_or("bad file")?
                .to_owned();
            tables.insert(
                name.clone(),
                fs::read_to_string(path)?.replace("\r\n", "\n"),
            );
            dict.push(name);
        }
    }
    let leaf = |v: Vec<String>| {
        v.iter()
            .map(|n| format!("{n}\n{n}\n"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    tables.insert("v".into(), leaf(vocabulary.into_iter().collect()));
    tables.insert("n".into(), leaf((1..=99).map(|x| x.to_string()).collect()));
    // Build the recognition corpus independently of the output directory:
    // listing templates and invalid requests must not create a partial book.
    let work = std::env::temp_dir().join(format!(
        "ontog-geo-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&work)?;
    let g = (|| -> Result<_> {
        for (k, src) in tables {
            fs::write(work.join(format!("{k}.txt")), src)?
        }
        Ok(Engine::from_dir(&work)?)
    })();
    fs::remove_dir_all(&work)?;
    let g = g?;
    let mut book = vec![];
    for (k, s) in all {
        book.push(model(&g, &dict, &k, s).map_err(|e| format!("{k}: {e}"))?)
    }
    book.sort_by_key(|m| (m.order, m.key.clone()));
    let page = one(&fs::read_to_string(assets.join("paper.txt"))?)?;
    Ok(Catalog { book, g, page })
}
