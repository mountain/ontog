# OntoG M0.6 · Construction history and evidence of interval equality

[简体中文](README.zh-CN.md) · 2026-12-30 · follows [M0.5](../m05/README.md) · Rust research prototype

**Different construction histories can share a proof of token-by-token equality.** M0.6 asks for this evidence when checking an essential hypothesis or a final claim. A saved proof licenses reuse of one interval equality. Each application checks its own arguments and scope. WD1 syntax and the sampling algorithm are unchanged.

## A six-token example

The [runnable example](examples/regroup.mm) named `tiny` takes $P=AA$. Parentheses describe the construction and do not occur in the output.

$$
L=(PB)(PB),\qquad R=(P(BP))B.
$$

Both bodies spell `A A B A A B`. The root of the left tree splits after token 3 and the right after token 5. The typed values have IDs 3 and 5. The essential hypothesis of `drop` requires their equality before returning the short conclusion `wff A`.

With `from-left` the solver cuts both sides at relative offset 3. These are the [actual events](reports/controls.json) in demand order, using half-open intervals starting at body offset 0.

| Event | Body span | Result | Evidence |
|---:|---|---|---|
| 1 | [0,6) | Split at 3 | Proof 5 depends on 3 and 4 |
| 2 | [0,3) | Check the first half | Proof 3 depends on 1 and 2 |
| 3 | [0,2) | Same `AA` | Create proof 1 |
| 4 | [2,3) | Same `B` | Create proof 2 |
| 5 | [3,6) | Check the second half | Proof 4 depends on 1 and 2 |
| 6 | [3,5) | Encounter `AA` again | Reuse proof 1 from event 3 |
| 7 | [5,6) | Encounter `B` again | Reuse proof 2 from event 4 |

Event 8 independently checks the final claim. Events are numbered when requested and proofs when established. Events 6 and 3 have different positions in the original expression and share one proof.

Switching only `from-left` to `from-right` changes the first cut from 3 to 5. Both runs agree on the construction graph, bindings, substitution positions, stack behavior and verdict.

## Decisions expressed as relations

The [profile](data/interval.schemeta) keeps the existing one-field-per-line format.

~~~text
{relation:compare}｜{relation:align}｜{relation:reuse}｜{relation:explain}

comparison
from-left
prior-equality
justifications
~~~

These are the central records of the [interval package](packages/interval/data/interval-plan.schemeta).

~~~text
{relation:result}｜{relation:reading}｜{relation:source}｜{template:argument}

from-left
join
left-boundary
boundaries

prior-equality
join
interval-goal
interval-equalities

witnessed
join
interval-uses
interval-equalities

justifications
join
witnessed
demands
~~~

- `encounter` joins `policy-for-intervals` to select a proof rule. `boundaries` supplies each side's available cut.
- `demands` records the label, consumer, mandatory slot, actual producer and both typed values at each check. Only the final producer applies to a claim.
- `interval-uses` records a parent event, absolute offset in the body and the evidence used by each request. `interval-equalities` holds only proven statements, with both sequence nodes, local offsets, width, rule, cut, child proofs and the event that produced the evidence.
- `prior-equality` permits exact reuse in either orientation. `prove-again` uses ordinary set difference to suppress hits. `justifications` connects the current use to the first evidence. `brief-justifications` projects five columns. The single-event `why` query supplies only the selected event, proof and demand rows.

### Trusted kernel

Write $E(u,i,v,j,n)$ when the two spans of length $n$ are tokenwise equal. If a whole span lies in one child, update the node and offset until reaching the smallest subtree containing the span. This creates no new sequence nodes.

Empty intervals are equal. The same interval of the same immutable node is equal to itself. Single tokens use exact symbol identity. Otherwise choose a cut $0<c<n$ and check

$$
E(u,i,v,j,c)\ \land\ E(u,i+c,v,j+c,n-c).
$$

Only a successful prefix schedules the suffix. The disjoint children cover the entire interval. Parent proofs name only completed child proofs. These conditions give an induction on length. Equality also holds in reverse. Check typecodes first. For unequal lengths, locate the earliest discrepancy within the common range before reporting an exhausted side. Full-expression diagnostics count the type at 0 and the first body token at 1.

