# Relational propagation before a question is complete

Trial 10 · 2026-12-30 · [简体中文](PROPAGATION.zh-CN.md) · [Package](packages/propagation/README.md) · [Rust](src/bin/mse5/prefix.rs) · [Previous trial](PREFIX.md)

The new `propagation` package selects the partial bindings, the quantities to compare and the conditions for a cut. It uses existing WD1 records. The article, signed decimal vocabulary, mathematical laws and finite evaluator are unchanged. Within this profile the first accepted proposal and the subsequent random state are preserved.

## What the author can change

The [reading table](packages/propagation/data/readings.schemeta) contains two rows. The first required goal in the exercise stack supplies the guard kind. The declarations below are the actual WD1 format.

~~~text
{kind:guard}｜{relation:bindings}｜{relation:projections}｜{relation:pruning}

law
line
individual
supported

collect
plane
relative
supported
~~~

For C2 the fixed chord separates the points into two regions. [The original split law](examples/queries/data/mse-C/catalan-split.law) gives $p=2+2L$ and $n=p+2R$. [The range law](examples/queries/data/eligibility/allow-chord-sides.law) gives $1\le L,R\le9$. An article draws n, then p. The [plane relation](packages/propagation/data/plane.relation) specifies three partial bindings of L and R. The same WD1 solver supplies the other columns.

| Left | Right | Points n | Partner p | p − n |
|---:|---:|---:|---:|---:|
| 1 | 1 | 6 | 4 | −2 |
| 2 | 1 | 8 | 6 | −2 |
| 1 | 2 | 8 | 4 | −4 |

The compiler first checks the affine restriction. The three bindings then determine the initial value and both changes exactly. An additional inverse solve checks that the concrete question can bind the hidden variables. For each quantity in [relative](packages/propagation/data/relative.relation), signed changes give an enclosing interval and their GCD gives the step. The tests serialize the [bindings](reports/propagate/bindings.relation) and [resulting windows](reports/propagate/windows.relation) as ordinary WD1 tables and read them back. The generator never loads these test fixtures.

| Quantity | Interval | Step |
|---|---:|---:|
| n | 6 … 38 | 2 |
| p | 4 … 20 | 2 |
| p − n | −18 … −2 | 2 |

When n = 20, p must be even in 4 … 18. If p has two digits and starts with 2, all completions lie in 20 … 29. The absolute bound alone would still allow 20. The bound on p − n excludes the whole prefix. Seed 1 first succeeds on proposal 997 with p = 12, giving $42\times14=588$ matchings. A surviving prefix is only a candidate. The exact solver still rejects $(38,20)$ because the product exceeds 9,999.

The [pruning relation](packages/propagation/data/supported.relation) first tests for an overlap, then for an admissible residue in the intersection. Each record names a state, a test and its two successors.

~~~text
{state:from}｜{test:require}｜{state:yes}｜{state:no}

start
overlap
check-step
cut

check-step
congruent
keep
cut
~~~

## Data-only controls

A single executable ran the following policies over the same 100 warm C2 seeds. The three runs made 248,083 proposals each and agreed on the first hit for every seed. The counters were checked against an independent Python replay of the original vocabulary.

| Projections | Pruning | Rejected before slot two | Solver starts |
|---|---|---:|---:|
| relative | supported | 240,158 | 105 |
| independent | supported | 240,158 | 242 |
| relative | overlap | 232,301 | 419 |

[Independent](packages/propagation/data/independent.relation) omits the dependence of p on n. [Overlap](packages/propagation/data/overlap.relation) drops the congruence check. With the default policy, another 7,820 proposals fail in slot two. Five of the 105 survivors exceed the product bound. Duplicate axes, cycles, reversed cut transitions, nonlinear products and missing locks all reverted to the original draw. For seed 0 each such run entered the solver 359 times and first succeeded at proposal 3,086. [Controls](reports/propagate/controls.json)

The plan is built once per requested family. Rejected paths do not allocate a trace, render either language or start a solver session. Remaining RNG choices still occur in order, including singletons and variable-length rejection within `below`. This retains the original attempt cap and the 100∶10∶1 relative weights across the three groups of valid C2 pairs. The number of random draws still scales with attempts. The 81 linearly feasible pairs and 53 valid pairs are enumerated only in tests.

## How much Rust was removed?

