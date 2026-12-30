//! Read a stable, host-supplied deployment tree into an ordered catalog.
//! Physical paths stay in diagnostics. References are always logical names.
use crate::{invalid, Table};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

const LIBRARIES: &str = "libraries.schemeta";
const MOUNTS: &str = "mounts.schemeta";
const IMPORTS: &str = "imports.schemeta";

#[derive(Clone, Debug)]
pub struct Source {
    pub space: String,
    pub instance: String,
    pub kind: String,
    pub path: PathBuf,
    pub text: String,
}
impl Source {
    pub fn id(&self) -> String {
        format!("{}/{}.{}", self.space, self.instance, self.kind)
    }
}

pub fn valid_atom(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !matches!(s, "con" | "prn" | "aux" | "nul")
        && !matches!(
            s.as_bytes(),
            [b'c', b'o', b'm', b'1'..=b'9'] | [b'l', b'p', b't', b'1'..=b'9']
        )
}

pub fn valid_space(s: &str) -> bool {
    s.split('/').all(valid_atom)
}

fn read(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))
}

fn directory(path: &Path) -> io::Result<()> {
    // symlink_metadata rejects a link at the component currently being checked.
    // Check each component before appending the next one.
    if !fs::symlink_metadata(path)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?
        .is_dir()
    {
        return Err(invalid(format!(
            "expected a real directory: {}",
            path.display()
        )));
    }
    Ok(())
}

fn deployment(root: &Path) -> io::Result<PathBuf> {
    if root.as_os_str().is_empty() {
        return Err(invalid("empty deployment path"));
    }
    let mut path = PathBuf::new();
    for component in std::env::current_dir()?.join(root).components() {
        path.push(component.as_os_str());
        if !matches!(component, std::path::Component::Prefix(_)) {
            directory(&path)?;
        }
    }
    fs::canonicalize(path)
}

fn resolve(root: &Path, relative: &str) -> io::Result<PathBuf> {
    if relative == "." {
        return Ok(root.to_owned());
    }
    let mut path = root.to_owned();
    // Parse the portable spelling first. Path::components() alone would erase
    // embedded "." and empty segments and accept different inputs on Unix.
    for part in relative.split('/') {
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || part.contains(['\\', ':'])
            || part.chars().any(char::is_control)
        {
            return Err(invalid(format!("invalid relative directory {relative:?}")));
        }
        path.push(part);
        directory(&path)?;
    }
    let path = fs::canonicalize(path)?;
    if !path.starts_with(root) {
        return Err(invalid(format!("mount outside deployment {relative:?}")));
    }
    Ok(path)
}

fn mounts(root: &Path) -> io::Result<BTreeMap<String, PathBuf>> {
    let manifest = root.join(MOUNTS);
    match fs::symlink_metadata(&manifest) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Ok(BTreeMap::from([("main".into(), root.to_owned())]))
        }
        Err(e) => return Err(e),
        Ok(m) if !m.is_file() => return Err(invalid("mounts.schemeta must be a regular file")),
        _ => {}
    }
    let table = Table::parse(MOUNTS, &read(&manifest)?)?;
    let n = table.index("space")?;
    let d = table.index("root")?;
    if table.keys.len() != 2
        || table.keys[n].0 != "namespace"
        || table.keys[d].0 != "directory"
        || table.rows.is_empty()
    {
        return Err(invalid(
            "expected nonempty {namespace:space}｜{directory:root} in mounts.schemeta",
        ));
    }
    let mut out = BTreeMap::<String, PathBuf>::new();
    for row in table.rows {
        let name = &row[n];
        if !valid_space(name) {
            return Err(invalid(format!("invalid namespace {name:?}")));
        }
        let path = resolve(root, &row[d])?;
        for (other, dir) in &out {
            if other == name || dir.starts_with(&path) || path.starts_with(dir) {
                return Err(invalid(format!(
                    "conflicting mounts {other} at {} and {name} at {}",
                    dir.display(),
                    path.display()
                )));
            }
        }
        out.insert(name.clone(), path);
    }
    Ok(out)
}

// Only the final filename supplies the instance and kind. All directory
// components below a mount are physical organization, irrespective of spelling.
fn instance_kind(file: &Path, name: &str) -> io::Result<(String, String)> {
    let bad = || {
        invalid(format!(
            "expected portable instance.kind at {}",
            file.display()
        ))
    };
    let (instance, kind) = name.split_once('.').ok_or_else(bad)?;
    if !valid_atom(&instance.to_ascii_lowercase()) || !valid_atom(&kind.to_ascii_lowercase()) {
        return Err(bad());
    }
    Ok((instance.to_owned(), kind.to_owned()))
}

