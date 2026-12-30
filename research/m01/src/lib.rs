//! M0.1. One typed, simultaneous application. No proof search or recursive expansion.
use ontog::PyRandom;
use ontog_l1::Sets;
use ontog_wd1::Table;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Error, ErrorKind, Result},
    path::Path,
};
mod apply;
pub use apply::Binding;
mod link;
mod pattern;
use pattern::{canonical, Pattern};

fn bad(s: impl ToString) -> Error {
    Error::new(ErrorKind::InvalidData, s.to_string())
}
type Row = Vec<String>;
fn lookup<'a, T>(m: &'a BTreeMap<String, T>, name: &str) -> Result<&'a T> {
    m.get(name)
        .ok_or_else(|| bad(format!("unknown name {name}")))
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Work {
    pub visits: usize,
    pub tokens: usize,
    pub obligations: usize,
    pub fills: usize,
}

#[derive(Debug)]
pub struct Report {
    pub valid: bool,
    pub output: Option<String>,
    pub reason: String,
    pub witness: BTreeMap<String, String>,
    pub work: Work,
}
impl Report {
    /// The conclusion can be passed on as a WD1 relation, including its typecode at 0.
    pub fn sequence(&self) -> Option<Table> {
        let text = self.output.as_ref()?;
        Some(Table {
            keys: vec![
                ("integer".into(), "position".into()),
                ("symbol".into(), "symbol".into()),
            ],
            rows: text
                .split_ascii_whitespace()
                .enumerate()
                .map(|(n, s)| vec![n.to_string(), s.into()])
                .collect(),
        })
    }
}

pub struct Machine {
    sets: Sets,
    patterns: BTreeMap<String, Pattern>,
    maps: BTreeMap<String, Vec<(String, String)>>,
    images: BTreeMap<String, String>,
    cases: BTreeMap<String, Row>,
    contexts: BTreeMap<String, Vec<Vec<String>>>,
    checks: Vec<Row>,
    occurrences: String,
    inputs: BTreeMap<String, Table>,
    draws: BTreeMap<String, (String, usize, Vec<String>)>,
}

impl Machine {
    pub fn check(&self, name: &str) -> Result<Report> {
        let case = lookup(&self.cases, name)?;
        let mut args = vec![];
        for (formal, image) in lookup(&self.maps, &case[2])? {
            args.push((formal.as_str(), lookup(&self.images, image)?.as_str()));
        }
        self.apply(&case[1], &case[3], &args)
    }
    pub fn verify(&self, name: &str, claim: &str) -> Result<Report> {
        let mut r = self.check(name)?;
        if r.valid && r.output.as_ref() != Some(&canonical(claim)) {
            r.valid = false;
            r.reason = "claim-mismatch".into();
            r.witness.insert("derived".into(), r.output.take().unwrap());
        }
        Ok(r)
    }

    /// One native trace per proposal. Rejection always discards the entire trace.
    pub fn draw(&self, pattern: &str, rng: &mut PyRandom, limit: usize) -> Result<(Report, usize)> {
        let (context, id, tags) = lookup(&self.draws, pattern)?;
        let engine = self.sets.bundle().engine()?;
        let slots = &lookup(&self.patterns, pattern)?.slots.rows;
        for attempt in 1..=limit {
            let (native, trace) = engine.traced(*id, rng);
            let values = engine.bindings(*id, &trace);
            if values.len() != slots.len() {
                return Err(bad("proposal signature mismatch"));
            }
            let mut images = vec![];
            for (slot, key) in slots.iter().zip(tags) {
                images.push(format!("{} {}", slot[1], lookup(&values, key)?[0]));
            }
            let args = slots
                .iter()
                .zip(&images)
                .map(|(s, i)| (s[0].as_str(), i.as_str()))
                .collect::<Vec<_>>();
            let r = self.apply(pattern, context, &args)?;
            if r.valid {
                if r.output.as_ref() != Some(&canonical(&native[0])) {
                    return Err(bad("proposal and conclusion differ"));
                }
                return Ok((r, attempt));
            }
        }
        Err(bad("proposal budget exhausted"))
    }
}
