# A partial binding can feed another relation

Trial 11 · 2026-12-30 · [简体中文](DOMAINS.zh-CN.md) · [Domain package](packages/domains/README.md) · [Trial 10](PROPAGATION.md)

The MSE adapter now treats `domain`, `interval` and `progression` as WD1 kinds. No new punctuation, grammar, questions or application-specific Rust solver is needed. A support can be projected in either direction and saved for another process. The original finite evaluator consumes the resulting file unchanged.

## An executable C2 example

Run these commands in `research/mse12` after `cargo build --release --locked --bins`.

~~~bash
m=target/release/mse5
"$m" domain C2 > target/chord.domain
"$m" project target/chord.domain partner points=20 > target/partner.progression
"$m" project target/chord.domain points partner=12
"$m" intersect target/partner.progression examples/domain/prefer.interval > target/middle.progression
"$m" intersect target/middle.progression examples/domain/every-third.progression > target/selected.progression
"$m" compatible target/middle.progression examples/domain/every-third.progression
~~~

The [exported domain](reports/domain/chord.domain) is derived on demand from the [split law](examples/queries/data/mse-C/catalan-split.law) and [bounds](examples/queries/data/eligibility/allow-chord-sides.law). After the affine check, three forward probes and one inverse check suffice. No candidate-pair table is loaded. The rows below are simultaneous constraints on the difference of two roles.

| Target | Relative to | Lower | Upper | Step |
|---|---|---:|---:|---:|
| points | zero | 6 | 38 | 2 |
| partner | zero | 4 | 20 | 2 |
| partner | points | −18 | −2 | 2 |

If the circle has 20 points, the [partner](reports/domain/partner.progression) ranges over the even numbers 4 to 18. Fix partner 12 instead and [points](reports/domain/points.progression) ranges over the even numbers 14 to 30. Intersect the former with [5 through 9](examples/domain/prefer.interval) to obtain [6 and 8](reports/domain/middle.progression). Intersect again with [2 through 14 by threes](examples/domain/every-third.progression) to obtain [8 alone](reports/domain/selected.progression). Its recorded stride is 6.

The [continuation](examples/domain/queries/chord-steps.stack) is an ordinary stack. The last physical row runs first.

~~~text
{relation:part}

exercise-c2

partner-at

candidate-indices

candidate-count

selected
~~~

[The replay](bench/mse5/domain_join.py) mounts the emitted file in an isolated deployment. It imports the physical row as an ordered source. [Counting](examples/domain/queries/candidate-count.law), [index traversal](examples/domain/queries/candidate-indices.interval) and [recovering the partner](examples/domain/queries/partner-at.law) use existing OntoG relations. Then `exercise-c2` checks the exact product and returns the answer. The generator itself keeps only the current prefix. It never goes through the file system for each proposal.

| Input | Partners visited | Result (partner, ways) | Finite evaluator work |
|---|---:|---|---:|
| 20 points, first answer | 1 | (4, 1430) | 161 |
| 20 points, all answers | 8 | Eight answers | 1,195 |
| 20 points, clipped | 2 | (6, 858), (8, 660) | 307 |
| 20 points, both intersections | 1 | (8, 660) | 159 |
| 19 points | 0 | Empty support | 4 |
| 26 points | 7 | All products exceed 9,999 | 1,152 |

The [complete check](reports/domain/join.json) continues all 17 projected point counts through the original solver. It confirms 81 linear candidates, 53 actual answers and 28 overflows with an independent binomial-coefficient oracle. This exhaustive run belongs to verification only. The continuation example expects positive bounds within the small integer world. Explicit domain algebra also handles signed integers.

## The safety boundary

[Kind readings](packages/domains/data/kinds.schemeta) select [projection](packages/domains/data/translate.relation), [interval clipping](packages/domains/data/clip.relation), [progression intersection](packages/domains/data/meet.relation) and [compatibility](packages/domains/data/nonempty.relation). Each relation binds intermediate values using scalar operations. The adapter links the rules once, shares them between cases and derives only the requested exercise’s constraints. These are sufficient reasons to reject a prefix when the intersection is empty. Nonempty support still needs the exact solver. More general projections can overestimate support when other roles remain unbound.

Changing only a kind reading creates `span` as an alias. Changing one comparison from `at-most` to `less` makes an explicit singleton query false. That change could drop a valid sample. The sampler trusts only the reviewed arithmetic digest in its compiled profile and falls back to whole draws after the deployment is repinned. For C2 seed 0 the changed deployment made 359 solver starts and hit the same answer on attempt 3,086. The separate propagation policy still admits weaker safe tests. Across 100 seeds the solver starts were 105 by default, 242 with independent bounds and 419 with overlap only. [Data edits](reports/domain/controls.json) · [Policy controls](reports/domain/propagate-controls.json)

