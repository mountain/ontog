# OntoG MSE-12 × 5

Trial 8 · 2026-12-30 · [简体中文](README.zh-CN.md) · [Original tasks and sources](MSE12.md) · [Results](reports/mse5/profile.tsv) · [Test log](reports/mse5/checks.txt)

**Trial 11** · [Domains, intersection and continued solving](DOMAINS.md) is the current experimental adapter.

**Trial 10** · [Relational propagation and prefix pruning](PROPAGATION.md). The tables below preserve Trial 8.

**Trial 9** · [Pruning impossible prefixes](PREFIX.md) compares the original Rust optimization with the Trial 8 measurements below. Use `ONTOG_PREFIX=off` to replay the full-trace path.

Each of twelve mathematics templates generated 100 accepted bilingual questions. **All 1,200 warm trials passed, covering 652 different prompts and 2,980 answer rows.** Independent replay reproduced the first admissible sample from each seed, including 262,427 full proposal draws. Every resumed evaluation produced the same rows and work counter as a fresh evaluation.

This is a research build. The runtime adapter is in [src/bin/mse5](src/bin/mse5/). The grammar, interpreter, arithmetic, execution packages, sampling code and twelve mathematical solutions are unchanged. The new binary reads additional data under [queries](examples/queries/data/exercises/) and [questions](examples/questions/data/). Code retains the MIT license with upstream notices. The crate is built separately from the main workspace.

## Read an actual sample

C2, seed 1, draw 997.

> Number 20 points consecutively around a circle and join 1 to 12. Starting with the side containing point 2, give the pair counts and noncrossing matching counts on both sides and the total.
>
> 圆周上依次编号的20个点，指定1号与12号相连。从含2号点的一侧说起，两侧各有几对、各有几种配法，共有几种不交叉的完全配对？

Both prompts recover `points=20` and `partner=12`. The typed solution row is (5, 4, 42, 14, 588).

> On a circle with 20 points, joining 1 to 12 leaves 5 pairs on the side containing point 2 and 4 on the other, giving 42 × 14 = 588 noncrossing perfect matchings.
>
> 圆周上有20个点，连接1号和12号后，含2号点的一侧配成5对，另一侧配成4对，分别有42种和14种配法，共有588种不交叉的完全配对。

Both sides have to be identified consistently. The new prompts and replies start with the side containing point 2. The old question remains registered with the original `ontog-finite ask` command.

## Where the constraints live

Here is [exercise-c2-goals.stack](examples/queries/data/exercises/exercise-c2-goals.stack).

~~~text
{relation:part}

catalan-chord

allow-chord
~~~

The second goal expands to [allow-chord-steps.stack](examples/queries/data/eligibility/allow-chord-steps.stack).

~~~text
{relation:part}

allow-chord-sides

catalan-split
~~~

Execution starts at the bottom. The existing split relation requires integral pair counts. Both sides must have 1 through 9 pairs. The original matching query also limits the product to four digits. A chord between 1 and 20 on a circle of 38 points passes the shape test but has too many matchings.

Eight reusable [eligibility relations](examples/queries/data/eligibility/) cover the twelve stacks. The positive input type is read from `outputs.schemeta`. A disposable control narrows the keys bound from 9 to 4 in a single law. The same executable and seed then skip the five-key case and accept a smaller one.

One [registry entry](examples/questions/data/exercises.relation) for D3 reads

~~~text
{name:exercise}｜{name:question}｜{relation:solutions}｜{name:reply}｜{name:cardinality}

D3
mse-d3
exercise-d3
reply-d3
all
~~~

- `one` requires exactly one row. The solver exhausts the query to rule out a second row. This covers P1, P2, C1, C2, D1 and D2.
- `all` requires the full nonempty result set. Construction stops at the first witness. The same session resumes to supply the rest, including ties. This covers P3, C3, L1–L3 and D3.
- The new Rust adapter interprets these two registry values. They add no template syntax. Each answer pattern carries every input and output role. One line represents one row.

## Sampling and limits

The reference path selects a family and uses the original recursive `traced` draw and `PyRandom` stream. Chinese and English share the whole trace. A type mismatch, failed constraint, empty result or disallowed multiplicity rejects the entire draw. No list of valid inputs is materialized. No draw is weighted by its number of solutions.

With independent proposals of probability P(t) and admissible set A, successful paths have mass P(t)/P(A) on A. Thus relative weights among admissible paths survive filtering. Raw integer draws include zero and negatives and are not uniform over positive magnitudes. Replay compares the exact sequence, including singleton selections. The default 100,000-try cap reports exhaustion with no fallback. An ambiguous parse or exhausted 5,000,000-unit solver budget is an error.

## Five dimensions

| Operation | What is measured | Median time | Median additional peak heap |
|---|---|---:|---:|
| Construct | All proposals, guards and first witness or uniqueness | 1,044.15 µs | 26.12 KiB |
| Parse | Chinese, English and joint reverse match, binding equality | 60.13 µs | 4.09 KiB |
| Solve | Continue the accepted session to completion | 13.95 µs | 0.00 KiB |
| Answer | Expand both answer patterns for every row | 3.53 µs | 0.71 KiB |
| Verify | Reparse submitted texts and solve again from scratch | 1,820.57 µs | 26.42 KiB |

**Median 4.76 ms, mean 39.81 ms, p95 202.10 ms** for the complete cycle. Phase medians do not add. Part or all of the solve runs in construction. A separately timed full solve took a median of 1.09 ms. Phase heap deltas are relative to live heap at entry, so a zero median can include allocations whose net live size stays below that baseline.

