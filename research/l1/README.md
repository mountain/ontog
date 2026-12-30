# OntoG L1 · Finite sets by extension and intension

[简体中文](README.zh-CN.md) · [Candidate package](packages/set/finite/README.md) · [Trial 11 base](https://github.com/mountain/ontog/commit/c4c557704543f338d3205c95d7103c474992e44e)

A finite set can be given by its members or by a condition on a bounded source. Both presentations participate in the same operations. Equality of sets determines membership. Exact replay of a generator additionally requires the occurrence order, multiplicity and sequence of choices.

This research crate uses the existing WD1 table, catalog, namespaces, C7 solver and OntoG RNG. The application plans use ordinary relations and `schemeta`. They need the L1 reader. The language grammar, core, W1 and MSE sources are unchanged. The normal dependencies are `ontog` and `ontog-wd1`. W1 and the integer research program are development dependencies. No package was published to the standard library.

## A set with two presentations

[The extension](data/number/listed.relation) lists 24 positive divisors of 360. [The intension](data/number/number-plan.schemeta) starts from [bounds](data/number/bounds.relation) carrying `n=360`. It imports the existing `divides.law`, which checks for a positive quotient satisfying `d × q = n`.

~~~text
{relation:result}｜{relation:reading}｜{relation:source}｜{template:argument}

trials
range
bounds
{integer:d}

factors
where
trials
divides

divisors
project
factors
{integer:d}

common-divisors
intersect
divisors
other-divisors
~~~

In the complete plan the second operand uses 84. A bound membership query for 45 pushes the binding through projection to the interval and checks just one candidate. The first two common divisors need four guard evaluations. Listing the intersection gives 1, 2, 3, 4, 6 and 12, with 380 guard evaluations across both inputs. The right side runs only for survivors of the left side.

## What is reusable?

[The reading table](packages/set/finite/data/readings.schemeta) defines intersection with one record.

~~~text
{relation:reading}｜{operation:operation}｜{schema:columns}｜{multiplicity:keep}

intersect
exists
same
first
~~~

Require a right witness, require identical typed roles in any column order, and retain the first occurrence of each left tuple. Changing `exists` to `absent` computes left difference. Choosing `all` keeps left occurrences. Extra right witnesses never multiply the left row. A natural join keeps all compatible pairs.

The [linker](src/link.rs) compiles a typed acyclic graph up to depth 64. The [visitor](src/visit.rs) passes equality bindings upstream and propagates stop requests. Exact string identity, stable encounter order and explicit projection govern membership. The caller can bound work, with a default of two million visitor steps. Failure to finish within budget raises an error. The optional numeric guard expects a solvable positive-integer WD1 law. The [sampler](src/sample.rs) is independent of the three examples.

| Rust operation | Meaning |
|---|---|
| `member` | Test a complete named tuple. Missing, duplicate and unknown roles fail. |
| `exists`, `visit` | Use partial bindings and stop on a witness or consumer request. |
| `members` | Return distinct complete tuples in first-seen order. |
| `occurrences` | Materialize the ordered output, preserving any multiplicity left by the plan. |
| `evaluate` | Borrow compatible input tables for this call only, bypassing sampling caches. |
| `visit_with` | Borrow input tables and stop the producer when the consumer returns `false`. |
| `sample` | Choose a uniform occurrence in the resulting relation. |
| `propose` | Draw in declared source order, test the complete proposal and return the first hit and its attempt number. |

[Controls](bench/controls.py) remove all three answer tables, drop one province, reverse the skill preference, and mount the same package in a second deployment with only items and colors. They check duplicate inputs on both sides, column permutations, empty outputs and changing the reading table. Type mismatches, duplicate definitions, cycles and unkeyed joins fail. No arithmetic package or application-specific files are needed by the second host.

## Three independent checks

| Example | Paired presentations | Intersection and projection |
|---|---|---|
| [Divisors](tests/number.rs) | 24 members in the same order as the original finite solver. Independent checks for 0 through 361. | Six common divisors with 84. Project away the carried number. |
| [Places](GEO.md) | All 27 province and city bindings compared with the nine explicit pairs. | Three selected pairs, three provinces and eight English spellings. |
| [Surgeons](WARD.md) | Ten snapshots yield eleven answer pairs. Check all twenty person and snapshot combinations. | Six pairs involving Li. Project to eleven occurrences of two people. |

W1 supplies the parsed roles, feasible allocations, holders of the harder case, effective roster and enabled preference. L1 tests the assignments against each duty and eliminates a disfavoured allocation only when a better feasible alternative exists. It never uses W1's answers to derive its own. Daytime goes from Li to Zhang and back. Night goes from a tie to Li, then Zhang, then no feasible allocation with conflicting covers. Deleting in reverse order restores Zhang, Li and the tie. An explicit draw from candidates leaves the logical status unchanged.

### Two sampling contracts

With seed 42, drawing one of 24 divisor positions gives 90. Drawing from 1 through 360 until the first divisor gives 72 on attempt seven. Both are uniform over divisors conditional on success. Switching paths changes the subsequent stream.

- The original place template draws a singleton template, a province, then a child city. All 1,000 seeds match the native engine. Suzhou has mass 2/9 across English spelling occurrences and 1/8 among distinct spellings. Each path matches 1,000 WD1 draws and states.
- For divisors, 1,000 draws match the original WD1 occurrence choices. A separate 1,000 seeds give 15,664 complete range proposals. First hits and RNG states agree with independent rejection sampling.
- The live W1 test uses the original producer and rejects identical participants at parsing. The five inputs to L1 are borrowed for each candidate. A unique answer accepts the proposal. All 1,000 seeds match the original bilingual prompt, answer, attempt count, state and continuation across 1,907 draws.

Direct tables and intervals support rank access. A filtered stream with unknown cardinality needs a counting pass for the exact single-draw contract. Cache at most 64 rows per unbound sampled stream. Larger streams cache only their count and revisit a prefix for the selected rank. Distinct producers also track seen tuples. Empty results consume no draw. A completed count can survive a failed prefix visit, while the trial RNG is committed only on success. Proposal sampling can stop earlier, at the cost of possible budget exhaustion.

Raising both the integer bound and target through 360, 10,000, 1,000,000 and 1,000,000,000 leaves three probes at one candidate and one guard each. They test the upper bound, its predecessor and the first witness. Sampling an unfiltered range visits no rows. These counts describe bound intervals only. Explicit tables scan in encounter order and nested joins can rescan their right input. [Results](reports/controls.json)

## Measurements

Linux x86_64, Xeon Platinum 8573C, Rust 1.89.0 release, Python 3.12.16. Use 21 fresh processes, then 300 warm timings and 40 separate heap samples in alternating presentation order. Read booleans or full rows before printing. W1 probes use exported snapshots and exclude natural-language parsing.

| Median | Divisors | Places | W1 |
|---|---:|---:|---:|
| Membership by extension | 0.68 µs | 0.74 µs | 0.49 µs |
| Membership by intension | 2.12 µs | 2.27 µs | 7.24 µs |
| Intensional membership extra peak heap | 1,421 B | 753 B | 2,400 B |
| List extension | 1.76 µs | 1.15 µs | 1.21 µs |
| List intension | 385.59 µs | 4.10 µs | 62.19 µs |
| List intension extra peak heap | 2,615 B | 1,279 B | 4,035 B |
| Intersection | 416.27 µs | 5.08 µs | 63.59 µs |
| Distinct projected members | 384.12 µs | 3.98 µs | 55.96 µs |
| Draw with empty rank cache | 403.78 µs | 5.75 µs | 54.00 µs |
| Draw with warm rank cache | 0.98 µs | 1.09 µs | 0.88 µs |

Median load was 2.928 ms. First membership for 360 added 391.43 µs including initial law compilation. Corresponding RSS medians were 2,672 and 2,784 KiB. Listing the 24 divisors allocated 654,358 bytes cumulatively despite a small extra peak. Range proposals took 21.09 µs with nine attempts at the median over 300 seeds. The place cascade took 4.15 µs. [Raw samples](reports/sets/) · [Summary](reports/sets/profile.tsv)

### MSE-12 × 5 regression

Alternate arm order in ten blocks on the same core and executable. Compare math alone to math with L1 resident and idle after warming six goals. Both arms run the unchanged Trial 11 math implementation. This measures coexistence overhead. The twelve math problems have not been ported to the new reader.

| Metric | Math | Math with L1 |
|---|---:|---:|
| Construct median | 358.65 µs | 359.10 µs |
| Parse median | 54.52 µs | 54.37 µs |
| Remaining solve median | 15.48 µs | 13.56 µs |
| Answer median | 3.06 µs | 3.22 µs |
| Verify median | 1,154.06 µs | 1,144.75 µs |
| Cycle median / P95 | 2.241 / 128.147 ms | 2.226 / 123.113 ms |
| 1,200 warm cycles | 28.814 s | 28.437 s |
| Child CPU including startup and checks | 32.009 s | 31.671 s |
| Maximum process RSS | 4,788 KiB | 4,980 KiB |

Construction already obtains a witness. Stage medians are nonadditive. Total time changed by −1.31%, with four slower blocks. Block six accounted for 371 ms of the 377 ms difference. Omitting it leaves −0.023%, insufficient evidence for a consistent speedup. Loading and warming L1 took 2.803 ms. The median within-process RSS increment was 208 KiB, with 123.85 KiB of retained heap and 141.90 KiB extra peak.

Each arm matched the frozen results for 12 problems and 101 seeds, with 108 additional boundary repetitions and independent sampling replay. Warm cycles covered 652 distinct prompts and 2,980 output rows. Checks covered 265,682 full RNG states and 264,278 prefix cuts. Each arm matched Trial 11 in 240 warm allocation probes for per-stage calls, traffic, net and peak. Median extra peak was 33.36 KiB and maximum 74.47 KiB. Cold probes differed from Trial 11 by +2 bytes and zero bytes respectively. [Raw runs](reports/mse/) · [Per-problem results](reports/mse/summary.json)

## Reproduce

Extract `OntoG-L1.zip` at the root of the clean Trial 11 checkout linked above. It includes both `research/l1` and `research/w1`. Verify, replay and query with the following commands.

~~~bash
cd research/l1
sha256sum --quiet -c SHA256SUMS
bash check.sh
target/release/examples/query target/deployment examples member divisors d 45
target/release/examples/query target/deployment examples members common-divisors
target/release/examples/query target/deployment examples members geo-homonyms
target/release/examples/query target/deployment examples member ward-answers scene night-cover answer 'Xiao Zhang'
target/release/examples/query target/deployment examples propose divisor 42 500
~~~

The check recomputes summaries from saved measurements. For new timings, choose fresh output directories.

~~~bash
python3 -B bench/sets.py measure target/new-sets
python3 -B bench/mse_l1.py measure target/new-mse
~~~

Code and authored data follow the repository MIT license.
