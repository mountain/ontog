//! Separate allocation experiment. Never link this allocator to a timed probe.
use ontog_finite::Program;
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

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [name, role, value] = args.as_slice() else {
        panic!("use probe_heap name role value")
    };
    let (p, load) = measure(|| Program::load("."))?;
    let run = || p.run("numbers", name, &[(role, value)]);
    let (expected, first) = measure(run)?;
    for _ in 0..3 {
        assert_eq!(run()?.table, expected.table);
    }
    let (answer, warm) = measure(run)?;
    assert_eq!(answer.table, expected.table);
    println!(
        "{}",
        json!({"load":load,"first":first,"warm":warm,
        "keys":answer.table.keys,"rows":answer.table.rows})
    );
    Ok(())
}
