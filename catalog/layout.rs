//! Lossless WD1 <-> v0.0.2 source layout for a whole local source tree.
//! The library's framing reader is the sole parser. No template is evaluated.
#[path = "../research/ontog-kind/src/source.rs"]
mod source;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs, io,
    path::{Path, PathBuf},
};

const KINDS:&str="relation schemeta collect law stack vocabulary article map interval exists predicate maximum scan list once count progression first null set minimum length last head domain construction example issue worksheet";
fn manifest(name: &str) -> bool {
    matches!(
        name,
        "mounts.schemeta" | "libraries.schemeta" | "imports.schemeta"
    )
}
fn invalid(m: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m.into())
}

fn encode(name: &str, body: &str) -> io::Result<String> {
    let mut out = format!("{name} {{\n");
    for line in body.split_terminator('\n') {
        if !line.is_empty() {
            out.push_str("    ");
            let content = line.trim_start_matches([' ', '\t']);
            if content.starts_with('\\')
                && content
                    .trim_start_matches('\\')
                    .trim_end_matches([' ', '\t'])
                    == "}"
            {
                out.push_str(&line[..line.len() - content.len()]);
                out.push('\\');
                out.push_str(content);
            } else {
                out.push_str(line)
            }
        }
        out.push('\n');
    }
    out.push_str("}\n");
    let check = source::parse(&out)?;
    if check.definitions[name] != body {
        return Err(invalid(format!("{name}: cannot preserve exact WD1 bytes")));
    }
    Ok(out)
}

fn insert(files: &mut BTreeMap<String, Vec<u8>>, name: String, data: Vec<u8>) -> io::Result<()> {
    if files.insert(name.clone(), data).is_some() {
        return Err(invalid(format!("conflicting file {name}")));
    }
    Ok(())
}
fn visit<'a>(
    name: &'a str,
    graph: &'a BTreeMap<String, Vec<String>>,
    active: &mut BTreeSet<&'a str>,
    seen: &mut BTreeSet<&'a str>,
) -> io::Result<()> {
    if seen.contains(name) {
        return Ok(());
    }
    if active.len() >= 128 || !active.insert(name) {
        return Err(invalid(format!(
            "cycle or excessive import depth at {name}"
        )));
    }
    for child in graph
        .get(name)
        .ok_or_else(|| invalid(format!("missing sibling {name}")))?
    {
        visit(child, graph, active, seen)?
    }
    active.remove(name);
    seen.insert(name);
    Ok(())
}

fn tree(src: &Path, dst: &Path, pack: bool) -> io::Result<usize> {
    let mut entries = fs::read_dir(src)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(|f| f.file_name());
    let mut files = BTreeMap::new();
    let mut graph = BTreeMap::new();
    let mut count = 0;
    let mut blocks = Vec::new();
    for item in entries {
        let name = item
            .file_name()
            .into_string()
            .map_err(|_| invalid("non-UTF8 path"))?;
        let path = item.path();
        let kind = item.file_type()?;
        if kind.is_dir() {
            let child = dst.join(&name);
            fs::create_dir(&child)?;
            count += tree(&path, &child, pack)?;
            continue;
        }
        if !kind.is_file() {
            return Err(invalid(format!("not a regular file: {}", path.display())));
        }
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        if pack && !manifest(&name) && KINDS.split_whitespace().any(|k| k == ext) {
            let body = fs::read_to_string(&path)?;
            blocks.push(
                encode(&name, &body).map_err(|e| invalid(format!("{}: {e}", path.display())))?,
            );
            count += 1;
        } else if ext == "ontog" {
            if pack || !source::valid_atom(name.strip_suffix(".ontog").unwrap_or("")) {
                return Err(invalid(format!("unexpected module {name}")));
            }
            let module = source::parse(&fs::read_to_string(&path)?)
                .map_err(|e| invalid(format!("{}: {e}", path.display())))?;
            graph.insert(name, module.imports);
            for (key, data) in module.definitions {
                if manifest(&key) {
                    return Err(invalid(format!(
                        "deployment directive inside module: {key}"
                    )));
                }
                insert(&mut files, key, data.into_bytes())?;
                count += 1;
            }
        } else {
            insert(&mut files, name, fs::read(&path)?)?
        }
    }
    let mut seen = BTreeSet::new();
    for name in graph.keys() {
        visit(name, &graph, &mut BTreeSet::new(), &mut seen)?;
    }
    if !blocks.is_empty() {
        let stem = src
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("source")
            .to_ascii_lowercase();
        let module = if source::valid_atom(&stem) {
            &stem
        } else {
            "source"
        };
        insert(
            &mut files,
            format!("{module}.ontog"),
            blocks.join("\n").into_bytes(),
        )?;
    }
    for (name, data) in files {
        fs::write(dst.join(name), data)?;
    }
    Ok(count)
}
fn main() -> io::Result<()> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    if args.len() == 3 && args[0] == "read" {
        let module = source::parse(&fs::read_to_string(&args[1])?)?;
        let key = args[2].to_str().ok_or_else(|| invalid("invalid key"))?;
        let data = module
            .definitions
            .get(key)
            .ok_or_else(|| invalid("unknown definition"))?;
        print!("{data}");
        return Ok(());
    }
    if args.len() != 3 || (args[0] != "pack" && args[0] != "expand") {
        return Err(invalid(
            "usage: layout pack|expand SOURCE NEW_DIRECTORY | read FILE KEY",
        ));
    }
    let src = PathBuf::from(&args[1]);
    let dst = PathBuf::from(&args[2]);
    if !src.symlink_metadata()?.is_dir() {
        return Err(invalid("expected a regular directory"));
    }
    let parent = dst
        .parent()
        .filter(|s| !s.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let existing = parent
        .ancestors()
        .find(|p| p.is_dir())
        .unwrap_or(Path::new("."));
    if existing.canonicalize()?.starts_with(src.canonicalize()?) {
        return Err(invalid("output inside source"));
    }
    fs::create_dir_all(parent)?;
    if parent.canonicalize()?.starts_with(src.canonicalize()?) {
        return Err(invalid("output inside source"));
    }
    fs::create_dir(&dst)?;
    match tree(&src, &dst, args[0] == "pack") {
        Ok(n) => {
            println!("{n} definitions");
            Ok(())
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&dst);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opaque_lines_and_exact_bytes() {
        let body = "{text:piece}\n\n# title\n\n#fff\n\n}\n\n\\}\n\n  \\\\}\n\n{{p}-city:c}｜杭\n";
        let text = encode("places.article", body).unwrap();
        assert_eq!(
            source::parse(&text).unwrap().definitions["places.article"],
            body
        );
        assert!(encode("places.article", "unterminated").is_err());
    }

    #[test]
    fn imports_are_local_and_acyclic() {
        let mut graph = BTreeMap::from([
            ("a".into(), vec!["b".into()]),
            ("b".into(), vec!["a".into()]),
        ]);
        let test = |graph: &BTreeMap<String, Vec<String>>| {
            visit("a", graph, &mut BTreeSet::new(), &mut BTreeSet::new())
        };
        assert!(test(&graph).is_err());
        graph.remove("b");
        assert!(test(&graph).is_err());
        graph.insert("b".into(), Vec::new());
        test(&graph).unwrap();
        assert!(source::parse("{../b.ontog}").is_err());
    }
}
