//! Per-family, per-language indexes, published exactly once for an immutable engine.
//! Indexes only store physical row numbers. They never contain traces or random state.
use crate::{
    snapshot::{bucket_hash, Snapshot},
    Engine,
};
use std::{
    io,
    sync::{
        atomic::{
            AtomicBool, AtomicU64,
            Ordering::{AcqRel, Acquire, Relaxed, Release},
        },
        mpsc::{self, SyncSender},
        Arc, OnceLock, Weak,
    },
    time::Instant,
};

#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub enum IndexPolicy {
    #[default]
    Auto,
    Mapped,
    Eager,
}

#[derive(Debug, Clone)]
pub struct IndexStats {
    pub parent: String,
    pub suffix: String,
    pub lane: &'static str,
    pub sources: usize,
    pub rows: usize,
    pub state: &'static str,
    pub threshold: u32,
    pub cold_requests: u64,
    pub bytes: usize,
    pub build_ns: u64,
    pub attempts: u64,
}

// No per-row source vector, even for a million-entry family.
pub(crate) struct Layout {
    pub sources: Vec<(usize, usize)>, // physical table, virtual base
    pub n: usize,
}
impl Layout {
    #[inline]
    pub fn physical(&self, flat: usize) -> (usize, usize) {
        let i = self.sources.partition_point(|&(_, base)| base <= flat);
        let (table, base) = self.sources[i - 1];
        (table, flat - base)
    }
    fn mapped(&self, s: &Snapshot, lane: usize, text: &str, mode: u8) -> Vec<usize> {
        let mut ids = Vec::new();
        let probe = crate::snapshot::bucket_hash(text, lane);
        for &(id, base) in &self.sources {
            s.lookup_family(id, lane, text, mode, probe, base, &mut ids);
        }
        ids
    }
}

