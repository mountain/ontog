# OntoG M0.4 · Saved subproofs in Metamath

[简体中文](README.zh-CN.md) · [Metamath Appendix B](https://us.metamath.org/downloads/metamath.pdf#page=205) · [Base revision](https://github.com/mountain/ontog/commit/c4c557704543f338d3205c95d7103c474992e44e)

**Save a reference to a checked result. Give each use its own position on the stack.** In this Rust study a WD1 relation records the result of a proof step. Another records every read. A natural join can reconstruct the origin of each read, including reads of previously read results. No OntoG template syntax was added.

## One proof, two independent uses

~~~text
$c |- T $.
fact $a |- T $.
${ left $e |- T $. right $e |- T $. merge $a |- T $. $}
test $p |- T $= ( fact merge ) AZCCBB $.
~~~

With no mandatory hypotheses, `A` denotes `fact`, `B` denotes `merge` and `C` is the first saved result. `Z` tags the preceding proof step. It changes neither stack height nor step number.

| Character | Operation | Step | Stack after the operation, bottom first |
|---|---|---:|---|
| A | Apply fact | 1 | 1 |
| Z | Save node 1 as local slot 1 | — | 1 |
| C | Read slot 1 | 2 | 1, 2 |
| C | Read slot 1 | 3 | 1, 2, 3 |
| B | Apply merge to 2 and 3 | 4 | 1, 4 |
| B | Apply merge to 1 and 4 | 5 | 5 |

Nodes 2 and 3 share origin 1. They occupy distinct argument positions. Consuming them leaves node 1 untouched. In the ordinary proof `fact fact fact merge merge`, all three facts would be evaluated separately.

### Which scope owns a slot?

The [native example](data/source.relation) and [script](data/proof-lines.relation) put a theorem and its caller in sibling blocks. The following lines follow the `merge` declaration above.

~~~text
${ old   $e |- T $. lemma $p |- T $= ( merge ) AZCB $. $}
${ fresh $e |- T $. test  $p |- T $= ( lemma merge ) AZBDCDC $. $}
~~~

In `verify("test")` the caller saves `fresh`, suspends while verifying `lemma` and resumes with its original slot intact. The [history query](packages/sharing/data/sharing-plan.schemeta) returns the following rows, abridged.

| Proof | Block | Slot | Step | Letter offset | New node | Saved producer |
|---|---:|---:|---:|---:|---:|---:|
| lemma | 2 | 1 | 2 | 3 | 3 | 2 · old |
| test | 3 | 1 | 3 | 4 | 6 | 1 · fresh |
| test | 3 | 1 | 5 | 6 | 8 | 1 · fresh |

Each use carries its enclosing theorem and block. Reading a value creates no new lexical scope. Two theorems in the same block also have separate slot spaces. Node IDs belong to one verification request. Offsets count letters only, starting at one, including `Z` and prefix digits. The stack height immediately before a read is in `before`.

## The language boundary

[sharing.schemeta](data/sharing.schemeta) selects the save, read and explanation plans. These are ordinary L1 operations. Here are the records from [sharing-plan.schemeta](packages/sharing/data/sharing-plan.schemeta) laid out horizontally.

| Result | Reading | Source | Argument |
|---|---|---|---|
| at-top | join | save-point | stack-result |
| record | join | at-top | effects |
| in-scope | join | read-point | saved-results |
| restore | join | in-scope | effects |
| history | join | read-events | saved-results |
| sources | project | history | theorem, step, node, source, root |

`saved-results` is keyed by theorem, block and local slot. A frame owns a dense index into the request's saved rows. The reader passes a single matching row into the join. It checks the key again and checks that the producer is an earlier node of this proof. The [effects relation](packages/sharing/data/effects.relation) pairs `save` with `keep` and `read` with `push`. A save stores a producer ID and the original root. It stores no proof body.

After saving a read, the next read can point to its immediate producer or directly to the original producer. Switching `source` to `root` in the read policy changes a reuse edge from node 2 to node 1 in `AZCZBDB`. The argument edges, results, occurrence IDs and stack behavior stay fixed. Changing the explanation from `history` to `sources` selects a projection. Missing, ambiguous and unsafe effects fail closed. [Controls](reports/controls.json) change only deployed files.

Rust still handles lexical analysis, the base-5/base-20 decoder, ordinal arithmetic, the per-proof cursor, stack mutation and scheduling. M0.3 now exposes a trusted instruction reader, retaining its label-only default. M0.4 uses that same verifier, M0.2 frames and M0.1 substitution. Header entries are checked for visibility even when unused. The mandatory prefix comes from the declaration-ordered frame. An unused visible theorem need not be executed. The decoder consumes one step at a time, including across whitespace and comments. A failure on the first instruction leaves a 100,000-letter suffix undecoded.

`verify(target)` links the database and checks the target's dependencies. `verify_all()` checks the entire database. Saving is local to one proof. A completed theorem can be reused within one request, with its mandatory hypotheses and distinct-variable conditions checked at each call. The M0.3 `argument` and `proof` edges are joined by a third role, `reuse`. The printed label `@1` is a diagnostic identifier only. Reports cannot be submitted as proofs.

## Independent comparison

The Rust verifier and [ProofScaffold 0.3.1](https://github.com/epistemic-frontier/proof-scaffold/blob/ae2bae2f984caf35765040ba9801d632e18b5109/src/skfd/verifier/mmverify.py) ran on the same 89 small databases, comprising 56 compressed cases and 33 controls with the target proof written out. The [harness](bench/oracle.py) checks the Python digest and runs it as an independent process. Both programs accepted 50 and rejected 39. All 89 decisions and theorem entry orders agreed. There were four diagnostic name differences, including more specific Rust diagnostics for self and forward references.

For 25 successful pairs the harness reconstructed the tiny target proof from dependency edges and compared the entire label and formula sequence with the written-out control. The other eight pairs failed in the expected categories. The test suite includes the 20/21, 40/41 and 120/121 boundaries, invalid saves, optional and mandatory hypotheses, mixed `$e` and `$f` order, `$d` failures and cross-proof isolation. A separate height model agreed on all 5,460 strings over `A B C Z` of lengths 1–6, with 35 valid. See [raw databases and traces](reports/oracle.json).

These are bounded tests. M0.3's earlier global-type disagreement with ProofScaffold remains documented in [M0.3](../m03/README.md). The M0.4 comparison covers this new corpus only.

## Sharing benchmark

One binary rule consumes two equal premises, always yielding the same short formula. At depth `d` a written-out tree needs 2^(d+1) − 1 label steps. The shared proof uses `d+1` labels, `d` reads and `d` saves. Saves create no formula nodes. Encoded byte length also depends on index width. The large trees were never materialized.

Linux, Xeon Platinum 8573C, Rust 1.89.0 release, logical CPU 8. Medians over 11 rotated rounds after one discarded round. Loading starts with the source string in memory and includes deployment, parsing and linking. First and warm mean requests one and five, each with an empty memo. The incremental peak measures requested heap including the returned trace in a separate binary. The optional explanation joins and JSON rendering are outside the measurement.

| Encoding | Depth | Proof bytes | Nodes | Load ms | First µs | Warm µs | Peak KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| Plain | 0 | 4 | 1 | 5.898 | 59.94 | 35.67 | 8.12 |
| Plain | 4 | 169 | 31 | 6.179 | 308.54 | 280.56 | 21.69 |
| Labels only | 4 | 46 | 31 | 5.882 | 420.44 | 357.82 | 21.69 |
| Saved | 4 | 28 | 9 | 5.517 | 148.78 | 108.29 | 12.08 |
| Plain | 8 | 2,809 | 511 | 5.973 | 4,366.99 | 4,463.52 | 287.62 |
| Labels only | 8 | 526 | 511 | 5.557 | 4,660.28 | 4,381.44 | 287.62 |
| Saved | 8 | 40 | 17 | 5.984 | 216.29 | 179.82 | 18.81 |
| Plain | 10 | 11,257 | 2,047 | 6.057 | 18,357.63 | 18,251.63 | 1,143.99 |
| Labels only | 10 | 2,062 | 2,047 | 5.962 | 17,237.66 | 18,305.95 | 1,143.99 |
| Saved | 10 | 46 | 21 | 6.798 | 250.17 | 208.13 | 22.89 |
| Saved | 32 | 126 | 65 | 6.111 | 744.54 | 660.71 | 60.86 |
| Saved | 128 | 520 | 257 | 5.885 | 2,176.78 | 2,352.47 | 233.61 |
| Saved | 1,024 | 5,406 | 2,049 | 6.580 | 17,997.10 | 17,385.97 | 1,861.37 |

At depth 10, label compression alone cuts the proof field to 2,062 bytes while still executing 2,047 nodes. Saving subproofs cuts it to 46 bytes and 21 nodes. Warm verification took 1/87.7 of the plain time and about 1/50 of the incremental peak heap. These ratios apply to the deliberately repetitive example. A separate unused depth-1,024 proof left the depth-4 query at nine nodes and 12,365 peak bytes. Warm timings were 108 and 146 µs respectively. [Measurements](reports/sharing/summary.json)

### What sharing leaves expensive

The trace shares proof origins. Stack entries and node outputs still own strings. A second test doubles the intermediate expression at each substitution and returns `wff A` in the end. At depth 12, each of the two inputs is 8,195 bytes. Sharing one derivation reduces the nodes from 27 to 15, yet incremental peak heap only falls from 649.95 to 635.89 KiB. Warm times were 7.147 and 5.772 ms. The median uses seven requests per condition after an untimed warm-up, with one full round discarded. See [formula growth](reports/formula/summary.json).

## Sampling and MSE-12 × 5

The [vocabulary](data/choice.vocabulary) retains two occurrences of the same compressed proof, one equivalent unshared proof and one invalid candidate. A rejection discards the whole script. Across 1,000 seeds, 1,310 attempts led to accepted counts of 0, 332, 325 and 343 by position. Native traces, an independent occurrence sampler and the M0.4 result agreed on first hits, attempt counts and complete RNG states. Checking a given proof consumes no randomness.

One executable ran math alone, math with the M0.3 example and math with the M0.4 example. The M0.3 arm used the label-only path of the extended reader. Each resident arm verified its own `test` once and then stayed idle. Ten matched blocks balanced every pair of orders five times each, retaining 1,200 warm cycles per arm. The resident delta includes differences between the two deployments.

| Arm | Total s | Median ms | P95 ms | Retained KiB | RSS delta KiB |
|---|---:|---:|---:|---:|---:|
| Math | 30.597 | 2.336 | 126.587 | 0.00 | 0 |
| M0.3 | 30.040 | 2.277 | 133.532 | 190.13 | 1,188 |
| M0.4 | 29.771 | 2.245 | 128.469 | 222.98 | 1,346 |

| Phase totals, ms | Construct | Parse | Solve | Answer | Verify |
|---|---:|---:|---:|---:|---:|
| Math | 12,747.90 | 88.82 | 2,461.85 | 6.87 | 15,288.40 |
| M0.3 | 12,705.19 | 87.52 | 2,437.93 | 7.96 | 14,797.52 |
| M0.4 | 12,695.76 | 81.13 | 2,391.34 | 7.43 | 14,590.45 |

Cycle totals include work between phases. M0.4 took 0.89% less total time than M0.3, with five of ten pairs slower and a median paired change of +0.10%. Other checks overlapped this run. We infer no speed change. The example retained an additional 32.84 KiB of heap. The median incremental math peak was 33.36 KiB across all three arms. All 240 warm heap samples per arm matched the frozen baseline. Independent controls compared 265,682 complete RNG states, 264,278 cuts and 1,212 first hits. [MSE report](reports/mse/summary.json)

## Reproduction and limits

Unpack `OntoG-M04.zip`. The snapshot contains the full project, including the earlier research packages. Use Linux, Python 3.11+, Rust and the locked Cargo dependencies. Set `PROOF_SCAFFOLD_MMVERIFY` to the pinned external file to repeat the live comparison. Without it the script explicitly skips that process and reruns Rust against recorded Python results. See [external verifier licensing](../m02/vendor/README.md).

~~~bash
cd research/m04
sha256sum --quiet -c SHA256SUMS
bash check.sh
target/release/examples/query target/deployment examples explain test
target/release/examples/query target/deployment examples draw test 42
~~~

To retime, use fresh output directories.

~~~bash
python3 -B bench/sharing.py measure target/new-sharing
python3 -B bench/formula.py measure target/new-formula
python3 -B bench/mse_m04.py measure target/new-mse
~~~

`mm FILE` checks all proofs, and `mm FILE THEOREM` checks a target. The input subset is single-file ASCII with complete proofs. Includes and incomplete `?` steps are unsupported. No full `set.mm` run is claimed. A large optional history join can hit L1's visit budget. The reader, deployment and axioms are trusted. The next useful boundary is sharing immutable expression storage while preserving occurrence-specific stack and diagnostic records.
