# OntoG M0.3 · Proof origins, visibility and scope

[简体中文](README.zh-CN.md) · [Source package](packages/source/README.md) · [Metamath sections 4.1.3–4.1.4](https://us.metamath.org/downloads/metamath.pdf#page=132) · [Base revision](https://github.com/mountain/ontog/commit/c4c557704543f338d3205c95d7103c474992e44e)

M0.2 checks an assertion against a supplied stack. M0.3 starts with an empty stack and establishes how each entry got there. **A local hypothesis can justify a lemma while being inaccessible to its caller.**

This Rust study reuses WD1, the L1 finite relations, M0.1 substitution, M0.2 assertion application and the existing `stack` and `map`. The template syntax, core, WD1 and MSE sources are unchanged. This research package has not entered the standard library.

## Two blocks and one lemma

~~~text
$c |- T $.
fact $a |- T $.
${
    old   $e |- T $.
    lemma $p |- T $= old $.
$}
${
    fresh $e |- T $.
    test  $p |- T $= fresh lemma $.
$}
~~~

The axiom `fact` deliberately gives us a third source for the same expression. Change only the proof of `test`.

| Labels | Result | Reason |
|---|---|---|
| `fresh lemma` | Pass | The current hypothesis satisfies the lemma's premise. |
| `fact lemma` | Pass | The earlier axiom supplies the same expression. |
| `old lemma` | Reject | Step 1 names an expired hypothesis. The stack remains empty. |
| `lemma` | Reject | The lemma checks in its own block. Its caller is one argument short. |

Move the first closing delimiter to the end. The two blocks are now nested, so `old lemma` succeeds. Restoring the original delimiter restores the rejection. The executable and all labels stay fixed.

### Where did node 3 come from?

`explain test` runs an optional `support` query. All three nodes produce `|- T`. The edges distinguish two questions.

| Consumer | Role | Formal | Producer | Theorem | Actual label | Declaration | Block |
|---|---|---|---|---|---|---:|---:|
| 3 | argument | old | 1 | test | fresh | 8 | 2 |
| 3 | proof | lemma | 2 | lemma | old | 4 | 1 |

The first edge identifies what discharged the premise here. The second identifies what proved the lemma there. Collapsing nodes by expression would erase that distinction. IDs are local to a report. Statement ordinals start at one and include the block delimiters. Physical line numbers play no role.

## What the relations compute

The [source](data/source.relation) and [proof lines](data/proof-lines.relation) use `{marker:kind}｜{name:label}｜{sequence:body}` and `{name:theorem}｜{name:label}`, preserving declaration order and the order of references within each proof. The native deployment and single-file `.mm` reader feed the same linker and verifier.

| [Policy](packages/source/data/policy.relation) | Required extent | Operation |
|---|---|---|
| `$f` | block | push |
| `$e` | block | push |
| `$a` | database | apply |
| `$p` | database | verify |

For one indexed label, Rust supplies the candidate, a strict precedence witness when available, and the applicable extents of its block. The [schemeta plan](packages/source/data/visibility-plan.schemeta) uses natural joins.

| Result | Reading | Source | Argument |
|---|---|---|---|
| prior-source | join | candidate | preceding |
| interpretation | join | prior-source | policy |
| visible | join | interpretation | extent |
| origins | join | proof-nodes | reference-log |
| support | join | dependency-edges | origins |

The last two queries run only on request. `origins` joins on theorem, step and label. `support` joins on the producing node. Selecting `origins` as the explanation in [visibility.schemeta](data/visibility.schemeta) returns three resolved occurrences in place of two dependency edges, with identical verification results. Narrowing `$p` to `block` prevents the cross-block call.

Rust retains the reader, block matching, declaration order, symbol activity, frame construction, label lookup, scheduling and request-local memoization. A policy can narrow visibility. The host rejects attempts to export a hypothesis, bypass a theorem proof, or return ambiguous instructions. The deployment, plans and axioms remain trusted. Returned relations can be queried but cannot serve as trusted inputs to the verifier.

### Three distinctions that matter

- **Identity and depth.** Block 0 is the root. Each opening delimiter creates a new block. The declaration must precede the proof. A local label additionally needs `open < use < end`. Sibling blocks never inherit from each other. Leaving a block retracts active `$v`, `$f`, `$e` and `$d` statements. Labels remain reserved globally.
- **Definition and use.** A captured frame preserves mandatory `$f` and all `$e` in declaration order, together with the required `$d` constraints. The caller supplies the active distinctness context. Adding a later restriction cannot repair an earlier proof. Two required premises with the same expression still occupy two positions.
- **Target and database.** Linking reads all declarations and scripts, validates structure and compiles the assertion frames. `verify(target)` executes only the required proofs. `verify_all()` checks all proofs in order until the first failure. An unrelated faulty proof may coexist with a valid target. A malformed declaration prevents either query.

Each theorem starts with its own empty stack. Only a single final expression equal to the claim earns a completed root in this request. A diamond checks the shared proof once, then checks each application separately. An explicit frame stack handles the 2,048-dependency regression test.

A binary tree of 31 blocks puts an equal hypothesis and a proof in each block. An independent path-prefix test agreed on all 961 pairs, including 129 visible, 465 forward and 367 expired references.

## Independent comparison

All three programs read the same **33 complete microdatabases**. [Inputs and outcomes](reports/oracle.json) include the actual order of proofs entered. The [harness](bench/oracle.py) pins both Python files by digest. They share ancestry and run independently of the Rust engine.

Rust accepted 15 and rejected 18. It agreed on acceptance with ProofScaffold 0.3.1 in 32 cases and with the Wheeler version in 29. The table lists every disagreement.

| Probe | OntoG | ProofScaffold | Wheeler |
|---|---|---|---|
| First of two equal `$e` labels in one block | Pass | Pass | Reject |
| Outer `$e` then inner `$f`, supplied in order | Pass | Pass | Reject |
| Same rule with the floating argument first | Reject | Reject | Pass |
| Redeclare `x` with types `A` then `B` in disjoint blocks | Reject | Pass | Pass |

The last case follows the global type requirement of section 4.1.3. A variable may be redeclared after it expires, subject to type consistency. Both Python programs checked both local proofs. Rust rejected the change at link time. Rust separately diagnoses self-reference, forward references and missing labels, which both Python scripts report as unknown labels.

The study also exposed a false acceptance in M0.1. A typecode spelled `{slot:v0}` collided with a generated slot, changing `{slot:v0} A` into `A A`. Raw token compilation now quotes the leading constant in the same way as body constants. Positive and negative probes exercise this case in all three programs.

## Cost of demand-driven verification

Linux, Xeon Platinum 8573C, Rust 1.89.0 release, pinned to one logical CPU. Medians over 15 rotated rounds after discarding one round. The input text is in memory and OS file caches may be warm. Loading includes deployment, parsing and linking. The first and fifth independent requests include the returned trace and exclude the optional `support` join and JSON rendering. A separate binary measures incremental peak requested heap in KiB. Both requests had the same incremental peak.

| Case | Size | Proofs checked | Load ms | Load peak KiB | First µs | Warm µs | Query peak KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| Unrelated | 0 | 1 | 5.835 | 371.28 | 61.79 | 31.85 | 7.36 |
| Unrelated | 64 | 1 | 5.992 | 546.72 | 64.66 | 31.20 | 7.36 |
| Unrelated | 1,024 | 1 | 19.110 | 3,443.61 | 117.53 | 30.32 | 7.36 |
| Chain | 0 | 1 | 5.929 | 371.28 | 61.57 | 31.44 | 7.36 |
| Chain | 16 | 17 | 6.060 | 415.05 | 206.95 | 162.57 | 18.79 |
| Chain | 128 | 129 | 8.038 | 747.93 | 1,291.32 | 1,233.68 | 135.57 |
| Chain | 512 | 513 | 12.305 | 1,906.99 | 4,697.38 | 4,585.04 | 540.57 |
| Diamond | 3 | 4 | 6.354 | 380.39 | 114.81 | 72.60 | 7.36 |
| Block depth | 0 | 1 | 5.065 | 372.74 | 47.13 | 26.48 | 7.36 |
| Block depth | 1,024 | 1 | 6.016 | 732.59 | 46.96 | 26.61 | 7.36 |

With 1,024 unrelated proofs both loading and the first query cost more. Both endpoints execute one step and take about 31 µs after warm-up. Looking up an enclosing hypothesis at depths 0 and 1,024 took similar time. A chain of 512 required lemmas actually needs 513 proofs and their traces. The diamond checks four proofs and six references with one memo hit. These measurements do not establish a constant-time bound.

[Scope measurements](reports/scope/summary.json) · [Data-only controls](reports/controls.json)

## Sampling and math regression

The native `{choice:input} lemma` proposal samples the four occurrences `old, fresh, fact, fresh`. A rejection discards the entire script. Across 1,000 seeds the verifier tried 1,310 scripts. Accepted counts by position were 0, 332, 325 and 343. First hits, attempt counts and complete RNG states matched the native engine and a separate occurrence sampler. Checking a given proof consumes no randomness.

The same executable ran math alone and math with a resident M0.3 machine. Each run alternated the order of ten process pairs and retained 1,200 warm construct, parse, solve, answer and verify cycles per arm. The verifier stayed idle during timing. The repeat reused the independent sampling and allocation controls and measured both arms and the resident heap again.

| MSE-12 × 5 | Math only | M0.3 resident | Total change | Slower pairs |
|---|---:|---:|---:|---:|
| [First](reports/mse/summary.json) | 32.744 s | 31.576 s | -3.57% | 3/10 |
| [Repeat](reports/repeat/summary.json) | 60.475 s | 53.574 s | -11.41% | 3/10 |

Absolute times varied substantially. The repeat overlapped other build and verification processes. These results give no basis for claiming a speedup. Outputs, first hits and pruning agreed. Independent controls checked 265,682 complete RNG states, 264,278 cuts and 1,212 first hits. All 240 warm allocation samples per arm matched, with a median incremental cycle peak of 33.36 KiB. The small example verifier retained 190.13 KiB of heap after warm-up. The median RSS increase was 1,132 KiB.

## Reproduction and limits

Unpack `OntoG-M03.zip` and run the commands from its project root. Use Linux, Rust, Python 3.11+ and the locked Cargo dependencies. For a live three-way comparison set `PROOF_SCAFFOLD_MMVERIFY` to [this exact revision](https://github.com/epistemic-frontier/proof-scaffold/blob/ae2bae2f984caf35765040ba9801d632e18b5109/src/skfd/verifier/mmverify.py). Without it the harness explicitly skips that external script, retains its recorded results, and reruns Rust and the bundled Wheeler verifier. See the [external verifier and license notes](../m02/vendor/README.md).

~~~bash
cd research/m03
sha256sum --quiet -c SHA256SUMS
bash check.sh
target/release/examples/query target/deployment examples explain test
target/release/examples/query target/deployment examples script test old lemma
target/release/examples/query target/deployment examples draw test 42
~~~

For external input use `mm FILE` for the whole database or `mm FILE NAME` for a target. Use fresh directories to retime.

~~~bash
python3 -B bench/scope.py measure target/new-scope
python3 -B bench/mse_m03.py measure target/new-mse
~~~

The reader accepts a single ASCII file with complete uncompressed proofs. It rejects includes, compressed proofs and `?`. The study did not run all of `set.mm`. Linking still compiles each assertion frame, so a large active environment may be copied many times. The L1 visit budget can limit large explanation queries. The Rust API separates errors from proof rejections. The example CLI also encodes invalid input as `valid=false`, so inspect `reason`.

A natural next test is a saved subproof in a compressed proof. Two reads should share a justification while retaining distinct occurrence IDs and stack positions. The two edge roles in M0.3 make that property observable.