In `src/bin/mse5/prefix.rs` the production section before `#[cfg(test)]` went from 358 to 346 formatted lines and from 326 to 324 nonblank, non-comment lines. The standalone symbolic form and its propagation loop disappeared. The existing WD1 solver now does the arithmetic for partial bindings. Rust still checks applicability, computes the enclosing intervals and strides, compiles a conjunction of necessary tests, and consumes the decimal RNG stream. The service and frozen core did not change. The new release executable grew from 2,674,328 to 2,685,816 bytes on this host. The main gain is control from data. Rust size changed little.

The implementation specializes a single bilingual article with one or two positive input slots, a direct range or a required two-law guard, sums and positive literal multiples. A rule that cannot be certified keeps the original evaluator. An application-specific product such as $C_L C_R$ stays in the exact solver. The compiler reads the named relations through the mounted catalog. It does not reread them for every digit.

## Measurements

Linux x86-64, Xeon Platinum 8573C, logical CPU 3, Rust 1.89.0, release build. Full generation (8), Rust prefix pruning (9) and the relation-driven version (10) ran with the same vocabulary, seeded draws and exact solver. Seed 0 warmed each exercise. Seeds 1 through 100 gave 1,200 timed cycles per build, 652 distinct bilingual questions and 2,980 answer rows. For the primary comparison a single process loaded three suites. It rotated through the six orders equally often, 200 times each. Output serialization and the separate cold solve check were excluded.

The first five columns of timings are stage medians in µs. The complete cycle uses a separate wall clock in ms. Construction already seeks a witness. Solving continues from that witness to produce all remaining rows. Medians do not add.

| Case · trial | Construct | Parse | Solve remainder | Answer | Verify | Cycle ms | P95 ms | Sum s |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| C2 · 8 | 9,688.40 | 87.36 | 2.31 | 4.51 | 317.48 | 10.115 | 56.952 | 1.7013 |
| C2 · 9 | 490.79 | 89.57 | 1.86 | 5.36 | 323.75 | 1.101 | 4.884 | 0.1855 |
| C2 · 10 | 572.19 | 90.17 | 1.96 | 5.04 | 338.57 | 1.265 | 5.085 | 0.1924 |
| ALL · 8 | 1,239.85 | 60.48 | 18.03 | 3.92 | 1,904.85 | 5.207 | 242.572 | 54.4752 |
| ALL · 9 | 633.13 | 62.62 | 14.10 | 4.11 | 1,808.59 | 4.135 | 256.921 | 52.2886 |
| ALL · 10 | 649.20 | 62.80 | 12.65 | 3.85 | 1,939.18 | 4.160 | 261.101 | 52.9985 |

Over all 1,200 samples the total time changed by +1.36% from trial 9 to trial 10. P3 alone used 40.92 s in trial 10. The median of paired cycle ratios on a log scale was 1.005. In C2 the new version won 51 of 100 pairs, with a median ratio of 0.972. Individual medians depend on which seeds lie near the middle. There is no clear speed gain over trial 9.

### By exercise

| Case | 8 ms | 9 ms | 10 ms | 10 P95 ms | 10 allocation KiB | 10 extra peak KiB |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| P1 | 15.505 | 14.400 | 15.123 | 38.811 | 6,227.34 | 44.27 |
| P2 | 9.600 | 9.884 | 10.525 | 23.949 | 4,824.30 | 34.24 |
| P3 | 312.324 | 315.457 | 324.017 | 1063.466 | 136,847.47 | 32.09 |
| C1 | 0.448 | 0.408 | 0.328 | 2.619 | 296.10 | 16.35 |
| C2 | 10.115 | 1.101 | 1.265 | 5.085 | 552.21 | 39.74 |
| C3 | 0.496 | 0.456 | 0.512 | 3.883 | 585.36 | 15.54 |
| L1 | 4.321 | 4.401 | 4.133 | 11.222 | 3,410.96 | 30.34 |
| L2 | 2.817 | 2.549 | 2.745 | 7.197 | 1,879.32 | 23.93 |
| L3 | 3.695 | 4.317 | 4.266 | 60.276 | 2,370.10 | 33.52 |
| D1 | 4.436 | 4.923 | 5.468 | 23.278 | 2,175.01 | 41.06 |
| D2 | 0.926 | 0.817 | 0.891 | 4.604 | 638.19 | 22.51 |
| D3 | 53.305 | 52.277 | 54.728 | 91.059 | 23,099.55 | 70.86 |
| ALL | 5.207 | 4.135 | 4.160 | 261.101 | 2,362.99 | 33.36 |

