use ontog::{Engine, IndexPolicy, IndexStats, PyRandom};
use std::{
    fmt::Write,
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Barrier,
    },
    thread,
    time::{Duration, Instant},
};

struct Corpus(PathBuf);

impl Drop for Corpus {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn engine(sources: usize, rows_per_source: usize) -> Engine {
    static SERIAL: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "ontog-adaptive11-{}-{}",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    let dir = Corpus(path);
    let write = |file: &str, data: &str| fs::write(dir.0.join(file), data).unwrap();
    let mut parents = String::new();
    // The two homonyms collide in the English bucket but differ in exact spelling.
    let mut cities = String::from("同名\nTwin\n\n同名\ntWIN\n\n");
    for i in 2..rows_per_source {
        writeln!(cities, "城{i}\nCity{i}\n").unwrap();
    }
    for p in 0..sources {
        writeln!(parents, "省{p}\nP{p}\n").unwrap();
        write(&format!("p{p}-city.txt"), &cities);
    }
    write("provence.txt", &parents);
    write(
        "address.txt",
        "{provence:p}/{{p}-city:c}\n{{p}-city:c}/{provence:p}\n",
    );
    write(
        "repeat.txt",
        concat!(
            "{provence:p}/{{p}-city:c}/{{p}-city:b}/{{p}-city:c}\n",
            "{{p}-city:c}/{{p}-city:b}/{{p}-city:c}/{provence:p}\n",
        ),
    );
    Engine::from_dir_with_policy(&dir.0, IndexPolicy::Auto).unwrap()
}

fn stats(g: &Engine, lane: &str) -> IndexStats {
    let all = g.index_stats();
    assert_eq!(all.len(), 2, "both templates share a family");
    all.into_iter().find(|s| s.lane == lane).unwrap()
}

fn check_zh(g: &Engine, id: usize) {
    let f = g.reverse(id, Some("省0/同名"), None).unwrap();
    assert_eq!(f.count().to_string(), "2");
    for (rank, en) in [(0u32, "Twin/P0"), (1, "tWIN/P0")] {
        let t = f.at(&rank.into()).unwrap();
        assert_eq!(g.render(id, &t)[1], en);
    }
}

#[test]
fn generation_is_cold_and_one_request_counts_once_per_lane() {
    let g = engine(8, 4);
    let id = g.id("repeat").unwrap();
    let mut rng = PyRandom::new(123);
    for _ in 0..32 {
        g.draw(id, &mut rng);
        let (pair, trace) = g.traced(id, &mut rng);
        assert_eq!(g.render(id, &trace), pair);
    }
    for lane in ["zh", "en"] {
        let s = stats(&g, lane);
        assert_eq!(s.state, "adaptive");
        assert_eq!((s.cold_requests, s.attempts, s.bytes), (0, 0, 0));
    }

    // Three positions touch the same family. The two c occurrences share one draw.
    let zh = Some("省0/同名/城2/同名");
    let f = g.reverse(id, zh, None).unwrap();
    assert_eq!(f.count().to_string(), "2");
    assert_eq!(f.mass().to_string(), "1/64");
    assert_eq!(stats(&g, "zh").cold_requests, 1);
    assert_eq!(stats(&g, "en").cold_requests, 0);
    let both = g.reverse(id, zh, Some("Twin/City2/Twin/P0")).unwrap();
    assert_eq!(both.count().to_string(), "1");
    assert_eq!(stats(&g, "zh").cold_requests, 2);
    assert_eq!(stats(&g, "en").cold_requests, 1);
}

#[test]
fn promoting_one_language_leaves_the_other_cold() {
    let g = engine(8, 4);
    let id = g.id("address").unwrap();
    let threshold = stats(&g, "zh").threshold;
    assert!(threshold > 1);
    for _ in 1..threshold {
        check_zh(&g, id);
    }
    assert_eq!(stats(&g, "zh").state, "adaptive");
    check_zh(&g, id);
    let zh = stats(&g, "zh");
    assert_eq!(zh.state, "compact");
    assert_eq!(zh.attempts, 1);
    assert!(zh.bytes > 0);
    let en = stats(&g, "en");
    assert_eq!(en.state, "adaptive");
    assert_eq!((en.cold_requests, en.attempts, en.bytes), (0, 0, 0));
    for _ in 0..=en.threshold {
        let f = g.reverse(id, None, Some("Twin/P0")).unwrap();
        assert_eq!(f.count().to_string(), "1");
        assert_eq!(g.render(id, &f.first().unwrap())[1], "Twin/P0");
    }
    assert_eq!(stats(&g, "en").state, "compact");
    assert!(g.reverse(id, None, Some("TWIN/P0")).unwrap().is_empty());
    check_zh(&g, id);
    for lane in ["zh", "en"] {
        let s = stats(&g, lane);
        assert_eq!(s.attempts, 1);
        assert_eq!(s.cold_requests, u64::from(s.threshold));
    }
}

#[test]
fn few_sources_stay_mapped_even_for_many_rows() {
    let g = engine(4, 300);
    let id = g.id("address").unwrap();
    for _ in 0..200 {
        check_zh(&g, id);
    }
    let s = stats(&g, "zh");
    assert_eq!((s.sources, s.rows), (4, 1200));
    assert_eq!(s.state, "mapped");
    assert_eq!((s.threshold, s.attempts, s.bytes), (0, 0, 0));
}

#[test]
fn concurrent_threshold_crossing_publishes_once() {
    let g = engine(16, 72);
    let id = g.id("address").unwrap();
    let s = stats(&g, "zh");
    assert_eq!((s.sources, s.rows), (16, 1152));
    assert!(s.threshold > 1);
    for _ in 1..s.threshold {
        check_zh(&g, id);
    }
    assert_eq!(stats(&g, "zh").attempts, 0);
    let gate = Barrier::new(8);
    // Only the engine is shared. Each worker consumes its own Rc-backed forests.
    thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                gate.wait();
                for _ in 0..8 {
                    check_zh(&g, id);
                }
            });
        }
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let s = stats(&g, "zh");
        if s.state == "compact" {
            assert!(s.bytes > 0);
            break;
        }
        assert!(Instant::now() < deadline, "index did not publish: {s:?}");
        thread::sleep(Duration::from_millis(1));
    }
    check_zh(&g, id);
    assert_eq!(stats(&g, "zh").attempts, 1);
    assert_eq!(stats(&g, "en").cold_requests, 0);
}
