//! Read and write the immutable ONTOG03 snapshot interchange format.
//! Offsets and postings are 32-bit little-endian, with one posting per physical row.
use memchr::{memchr, memchr_iter};
use memmap2::Mmap;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::str;

const MAGIC: &[u8] = b"ONTOG03\n";
type Word = [u8; 4];

fn invalid(reason: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason.to_string())
}

fn capacity(n: usize) -> usize {
    let mut p = (n * 5 / 3 + 7) | 1;
    while (3..)
        .step_by(2)
        .take_while(|q| *q <= p / *q)
        .any(|q| p % q == 0)
    {
        p += 2;
    }
    p
}

// Python folds only ASCII bytes for the English bucket. Exact equality is checked later.
#[inline]
pub(crate) fn bucket_hash(s: &str, lane: usize) -> usize {
    let bytes = s.as_bytes();
    let h = if lane == 0 {
        crc32fast::hash(bytes)
    } else if bytes.len() <= 128 {
        let mut lowered = [0u8; 128];
        let buf = &mut lowered[..bytes.len()];
        buf.copy_from_slice(bytes);
        buf.make_ascii_lowercase();
        crc32fast::hash(buf)
    } else {
        crc32fast::hash(&bytes.to_ascii_lowercase())
    } as usize;
    h
}
#[inline]
fn probe(s: &str, lane: usize, size: usize) -> (usize, usize) {
    let h = bucket_hash(s, lane);
    (h % size, 1 + (h >> 16) % (size - 1))
}

/// A .article groups ordinary bilingual pairs into one template. A blank
/// line separates paragraphs. Join *before* parsing so that repeated roles
/// share one draw across the whole document, even with forward references.
fn article(src: &Path, raw: &str) -> io::Result<String> {
    let mut lanes = [Vec::new(), Vec::new()];
    let mut lines = raw.lines().enumerate().peekable();
    let bad = |i| {
        invalid(format!("{}:{i}: expected two nonempty paragraph lines separated from the next pair by a blank line",src.display()))
    };
    while lines.peek().is_some() {
        for lane in &mut lanes {
            let (i, line) = lines.next().ok_or_else(|| bad(raw.lines().count() + 1))?;
            if line.trim().is_empty() {
                return Err(bad(i + 1));
            }
            if line.contains('｜') {
                return Err(invalid(format!(
                    "{}:{}: paragraph separator ｜ is reserved in .article files",
                    src.display(),
                    i + 1
                )));
            }
            lane.push(line);
        }
        if let Some((i, gap)) = lines.next() {
            if !gap.is_empty() {
                return Err(bad(i + 1));
            }
        }
    }
    if lanes[0].is_empty() {
        return Err(bad(1));
    }
    Ok(format!(
        "{}\n{}\n",
        lanes[0].join("｜"),
        lanes[1].join("｜")
    ))
}

