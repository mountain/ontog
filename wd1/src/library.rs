//! A local deployment can pin every package without teaching the template
//! evaluator about Git, downloads or the host's package cache.
use crate::{invalid, mount::Source, Table};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

pub fn digests(sources: &[Source]) -> BTreeMap<String, String> {
    // scan() has already ordered these by the qualified UTF-8 name.
    let mut state = BTreeMap::new();
    for src in sources {
        let h = state
            .entry(src.space.clone())
            .or_insert_with(|| Sha256::new_with_prefix(b"OntoG WD1\n"));
        for bytes in [src.id().as_bytes(), src.text.as_bytes()] {
            h.update((bytes.len() as u64).to_be_bytes());
            h.update(bytes);
        }
    }
    state
        .into_iter()
        .map(|(k, h)| (k, format!("sha256:{:x}", h.finalize())))
        .collect()
}

pub fn check(text: &str, sources: &[Source]) -> io::Result<()> {
    let t = Table::parse("libraries.schemeta", text)?;
    let mut remaining = digests(sources);
    let mut seen = BTreeSet::new();
    let fields = [
        ("namespace", "space"),
        ("library", "origin"),
        ("revision", "revision"),
        ("digest", "digest"),
    ];
    if t.keys.len() != fields.len()
        || fields
            .into_iter()
            .any(|(ty, role)| !t.keys.iter().any(|(k, r)| k == ty && r == role))
    {
        return Err(invalid("invalid libraries.schemeta header"));
    }
    for row in &t.rows {
        let s = &row[t.index("space")?];
        if !seen.insert(s) {
            return Err(invalid(format!("duplicate library pin for {s}")));
        }
        let want = remaining
            .remove(s)
            .ok_or_else(|| invalid(format!("unmounted library {s}")))?;
        let rev = &row[t.index("revision")?];
        let origin = &row[t.index("origin")?];
        if origin.trim() != origin || rev.trim() != rev || rev == "*" {
            return Err(invalid(format!("invalid library pin for {s}")));
        }
        if row[t.index("digest")?] != want {
            return Err(invalid(format!(
                "library content mismatch for {s} ({origin}, {rev})"
            )));
        }
    }
    if let Some((s, _)) = remaining.first_key_value() {
        return Err(invalid(format!("missing library pin for {s}")));
    }
    Ok(())
}