// Linked postings. Reverse insertion gives ascending physical row order, including
// duplicate rows; every candidate is checked for actual equality before use.
struct Compact {
    heads: Vec<u32>,
    next: Vec<u32>,
    ns: u64,
}
impl Compact {
    fn new(s: &Snapshot, l: &Layout, lane: usize) -> io::Result<Self> {
        let start = Instant::now();
        if l.n > u32::MAX as usize {
            return Err(io::Error::other("too many rows for 32-bit postings"));
        }
        let vec = || -> io::Result<Vec<u32>> {
            let mut v = Vec::new();
            v.try_reserve_exact(l.n).map_err(io::Error::other)?;
            v.resize(l.n, 0);
            Ok(v)
        };
        let mut heads = vec()?;
        let mut next = vec()?;
        for &(table, base) in l.sources.iter().rev() {
            for j in (0..s.tables[table].n).rev() {
                let pair = s.row(table, j);
                let h = bucket_hash(if lane == 0 { pair.0 } else { pair.1 }, lane) % l.n;
                next[base + j] = heads[h];
                heads[h] = (base + j + 1) as u32;
            }
        }
        Ok(Self {
            heads,
            next,
            ns: start.elapsed().as_nanos() as u64,
        })
    }
    #[inline]
    fn lookup(&self, s: &Snapshot, l: &Layout, lane: usize, text: &str, mode: u8) -> Vec<usize> {
        let mut id = self.heads[bucket_hash(text, lane) % l.n];
        let mut out = vec![];
        while id != 0 {
            let flat = id as usize - 1;
            let (t, j) = l.physical(flat);
            if crate::snapshot::family_matches(s.row(t, j), lane, text, mode) {
                out.push(flat)
            }
            id = self.next[flat];
        }
        out
    }
}
struct State {
    ready: OnceLock<Compact>,
    busy: AtomicBool,
    heat: AtomicU64,
    queries: AtomicU64,
    attempts: AtomicU64,
}
impl State {
    fn new() -> Self {
        Self {
            ready: OnceLock::new(),
            busy: AtomicBool::new(false),
            heat: AtomicU64::new(0),
            queries: AtomicU64::new(0),
            attempts: AtomicU64::new(0),
        }
    }
    fn publish(&self, s: &Snapshot, l: &Layout, lane: usize) -> io::Result<()> {
        self.attempts.fetch_add(1, Relaxed);
        let r = Compact::new(s, l, lane);
        let result = r.map(|idx| {
            let _ = self.ready.set(idx);
        });
        self.busy.store(false, Release);
        result
    }
}
// 30 s half-life in discrete epochs. A low, infrequent trickle cannot
// accumulate forever. Time comes from the monotonic per-engine clock.
fn decay(word: u64, epoch: u32) -> u64 {
    let last = (word >> 32) as u32;
    let age = epoch.saturating_sub(last);
    let prior = (word as u32).checked_shr(age).unwrap_or(0);
    (u64::from(last.max(epoch)) << 32) | u64::from(prior.saturating_add(1))
}
struct Work {
    state: Weak<State>,
    snapshot: Snapshot,
    layout: Arc<Layout>,
    lane: usize,
}
pub(crate) struct Scheduler {
    pub policy: IndexPolicy,
    clock: Instant,
    tx: OnceLock<Option<SyncSender<Work>>>,
}
impl Scheduler {
    pub fn new(policy: IndexPolicy) -> Self {
        Self {
            policy,
            clock: Instant::now(),
            tx: OnceLock::new(),
        }
    }
    // One bounded worker per active engine. No worker for pure draws or tiny indexes.
    fn enqueue(&self, w: Work) -> bool {
        self.tx
            .get_or_init(|| {
                let (tx, rx) = mpsc::sync_channel::<Work>(16);
                std::thread::Builder::new()
                    .name("ontog-index".into())
                    .spawn(move || {
                        while let Ok(task) = rx.recv() {
                            if let Some(slot) = task.state.upgrade() {
                                let _ = slot.publish(&task.snapshot, &task.layout, task.lane);
                            }
                        }
                    })
                    .ok()
                    .map(|_| tx)
            })
            .as_ref()
            .is_some_and(|tx| tx.try_send(w).is_ok())
    }
}
pub(crate) struct Index {
    pub layout: Arc<Layout>,
    lanes: [Arc<State>; 2],
    threshold: u32,
}
impl Index {
    pub(crate) fn new(s: &Snapshot, layout: Layout, policy: IndexPolicy) -> io::Result<Self> {
        let m = layout.sources.len();
        let n = layout.n;
        let mut p = policy;
        if p == IndexPolicy::Auto {
            // Bound cold scatter for large, wide families. Otherwise charge
            // the expected build cost against recent per-language demand.
            if m <= 4 || n > u32::MAX as usize {
                p = IndexPolicy::Mapped
            } else if m >= 512 && n / m <= 256 {
                p = IndexPolicy::Eager
            }
        }
        let threshold = if p == IndexPolicy::Auto {
            n.div_ceil(4 * (m - 2)).clamp(8, 4096) as u32
        } else {
            0
        };
        let ix = Self {
            layout: Arc::new(layout),
            lanes: std::array::from_fn(|_| Arc::new(State::new())),
            threshold,
        };
        if p == IndexPolicy::Eager {
            for lane in 0..2 {
                ix.lanes[lane].publish(s, &ix.layout, lane)?;
            }
        }
        Ok(ix)
    }
    #[inline]
    pub fn tracking(&self, lane: usize) -> bool {
        self.threshold != 0 && self.lanes[lane].ready.get().is_none()
    }
    pub fn observe(&self, g: &Engine, lane: usize) {
        if !self.tracking(lane) {
            return;
        }
        let st = &self.lanes[lane];
        st.queries.fetch_add(1, Relaxed);
        if st.busy.load(Acquire) {
            return;
        }
        let epoch = (g.scheduler.clock.elapsed().as_secs() / 30) as u32;
        let old = st
            .heat
            .fetch_update(Relaxed, Relaxed, |w| Some(decay(w, epoch)))
            .unwrap();
        if (decay(old, epoch) as u32) < self.threshold {
            return;
        }
        if st
            .busy
            .compare_exchange(false, true, AcqRel, Acquire)
            .is_err()
        {
            return;
        }
        if st.ready.get().is_some() {
            st.busy.store(false, Release);
            return;
        }
        if self.layout.n <= 1024 {
            let _ = st.publish(&g.snapshot, &self.layout, lane);
        } else {
            let work = Work {
                state: Arc::downgrade(st),
                snapshot: g.snapshot.clone(),
                layout: self.layout.clone(),
                lane,
            };
            if !g.scheduler.enqueue(work) {
                st.busy.store(false, Release);
            }
        }
    }
    pub fn lookup(&self, s: &Snapshot, lane: usize, text: &str, mode: u8) -> Vec<usize> {
        if let Some(joint) = self.lanes[lane].ready.get() {
            joint.lookup(s, &self.layout, lane, text, mode)
        } else {
            self.layout.mapped(s, lane, text, mode)
        }
    }
    pub fn stats(&self, parent: &str, suffix: &str, lane: usize) -> IndexStats {
        let st = &self.lanes[lane];
        let busy = st.busy.load(Acquire);
        let built = st.ready.get();
        IndexStats {
            parent: parent.into(),
            suffix: suffix.into(),
            lane: ["zh", "en"][lane],
            sources: self.layout.sources.len(),
            rows: self.layout.n,
            state: if built.is_some() {
                "compact"
            } else if busy {
                "building"
            } else if self.threshold != 0 {
                "adaptive"
            } else {
                "mapped"
            },
            threshold: self.threshold,
            cold_requests: st.queries.load(Relaxed),
            attempts: st.attempts.load(Relaxed),
            bytes: built.map_or(0, |idx| 4 * (idx.heads.capacity() + idx.next.capacity())),
            build_ns: built.map_or(0, |idx| idx.ns),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::decay;
    #[test]
    fn decaying_score() {
        let mut score = 0;
        for i in 0..32 {
            score = decay(score, i);
            assert_eq!(score as u32, 1)
        }
        let mut x = 0;
        for _ in 0..32 {
            x = decay(x, 1);
        }
        assert_eq!(decay(x, 4) as u32, 5);
        assert_eq!(decay(x, 99) as u32, 1);
    }
}