fn write_table(src: &Path, out: &mut File, pos: u64) -> io::Result<(Value, u64)> {
    let original = fs::read(src)?;
    let digest = format!("{:x}", Sha256::digest(&original));
    let mut raw = String::from_utf8(original).map_err(invalid)?;
    if raw.contains("\r\n") {
        raw = raw.replace("\r\n", "\n");
    }
    if src.extension().and_then(|x| x.to_str()) == Some("article") {
        raw = article(src, &raw)?;
    }
    if !raw.is_empty() && !raw.ends_with('\n') {
        raw.push('\n');
    }
    let b = raw.as_bytes();
    let n = (memchr_iter(b'\n', b).count() + 1) / 3;
    if n == 0 || b.len() > u32::MAX as usize || !raw.ends_with('\n') {
        return Err(invalid(format!(
            "Empty, oversized or unterminated: {}",
            src.display()
        )));
    }
    let size = capacity(n);
    let mut offsets = Vec::<Word>::with_capacity(n + 1);
    let mut lengths = [BTreeSet::new(), BTreeSet::new()];
    let mut buckets = [vec![[0u8; 4]; size], vec![[0u8; 4]; size]];
    let mut rule = false;
    let mut start = 0;
    for i in 0..n {
        let bad = || invalid(format!("Invalid pair {}:{}", src.display(), 3 * i + 1));
        let a = start + memchr(b'\n', &b[start..]).ok_or_else(bad)?;
        let end = a + 1 + memchr(b'\n', &b[a + 1..]).ok_or_else(bad)?;
        let has_slot = memchr(b'{', &b[start..end]).is_some();
        if i == 0 {
            rule = has_slot;
        } else if rule != has_slot {
            return Err(invalid(format!("Mixed rule/leaf table {}", src.display())));
        }
        offsets.push((start as u32).to_le_bytes());
        if !rule {
            for (lane, value) in [&raw[start..a], &raw[a + 1..end]].into_iter().enumerate() {
                lengths[lane].insert(value.chars().count());
                let (mut k, step) = probe(value, lane, size);
                let bins = &mut buckets[lane];
                while bins[k] != [0; 4] {
                    k = (k + step) % size;
                }
                bins[k] = ((i + 1) as u32).to_le_bytes();
            }
        }
        start = end + 1;
        if start < b.len() {
            if b[start] != b'\n' {
                return Err(bad());
            }
            start += 1;
        }
    }
    if start != b.len() {
        return Err(invalid(format!("Bad trailing record: {}", src.display())));
    }
    offsets.push((start as u32).to_le_bytes());
    let index = pos + b.len() as u64;
    out.write_all(b)?;
    out.write_all(offsets.as_flattened())?;
    if !rule {
        for lane in &buckets {
            out.write_all(lane.as_flattened())?;
        }
    }
    let end = index + 4 * (n as u64 + 1 + if rule { 0 } else { 2 * size as u64 });
    Ok((
        json!({"index":index,"lengths":lengths,"n":n,"pos":pos,
               "rule":rule,"sha256":digest,"size":size}),
        end,
    ))
}

// Only the final stem identifies a table. Moving a source between directories
// cannot introduce a prefix or disambiguate two definitions.
fn table_name(source: &Path) -> io::Result<String> {
    source
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_owned)
        .ok_or_else(|| invalid("Non-UTF8 table stem"))
}

/// Return the same logical table names and paths used to compile a directory.
/// This lets an editor jump to a source without embedding host paths in snapshots.
pub fn sources(directory: &Path) -> io::Result<Vec<(String, std::path::PathBuf)>> {
    let mut files = Vec::new();
    let mut dirs = vec![directory.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                continue;
            }
            let p = entry.path();
            if kind.is_dir() {
                dirs.push(p)
            } else if kind.is_file()
                && matches!(
                    p.extension().and_then(|s| s.to_str()),
                    Some("txt" | "ontog" | "article")
                )
            {
                files.push((table_name(&p)?, p));
            }
        }
    }
    if files.is_empty() {
        return Err(invalid("Empty corpus"));
    }
    // Serialization order must not change when an author reorganizes folders.
    files.sort();
    Ok(files)
}

pub fn build(directory: &Path, target: &Path) -> io::Result<()> {
    build_named(sources(directory)?, target)
}