Rust retains immutable concatenation, offset translation, ordered indexes, the explicit work stack and enforcement of proof-rule preconditions. Equality uses no fingerprints. Identical ordered child pairs can share storage. Occurrence bindings and provenance use the M0.5 relations. The [policy controls](bench/controls.py) reject a shortcut claiming distinct nodes are identical, ambiguous or missing rules, and invalid schemas.

## Formula growth

Let $n=2^k$ and $P=A^n$. Each proof checks a large intermediate and returns the same small conclusion.

1. **Doubling** repeats `A` for $d$ doublings, saves the result and reads it.
2. **Shifted** constructs $(PB)^n$ and uses `Z` to recall the entire value. This isolates construction cost.
3. **Regrouped** saves only $P$, constructs $(PB)^n$ and $((P(BP))B)^{n/2}$ separately and requires distinct value IDs. This forces extensional comparison.
4. **Rotated** compares $(PB)^n$ to $P(BP)^{n-1}B$. Build the latter by starting with $R=BP$ and iterating $R\gets RR(BP)$ until there are $n-1$ repeating units. This removes the common high-level cuts of the third family.

Linux, Xeon Platinum 8573C, Rust 1.89.0 release. The first three families alternate both backends on one logical CPU. Discard the first round and take the median of seven. Load includes parsing and linking from text already in memory. First and warm are requests one and five with fresh evidence each time. Separate processes measure elapsed time and heap. Verification includes the returned proof log. JSON, optional explanation joins and rendering are outside verification. Incremental peak requested heap and process RSS are reported separately.

| Family | Engine | Depth | Body nodes | Load ms | First ms | Warm ms | Warm peak KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| Doubling | M0.5 | 4 | 6 | 7.815 | 0.251 | 0.180 | 19.32 |
| Doubling | M0.6 | 4 | 6 | 8.678 | 0.287 | 0.155 | 22.90 |
| Doubling | M0.5 | 12 | 14 | 7.429 | 0.450 | 0.330 | 32.62 |
| Doubling | M0.6 | 12 | 14 | 8.301 | 0.420 | 0.354 | 36.22 |
| Doubling | M0.5 | 60 | 62 | 7.852 | 1.210 | 1.170 | 105.61 |
| Doubling | M0.6 | 60 | 62 | 8.027 | 1.575 | 1.188 | 109.23 |
| Shifted | M0.5 | 4 | 79 | 7.683 | 0.377 | 0.277 | 36.66 |
| Shifted | M0.6 | 4 | 12 | 9.947 | 0.421 | 0.260 | 30.12 |
| Shifted | M0.5 | 8 | 1,279 | 7.279 | 1.098 | 1.089 | 226.66 |
| Shifted | M0.6 | 8 | 20 | 8.188 | 0.479 | 0.446 | 45.40 |
| Shifted | M0.5 | 12 | 20,479 | 7.486 | 10.712 | 10.330 | 3,067.21 |
| Shifted | M0.6 | 12 | 28 | 9.284 | 0.655 | 0.616 | 55.81 |
| Shifted | M0.6 | 14 | 32 | 8.816 | 0.648 | 0.713 | 61.21 |
| Shifted | M0.6 | 30 | 64 | 7.967 | 1.340 | 1.264 | 110.48 |
| Regrouped | M0.5 | 4 | 81 | 7.602 | 0.477 | 0.381 | 43.08 |
| Regrouped | M0.6 | 4 | 18 | 8.179 | 0.650 | 0.397 | 45.21 |
| Regrouped | M0.5 | 8 | 1,281 | 11.166 | 1.574 | 1.069 | 234.54 |
| Regrouped | M0.6 | 8 | 30 | 7.554 | 0.734 | 0.640 | 68.22 |
| Regrouped | M0.5 | 12 | 20,481 | 7.328 | 10.415 | 10.473 | 3,081.70 |
| Regrouped | M0.6 | 12 | 42 | 8.711 | 0.872 | 0.864 | 95.65 |
| Regrouped | M0.6 | 14 | 48 | 8.154 | 1.001 | 1.150 | 105.87 |
| Regrouped | M0.6 | 30 | 96 | 8.244 | 2.039 | 2.191 | 205.03 |

