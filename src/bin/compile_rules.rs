//! Expand finite authoring patterns into the original leaf tables. This is
//! an offline step. No runtime queue, integer or tape is enumerated.
use ontog::{bound::Bound, english_key, Engine, Pair};
use std::{collections::BTreeMap, env, fs, io, path::Path};
type R<T> = Result<T, Box<dyn std::error::Error>>;
fn write(dir: &Path, name: &str, rows: impl IntoIterator<Item = Pair>) -> io::Result<()> {
    let text = rows
        .into_iter()
        .map(|[l, r]| format!("{l}\n{r}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    fs::write(dir.join(format!("{name}.txt")), text + "\n")
}
fn main() -> R<()> {
    let args: Vec<_> = env::args().collect();
    let [_, source, dest] = args.as_slice() else {
        return Err("compile_rules AUTHOR_DIR NEW_OUTPUT_DIR".into());
    };
    let dest = Path::new(dest);
    let e = Engine::from_dir(source)?;
    let s = &e.snapshot;
    let id = e.id("relation")?;
    if s.tables[id].rule {
        return Err("relation must be a vocabulary".into());
    }
    let mut heads = Vec::new();
    let mut groups = BTreeMap::new();
    for i in 0..s.tables[id].n {
        let (zh, en) = s.row(id, i);
        let name = english_key(en).ok_or("missing English key")? + "-rule";
        if groups.insert(zh, (name, BTreeMap::new())).is_some() {
            return Err(format!("duplicate label {zh}").into());
        }
        heads.push([zh.to_string(), en.to_string()]);
    }
    let mut keys = std::collections::HashSet::new();
    for (name, _) in groups.values() {
        if !keys.insert(name) {
            return Err(format!("conflicting key {name}").into());
        }
    }
    let mut total: usize = 0;
    let mut count = 0;
    for (tab, t) in s.tables.iter().enumerate() {
        let pattern = t.kind.ends_with("-patterns");
        if !pattern && !t.kind.ends_with("-facts") {
            continue;
        }
        if t.rule != pattern {
            return Err(format!("wrong kind for {}", t.kind).into());
        }
        for i in 0..t.n {
            count += 1;
            let (a, b) = s.row(tab, i);
            let rule = Bound::new(a, b)?;
            let mut slots = vec![];
            let mut n = 1usize;
            for (name, _) in &rule.keys {
                let id = e.id(name)?;
                let leaf = &s.tables[id];
                if leaf.rule || leaf.cap {
                    return Err("use plain, case-preserving vocabulary slots".into());
                }
                n = n.checked_mul(leaf.n).ok_or("too many instantiations")?;
                slots.push((id, leaf.n));
            }
            total = total
                .checked_add(n)
                .filter(|x| *x <= 1_000_000)
                .ok_or("too many transitions")?;
            for mut rank in 0..n {
                let mut iter = slots.iter();
                let [left, right] = rule.expand(|_, _| {
                    let &(id, radix) = iter.next().unwrap();
                    let (z, en) = s.row(id, rank % radix);
                    rank /= radix;
                    Ok::<Pair, io::Error>([z.into(), en.into()])
                })?;
                let (label, read) = left.split_once('｜').ok_or("expected relation｜input")?;
                let (_, table) = groups
                    .get_mut(label)
                    .ok_or_else(|| format!("unknown origin {label}"))?;
                if table.insert(read.to_string(), right).is_some() {
                    return Err(
                        format!("duplicate input at {} pair {}: {left}", t.kind, i + 1).into(),
                    );
                }
            }
        }
    }
    if let Some((zh, _)) = groups.iter().find(|(_, (_, m))| m.is_empty()) {
        return Err(format!("empty relation {zh}").into());
    }
    // A fresh destination keeps a failed compile from altering a deployed corpus.
    fs::create_dir(dest)?;
    write(dest, "relation", heads)?;
    let root = "{relation:r}｜{{r}-rule:t}".to_string();
    write(dest, "dispatch", [[root.clone(), root]])?;
    for (key, rows) in groups.values() {
        write(dest, key, rows.iter().map(|(a, b)| [a.clone(), b.clone()]))?;
    }
    let result = Engine::from_dir(dest)?;
    let p = result.program()?;
    let checked = p.verify(&result)?;
    assert_eq!(checked, total);
    println!(
        "{}",
        serde_json::json!({"authored_pairs":count,"relations":p.relations(),"transitions":total,"verified_via_reverse":checked})
    );
    Ok(())
}