pub fn scan(root: &Path) -> io::Result<Vec<Source>> {
    let root = deployment(root)?;
    let sources = collect(&root)?;
    if let Some(text) = pin_file(&root)? {
        crate::library::check(&text, &sources)?
    }
    Ok(sources)
}
fn pin_file(root: &Path) -> io::Result<Option<String>> {
    let path = root.join(LIBRARIES);
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
        Ok(m) if !m.is_file() => Err(invalid("libraries.schemeta must be a regular file")),
        Ok(_) => Ok(Some(read(&path)?)),
    }
}
pub fn inspect_digests(root: &Path) -> io::Result<BTreeMap<String, String>> {
    let root = deployment(root)?;
    pin_file(&root)?;
    Ok(crate::library::digests(&collect(&root)?))
}
fn collect(root: &Path) -> io::Result<Vec<Source>> {
    let mut catalog = BTreeMap::<String, Source>::new();
    for (space, dir) in mounts(root)? {
        let previous = catalog.len();
        let mut pending = vec![dir.clone()];
        while let Some(parent) = pending.pop() {
            let mut entries = fs::read_dir(&parent)?.collect::<io::Result<Vec<_>>>()?;
            entries.sort_by_key(|e| e.file_name());
            for entry in entries {
                let path = entry.path();
                if entry.file_name().as_encoded_bytes().starts_with(b".")
                    || path == root.join(MOUNTS)
                    || path == root.join(LIBRARIES)
                {
                    continue;
                }
                let ty = entry.file_type()?;
                if ty.is_dir() {
                    pending.push(path);
                    continue;
                }
                if !ty.is_file() {
                    return Err(invalid(format!(
                        "link or special file in mount: {}",
                        path.display()
                    )));
                }
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .ok_or_else(|| invalid(format!("non-UTF8 filename at {}", path.display())))?;
                if name == IMPORTS && parent != dir {
                    return Err(invalid(format!(
                        "imports.schemeta belongs at the mount root: {}",
                        path.display()
                    )));
                }
                let (instance, kind) = instance_kind(&path, name)?;
                let source = Source {
                    space: space.clone(),
                    instance,
                    kind,
                    path,
                    text: String::new(),
                };
                // Compare folded names before rejecting uppercase so a
                // collision on a case-sensitive host can report both sources.
                let key = source.id().to_ascii_lowercase();
                if let Some(old) = catalog.get(&key) {
                    return Err(invalid(format!(
                        "duplicate {key} at {} and {}",
                        old.path.display(),
                        source.path.display()
                    )));
                }
                catalog.insert(key, source);
            }
        }
        if catalog.len() == previous {
            return Err(invalid(format!("empty namespace {space}")));
        }
    }
    let mut sources = Vec::with_capacity(catalog.len());
    for (key, mut source) in catalog {
        if key != source.id() {
            return Err(invalid(format!(
                "expected lowercase name at {}",
                source.path.display()
            )));
        }
        source.text = read(&source.path)?;
        sources.push(source);
    }
    Ok(sources)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Tree(PathBuf);
    impl Tree {
        fn new() -> Self {
            static UNIQUE: AtomicUsize = AtomicUsize::new(0);
            let tmp = std::env::temp_dir().canonicalize().unwrap();
            let path = tmp.join(format!(
                "ontog-mount-{}-{}",
                std::process::id(),
                UNIQUE.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn write(&self, name: &str, text: &str) {
            let file = self.0.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        fn manifest(&self, body: &str) {
            self.write(
                MOUNTS,
                &format!("{{namespace:space}}｜{{directory:root}}\n\n{body}"),
            );
        }
        fn ids(&self) -> Vec<String> {
            scan(&self.0).unwrap().iter().map(Source::id).collect()
        }
    }
    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn portable_logical_names() {
        assert!(valid_space("china/east-2/zh"));
        for s in [
            "", "/bad", "bad/", "a//b", "A", "x.y", "..", "a b", "a--b", "-b", "a-", "nul", "aux",
            "con", "prn", "com1", "lpt9", "中文",
        ] {
            assert!(!valid_space(s), "{s}");
        }
    }

    #[test]
    fn default_space_and_explicit_dot() {
        let t = Tree::new();
        t.write("a 中文/province.vocabulary", "甲");
        t.write("b/province.article", "乙");
        t.write(".git/config", "ignored");
        t.write(".hidden", "ignored");
        t.write("@/jiangsu/suzhou/district.vocabulary", "丙");
        assert_eq!(
            t.ids(),
            [
                "main/district.vocabulary",
                "main/province.article",
                "main/province.vocabulary"
            ]
        );
        t.manifest("cn\n.");
        assert_eq!(
            t.ids(),
            [
                "cn/district.vocabulary",
                "cn/province.article",
                "cn/province.vocabulary"
            ]
        );
    }

    #[test]
    fn relocation_and_order_are_invisible() {
        let t = Tree::new();
        t.write("地名 中国/db/item.relation", "杭州");
        t.write("next/item.relation", "rain");
        t.write("next/imports.schemeta", "one");
        t.manifest("weather\nnext\n\ngeo/cn\n地名 中国");
        let values = || {
            scan(&t.0)
                .unwrap()
                .into_iter()
                .map(|s| (s.id(), s.text))
                .collect::<Vec<_>>()
        };
        let old = values();
        assert_eq!(old[0], ("geo/cn/item.relation".into(), "杭州".into()));
        assert_eq!(old[1].0, "weather/imports.schemeta");
        assert_eq!(old[2].0, "weather/item.relation");
        fs::rename(t.0.join("地名 中国"), t.0.join("relocated")).unwrap();
        t.manifest("geo/cn\nrelocated\n\nweather\nnext");
        assert_eq!(values(), old);
    }

    #[test]
    fn no_path_tricks_or_overlaps() {
        let t = Tree::new();
        t.write("store/area/a.b", "one");
        t.write("other/a.b", "two");
        for bad in [
            "",
            "wrong/name!\nstore",
            "a\n../store",
            "a\n/store",
            "a\nC:/store",
            "a\nstore/",
            "a\nstore//area",
            "a\nstore/.",
            "a\nstore/..",
            "a\nstore\\area",
            "a\nstore\n\na\nother",
            "a\nstore\n\nb\nstore",
            "a\nstore\n\nb\nstore/area",
            "a\nstore/area\n\nb\nstore",
        ] {
            t.manifest(bad);
            assert!(scan(&t.0).is_err(), "{bad}");
        }
    }

    #[test]
    fn names_cannot_shadow_each_other() {
        let t = Tree::new();
        t.write("@/jiangsu/suzhou/district.vocabulary", "A");
        t.write("jiangsu-suzhou-district.vocabulary", "B");
        assert_eq!(
            t.ids(),
            [
                "main/district.vocabulary",
                "main/jiangsu-suzhou-district.vocabulary"
            ]
        );
        t.write("other/district.vocabulary", "C");
        let e = scan(&t.0).unwrap_err().to_string();
        assert!(
            e.contains("duplicate main/district.vocabulary")
                && e.contains("jiangsu")
                && e.contains("other")
        );
        let t = Tree::new();
        t.write("first/name.kind", "A");
        t.write("second/Name.kind", "B");
        let e = scan(&t.0).unwrap_err().to_string();
        assert!(e.contains("first") && e.contains("second"));
    }

    #[test]
    fn reject_nonportable_sources() {
        for bad in [
            "Name.kind",
            "a.b.c",
            "README",
            "path/imports.schemeta",
            "aux.item",
            "bad!.kind",
        ] {
            let t = Tree::new();
            t.write(bad, "data");
            assert!(scan(&t.0).is_err(), "{bad}");
        }
        let t = Tree::new();
        fs::write(t.0.join("a.item"), [255u8]).unwrap();
        assert!(scan(&t.0).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn never_follow_links() {
        use std::os::unix::fs::symlink;
        let t = Tree::new();
        t.write("real/store/a.b", "one");
        symlink(t.0.join("real"), t.0.join("linked")).unwrap();
        assert!(scan(&t.0).is_err());
        assert!(scan(&t.0.join("linked/store")).is_err());
        t.manifest("x\nlinked/store");
        assert!(scan(&t.0).is_err());
        t.manifest("x\nreal");
        symlink(t.0.join("real/store/a.b"), t.0.join("real/other.item")).unwrap();
        assert!(scan(&t.0).is_err());
        let m = Tree::new();
        symlink(t.0.join(MOUNTS), m.0.join(MOUNTS)).unwrap();
        assert!(scan(&m.0).is_err());
    }
}