Each cut consumes exactly the remaining draws that the original decimal grammar would have used, including singleton choices and RNG rejections. It skips trace allocation, rendering and solver entry. This preserves the original per-pair weights 100∶10∶1, the attempt limit and the subsequent random state. The number of RNG draws still scales with attempts.

## What happened to the Rust kernel?

The WD1 reader, geometry solver and finite machine are unchanged. In `src/bin/mse5` the production code of `prefix.rs` fell from 324 to 307 lines, excluding comments, blank lines and test-only functions. The shared arithmetic adapter adds 220 lines and the WD1 file bridge adds 146. Including the CLI and shared cache, the complete MSE adapter grew from 943 to 1,312 lines. The release executable grew from 2,685,816 to 2,740,000 bytes on this host. Moving policy into records reduced specialized code, but the total Rust implementation grew. The scalar evaluator still has to check and execute the rows. A worthwhile next experiment is to reuse that evaluator across other integer laws before adding further kinds.

## Measurements

Linux x86-64, Xeon Platinum 8573C, logical CPU 3, Rust 1.89.0, release builds. The full sampler (trial 8), propagation (10) and domains (11) use the same vocabulary and exact solver. Each implementation ran 12 exercises with 100 timed seeds after seed 0. The 1,200 cycles produced 652 distinct bilingual questions and 2,980 answer rows. A single process loaded three separate suites and rotated the six possible execution orders 200 times each. Each implementation was checked against the others for every seed. Times exclude serialization and the separate fresh-solve check.

The first five columns of timings are stage medians in µs. The complete cycle uses a separate wall clock in ms. Construction already seeks a witness. Solving continues from that witness to produce all remaining rows. Medians do not add.

| Case · trial | Construct | Parse | Solve remainder | Answer | Verify | Cycle ms | P95 ms | Sum s |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| C2 · 8 | 14,767.58 | 90.29 | 2.28 | 5.41 | 351.91 | 16.016 | 84.778 | 2.3369 |
| C2 · 10 | 490.69 | 89.64 | 2.10 | 5.68 | 355.99 | 1.762 | 5.899 | 0.2363 |
| C2 · 11 | 572.67 | 90.34 | 1.78 | 5.55 | 340.92 | 2.707 | 7.277 | 0.2814 |
| ALL · 8 | 1,428.92 | 62.66 | 14.26 | 4.12 | 2,929.21 | 7.495 | 320.123 | 72.0414 |
| ALL · 10 | 799.93 | 64.75 | 13.27 | 4.30 | 2,870.69 | 5.865 | 327.443 | 69.5162 |
| ALL · 11 | 929.20 | 63.47 | 15.90 | 4.13 | 2,743.13 | 5.716 | 328.180 | 69.9243 |

The total over 1,200 questions rose by 0.59% from trial 10 to trial 11. P3 used 53.87 s of trial 11's 69.92 s. The median paired time ratio on a log scale was 1.005 for the suite. C2 improved on 50 of 100 seeds, with a paired time ratio of 0.993 for the whole cycle and 1.045 for construction. Separately taking the median of each interleaved C2 series is sensitive to scheduling and to the particular attempts near the midpoint. See the repeated runs and CPU control below.

### By exercise

| Case | 8 ms | 10 ms | 11 ms | 11 P95 ms | 11 allocation KiB | 11 extra peak KiB |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| P1 | 21.449 | 18.056 | 17.307 | 47.783 | 6,227.34 | 44.27 |
| P2 | 13.422 | 13.598 | 13.356 | 28.247 | 4,824.30 | 34.24 |
| P3 | 416.529 | 431.989 | 429.651 | 1531.538 | 136,847.47 | 32.09 |
| C1 | 0.415 | 0.402 | 0.373 | 4.804 | 296.10 | 16.35 |
| C2 | 16.016 | 1.762 | 2.707 | 7.277 | 552.21 | 39.74 |
| C3 | 0.514 | 0.511 | 0.532 | 3.860 | 585.36 | 15.54 |
| L1 | 6.324 | 6.104 | 6.112 | 12.753 | 3,410.96 | 30.34 |
| L2 | 3.839 | 4.090 | 3.901 | 8.467 | 1,879.32 | 23.93 |
| L3 | 5.059 | 6.048 | 5.791 | 77.132 | 2,370.10 | 33.52 |
| D1 | 7.290 | 6.963 | 7.023 | 32.916 | 2,175.01 | 41.06 |
| D2 | 1.498 | 0.870 | 0.963 | 6.200 | 638.19 | 22.51 |
| D3 | 68.442 | 66.152 | 66.124 | 142.186 | 23,099.55 | 70.86 |
| ALL | 7.495 | 5.865 | 5.716 | 328.180 | 2,362.99 | 33.36 |

