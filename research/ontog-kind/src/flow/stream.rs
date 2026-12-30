use super::{Mode, Values};
use crate::{bad, Library, Value};
use std::io::{self, BufRead, Read, Write};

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

const CHUNK: usize = 16 * 1024;
const MAX_LINE: u64 = 1024 * 1024;

fn get(reader: &mut impl BufRead, mode: Mode, buf: &mut Vec<u8>) -> io::Result<Option<Value>> {
    buf.clear();
    let media = match mode {
        Mode::Chunks => {
            buf.resize(CHUNK, 0);
            let n = loop {
                match reader.read(buf) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    r => break r?,
                }
            };
            if n == 0 {
                return Ok(None);
            }
            buf.truncate(n);
            "application/octet-stream"
        }
        Mode::Lines => {
            let n = reader.take(MAX_LINE + 1).read_until(b'\n', buf)?;
            if n == 0 {
                return Ok(None);
            }
            if n as u64 > MAX_LINE {
                return Err(bad("line exceeds 1 MiB including delimiter"));
            }
            if buf.last() == Some(&b'\n') {
                buf.pop();
                if buf.last() == Some(&b'\r') {
                    buf.pop();
                }
            }
            std::str::from_utf8(buf).map_err(|_| bad("invalid UTF-8 in lines mode"))?;
            "text/plain"
        }
        _ => return Err(bad("not a stream")),
    };
    Ok(Some(Value {
        media: media.into(),
        bytes: buf.as_slice().into(),
    }))
}

impl Library {
    /// The caller supplies both handles. Ordinary evaluation has neither.
    /// A completed write is irreversible. Never rerun a failed record.
    pub fn run_io(
        &mut self,
        name: &str,
        seed: u64,
        reader: &mut impl BufRead,
        writer: &mut impl Write,
    ) -> io::Result<Stats> {
        let plan = self.plan(name)?;
        if plan.mode == Mode::Program {
            return Err(bad("pure program has no native output"));
        }
        let mut session = self.session(seed);
        let mut stats = Stats::default();
        let mut buf = Vec::new();
        let args = Values::new();
        loop {
            let record = if plan.mode.streaming() {
                let Some(value) = get(reader, plan.mode, &mut buf)? else {
                    break;
                };
                stats.reads += 1;
                Some(value)
            } else {
                None
            };
            // Resolve all values first so a failed constraint cannot print a
            // partial record. A write failure itself cannot be rolled back.
            let outputs = plan
                .effects
                .iter()
                .map(|src| plan.resolve(&mut session, name, src, &args, record.as_ref()))
                .collect::<io::Result<Vec<_>>>()?;
            for data in outputs {
                writer.write_all(&data.bytes)?;
                if plan.mode == Mode::Lines {
                    writer.write_all(b"\n")?;
                }
                writer.flush()?;
                stats.writes += 1;
            }
            let trace = std::mem::take(&mut session.trace);
            stats.calls += trace.calls as u64;
            stats.draws += trace.draws.len() as u64;
            stats.solves += trace.solved.len() as u64;
            stats.hits += trace.hits as u64;
            if !plan.mode.streaming() {
                break;
            }
            // Next event: release every binding but continue the random stream.
            session.calls.clear();
            session.bindings.clear();
        }
        Ok(stats)
    }
}