### C2 in separate processes

Six permutations, six new processes per build. Each process loads once and runs seed 0 first, then seeds 1–100. The two warm medians pool 600 cycles per build. The last column is the range of the six round medians.

| Trial | Load ms | First cycle ms | Warm construct µs | Warm cycle ms | Round range ms |
| :--- | ---: | ---: | ---: | ---: | ---: |
| 8 | 32.636 | 24.088 | 10103.44 | 11.125 | 10.786–11.794 |
| 9 | 34.392 | 8.204 | 519.92 | 1.338 | 1.042–1.535 |
| 10 | 32.207 | 5.334 | 494.70 | 1.287 | 1.109–1.708 |

The earlier three separate suite runs took 44.01, 42.04 and 52.72 s. P3 accounted for 32.88, 32.56 and 40.29 s. This variation motivated the balanced comparison above. All measurements are local and single-threaded.

### Startup and memory

Startup is the median of 21 fresh loads. The live heap is read after loading and again immediately before P1 at seed 1, after a full warm-up. RSS high water comes from the standalone timed process. A separate allocator run uses 20 warm seeds per exercise. Traffic counts every allocation during a cycle. The extra peak is the maximum increase over that cycle’s baseline. All memory entries are in KiB.

| Trial | Load ms | Heap at load | Heap after warm-up | RSS at load | Peak RSS |
| :--- | ---: | ---: | ---: | ---: | ---: |
| 8 | 25.910 | 952.00 | 1009.54 | 4192 | 4564 |
| 9 | 22.873 | 951.86 | 1009.75 | 4244 | 4600 |
| 10 | 26.517 | 970.68 | 1030.15 | 4284 | 4656 |

| Case · trial | Solver starts | Allocated KiB | Allocations | Median extra peak KiB | Max extra peak KiB |
| :--- | ---: | ---: | ---: | ---: | ---: |
| C2 · 8 | 27,388 | 6,918.97 | 122,817.5 | 39.74 | 39.87 |
| C2 · 9 | 105 | 552.21 | 6,716.0 | 39.74 | 39.87 |
| C2 · 10 | 105 | 552.21 | 6,716.0 | 39.74 | 39.87 |
| ALL · 8 | 32,180 | 2,921.52 | 54,088.5 | 33.36 | 74.47 |
| ALL · 9 | 1,390 | 2,362.99 | 41,883.0 | 33.36 | 74.47 |
| ALL · 10 | 1,390 | 2,362.99 | 41,883.0 | 33.36 | 74.47 |

The solver counts cover the 100 timed seeds per exercise. They count candidate sessions during construction and exclude one-time plan probes. The two pruning builds agree on every seed’s counters. Warm heap traffic and extra peak medians agree for all 12 exercises. The new version retains 20.40 KiB more heap after warm-up. The observed process high water rose by 56 KiB.

## Replay

All three builds agree on first hit, parameters, bilingual question and answer, rows, work and verification for 1,212 cycles including seed 0. The Rust replay also checks the entire generator state after 265,682 proposals. Of those, 264,278 were cut. The 1,200 timed cycles alone made 262,427 proposals. Exact replay of the budget boundary for C2 seed 0 fails at 3,085 and succeeds at 3,086. The regression suite includes 71,936 positive guard inputs, 18 nonpositive checks and 48 WD1 adapter cases. The four pause examples have refreshed source manifests for the new package. Their other seven tables are unchanged.

From `research/mse12`, use the first three commands for verification. The final command reruns all measurements using absolute paths to clean project roots. Choose a CPU available on the host. All new measurements go to a fresh directory in `target`.

~~~bash
bash propagate.sh check
bash five.sh check
bash replay.sh
taskset -c 3 bash propagate.sh measure /path/to/trial8 /path/to/trial9
~~~

[Interleaved timing](reports/propagate/interleaved.json) · [C2 repeats](reports/propagate/repeated.json) · [Standalone runs](reports/propagate/summary.tsv) · [Oracle and memory](reports/propagate/summary.json) · [Test log](reports/propagate/checks.txt)