Pure doubling already aligns with M0.5. At depth 60 both versions have 62 body nodes, with additional evidence recorded by M0.6. At $k=30$ the regrouped case has 95 proof steps, 96 body nodes, 66 interval events including the claim, 35 proven equalities and 31 hits.

M0.5 reached its original normalization limit in all six probes at $k=14,20,30$ for families 2 and 3. Those runs have no verdict or timing in the table. [Raw samples](reports/growth/runs.jsonl) · [Summary](reports/growth/summary.json) · [Budget controls](reports/growth/budgets.json)

### What reuse saves

The third family keeps the construction graph and proof instructions fixed while changing only the profile. Rotate the three configurations after one warm-up each and report medians over seven requests. [Reuse controls](reports/policy/summary.json)

| Policy | $k$ | Events | Proofs | Hits | Warm ms | Peak KiB |
|---|---:|---:|---:|---:|---:|---:|
| from-left | 4 | 14 | 9 | 5 | 0.480 | 45.21 |
| from-right | 4 | 14 | 9 | 5 | 0.593 | 45.21 |
| prove-again | 4 | 64 | 64 | 0 | 0.864 | 77.61 |
| from-left | 8 | 22 | 13 | 9 | 0.764 | 68.22 |
| from-right | 8 | 22 | 13 | 9 | 0.814 | 68.22 |
| prove-again | 8 | 1024 | 1024 | 0 | 6.796 | 708.91 |
| from-left | 10 | 26 | 15 | 11 | 0.957 | 84.66 |
| from-right | 10 | 26 | 15 | 11 | 0.860 | 84.65 |
| prove-again | 10 | 4096 | 4096 | 0 | 26.802 | 2,714.96 |

The default uses $2k+6$ events here. The bottom pair has different groupings. Each higher doubling proves one half and reuses that proof for the other. Disabling reuse gives $4\cdot2^k$ events in these cases, including the final claim.

### Demand can still generate many different questions

| Rotation $k$ | Body nodes | Events | Proofs | Hits | Warm ms | Peak KiB |
|---|---:|---:|---:|---:|---:|---:|
| 4 | 21 | 46 | 25 | 21 | 0.763 | 73.56 |
| 8 | 37 | 196 | 100 | 96 | 1.798 | 186.69 |
| 12 | 53 | 544 | 274 | 270 | 3.551 | 415.03 |
| 14 | 61 | 824 | 414 | 410 | 8.518 | 573.55 |
| 20 | 85 | 2256 | 1130 | 1126 | 10.301 | 1,479.70 |
| 30 | 125 | 7486 | 3745 | 3741 | 32.895 | 4,573.76 |

The fourth family generates many more distinct local offsets. These measurements imply no linear guarantee for arbitrary compressed strings. Each replay is bounded by 65,536 comparison events, 2,000,000 interval descent iterations and the existing limit of 131,072 structural index entries. Exceeding these budgets or overflowing the length is a resource error. The proof remains undecided. Indexed explanation queries also avoid scanning three entire tables for each event. [Rotated periods](reports/rotation/summary.json)

## Cross-checks and sampling

