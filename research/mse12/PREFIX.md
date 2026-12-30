# Pruning impossible prefixes in MSE-12 × 5

Trial 9 · 2026-12-30 · [简体中文](PREFIX.zh-CN.md) · [Baseline](https://github.com/mountain/ontog/commit/4952e108d57d27e38d4eb43269547f4b9f222c7c) · [Rust](src/bin/mse5/prefix.rs)

**The first successful proposal stays the same for each seed.** With the deployed C2 vocabulary, 240,158 of 248,083 warm attempts failed before the second number needed a value. The solver started 105 times instead of 27,388. Five starts failed the four-digit product bound and 100 produced questions.

## A concrete prefix

The [bilingual question](examples/questions/data/mse-c2.article) first draws `{integer:points}`, then `{integer:partner}`. Call them n and p. The first goal in the [exercise stack](examples/queries/data/exercises/exercise-c2-goals.stack) requires a [split](examples/queries/data/mse-C/catalan-split.law) and [two ranges](examples/queries/data/eligibility/allow-chord-sides.law). These give

$$
p=2+2L,\qquad n=p+2R,\qquad 1\le L,R\le9.
$$

Thus n must be even and between 6 and 38. A three-digit width fails immediately. A two-digit number starting with 4 also fails. Once n is known, p must be even and satisfy

$$
\max(4,n-18)\le p\le\min(20,n-2).
$$

For n = 20 the range is 4 through 18 in steps of two. Seed 1 first succeeds at attempt 997 with p = 12. The two sides have 5 and 4 pairs, giving 42 × 14 = 588 matchings. The prefix test also admits n = 38, p = 20. Only the ordinary solver checks the final Catalan product and rejects that case.

## Why the sampler stays reproducible

1. The first construction of each family derives affine forms from the leading required guard. A range supplies a variable. Addition and multiplication by a positive literal propagate coefficients. The plan projects each slot and the difference of two slots to enclosing intervals and a congruence from the coefficient GCD. Subtracting the forms cancels shared variables. This retains the dependence on the first slot.
2. A partial decimal value denotes an interval. If it misses any necessary bound or congruence, all completions fail that guard. The implementation drops the rest of the arithmetic, trace construction, rendering and solving for that attempt. A surviving path is rendered and checked by the usual interpreter, including uniqueness or complete enumeration as declared.
3. Every original row choice still occurs in order, including one-row tables and variable-length rejection inside `PyRandom::below`. A discarded suffix consumes random choices only. The attempt counter advances exactly once. By induction the next attempt starts in the same RNG state. This preserves the first hit and the failure boundary at every cap. Work is still linear in the number of random choices.

For a positive k-digit integer the raw probability is $1/(3\cdot4\cdot9\cdot10^{k-1})$. Independent proposals conditioned on acceptance preserve relative weights. The [offline oracle](bench/mse5/prefix_oracle.py) finds 81 linearly feasible pairs and 53 valid pairs. Raw success probability is $557/1166400$, or about 2,094 proposals per hit in expectation. The individual conditional probabilities are $100/557$ for 3 pairs, $10/557$ for 23 and $1/557$ for 27. Uniform sampling from the valid pairs would bias the output. Only tests enumerate the small domain.

The optimization lives in the research adapter. It supports one bilingual article record, one or two positive decimal slots, at most two free range variables and the closed arithmetic subset above. It checks the [primitive profile](bench/mse5/prefix-profile.schemeta) against the validated WD1 lock. Question and law content is read at runtime. Missing locks, unfamiliar readers, unsupported guards, hidden bindings or inconclusive compilation select the original generator. No grammar, question, arithmetic, solver or vocabulary files changed. Set `ONTOG_PREFIX=off` for a control.

## Measurements

Intel Xeon Platinum 8573C, Linux x86-64, Rust 1.89.0 release, Python 3.12.16, timed processes pinned to logical CPU 3. Each case used seed 0 for warm-up, seeds 1–100 for time and 1–20 for the separate allocator probe. Construction includes finding the first witness or proving uniqueness. Solving resumes that session. Verification starts fresh from both texts. Columns are independent medians and do not add up.

**The primary timing comparison alternates two independent suites in the same executable.** Each path ran first for 50 seeds per family. C2 was faster on all 100 pairs. Construction sped up by 19.16× at the median and the full cycle by 9.23×. Cycle P95 fell from 59.96 to 4.33 ms.

| Sample | Construct µs | Parse µs | Resume µs | Answer µs | Verify µs | Cycle ms |
|---|---:|---:|---:|---:|---:|---:|
| C2 · old | 9,066.16 | 85.86 | 2.60 | 4.72 | 339.62 | 10.001 |
| C2 · new | 473.21 | 80.17 | 1.86 | 3.78 | 319.60 | 1.084 |
| ALL · old | 1,037.54 | 56.84 | 13.43 | 3.57 | 1,650.65 | 4.623 |
| ALL · new | 510.63 | 57.64 | 11.67 | 3.26 | 1,678.37 | 3.661 |

### All families and memory

Arrows go from reference to pruned. Times come from the paired experiment. Memory comes from separate allocator processes. Traffic counts all allocations, including freed ones. Peak is the maximum live heap increase over the start of a question. Both versions have the same median cycle peak in each family. C2 construction alone went from 35.31 to 34.87 KiB. Later phases set the cycle peak.

| Case | Solver starts | Median cycle ms | P95 ms | Median traffic KiB | Peak KiB |
|---|---:|---:|---:|---:|---:|
| P1 | 434 → 113 | 12.287 → 12.431 | 27.42 → 29.36 | 6,284.3 → 6,227.3 | 44.27 |
| P2 | 447 → 222 | 8.591 → 9.304 | 16.29 → 16.00 | 4,874.8 → 4,824.3 | 34.24 |
| P3 | 434 → 100 | 295.973 → 290.555 | 894.93 → 896.51 | 136,854.5 → 136,847.5 | 32.09 |
| C1 | 373 → 100 | 0.449 → 0.342 | 2.95 → 2.67 | 344.1 → 296.1 | 16.35 |
| C2 | 27,388 → 105 | 10.001 → 1.084 | 59.96 → 4.33 | 6,919.0 → 552.2 | 39.74 |
| C3 | 100 → 100 | 0.481 → 0.463 | 2.62 → 2.28 | 586.7 → 585.4 | 15.54 |
| L1 | 107 → 107 | 3.649 → 3.686 | 9.17 → 9.16 | 3,412.4 → 3,411.0 | 30.34 |
| L2 | 102 → 102 | 2.551 → 2.181 | 7.15 → 6.43 | 1,880.7 → 1,879.3 | 23.93 |
| L3 | 102 → 102 | 3.867 → 3.874 | 44.25 → 48.58 | 2,371.5 → 2,370.1 | 33.52 |
| D1 | 356 → 100 | 4.378 → 4.710 | 21.99 → 19.11 | 2,199.7 → 2,175.0 | 41.06 |
| D2 | 356 → 100 | 0.843 → 0.781 | 3.77 → 3.73 | 662.1 → 638.2 | 22.51 |
| D3 | 1,981 → 139 | 48.425 → 46.288 | 82.16 → 81.26 | 23,429.6 → 23,099.6 | 70.86 |
| ALL | 32,180 → 1,390 | 4.623 → 3.661 | 202.48 → 196.59 | 2,921.5 → 2,363.0 | 33.36 |

For 1,200 timed pairs, summed wall time fell from 46.530 to 44.929 seconds, a 3.44% reduction. C2 accounts for 1.383 seconds of the saving. P3 still used 34.635 seconds, about 77% of the new total. Its cost is dominated by searching candidates, collecting ties and running verification again.

A second comparison used the exact merged commit and the new binary in separate runs. C2 medians were 9.127 → 0.442 ms for construction and 9.586 → 1.024 ms per cycle. Total wall time across the whole suite rose from 45.155 to 45.840 seconds, with P3 rising from 33.743 to 35.356 seconds. Both measurements show a large C2 gain. Variation in long cases limits conclusions about overall throughput.

Across 21 fresh loads the median changed from 24.42 to 28.03 ms. Median RSS after load was 4,196 → 4,244 KiB and the timed process high-water mark was 4,580 → 4,612 KiB. The single cold seed-0 C2 cycle excluding load took 22.24 → 6.24 ms. Median allocation calls per warm C2 cycle were 122,817.5 → 6,716. The main memory benefit is lower allocation traffic.

### Validation and replay

The 1,200 warm samples covered 652 different bilingual questions and 2,980 answer rows. Including warm-up, all 1,212 cycles matched on case, seed, attempt, parameters, both prompts, answers, rows, accepted-session work and verification. Rust compared all 624 RNG words and the position after each of 265,682 proposals. With seed 0, C2 still exhausts a 3,085-attempt cap and first succeeds with $(10,4)$ at attempt 3,086.

Run from `research/mse12`. The check validates the recorded samples. Measurement writes to a fresh target directory. By default the control disables pruning in the same executable. Set `ONTOG_BASELINE` to a checkout of the base repository for a separate historical build. Paired timings always use two paths in one executable.

~~~sh
bash prefix.sh check
bash five.sh check
bash prefix.sh measure
~~~

[Standalone runs](reports/prefix/comparison.json) · [Paired times](reports/prefix/paired.json) · [Raw pairs](reports/prefix/pairs.jsonl) · [Exact probabilities](reports/prefix/oracle.json) · [Old](reports/prefix/old/profile.tsv) · [New](reports/prefix/new/profile.tsv)
