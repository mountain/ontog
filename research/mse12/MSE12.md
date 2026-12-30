# OntoG MSE-12 · Twelve exercises in relational programming

Trial 7 · 2026-12-30 · [简体中文](MSE12.zh-CN.md) · [Exact prompts](bench/questions.md) · [Cases](bench/cases.json) · [Raw results](reports/mse/verified.json) · [Replay log](reports/mse/replay.txt)

**All 12 primary cases and 36 parameter changes passed.** We first ran the original Fibonacci trial binary against new data and then rebuilt it offline. The grammar, Rust code, arithmetic, execution mechanisms and collection packages were held fixed. The two question forms gave the same ordered WD1 relations and work counters as direct invocation in all 96 checks.

Start with C2 to read a solution from the shape of the question. L3 shows the cost of exchanging two goals. D2 exposes the gap between a short formula and the history that a running program has to keep.

## Selection

Three distinct [Mathematics Stack Exchange](https://math.stackexchange.com/) posts per family. Seven tasks retain numerical targets from questions or their worked inputs. C3 and L1–L3 test bounded versions. D3 uses the input from Henry’s answer. Follow a task ID to see its source.

| Source | Finite task | Main result | Language exercise |
|---|---|---|---|
| [P1](https://math.stackexchange.com/questions/2878989) | Each digit must itself be prime. Find the largest three-digit prime. | 773 | descending search and first match |
| [P2](https://math.stackexchange.com/questions/1672226) | Find the largest prime below 100 that is a sum of two prime squares. | 53 = 2² + 7² | compose constraints and maximize |
| [P3](https://math.stackexchange.com/questions/4673943) | Which two-digit numbers have the most unordered representations as a sum of two primes? | 90, nine pairs | rank per sum and keep ties |
| [C1](https://math.stackexchange.com/questions/1131049) | How many binary search trees have precisely the keys 1 through 5? | 42 | index a recurrence |
| [C2](https://math.stackexchange.com/questions/2565257) | Pair 24 labelled points on a circle without crossings, fixing chord 1–10. Count the matchings. | C₄ C₇ = 14 × 429 = 6006 | split and reuse the same relation twice |
| [C3](https://math.stackexchange.com/questions/2135251) | For positive i with Cᵢ ≤ 9999, when is gcd(Cᵢ+1, Cᵢ−1) > 1? | i = 1, 3, 7 | translate a condition to parity |
| [L1](https://math.stackexchange.com/questions/1166269) | For cycles with i ≥ 3 and Lᵢ ≤ 9999, split independent subsets by occupancy of the first chair. | 17 rows, e.g. L₈ = 13 + 34 = 47 | align two sequences |
| [L2](https://math.stackexchange.com/questions/4247252) | For positive i and Lᵢ ≤ 9999, which Lᵢ−1 are prime? | 3−1 = 2, 4−1 = 3, 18−1 = 17 | shift and filter |
| [L3](https://math.stackexchange.com/questions/2196760) | When i is even and 3 ∤ i, find the least prime factor of Lᵢ congruent to 3 modulo 4, for Lᵢ ≤ 9999. | (i → p) 2→3, 4→7, 8→47, 10→3, 14→3, 16→2207 | filter indices and produce witnesses |
| [D1](https://math.stackexchange.com/questions/2293589) | Partition 8 into any, at least three, or at most three positive parts, then exactly three nonnegative parts. | 22, 17, 10, 10 | return four counts |
| [D2](https://math.stackexchange.com/questions/33300) | Count partitions of 13 into parts at least 3, including 13 itself. | 10 | reuse four past states |
| [D3](https://math.stackexchange.com/questions/45496) | List all partitions of 40 into five distinct primes. | 4 tuples, listed below | enumerate witnesses in strict order |

P3 gives (7,83), (11,79), (17,73), (19,71), (23,67), (29,61), (31,59), (37,53) and (43,47). At a ceiling of 14 both 10 and 14 have two representations. Taking only the first maximum would drop a valid row.

D3 gives (2, 3, 5, 7, 23), (2, 3, 5, 11, 19), (2, 3, 5, 13, 17), (2, 3, 7, 11, 17). The most revealing parameter change is 53, the smallest sum of five distinct primes all at least five. The row (5,7,11,13,17) checks that the first term is free to vary. Each successive candidate must be larger than its predecessor. The last term is solved from the remaining sum. All five are checked for primality.

## Reading two programs

### C2 · One chord, two independent regions

The entire [catalan-chord-goals.stack](examples/queries/data/mse-C/catalan-chord-goals.stack) reads

~~~text
{relation:part}

catalan-combine

catalan-right-region

catalan-left-region

catalan-split
~~~

Read from the top to see the desired result. Execution starts at the bottom. Fixing 1 and 10 leaves 8 points on one side and 14 on the other. The two regions reuse the same sequence at indices 4 and 7. The answer row (4,7,14,429,6006) retains both pair counts, both matching counts and their product.

The [recurrence](examples/queries/data/mse-C/catalan-next.law) starts at C₁ = 1 and uses (i+1)Cᵢ = (4i−2)Cᵢ₋₁. C3 exploits gcd(Cᵢ+1,Cᵢ−1) = gcd(Cᵢ−1,2), so an oddness test suffices. The three indices fit the pattern 2ᵏ−1 within the bound. The general statement requires a proof.

### L3 · Filter indices before looking for witnesses

The entire [lucas-factor-goals.stack](examples/queries/data/mse-L/lucas-factor-goals.stack) has three goals.

~~~text
{relation:part}

lucas-witness

lucas-eligible-index

lucas-numbers
~~~

The Lucas and Fibonacci scans share `advance-pair`. Start at (L₁,L₂) = (1,3). Keep even indices indivisible by three. Try candidate factors in increasing order and stop at the first prime divisor congruent to three modulo four. L₁₆ = 2207 is its own least witness.

| Evaluation order | Output | Candidates visited | Work |
|---|---:|---:|---:|
| Index before witness | 6 rows | 2,270 | 19,491 |
| Witness before index | Same 6 rows | 15,998 | 130,648 |

The [control](bench/controls.py) swaps the two goals in a disposable deployment and compares every byte. Index filtering saves about 86% of the candidate visits. A second control changes only the seed to (1,1). The L2 query then finds F₄ = 3 and F₆ = 8.

L1 uses L₀ = 2, F₀ = 0, F₁ = 1. For cycle lengths i from 3 through 19 the first seat is either taken or vacant. The counts are Fᵢ₋₁ and Fᵢ₊₁ and sum to Lᵢ. The empty set counts. A separate checker enumerates every subset and checks adjacency across the last and first seats.

## What the partition problems cost

Use p(0) = 1 and p(j) = 0 for negative j. The last admissible value is p(32) = 8349, followed by p(33) = 10143. The [history scan](examples/queries/data/mse-D/part-memory.scan) builds the prefix by [Euler’s pentagonal recurrence](https://dlmf.nist.gov/27.14). Through 32 the positive lags are 1, 2, 12 and 15. The negative lags are 5, 7, 22 and 26.

For D2, removing partitions that contain a 1 or 2 gives

$$
q(n)=p(n)-p(n-1)-p(n-2)+p(n-3).
$$

Hence q(13) = 101−77−56+42 = 10. In D1, padding with zeros bijects partitions with at most three positive parts and triples of nonnegative parts. The checker computes these columns independently using a length distribution and direct enumeration.

The positive solver requires an offset of one for zero-valued history. The scan carries 26 named fields. [The transition](examples/queries/data/mse-D/part-pentagonal.law) includes monotonicity guards to bind intermediate fields. D1 and D2 agree with independent dynamic programs for all totals from 3 to 32. For 1 and 2 a zero count currently leads to an absent row. A useful next experiment would measure whether addressing history by lag and representing a numeric zero reduce this cost.

## Scoring and reproduction

[The manifest](bench/cases.json) specifies the source, both templates, input domain, three variations and ordered columns. [The runner](bench/run.py) checks the schema, entire row sequence, multiplicity and empty cases. The twelve primary answers contain 40 rows. Six of the 48 inputs give empty relations. The 96 bilingual checks reuse those inputs. Four additional probes cover the nine witnesses for 90 and the C₁–C₉, L₁–L₁₉ and p(1)–p(32) streams.

The [independent checker](bench/oracle.py) uses a sieve and enumeration, binary-tree root splits, cyclic subset enumeration and binomial sums, and dynamic programs and combinations. Only OntoG data is mounted during solving. This is an open regression suite designed alongside its solutions. The text interface matches supplied templates exactly. General proof, unrestricted language understanding and success on unseen questions are outside the score.

| Task | OntoG query | Parameter changes | Rows | Work | CLI median (ms) |
|---|---|---|---:|---:|---:|
| P1 | `prime-digits` | 222, 223, 772 | 1 | 1,276 | 28.91 |
| P2 | `prime-squares` | 12, 13, 52 | 1 | 2,953 | 34.59 |
| P3 | `prime-goldbach` | 14, 70, 89 | 1 | 447,697 | 367.27 |
| C1 | `catalan-trees` | 1, 6, 9 | 1 | 55 | 17.15 |
| C2 | `catalan-chord` | 8 / 4, 12 / 6, 10 / 5 | 1 | 132 | 29.52 |
| C3 | `catalan-gcd` | 4, 428, 429 | 3 | 114 | 36.15 |
| L1 | `lucas-seats` | 3, 47, 322 | 17 | 1,677 | 22.08 |
| L2 | `lucas-shift` | 2, 17, 18 | 3 | 2,094 | 35.53 |
| L3 | `lucas-factor` | 7, 123, 2206 | 6 | 19,491 | 47.81 |
| D1 | `partition-profile` | 3, 7, 12 | 1 | 1,095 | 36.17 |
| D2 | `partition-large` | 3, 10, 32 | 1 | 134 | 22.31 |
| D3 | `partition-primes` | 27, 28, 53 | 4 | 7,734 | 34.27 |

Work is the evaluator's `work` counter. CLI times are medians of seven fresh processes on a shared Linux x86-64 Intel Xeon Platinum 8573C with Rust 1.89.0 in release mode. They include startup, loading, solving and serialization. Startup can dominate smaller cases. P3 computes the best score and scans again to return every tie, visiting the 90 candidate sums 180 times. Sharing that pass is a promising optimization. See [samples](reports/mse/timings.json) and [counters](reports/mse/verified.json).

### Limits and maintenance

- The limit for P1 is 100–999, P2 uses 1–99 and P3 uses 10–99. P3 counts p ≤ q including equality. Out-of-domain inputs need not be rejected.
- C1 has 1–9 keys. C2 requires 2–18 remaining points per side. Even sides and a product at most 9999 yield one row. An odd side yields no row. Adjacent endpoints require the unsupported C₀ = 1 case.
- C3 and L use an inclusive ceiling on the term value. C₉ = 4862 and C₁₀ = 16796. L₁₉ = 9349 and L₂₀ = 15127. Intermediate arithmetic may exceed four digits. D1 and D2 have totals 3–32. D3 tests 27, 28, 40 and 53.
- The four new query directories contain 123 small files and 13,989 bytes, including 15 stacks and 42 laws. There are also twelve question files, a mapping and output declarations. The short stacks hide some maintenance cost. D3 still needs five local adapters for the same primality test.

### Run from a checkout

Enter `research/mse12` with Bash, Rust and Cargo, Python 3.10 or later, GNU coreutils and diff. The first build requires access to the locked Cargo dependencies. The Rust engine is shared with the root workspace.

~~~bash
bash benchmark.sh
bin=target/release/ontog-finite
"$bin" run catalan-chord points=24 partner=10
"$bin" run lucas-factor limit=9999
"$bin" run partition-numbers total=32
"$bin" ask zh '把40写成五个互异质数之和，按递增次序列出所有分拆。'
"$bin" ask en 'List every partition of 40 into five distinct primes, writing each in increasing order.'
~~~

`bash replay.sh` also builds the historical control, runs WD1 conformance and exercises seeded sampling, resumable execution and the earlier Fibonacci suite. Reports are in `reports/mse`. Each run writes to a fresh directory under `target`. To check another deployment, use `python3 -B bench/run.py --root PATH --binary BIN --out NEW`. The checkout pins the unchanged research and engine sources in `bench/frozen.sha256`.

## Attribution

Prompts were newly written from the mathematical tasks linked below. Parameters, output schemas and finite variants are local choices. See the linked posts for original authorship and licensing. Project code is MIT, with upstream notices retained. This is a local research build based on [OntoG](https://github.com/mountain/ontog/tree/0f57fd73925e73f8ee63148e11aeb7e75af899d3) and [WD1](https://github.com/mountain/ontog-spec/tree/263835f4e555187520faa3ce5b46b61f79aa3c94).

| Original post | Author | Date | Use |
|---|---|---|---|
| [P1](https://math.stackexchange.com/questions/2878989) | A.Rin | 2018-08-11 | numerical target |
| [P2](https://math.stackexchange.com/questions/1672226) | Mathinator06 | 2016-02-25 | numerical target |
| [P3](https://math.stackexchange.com/questions/4673943) | user874087 | 2023-04-06 | numerical target |
| [C1](https://math.stackexchange.com/questions/1131049) | user180834 | 2015-02-02 | numerical target |
| [C2](https://math.stackexchange.com/questions/2565257) | zipzip12 | 2017-12-13 | numerical target |
| [C3](https://math.stackexchange.com/questions/2135251) | Mare | 2017-02-08 | bounded version |
| [L1](https://math.stackexchange.com/questions/1166269) | dosmath | 2015-02-26 | bounded version |
| [L2](https://math.stackexchange.com/questions/4247252) | dodicta | 2021-09-11 | bounded version |
| [L3](https://math.stackexchange.com/questions/2196760) | Student | 2017-03-21 | bounded version |
| [D1](https://math.stackexchange.com/questions/2293589) | user448692 | 2017-05-23 | numerical target |
| [D2](https://math.stackexchange.com/questions/33300) | Losy | 2011-04-16 | numerical target |
| [D3](https://math.stackexchange.com/questions/45496) | Alexandros Marinos | 2011-06-15 | Henry’s worked input |