/// Store exactly the caller-supplied logical names in the snapshot. The
/// paths identify input bytes only. The caller controls serialization order.
pub fn build_named(files: Vec<(String, std::path::PathBuf)>, target: &Path) -> io::Result<()> {
    if files.is_empty() {
        return Err(invalid("Empty corpus"));
    }
    // Never modify a mapped inode. Publish only after a complete, durable write.
    let tmp = target.with_extension(format!("{}.tmp", std::process::id()));
    let mut out = File::create_new(&tmp)?;
    let result = (|| {
        out.write_all(MAGIC)?;
        let mut pos = MAGIC.len() as u64;
        let mut metadata = BTreeMap::new();
        for (name, p) in files {
            if metadata.contains_key(&name) {
                return Err(invalid(format!(
                    "duplicate table {name} at {}",
                    p.display()
                )));
            }
            let (table, next) = write_table(&p, &mut out, pos)?;
            metadata.insert(name, table);
            pos = next;
        }
        // Match json.dumps(ensure_ascii=True, sort_keys=True, separators=(',',':')).
        let text = serde_json::to_string(&metadata).map_err(invalid)?;
        let mut trailer = String::with_capacity(text.len());
        for c in text.encode_utf16() {
            if c >= 127 {
                write!(trailer, "\\u{c:04x}").unwrap();
            } else {
                trailer.push(c as u8 as char);
            }
        }
        let len = u32::try_from(trailer.len()).map_err(invalid)?;
        out.write_all(trailer.as_bytes())?;
        out.write_all(&len.to_le_bytes())?;
        out.sync_all()?;
        drop(out);
        fs::rename(&tmp, target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub struct Table {
    pub kind: String,
    pub n: usize,
    pub lengths: [Vec<usize>; 2],
    pub rule: bool,
    pub cap: bool,
    base: usize,
    index: usize,
    size: usize,
    buckets: usize,
}

#[derive(Clone)]
pub struct Snapshot(std::sync::Arc<Storage>);
impl std::ops::Deref for Snapshot {
    type Target = Storage;
    fn deref(&self) -> &Storage {
        &self.0
    }
}
pub struct Storage {
    pub tables: Vec<Table>,
    map: Mmap,
}

#[inline]
fn word(data: &[u8], off: usize) -> usize {
    u32::from_le_bytes(data[off..off + 4].try_into().unwrap()) as usize
}

#[inline]
fn same(s: &str, value: &str, mode: u8) -> bool {
    if mode == 0 {
        return s == value;
    }
    if !s.is_ascii() {
        return s.chars().count() == value.chars().count() && crate::case(s, mode) == value;
    }
    if s.len() != value.len() {
        return false;
    }
    let mut first = mode == 1;
    s.bytes().zip(value.bytes()).all(|(x, y)| {
        let c = if first {
            x.to_ascii_uppercase()
        } else {
            x.to_ascii_lowercase()
        };
        first = x == b' ';
        c == y
    })
}

// Keep the original family semantics, including ASCII-only bucket folding.
#[inline]
pub(crate) fn family_matches((z, e): (&str, &str), lane: usize, value: &str, mode: u8) -> bool {
    if lane == 0 {
        return z == value;
    }
    if e.is_ascii() || mode == 0 {
        return same(e, value, mode);
    }
    e.eq_ignore_ascii_case(value) && crate::case(e, mode) == value
}
impl Snapshot {
    pub(crate) fn lookup_family(
        &self,
        tab: usize,
        lane: usize,
        value: &str,
        mode: u8,
        hash: usize,
        base: usize,
        out: &mut Vec<usize>,
    ) {
        let t = &self.tables[tab];
        let mut slot = hash % t.size;
        let step = 1 + (hash >> 16) % (t.size - 1);
        let b = t.buckets + 4 * lane * t.size;
        for _ in 0..t.size {
            let id = word(&self.map, b + 4 * slot);
            if id == 0 {
                return;
            }
            if family_matches(self.row(tab, id - 1), lane, value, mode) {
                out.push(base + id - 1)
            }
            slot = (slot + step) % t.size;
        }
        panic!("Corrupt snapshot: no empty hash bucket")
    }

    pub fn open(path: &Path) -> io::Result<Self> {
        Self::load(path, false)
    }

    pub(crate) fn load(path: &Path, namespaced: bool) -> io::Result<Self> {
        let file = File::open(path)?;
        // SAFETY: snapshots are immutable while mapped. Our builder uses atomic replacement,
        // and callers must likewise never truncate or edit the mapped file in place.
        let map = unsafe { Mmap::map(&file) }?;
        let bad = || invalid("Invalid ONTOG03 index");
        if !map.starts_with(MAGIC) || map.len() < MAGIC.len() + 4 {
            return Err(bad());
        }
        let end = map.len() - 4;
        let offset = end.checked_sub(word(&map, end)).ok_or_else(bad)?;
        let meta: BTreeMap<String, Value> =
            serde_json::from_slice(&map[offset..end]).map_err(invalid)?;
        let mut tables = Vec::with_capacity(meta.len());
        let mut ranges = Vec::new();
        for (kind, t) in meta {
            let field = |k: &str| {
                t[k].as_u64()
                    .and_then(|v| usize::try_from(v).ok())
                    .ok_or_else(bad)
            };
            let (n, base, index, size) =
                (field("n")?, field("pos")?, field("index")?, field("size")?);
            let rule = t["rule"].as_bool().ok_or_else(bad)?;
            let lengths: [Vec<usize>; 2] =
                serde_json::from_value(t["lengths"].clone()).map_err(invalid)?;
            if n == 0
                || base >= index
                || index > offset
                || n > (offset - index) / 4
                || size < 2
                || lengths.iter().flatten().any(|&x| x > index - base)
            {
                return Err(bad());
            }
            let buckets = index
                .checked_add((n + 1).checked_mul(4).ok_or_else(bad)?)
                .ok_or_else(bad)?;
            if buckets > offset || (!rule && size > (offset - buckets) / 8) {
                return Err(bad());
            }
            ranges.push((base, if rule { buckets } else { buckets + 8 * size }));
            let instance = if namespaced {
                let (space, local) = kind.rsplit_once('/').ok_or_else(bad)?;
                let (instance, ty) = local.rsplit_once('.').ok_or_else(bad)?;
                if space.is_empty() || instance.is_empty() || ty.is_empty() {
                    return Err(bad());
                }
                instance
            } else {
                kind.as_str()
            };
            let cap = instance.ends_with("name") && !instance.contains("morpheme");
            tables.push(Table {
                kind,
                n,
                base,
                index,
                size,
                buckets,
                rule,
                cap,
                lengths,
            });
        }
        ranges.sort_unstable();
        let mut cursor = MAGIC.len();
        for (a, b) in ranges {
            if a != cursor {
                return Err(bad());
            }
            cursor = b;
        }
        if cursor != offset || tables.is_empty() {
            return Err(bad());
        }
        Ok(Self(std::sync::Arc::new(Storage { tables, map })))
    }

    /// Read the fields without trimming whitespace, including an empty second field.
    #[inline]
    pub fn row(&self, tab: usize, rid: usize) -> (&str, &str) {
        let t = &self.tables[tab];
        assert!(rid < t.n);
        let i = t.index + 4 * rid;
        let (a, b) = (word(&self.map, i), word(&self.map, i + 4));
        assert!(a < b && b <= t.index - t.base, "Corrupt row offsets");
        let pair = &self.map[t.base + a..t.base + b];
        let z = memchr(b'\n', pair).expect("Invalid row");
        let e = z + 1 + memchr(b'\n', &pair[z + 1..]).expect("Invalid second field");
        let s = str::from_utf8(&pair[..e]).expect("Invalid UTF-8 in snapshot");
        (&s[..z], &s[z + 1..])
    }

    pub fn lookup(&self, tab: usize, lane: usize, value: &str, mode: u8) -> Vec<usize> {
        let t = &self.tables[tab];
        assert!(lane < 2 && !t.rule);
        let (mut slot, step) = probe(value, lane, t.size);
        let base = t.buckets + 4 * lane * t.size;
        let mut out = Vec::new();
        for _ in 0..t.size {
            let id = word(&self.map, base + 4 * slot);
            if id == 0 {
                return out;
            }
            let (z, e) = self.row(tab, id - 1);
            if same(if lane == 0 { z } else { e }, value, mode) {
                out.push(id - 1);
            }
            slot = (slot + step) % t.size;
        }
        panic!("Corrupt snapshot: no empty hash bucket")
    }

    pub fn touch(&self) -> usize {
        self.map.iter().step_by(4096).map(|&b| b as usize).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_format_and_atomic_replace() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "ontog-snapshot-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir)?;
        let target = dir.join("snapshot.ogi");
        let names = dir.join("地.txt");
        fs::write(&names, "甲\r\nAb\r\n\r\n甲\r\nAb\r\n\r\n空\r\n\r\n")?;
        fs::write(dir.join("city.txt"), "巧\nQiao \n\n")?;
        build(&dir, &target)?;
        let old = Snapshot::open(&target)?;
        // Reference: Python 0.3 snapshot.build over precisely the above input files.
        assert_eq!(
            format!("{:x}", Sha256::digest(&old.map[..])),
            "222a080980e398f46f9304987162b85d929fee19a514fd8b3f4f387f3f0db0b3"
        );
        assert_eq!(old.lookup(1, 0, "甲", 0), vec![0, 1]);
        assert_eq!(old.lookup(1, 1, "", 0), vec![2]);
        assert_eq!(old.row(0, 0), ("巧", "Qiao "));
        fs::write(&names, "缺行\n")?;
        assert!(build(&dir, &target).is_err());
        assert_eq!(Snapshot::open(&target)?.row(1, 0), ("甲", "Ab"));
        fs::write(&names, "乙\nB\n")?;
        build(&dir, &target)?;
        assert_eq!(Snapshot::open(&target)?.row(1, 0), ("乙", "B"));
        assert_eq!(old.row(1, 0), ("甲", "Ab"));
        drop(old);
        fs::remove_dir_all(dir)
    }
}
