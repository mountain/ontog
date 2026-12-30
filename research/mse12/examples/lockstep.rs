//! Stream an initial state, every transition (including completion), then totals.
//! Each block has a one-byte tag and a little-endian u64 payload byte count.
//! Within a table, counts and UTF-8 byte lengths are also little-endian u64.
use ontog_finite::Program;
use ontog_wd1::Table;
use std::io::{self, BufWriter, Write};

fn size(buf: &mut Vec<u8>, n: usize) {
    buf.extend_from_slice(&(n as u64).to_le_bytes());
}

fn cell(buf: &mut Vec<u8>, s: &str) {
    size(buf, s.len());
    buf.extend_from_slice(s.as_bytes());
}

fn table(buf: &mut Vec<u8>, t: &Table) {
    size(buf, t.keys.len());
    for (kind, role) in &t.keys {
        cell(buf, kind);
        cell(buf, role);
    }
    size(buf, t.rows.len());
    for row in &t.rows {
        size(buf, row.len());
        for s in row {
            cell(buf, s);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (name, inputs) = args.split_first().ok_or("missing query")?;
    let bindings = inputs
        .iter()
        .map(|s| s.split_once('=').ok_or("expected role=value"))
        .collect::<Result<Vec<_>, _>>()?;
    let p = Program::load(".")?;
    let mut s = p.start("numbers", name, &bindings)?;
    let mut out = BufWriter::with_capacity(65536, io::stdout().lock());
    let mut buf = Vec::new();
    let mut write = |tag: u8, bytes: &[u8]| -> io::Result<()> {
        out.write_all(&[tag])?;
        out.write_all(&(bytes.len() as u64).to_le_bytes())?;
        out.write_all(bytes)
    };
    let mut done = false;
    loop {
        let names = ["tasks", "bindings", "registers", "returns", "results"];
        for (i, name) in names.iter().enumerate() {
            buf.clear();
            table(&mut buf, s.relation(name)?);
            write(i as u8, &buf)?;
        }
        if done {
            break;
        }
        done = s.advance(1)?;
    }
    let a = s.finish()?;
    buf.clear();
    size(&mut buf, a.table.rows.len());
    size(&mut buf, a.stats.work);
    for counters in [&a.stats.visits, &a.stats.laws, &a.stats.stops] {
        size(&mut buf, counters.len());
        for (name, count) in counters {
            cell(&mut buf, name);
            size(&mut buf, *count);
        }
    }
    write(5, &buf)?;
    out.flush()?;
    Ok(())
}
