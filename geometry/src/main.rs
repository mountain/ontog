//! A question, a proof and a sequence of diagrams share one assignment.
//! Each family supplies its own laws, construction and SVG layers.
mod compile;
mod math;
mod paint;
use compile::{Catalog, Model};
use math::{Numbers, Points};
use ontog::{bound::Bound, Pair, PyRandom};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn text(t: &Bound, n: &Numbers) -> Result<Pair> {
    t.expand(|ty, name| {
        if ty != "n" {
            return Err(format!("unexpected text slot {ty}").into());
        }
        let v = n
            .get(name)
            .ok_or_else(|| format!("no numeric binding for {name}"))?
            .to_string();
        Ok([v.clone(), v])
    })
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
impl Model {
    fn solve(&self, vals: &[i64], other: bool) -> Result<Option<Numbers>> {
        if vals.len() != self.given.len()
            || vals
                .iter()
                .zip(&self.domain)
                .any(|(&v, &(l, h))| v < l || v > h)
        {
            return Ok(None);
        }
        let mut n = self.defaults.clone();
        if other {
            n.extend(self.alternates.get(vals).ok_or("no alternate")?.clone())
        }
        n.extend(self.given.iter().cloned().zip(vals.iter().copied()));
        if !math::solve(&self.ops, &mut n)? {
            return Ok(None);
        }
        if !n.contains_key(&self.result) {
            return Err("target is unbound".into());
        }
        Ok(Some(n))
    }
    fn frames(&self, page: &Bound, n: &Numbers, pts: &Points) -> Result<Vec<String>> {
        let last = self.steps.len();
        let mut frames = Vec::new();
        for stage in 0..=last {
            let mut desc = String::new();
            let mut svg = String::new();
            for (start, t) in &self.layers {
                if *start > stage {
                    continue;
                }
                let [a, b] = t.expand(|ty, k| -> Result<Pair> {
                    let r = paint::project(ty, k, pts, n, stage, last)?;
                    Ok([
                        if ty == "n" || ty == "answer" {
                            r.clone()
                        } else {
                            k.into()
                        },
                        xml(&r),
                    ])
                })?;
                desc.push_str(&a);
                svg.push_str(&b);
                svg.push('\n');
            }
            let [_, frame] = page.expand(|ty, _| -> Result<Pair> {
                Ok(match ty {
                    "title" => self.title.clone().map(|s| xml(&s)),
                    "layers" => [desc.clone(), svg.clone()],
                    _ => return Err("unknown paper slot".into()),
                })
            })?;
            frames.push(frame);
        }
        Ok(frames)
    }
}
impl Catalog {
    fn inverse(&self, z: Option<&str>, e: Option<&str>) -> Result<(usize, Vec<i64>)> {
        let mut hit = None;
        for (i, m) in self.book.iter().enumerate() {
            let f = self.g.reverse(m.qid, z, e)?;
            if let Some(tr) = f.first() {
                if f.count().to_string() != "1" {
                    return Err("ambiguous wording".into());
                }
                let binds = self.g.bindings(m.qid, &tr);
                let vals = m
                    .given
                    .iter()
                    .map(|k| Ok(binds.get(&format!("n:{k}")).ok_or("missing input")?[0].parse()?))
                    .collect::<Result<Vec<_>>>()?;
                if m.solve(&vals, false)?.is_some() {
                    if hit.is_some() {
                        return Err("multiple valid interpretations".into());
                    }
                    hit = Some((i, vals))
                }
            }
        }
        hit.ok_or_else(|| "no consistent template match".into())
    }
    fn record(
        &self,
        m: &Model,
        vals: &[i64],
        n: &Numbers,
        group: usize,
        full: bool,
    ) -> Result<Value> {
        let question = text(&m.question, n)?;
        let read = text(&m.read, n)?;
        let steps = m
            .steps
            .iter()
            .map(|b| text(b, n))
            .collect::<Result<Vec<_>>>()?;
        let [z, e] = &question;
        for (a, b) in [
            (Some(z.as_str()), None),
            (None, Some(e.as_str())),
            (Some(z.as_str()), Some(e.as_str())),
        ] {
            let (i, got) = self.inverse(a, b)?;
            if self.book[i].key != m.key || got != vals {
                return Err("inexact reverse reading".into());
            }
        }
        let points = math::construct(&m.ops, n)?;
        let frames = m.frames(&self.page, n, &points)?;
        let mut data = json!({
            "id": format!("{group:02}-{}", m.key), "group":group, "kind":m.key,
            "title":m.title, "target":m.target, "x":n[&m.result],
            "inputs":vals, "bindings":n, "question":question, "read":read,
            "steps":steps, "svg":frames
        });
        if full {
            data["source"] = json!(m.source)
        }
        if m.alternates.contains_key(vals) {
            let n2 = m.solve(vals, true)?.ok_or("invalid alternate")?;
            if n[&m.result] != n2[&m.result]
                || text(&m.question, &n2)? != question
                || text(&m.read, &n2)? != read
                || m.steps
                    .iter()
                    .map(|b| text(b, &n2))
                    .collect::<Result<Vec<_>>>()?
                    != steps
            {
                return Err("alternate changes mathematical content".into());
            }
            data["variant"] = json!(m.frames(&self.page, &n2, &math::construct(&m.ops, &n2)?)?);
        }
        Ok(data)
    }
    fn audit(&self) -> Result<()> {
        fn visit(
            cat: &Catalog,
            m: &Model,
            prefix: &mut Vec<i64>,
            w: &mut impl Write,
            index: &mut usize,
        ) -> Result<()> {
            if prefix.len() == m.domain.len() {
                if let Some(n) = m.solve(prefix, false)? {
                    *index += 1;
                    let entry = cat.record(m, prefix, &n, *index, false)?;
                    serde_json::to_writer(&mut *w, &entry)?;
                    w.write_all(b"\n")?;
                }
            } else {
                let (lo, hi) = m.domain[prefix.len()];
                for i in lo..=hi {
                    prefix.push(i);
                    visit(cat, m, prefix, w, index)?;
                    prefix.pop();
                }
            }
            Ok(())
        }
        let mut w = std::io::BufWriter::new(std::io::stdout().lock());
        let mut index = 0;
        for m in &self.book {
            visit(self, m, &mut vec![], &mut w, &mut index)?
        }
        w.flush()?;
        Ok(())
    }
    fn sample(&self, seed: u64) -> Result<(usize, Vec<i64>)> {
        let mut rng = PyRandom::new(seed);
        let idx = rng.below(self.book.len());
        let m = &self.book[idx];
        for _ in 0..50000 {
            let v = m
                .domain
                .iter()
                .map(|&(l, h)| l + rng.below((h - l + 1) as usize) as i64)
                .collect::<Vec<_>>();
            if m.solve(&v, false)?.is_some() {
                return Ok((idx, v));
            }
        }
        Err("no admissible input in 50000 independent draws".into())
    }
}
fn save(out: &Path, bank: &[Value]) -> Result<()> {
    fs::create_dir_all(out)?;
    let raw = serde_json::to_string(bank)?;
    fs::write(out.join("bank.json"), &raw)?;
    let page =
        include_str!("../gallery.html").replace("/*__DATA__*/", &raw.replace('<', "\\u003c"));
    fs::write(out.join("index.html"), page)?;
    for folder in ["student", "answer"] {
        fs::create_dir_all(out.join(folder))?
    }
    let mut q = fs::File::create(out.join("student/questions.jsonl"))?;
    let mut s = fs::File::create(out.join("answer/solutions.jsonl"))?;
    for item in bank {
        let id = item["id"].as_str().unwrap();
        let mut imgs = vec![];
        for (key, ext) in [("svg", ""), ("variant", "-alt")] {
            if let Some(pics) = item[key].as_array() {
                let filename = format!("{id}{ext}.svg");
                for (j, pic) in pics.iter().enumerate() {
                    let folder = if j == 0 {
                        "student".into()
                    } else if j + 1 == pics.len() {
                        "answer".into()
                    } else {
                        format!("step{j}")
                    };
                    let dir = out.join(folder);
                    fs::create_dir_all(&dir)?;
                    fs::write(dir.join(&filename), pic.as_str().unwrap())?;
                }
                imgs.push(filename);
            }
        }
        writeln!(
            q,
            "{}",
            json!({"id":id,"question":item["question"],"read":item["read"],"images":imgs})
        )?;
        writeln!(
            s,
            "{}",
            json!({"id":id,"target":item["target"],"steps":item["steps"],"cm":item["x"],"images":imgs})
        )?;
    }
    Ok(())
}
fn run() -> Result<()> {
    let a = env::args().skip(1).collect::<Vec<_>>();
    let mut args = a.iter().map(String::as_str).collect::<Vec<_>>();
    let mut out = PathBuf::from("target/lesson");
    let mut assets = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut templates = None;
    while matches!(args.first(), Some(&"--out" | &"--templates" | &"--assets")) {
        if args.len() < 2 {
            return Err("missing path".into());
        }
        match args[0] {
            "--out" => out = args[1].into(),
            "--assets" => assets = args[1].into(),
            _ => templates = Some(PathBuf::from(args[1])),
        }
        args.drain(0..2);
    }
    if matches!(args.first(), Some(&"--help" | &"-h")) {
        println!("ontog-geo [--assets DIR] [--templates DIR] [--out DIR] [bank | list | sample SEED | one KIND INPUT... | zh TEXT | en TEXT | both ZH EN | audit]");
        return Ok(());
    }
    let dir = templates.unwrap_or_else(|| assets.join("templates"));
    let cat = compile::load(&dir, &assets)?;
    let mut rows = vec![];
    match args.as_slice() {
        ["list"] => {
            for m in &cat.book {
                println!("{}  {}   {:?}", m.key, m.title[0], m.given)
            }
            return Ok(());
        }
        ["audit"] => return cat.audit(),
        [] | ["bank"] => {
            for (i, m) in cat.book.iter().enumerate() {
                for (j, vals) in m.samples.iter().enumerate() {
                    rows.push((j + 1, i, vals.clone()))
                }
            }
            rows.sort_by_key(|r| (r.0, r.1));
        }
        _ => {
            let (i, vals) = match args.as_slice() {
                ["one", k, x @ ..] => (
                    cat.book
                        .iter()
                        .position(|m| m.key == *k)
                        .ok_or("unknown family")?,
                    x.iter()
                        .map(|v| v.parse())
                        .collect::<std::result::Result<_, _>>()?,
                ),
                ["sample", s] => cat.sample(s.parse()?)?,
                ["zh", z] => cat.inverse(Some(z), None)?,
                ["en", e] => cat.inverse(None, Some(e))?,
                ["both", z, e] => cat.inverse(Some(z), Some(e))?,
                _ => return Err("unknown command; see --help".into()),
            };
            rows.push((1, i, vals));
        }
    }
    let mut bank = vec![];
    for (group, i, vals) in rows {
        let m = &cat.book[i];
        let n = m
            .solve(&vals, false)?
            .ok_or_else(|| format!("invalid input for {}: {:?}", m.key, vals))?;
        bank.push(
            cat.record(m, &vals, &n, group, true)
                .map_err(|e| format!("{} {:?}: {e}", m.key, vals))?,
        );
    }
    save(&out, &bank)?;
    println!(
        "{} exercises, {} exact reverse checks. {}",
        bank.len(),
        3 * bank.len(),
        out.join("index.html").display()
    );
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("ontog-geo: {e}");
        std::process::exit(1)
    }
}