| Family | Distinct | Draws | First ms | Median ms | P95 ms | Fresh solve ms | Extra heap KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| P1 Prime digits | 97 | 1,293 | 6.64 | 13.63 | 33.77 | 4.94 | 44.27 |
| P2 Prime squares | 62 | 1,364 | 21.37 | 9.52 | 20.51 | 3.18 | 34.24 |
| P3 Most prime pairs | 64 | 1,326 | 963.54 | 295.43 | 970.15 | 139.01 | 32.09 |
| C1 Search trees | 9 | 1,092 | 1.51 | 0.42 | 2.59 | 0.06 | 16.35 |
| C2 Fixed chord | 25 | 248,083 | 19.85 | 9.83 | 57.83 | 0.16 | 39.74 |
| C3 Catalan gcd | 84 | 288 | 1.28 | 0.50 | 1.98 | 0.09 | 15.54 |
| L1 Circular seats | 87 | 312 | 1.49 | 4.18 | 9.01 | 0.70 | 30.34 |
| L2 Lucas minus one | 84 | 297 | 3.85 | 2.46 | 6.54 | 0.69 | 23.93 |
| L3 Prime divisor | 84 | 297 | 6.24 | 3.82 | 45.91 | 0.92 | 33.52 |
| D1 Four counts | 19 | 1,044 | 4.04 | 4.49 | 24.47 | 1.71 | 41.06 |
| D2 Parts at least three | 19 | 1,044 | 3.22 | 0.91 | 4.10 | 0.29 | 22.51 |
| D3 Five distinct primes | 18 | 5,987 | 70.84 | 49.04 | 83.83 | 21.24 | 70.86 |
| All families | 652 | 262,427 | 5.14 | 4.76 | 202.10 | 1.09 | 33.36 |

The 100 timed samples per family use seeds 1–100, with seed 0 as warm-up. First-call times use seed 0 in a fresh process per family, excluding load. The overall first-call figure is the median of those twelve runs. Distinct counts refer to Chinese prompts. Heap columns use median incremental peak live allocations per cycle.

- Median load across 21 new processes was 26.91 ms, p95 33.82 ms. Post-load median RSS was 4,176 KiB. The single timed process reported VmHWM of 4,556 KiB, about 4.45 MiB.
- A separate allocation probe sampled 20 warm seeds per family. Median incremental peak was 33.36 KiB, observed maximum 74.47 KiB. The starting live heap on the first and last warm passes was 998.01 KiB. Median cumulative allocation traffic was 2.85 MiB per cycle. Requested heap excludes stack, allocator internals and mapped files.
- Shared Linux x86-64, Xeon Platinum 8573C, Rust 1.89.0 release, one worker on logical CPU 3. Timing excludes startup, JSON, the extra direct solve control and Python reference work. See [raw timing](reports/mse5/cycles.jsonl), [memory](reports/mse5/allocations.jsonl) and [measurement code](bench/mse5/measure.sh).

### Correctness controls

The 48 fixed input sets include 42 solvable and six intentionally empty cases. All 96 monolingual question parses, 84 correct submissions and 34 whole-row permutations passed. All 250 incorrect submissions failed, including 84 changed numbers, 34 omitted rows, 34 extra rows, 24 duplicates, 24 changes to question parameters, 24 malformed answers, 12 invented answers for empty cases, 12 conflicting bilingual answers and two swapped sides. Twelve mismatched pairs of questions were separately rejected.

Verification accepts the complete set of distinct numeric rows. When submitting both languages, corresponding lines must align. Matching uses exact registered forms. The verifier reuses the mathematical definition in a new session. For an independent mathematical test, [the Python oracle](bench/oracle.py) and [sampling replay](bench/check_sampling.py) verified 1,212 records and 265,682 complete draws including warm-up. An offline exercise also checked 71,936 positive input combinations and 18 type violations. [Earlier WD1 and sampling regressions](reports/mse5/replay.txt) passed.

C2 accounts for 94.5% of all attempted draws. Its 100 accepted questions required 248,083 attempts, with a maximum of 13,664 for one seed. The median direct solve was 0.16 ms. The [prefix experiment](PREFIX.md) tests the distribution and every RNG state. P3 accounts for 74.9% of total cycle time. It scans for the best score and then enumerates all ties, with a fresh execution at verification. Reusing grouped counts within each solve is a separate opportunity.

## Run from a checkout

Use Bash, Rust and Cargo, Python 3.10+, GNU coreutils and diff. Linux is used for the full regression and memory probes. The first build requires access to the locked Cargo dependencies. The Rust engine is shared with the root workspace.

The WD1 conformance snapshot under `spec/` comes from [ontog-spec at 263835f](https://github.com/mountain/ontog-spec/tree/263835f4e555187520faa3ce5b46b61f79aa3c94). Keep its source files and notices together. The commands below start at the repository root.

~~~bash
cd research/mse12
bash five.sh check
bin=target/release/mse5
"$bin" draw C2 1
"$bin" generate D3 2
"$bin" parse en 'How many binary search trees use each key from 1 through 5 exactly once?'
"$bin" ask zh '用从1到5的每个整数各作一次键，能构成多少棵二叉搜索树？'
"$bin" verify zh '用从1到5的每个整数各作一次键，能构成多少棵二叉搜索树？' \
  '用从1到5的每个整数各作一次键，共能构成42棵二叉搜索树。'
bash five.sh measure
bash replay.sh
python3 -B bench/mse5/gallery.py target/viewer.html
~~~

`draw` gives a question and bindings, `generate` runs the five operations, `ask` returns bilingual answers and `verify both` takes the Chinese question, English question, Chinese answer and English answer in order. Use literal line breaks between rows. `five.sh measure` writes a fresh report under `target`. Set CPU affinity externally with `taskset` if appropriate. The HTML viewer displays recorded samples offline. New questions and arbitrary submissions require the Rust executable.