### C2 in separate processes

Six permutations, six new processes per build. Each process loads once and runs seed 0 first, then seeds 1–100. The two warm medians pool 600 cycles per build. The last column is the range of the six round medians.

| Trial | Load ms | First cycle ms | Warm construct µs | Warm cycle ms | Round range ms |
| :--- | ---: | ---: | ---: | ---: | ---: |
| 8 | 53.173 | 43.900 | 17510.51 | 19.043 | 17.109–22.097 |
| 10 | 50.276 | 11.218 | 495.25 | 2.148 | 1.807–2.765 |
| 11 | 43.753 | 12.135 | 567.94 | 1.902 | 1.328–3.215 |

A second six-order check measures the entire C2 process with Linux child user plus system CPU time. This includes loading, seeds 0–100, the independent fresh solve and output. These numbers describe a complete command, so they cannot be compared directly to the timed stages above.

| Trial | Median CPU ms per 101 cycles | CPU ms per cycle incl. overhead |
| :--- | ---: | ---: |
| 8 | 2159.271 | 21.379 |
| 10 | 302.694 | 2.997 |
| 11 | 327.233 | 3.240 |

The process CPU median for C2 was 8.1% higher than in trial 10. Six samples ranged from 295 to 310 ms for trial 10 and from 293 to 429 ms for trial 11. The overlap and variability make this a measurement of this run only.

Running each full suite separately took 48.50, 93.19, 79.00 seconds respectively. Scheduling noise was substantial. The interleaved run is the primary wall-time comparison. All estimates apply to this machine and workload.

### Startup and memory

Startup is the median of 21 fresh loads. The live heap is read after loading and again immediately before P1 at seed 1, after a full warm-up. RSS high water comes from the standalone timed process. A separate allocator run uses 20 warm seeds per exercise. Traffic counts every allocation during a cycle. The extra peak is the maximum increase over that cycle’s baseline. All memory entries are in KiB.

| Trial | Load ms | Heap at load | Heap after warm-up | RSS at load | Peak RSS |
| :--- | ---: | ---: | ---: | ---: | ---: |
| 8 | 28.752 | 952.00 | 1009.54 | 4192 | 4572 |
| 10 | 26.737 | 970.68 | 1030.15 | 4272 | 4664 |
| 11 | 45.871 | 992.59 | 1054.55 | 4348 | 4684 |

| Case · trial | Solver starts | Allocated KiB | Allocations | Median extra peak KiB | Max extra peak KiB |
| :--- | ---: | ---: | ---: | ---: | ---: |
| C2 · 8 | 27,388 | 6,918.97 | 122,817.5 | 39.74 | 39.87 |
| C2 · 10 | 105 | 552.21 | 6,716.0 | 39.74 | 39.87 |
| C2 · 11 | 105 | 552.21 | 6,716.0 | 39.74 | 39.87 |
| ALL · 8 | 32,180 | 2,921.52 | 54,088.5 | 33.36 | 74.47 |
| ALL · 10 | 1,390 | 2,362.99 | 41,883.0 | 33.36 | 74.47 |
| ALL · 11 | 1,390 | 2,362.99 | 41,883.0 | 33.36 | 74.47 |

Solver starts count complete candidate sessions in construction across 100 timed seeds and exclude the initial probes. Trials 10 and 11 matched on every proposal counter. All 240 paired warm samples had identical allocation calls, allocated bytes and incremental peak bytes. The change in live heap after warm-up was +24.40 KiB. The observed process high-water change was +20 KiB.

## Checks and reproduction

The complete RNG state matched after every one of 265,682 proposals including warm-up. The three implementations agreed on first hits, parameters, questions, rows, answers, work and verification in 1,212 cycles. We checked 165,649 ordered pairs of signed progressions against finite sets, 22 standalone intersections in both operand orders combined, all nine reverse C2 projections, 71,936 positive guard inputs, 18 nonpositive cases and 48 WD1 conformance cases. Four saved continuations were updated only in their source manifests.

From `research/mse12`, use the first three commands for verification. The final command reruns all measurements using absolute paths to clean project roots. Choose a CPU available on the host. All new measurements go to a fresh directory in `target`.

~~~bash
bash domain.sh check
bash five.sh check
bash replay.sh
taskset -c 3 bash domain.sh measure /path/to/trial8 /path/to/trial10
~~~

[Code size](reports/domain/size.json) · [CPU samples](reports/domain/cpu.jsonl) · [Interleaved timing](reports/domain/interleaved.json) · [C2 repeats](reports/domain/repeated.json) · [Standalone runs](reports/domain/summary.tsv) · [Oracle and memory](reports/domain/summary.json) · [Test log](reports/domain/checks.txt)
