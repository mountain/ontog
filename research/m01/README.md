# OntoG M0.1 · One typed simultaneous substitution

[简体中文](README.zh-CN.md) · [OntoG base](https://github.com/mountain/ontog/commit/c4c557704543f338d3205c95d7103c474992e44e) · [Metamath, §4.1.4](https://us.metamath.org/downloads/metamath.pdf#page=133)

**A repeated slot and a repeated formal variable share the same operation.** Give each key one value and expand the original expression once. The additional work for Metamath is to establish which substitutions are admissible in a given context.

This is an experimental Rust crate. It uses the existing WD1 record grammar, OntoG `Bound`, the native sampler and the L1 finite relation reader. L1 gains `visit_with`, a borrowed input visitor that can stop on the first counterexample. Core, WD1, W1 and the MSE-12 program are unchanged. No standard library package has been published.

## First example

[patterns.relation](data/patterns.relation) supports two readings of the same formula.

~~~text
{pattern:name}｜{reading:reading}｜{template:expression}

nested
slots
|- ( ( {wff:P} -> {wff:Q} ) -> {wff:P} )

plain
tokens
|- ( ( P -> Q ) -> P )
~~~

Use `P ↦ wff ( Q -> R )` and `Q ↦ wff ( R -> P )`. The first token of each supplied entry is its typecode. Both readings produce this conclusion.

~~~text
|- ( ( ( Q -> R ) -> ( R -> P ) ) -> ( Q -> R ) )
~~~

The two original occurrences of `P` share one image. The `Q` inserted with the first image stays a `Q`. With `P ↦ wff ( Q -> P )` and `Q ↦ wff R`, the simpler template `|- ( P -> Q )` yields `|- ( ( Q -> P ) -> R )`. The self-reference is finite. Exchanging `P` and `Q` works for the same reason. No occurs check, recursive substitution or search for a fixed point takes place.

The [compiler](src/pattern.rs) accepts standalone named slots or whitespace-separated math symbols. The token reader classifies whole symbols and assigns internal slot names. Literal braces and dotted names such as `p.1` survive this conversion. All expansions call the same `Bound::expand`. The result normalizes ASCII whitespace and preserves order, multiplicity and case. A typecode alone can supply an empty body if the caller has such a typed entry. The external proof fixture includes an explicit axiom for it.

## Where the semantics live

| Input or plan | Responsibility |
|---|---|
| [substitution.schemeta](data/substitution.schemeta) | Select the data relations, occurrence plan, checks and proposal roots. |
| [types](data/types.relation), [constants](data/constants.relation), [declarations](data/declarations.relation) | Distinguish typecodes, constants and variables with declared types. |
| [images](data/images.relation), [bindings](data/bindings.relation), [applications](data/applications.relation) | Name typed sequences, bind formals to sequences and select a pattern, map and context. |
| [restrictions](data/restrictions.relation), [active](data/active.relation) | Separate obligations of the referenced rule from declarations available at this application. |
| [checks.schemeta](packages/substitution/data/checks.schemeta) | Order the counterexample queries within binding, sequence and distinctness phases and label their failures. |
| [validation.schemeta](packages/substitution/data/validation.schemeta) | Use ordinary L1 projection, distinct, join and anti-join to define admissibility. |
| [draws](data/draws.relation) | Select the native vocabulary root and context for complete proposals. |

The [Rust adapter](src/apply.rs) indexes the snapshot, splits typed values and presents ordinary tables to L1. The signature is a relation over formal and sort. The supplied entries also carry row numbers, so even two identical assignments to a single key can be rejected. Missing, extra and mistyped bindings are separate counterexample queries. Only after those pass does the adapter expose `tokens(formal, position, symbol)` with one-based body positions. The alphabet query rejects unknown symbols. `Report::sequence()` returns an ordered WD1 table with the result typecode at position zero.

For a mandatory pair `X Y`, let `A` and `B` be the sets of variable symbols occurring in the respective bodies. Let `D` contain all ordered pairs of distinct variables from a common active declaration. Acceptance requires the following relation to be empty.

\[
(A\times B)\setminus D
\]

The plan's last four records implement that test.

~~~text
required
join
left-use
right-use

declared
join
left-group
right-group

licensed
without
declared
diagonal

violation
without
required
licensed
~~~

Only variables count. Repetition of the same constant on both sides is fine. An active declaration `u v w` licenses both orders of every distinct pair in that group. Two declarations `u w` and `v w` give no license for `u v`. No transitive closure applies. For three formals the adapter requests each of the three obligations in turn. L1 streams each product and stops at the first violating pair.

| Substitution bodies for `X` and `Y` | Active groups | Outcome |
|---|---|---|
| `( u -> v )`, `w` | `u w`, `v w` | Accept |
| `( u -> v )`, `w` | `u w` | Reject with `v,w` |
| `( u -> v )`, `v` | `u v w` | Reject with `v,v` |
| `T`, `T` | None | Accept |

## Scope of verification

`Machine::apply` takes a ready-made typed map for one conclusion. `check` looks up a named case. `verify` also compares the entire derived token sequence to a supplied claim. Invalid candidates have no usable output. Broken references, bad deployments and exhausted budgets return an error. There is no random choice in these paths.

The application supplies the active scope and trusted typed entries. A matching typecode alone cannot establish that `wff )` is derivable. M0.1 neither parses arbitrary `.mm` databases nor reconstructs mandatory hypotheses from a proof stack. It does not verify essential hypotheses, provenance, label order or compressed proofs. Patterns here have no extra mandatory variables introduced only through essential hypotheses. The deployment and its policy are trusted inputs. Editing a plan changes what the machine accepts. A proof checker would have to fix the policy independently of the certificate.

## Evidence

- [Rust property tests](tests/properties.rs) compare 484 applications in both map orders with an independent token walk. The separate variable-mask checker covers 4,050 cases over two and three formals across five contexts. It accepts 808 and rejects 3,242.
- [The offline oracle](bench/oracle.py) builds 14 small uncompressed proofs and runs [a pinned mmverify.py](vendor/mmverify/README.md). Seven succeed. The rest fail for an incorrect claim (3), wrong type (1) or distinct variable condition (3). All outcomes and failure categories agree. The [report](reports/oracle.json) contains the databases as a common prelude and individual proof tails.
- [Data controls](reports/controls.json) add `w v` to a scope and then remove it. The failing case succeeds and fails again. A new type `term` and a repeated slot give `|- x = x`. Adding an application-specific check via two schemeta records and a one-row relation rejects it with `local-policy`. Neither change recompiles Rust.
- [Demand tests](tests/semantics.rs) skip a 100,000-token body on type mismatch. Adding 4,096 unused applications with unknown symbols leaves the selected check's visitor counters unchanged. Loading still reads and indexes the whole deployment. The evaluator materializes the selected bodies, their variable supports when needed, and the conclusion on success. It never enumerates the space of possible maps.
- `draw` takes a complete native trace before testing the map. Failed proposals consume their draws. On 1,000 seeds per root the tests compare native output, attempts and all 624 RNG words plus the position. The repeated-slot root uses 1,000 proposals, the constrained root 1,989. Two equal `v` rows keep their independent occurrence weights. This experiment uses identical token text in both vocabulary lanes and feeds the first lane to the checker.

## Measurements

Linux, Xeon Platinum 8573C, Rust 1.89.0 release, Python 3.12.16. Each timing experiment pins its processes to one logical CPU. Timing and heap instrumentation use separate executables. Heap peaks are additional live bytes above the call baseline, including its result. Allocation traffic counts all bytes allocated. RSS is process memory and includes code, mappings and allocator effects.

[Single applications](reports/probe/profile.tsv) use 21 fresh processes per cold probe, with the operating system file cache intact. Each warm timing uses 350 observations in rotating order and each heap estimate 42. Median process RSS before load, after load and after first use was 1,560, 2,920 and 2,924 KiB respectively. The retained heap after load was 131,401 B.

| Operation | Median µs | P95 µs | Extra peak B |
|---|---:|---:|---:|
| Load | 1,469.908 | 1,885.082 | 134,551 |
| First nested after load | 19.039 | 19.583 | 3,491 |
| Warm nested | 7.109 | 8.894 | 3,491 |
| Self-reference | 6.376 | 7.371 | 2,853 |
| Swap | 5.723 | 6.686 | 2,591 |
| Valid `$d` | 11.239 | 13.195 | 5,184 |
| Missing pair | 10.457 | 12.151 | 4,984 |
| Shared variable | 10.849 | 12.085 | 5,084 |
| Wrong type | 4.630 | 5.103 | 2,594 |
| Bare nested `Bound` | 0.173 | 0.351 | 330 |

Bare rendering uses two fixed values and a precompiled template. M0.1 also looks up data, constructs typed input tables, executes the plan and returns a report. Warm nested checking makes 239 allocations totaling 10,030 B. Bare expansion makes seven totaling 330 B.

[Support growth](reports/growth/summary.json) uses two synthetic typed bodies, each with `n` distinct variables from disjoint alphabets. A single active group licenses all cross pairs in the positive case. An empty scope exposes the first missing pair in the negative case. Each cell uses 21 warm samples and excludes input setup.

| n per side | Missing µs | All licensed µs | Missing / licensed peak B | Licensed L1 visits |
|---:|---:|---:|---:|---:|
| 1 | 8.362 | 9.120 | 3,685 / 4,381 | 157 |
| 4 | 11.859 | 22.922 | 4,945 / 6,445 | 997 |
| 16 | 29.690 | 247.391 | 10,995 / 16,131 | 23,977 |
| 32 | 75.568 | 1,055.604 | 19,320 / 29,123 | 159,001 |
| 64 | 150.250 | 6,334.037 | 37,312 / 55,107 | 1,155,577 |

A positive check can inspect every required pair. Repeated linear scans of the right-hand tables add another factor. L1 limits each relation query to two million visits. An index on the bound columns would be worth testing before larger proofs.

## MSE-12 × 5 regression

[Paired results](reports/mse/summary.json) compare the same executable running math alone or with a loaded, idle M0.1 machine after six warm checks. Setup is outside the cycles. Neither arm calls M0.1 during arithmetic verification. This measures coexistence. It cannot estimate a future proof-producing MSE verifier.

Ten pairs of processes alternate order. Each arm checks 1,212 distinct task/seed combinations and 108 repeated boundary cases. Discarding each process's first 12 cycles gives 1,200 warm cycles per arm. The frozen sampling control compares 265,682 complete RNG states, 264,278 cuts and 1,212 first hits. Both arms reproduce the saved Trial 11 results, including attempt counts and prefix cuts.

| Phase | Math median µs | Resident median µs | Median extra heap KiB in both |
|---|---:|---:|---:|
| Construct | 389.406 | 388.197 | 25.856 |
| Parse | 55.740 | 55.919 | 4.086 |
| Remaining solve | 15.533 | 13.346 | 0.000 |
| Answer | 3.105 | 3.309 | 0.706 |
| Verify | 1,172.670 | 1,172.914 | 26.417 |

Total wall time went from 30.433 s to 30.396 s (−0.12%). Median cycles were 2.311 and 2.287 ms, P95 130.541 and 128.881 ms. Seven of ten paired blocks slowed down, with median change +3.06%. Leaving one block out moves the total change between −0.65% and +2.06%. Child CPU time rose 0.42%. These results do not establish a stable speedup.

Both arms reproduce all 240 warm heap profiles per arm against Trial 11. Median and maximum incremental peaks were 33.36 and 74.47 KiB. The median RSS increment across setup rose from 4 to 250 KiB. Maximum process high-water marks were 4,828 and 5,128 KiB. Resident setup including six checks took 1.695 ms and retained 128.32 KiB of heap.

## Next test

Apply an assertion with floating and essential hypotheses. Use one substitution across every mandatory hypothesis and the conclusion. Feed a second proof with an identical conclusion but one wrong premise. The stack should reject it and identify the first mismatch.

## Reproduce

Extract `OntoG-M01.zip` at the clean root of the linked OntoG base. It carries `research/m01`, the revised `research/l1` and its original `research/w1` dependency. Use Linux, Rust, Python 3.10+ and the locked Cargo dependencies.

~~~bash
cd research/m01
sha256sum --quiet -c SHA256SUMS
bash check.sh
target/release/examples/query target/deployment examples check nested
target/release/examples/query target/deployment examples verify self '|- ( ( Q -> P ) -> R )'
target/release/examples/query target/deployment examples check dv-missing
target/release/examples/query target/deployment examples draw apart 42
~~~

The script reruns the semantic tests and recomputes published summaries from raw records. For new measurements, choose fresh output directories.

~~~bash
python3 -B bench/probe.py measure target/new-probe
python3 -B bench/growth.py measure target/new-growth
python3 -B bench/mse_m01.py measure target/new-mse
~~~

The independent L1 regression runs with `bash ../l1/check.sh`. Authored code and data follow the repository MIT license. The bundled checker retains its own [MIT license](vendor/mmverify/LICENSE).
