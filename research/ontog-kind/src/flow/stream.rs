use super::{machine::Action, Values};
use crate::{bad, Library, Value};
use std::{
    collections::VecDeque,
    io::{self, BufRead, Write},
};

/// Host-level effects, not counts of OS syscalls. No history grows with input.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Stats {
    pub reads: u64,
    pub writes: u64,
    pub calls: u64,
    pub draws: u64,
    pub solves: u64,
    pub hits: u64,
}

// One successful read or one borrowed span. Only the transition relation
// can ask for another span. Never consume a byte past a matched delimiter.
fn get(
    reader: &mut impl BufRead,
    buf: &mut Vec<u8>,
    until: Option<u8>,
    limit: usize,
) -> io::Result<&'static str> {
    let Some(delimiter) = until else {
        debug_assert!(buf.is_empty());
        buf.resize(limit, 0);
        let n = loop {
            match reader.read(buf) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                r => break r?,
            }
        };
        buf.truncate(n);
        return Ok(if n == 0 { "eof" } else { "piece" });
    };
    let block = loop {
        match reader.fill_buf() {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            r => break r?,
        }
    };
    let remaining = limit
        .checked_sub(buf.len())
        .ok_or_else(|| bad("receive limit exceeded"))?;
    if block.is_empty() {
        return Ok(if buf.is_empty() { "eof" } else { "tail" });
    }
    let span = &block[..block.len().min(remaining + 1)];
    let end = span.iter().position(|&byte| byte == delimiter);
    let used = end.map_or(span.len(), |i| i + 1);
    if used > remaining {
        reader.consume(used);
        return Err(bad(format!(
            "record exceeds {limit} bytes including delimiter"
        )));
    }
    buf.extend_from_slice(&span[..end.unwrap_or(used)]);
    reader.consume(used);
    Ok(if end.is_some() { "boundary" } else { "piece" })
}

impl Library {
    /// The caller supplies both handles. Ordinary evaluation has neither.
    pub fn run_io(
        &mut self,
        name: &str,
        seed: u64,
        reader: &mut impl BufRead,
        writer: &mut impl Write,
    ) -> io::Result<Stats> {
        self.run_io_observed(name, seed, reader, writer, |_, _, _, _| {})
    }

    /// Report each completed transition (from, action, event, to) immediately.
    /// No history is retained. A write failure never replays the record.
    pub fn run_io_observed(
        &mut self,
        name: &str,
        seed: u64,
        reader: &mut impl BufRead,
        writer: &mut impl Write,
        mut observe: impl FnMut(&str, &str, &str, &str),
    ) -> io::Result<Stats> {
        let plan = self.plan(name)?;
        let driver = &plan.driver;
        let machine = driver
            .machine
            .as_ref()
            .ok_or_else(|| bad("pure program has no native output"))?;
        let mut session = self.session(seed);
        let mut stats = Stats::default();
        let mut buf = Vec::new();
        let args = Values::new();
        let mut pending = VecDeque::<Value>::new();
        let mut pc = Some(machine.start);
        while let Some(idx) = pc {
            let step = &machine.steps[idx];
            let event = match step.action {
                Action::Get { until, limit } => get(reader, &mut buf, until, limit)?,
                Action::Resolve { trim } => {
                    if trim.is_some() && buf.last() == trim.as_ref() {
                        buf.pop();
                    }
                    let record = if driver.reads() {
                        let media = if driver.input == "text" {
                            std::str::from_utf8(&buf)
                                .map_err(|_| bad("invalid UTF-8 in text input"))?;
                            "text/plain"
                        } else {
                            "application/octet-stream"
                        };
                        stats.reads += 1;
                        Some(Value {
                            media: media.into(),
                            bytes: buf.as_slice().into(),
                        })
                    } else {
                        None
                    };
                    // Stage all sinks. A failed constraint publishes nothing
                    // from this record, even if an earlier sink was ready.
                    debug_assert!(pending.is_empty());
                    for src in &plan.effects {
                        pending.push_back(plan.resolve(
                            &mut session,
                            name,
                            src,
                            &args,
                            record.as_ref(),
                        )?);
                    }
                    buf.clear();
                    let trace = std::mem::take(&mut session.trace);
                    stats.calls += trace.calls as u64;
                    stats.draws += trace.draws.len() as u64;
                    stats.solves += trace.solved.len() as u64;
                    stats.hits += trace.hits as u64;
                    // Release occurrence-local choices. Preserve the RNG.
                    session.calls.clear();
                    session.bindings.clear();
                    "ready"
                }
                Action::Put { append } => {
                    let data = pending
                        .pop_front()
                        .ok_or_else(|| bad("empty output queue"))?;
                    writer.write_all(&data.bytes)?;
                    if let Some(b) = append {
                        writer.write_all(&[b])?;
                    }
                    writer.flush()?;
                    stats.writes += 1;
                    if pending.is_empty() {
                        "done"
                    } else {
                        "more"
                    }
                }
            };
            pc = step.next[event];
            observe(
                &step.name,
                &step.operation,
                event,
                pc.map_or("stop", |j| machine.steps[j].name.as_str()),
            );
        }
        Ok(stats)
    }
}
