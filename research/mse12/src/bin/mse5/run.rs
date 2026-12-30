//! The wall-clock and allocation probes run the same five operations in separate binaries.
use super::pipeline::*;
use ontog::{Pair, PyRandom};
use ontog_wd1::Table;
use serde_json::{json, Value};
use std::{collections::BTreeMap, time::Instant};

pub trait Probe {
    type Sample;
    fn measure<T>(&mut self, op: impl FnOnce() -> R<T>) -> R<(T, Self::Sample)>;
}
pub struct Clock;
impl Probe for Clock {
    type Sample = u128;
    fn measure<T>(&mut self, op: impl FnOnce() -> R<T>) -> R<(T, u128)> {
        let start = Instant::now();
        let out = op()?;
        Ok((out, start.elapsed().as_nanos()))
    }
}
pub fn params(r: &Request) -> BTreeMap<&str, i64> {
    r.params
        .iter()
        .map(|(k, v)| (k.as_str(), v.parse().unwrap()))
        .collect()
}
pub fn rows(t: &Table) -> R<Vec<Vec<i64>>> {
    t.rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|v| v.parse::<i64>().map_err(invalid))
                .collect()
        })
        .collect()
}
pub const PHASES: [&str; 5] = ["construct", "parse", "solve_remaining", "answer", "verify"];
pub struct Record {
    pub question: Pair,
    pub request: Request,
    pub attempts: usize,
    pub entered: usize,
    pub prefix_cuts: usize,
    pub skipped_slots: usize,
    pub work: usize,
    pub table: Table,
    pub answer: Pair,
}
impl Record {
    pub fn value(&self, suite: &Suite, seed: u64) -> R<Value> {
        Ok(
            json!({"id":suite.name(&self.request),"seed":seed,"attempts":self.attempts,
            "entered":self.entered,"prefix_cuts":self.prefix_cuts,"skipped_slots":self.skipped_slots,"work":self.work,"params":params(&self.request),
            "question":self.question,"answer":self.answer,"rows":rows(&self.table)?,
            "verified":true}),
        )
    }
}
pub fn cycle<M: Probe>(
    suite: &Suite,
    id: &str,
    seed: u64,
    cap: usize,
    m: &mut M,
) -> R<(Record, [M::Sample; 5])> {
    let (d, c) = m.measure(|| suite.construct(id, seed, cap))?;
    let (r, p) = m.measure(|| suite.parse(both(&d.pair)))?;
    if r != d.request {
        return Err(invalid("question did not round-trip"));
    }
    let (t, s) = m.measure(|| suite.finish(&r, d.session))?;
    let (a, w) = m.measure(|| suite.answer(&r, &t.table))?;
    let (ok, v) = m.measure(|| suite.verify(both(&d.pair), both(&a)))?;
    if !ok {
        return Err(invalid("answer failed independent text re-entry"));
    }
    Ok((
        Record {
            question: d.pair,
            request: r,
            attempts: d.attempts,
            entered: d.entered,
            prefix_cuts: d.prefix_cuts,
            skipped_slots: d.skipped_slots,
            work: t.stats.work,
            table: t.table,
            answer: a,
        },
        [c, p, s, w, v],
    ))
}
pub fn raw(suite: &Suite, id: &str, count: usize) -> R<f64> {
    let mut rng = PyRandom::new(123);
    let t = Instant::now();
    for _ in 0..count {
        std::hint::black_box(suite.raw(id, &mut rng)?);
    }
    Ok(t.elapsed().as_nanos() as f64 / count as f64)
}
