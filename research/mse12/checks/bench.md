# Four-digit experiment

Use `bash fib-bench.sh` on Linux. The report used logical CPU 3. The script
builds a disposable, unpinned deployment from the same files, changing only
`small-pairs.collect` from `small-candidates` to `trials`. A single release
binary runs both. The two conditions are called current and linear.
The reported times exclude loading, so the absence of the lock on the
disposable variant is outside the timed section.

The [measurement script](fib_meter.py) runs eight pairs of processes per
query for timing, then eight pairs for allocation. Version order alternates.
The two queries use `limit=9999`. Each timed process makes one first call,
three warmups and nine timed warm calls. Thus each condition has eight first
and 72 warm samples per query. There are 64 processes in total. Every
response is checked for identical columns, values and ordering. First p95
is the maximum of eight observations and is noisy on a shared host.

The script writes fresh observations and their summary under `target`.
The first two sections below describe the optional historical `bench.sh`
comparison of the eight older questions against trial 5. Both experiments
use the same probes with different process counts.

# Comparing the two Rust readers

Prepare independent roots for the earlier and current readers. Put the same
`examples/probe.rs` and `examples/probe_heap.rs` in both. Run
`cargo build --release --locked --offline --bins --examples` from each root
using its own local `target` directory. On Linux, from the current root run

~~~sh
python3 -B checks/compare.py "$OLD_ROOT" . target/comparison
~~~

Use a fresh output directory for each run. The command writes `load.tsv`,
`queries.tsv` and `raw.json`. The last file stores every observation and
returned relation. A mismatch in the fields, values, row order or number of
occurrences fails the comparison. These checks establish equality for the
measured cases. Separate correctness tests establish the expected answers.

## Latency and process memory

For each of eight queries, twelve pairs of fresh processes run in sequence.
The first version in each pair alternates by round and query. A process loads
one program, runs the first query, warms up three more times, then measures
nine calls. This gives 96 loads per version, twelve first calls per query and
108 warm calls per query. Warm calls within each process share caches. They
are correlated. OS file caches can also survive process restarts.

`Instant` measures wall time for `Program::load` and `Program::run`. The
latter includes checks inside the interpreter, counters and answer construction.
Process launch, comparison, output formatting and freeing the returned answer
are outside each timed section. The first answer stays live as a reference.
The tables report the median and nearest-rank p95 in microseconds. For twelve
first calls, p95 is the slowest of the twelve. Raw times are in nanoseconds.
Shared CPU load can easily obscure small effects. Avoid concurrent builds and
repeat the comparison before drawing conclusions from small changes.

`rss_hwm_KiB` contains four pairs of absolute Linux `VmRSS` and `VmHWM`
values, taken before loading, after loading, after the first answer and after
the last warm answer is checked and freed. The final high-water reading
precedes printing. The tables give medians across processes. These counters
cover the whole process, including code and mapped pages. They can be coarse.
A few KiB of RSS variation does not establish a change in a query's heap needs.

## Rust heap

A separately linked executable wraps the Rust system allocator. For each
query, two further pairs of fresh processes record loading, first call and
one warm call after three warmups. These processes do not contribute any
timings. Each raw array for a phase contains

1. live requested bytes at entry,
2. peak live requested bytes above that entry level,
3. live requested bytes at return,
4. sum of successful allocation requests in bytes,
5. number of successful requests.

A successful reallocation replaces the old logical layout and contributes the
full new size to cumulative requests. This measurement excludes allocator
overhead, transient relocation copies, stack space and direct mappings.
The peak includes the returned value. The earlier reference answer is already
in the warm baseline. The TSV column `peak_extra_B` is the maximum additional
live footprint across the matching observations. The columns `end_extra_B`,
`requested_B` and `requests` give medians of end minus entry, cumulative
requested bytes and request count. High cumulative allocation traffic can
coexist with a small live peak.