- Run the pinned [ProofScaffold 0.3.1](../m02/vendor/README.md) `mmverify.py` at `ae2bae2f984caf35765040ba9801d632e18b5109` after checking its digest. Both implementations accepted 120 and rejected 99 of the same 219 databases, including 121 compressed and 98 expanded inputs. We also checked labels and expressions for 60 successful proof pairs and the first differing token and position in 30 negative cases. External verification covered doubling through depth 12, regrouped shifted expressions through $k=7$ and rotation through $k=6$. [Inputs and results](reports/oracle.json)
- The [independent certificate checker](bench/certificates.py) reconstructs six positive cases from the fixture vocabulary and exported relations. It checks interval coverage, acyclicity, creation order, reference orientation and actual arguments. It rejects nine kinds of corruption. Coverage includes doubling at depth 60 and an alternative shifted construction at $k=30$. The external Python verifier did not expand those enormous formulas. [Results](reports/certificates.json)
- All 650 pairs of subintervals in two differently grouped trees matched flat slices. A failed prefix left a huge suffix untouched. With rotation at $k=30$, replacing only the final `B` with `C` gave the exact position 1,152,921,505,680,588,800. Recalling an earlier saved slot moved the first discrepancy to 3,221,225,475.
- Equality evidence lives for one replay. Each application rechecks `$f`, `$e`, `$d` and scope. Repeated candidates keep their original multiplicities. Rejection resamples the entire script. Over 1,000 seeds and 1,310 attempts, the four rows were accepted 0, 332, 325 and 343 times. First hits, counts and full RNG states matched native draws and an independent occurrence sampler.

## MSE-12 × 5 regression

The frozen math program ran alone or with a warmed M0.5 or M0.6 instance resident. Run order alternated over ten matched blocks. In each block the first twelve cycles were checked and the next 120 timed. The verifier is idle during math. This measures co-residency and semantic regression.

| Arm | Total s | Median ms | P95 ms | Retained KiB | RSS change KiB |
|---|---:|---:|---:|---:|---:|
| Math only | 33.018 | 2.533 | 147.515 | 0.00 | 16 |
| M0.5 | 33.159 | 2.554 | 149.171 | 259.65 | 1,652 |
| M0.6 | 33.337 | 2.479 | 143.038 | 296.97 | 1,748 |

| Phase totals, ms | Construct | Parse | Solve | Answer | Verify |
|---|---:|---:|---:|---:|---:|
| Math only | 13,849.18 | 106.20 | 2,680.87 | 7.31 | 16,368.38 |
| M0.5 | 14,155.60 | 95.56 | 2,716.02 | 6.84 | 16,180.34 |
| M0.6 | 14,333.58 | 93.53 | 2,768.68 | 8.22 | 16,129.92 |

Cycle totals include work between phases. M0.6 retained 37.32 KiB more heap than M0.5. Total warm time rose 0.54%, with a median paired change of −1.81% and four of ten pairs slower. Omitting one block at a time gives a range of −2.39% to +1.67% for the total change. We infer no reliable change in math speed. The median incremental cycle peak was 33.36 KiB in all three arms.

Independent controls checked 265,682 complete RNG states, 264,278 prefix cuts and 1,212 first hits. Each arm's 240 warm heap samples matched the frozen reference on incremental phase peaks, net bytes, traffic and allocation counts. [Regression summary](reports/mse/summary.json)

## Reproduction

Start at the root of the snapshot on 64-bit Linux with Python 3.11+, Rust and the locked dependencies. Set `PROOF_SCAFFOLD_MMVERIFY` to the pinned external file to rerun that comparison. The snapshot excludes that script. Without it, the check explicitly reports the skip and compares fresh Rust output to saved Python results.

~~~bash
cd research/m06
sha256sum --quiet -c SHA256SUMS
bash check.sh
target/release/examples/query target/deployment examples graph examples/regroup.mm tiny
target/release/examples/query target/deployment examples why examples/regroup.mm tiny 6
target/release/examples/query target/deployment examples trace examples/regroup.mm tiny 7 6
target/release/examples/query target/deployment examples draw test 42
~~~

To retime, run these sequentially with fresh output directories.

~~~bash
python3 -B bench/growth.py measure target/new-growth
python3 -B bench/policy.py measure target/new-policy
python3 -B bench/rotation.py measure target/new-rotation
python3 -B bench/mse_m06.py measure target/new-mse_m06
~~~

The M0.4 single-file ASCII subset still excludes includes and incomplete `?` proofs. We made no full `set.mm` run. The next useful question is whether a few proven equalities can justify overlapping intervals of the same period at different offsets, while keeping all evidence independently replayable.
