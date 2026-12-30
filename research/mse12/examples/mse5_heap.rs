//! Separate allocation experiment. Never link this allocator to a timed probe.
#[allow(dead_code)]
#[path = "../src/bin/mse5/pipeline.rs"]
mod pipeline;
#[allow(dead_code)]
#[path = "../src/bin/mse5/run.rs"]
mod run;
use pipeline::{invalid, Suite, R};
use run::Probe;
use serde_json::json;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    env, io,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

struct Meter;
#[global_allocator]
static HEAP: Meter = Meter;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);

fn allocated(size: usize) {
    let now = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(now, Relaxed);
    CALLS.fetch_add(1, Relaxed);
    BYTES.fetch_add(size, Relaxed);
}

// SAFETY: pointer, layout and size pass through unchanged to the system
// allocator. Recording uses only non-allocating atomics in this serial probe.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            allocated(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            allocated(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        LIVE.fetch_sub(l.size(), Relaxed);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, size) };
        if !q.is_null() {
            LIVE.fetch_sub(l.size(), Relaxed);
            allocated(size);
        }
        q
    }
}

// Each phase starts at its own live baseline. Include the return value in
// both peak and end-of-call readings. Reallocation replaces the old layout.
fn measure<T>(f: impl FnOnce() -> io::Result<T>) -> io::Result<(T, [usize; 5])> {
    let base = LIVE.load(Relaxed);
    PEAK.store(base, Relaxed);
    BYTES.store(0, Relaxed);
    CALLS.store(0, Relaxed);
    let result = f()?;
    Ok((
        result,
        [
            base,
            PEAK.load(Relaxed) - base,
            LIVE.load(Relaxed),
            BYTES.load(Relaxed),
            CALLS.load(Relaxed),
        ],
    ))
}

struct Heap;
impl Probe for Heap {
    type Sample = [usize; 5];
    fn measure<T>(&mut self, f: impl FnOnce() -> R<T>) -> R<(T, Self::Sample)> {
        measure(f)
    }
}
fn main() -> R<()> {
    let count: u64 = env::args()
        .nth(1)
        .unwrap_or_else(|| "21".into())
        .parse()
        .map_err(invalid)?;
    let (suite, load) = measure(|| Suite::load("."))?;
    let mut ids = suite.ids().collect::<Vec<_>>();
    if let Some(only) = env::args().nth(2) {
        ids.retain(|id| *id == only);
    }
    if ids.is_empty() || count == 0 {
        return Err(invalid("empty allocation test"));
    }
    for seed in 0..count {
        for id in &ids {
            let (rec, stats) = run::cycle(&suite, id, seed, 100_000, &mut Heap)?;
            let peak = stats.iter().map(|s| s[0] + s[1]).max().unwrap() - stats[0][0];
            let end = stats[4][2];
            let (fresh, s) = measure(|| suite.solve(&rec.request))?;
            if fresh.table != rec.table || fresh.stats.work != rec.work {
                return Err(invalid("resume mismatch"));
            }
            println!(
                "{}",
                json!({"id":id,"seed":seed,"attempts":rec.attempts,"load":load,
                "extra_peak":peak,"end":end,"phases":stats,"fresh":s,"rows":rec.table.rows.len()})
            );
        }
    }
    Ok(())
}
