# OntoG M0.7 · Proof lifetimes and replay

[简体中文](README.zh-CN.md) · 2026-12-31 · follows [M0.6](../m06/README.md) · Rust research prototype

**A verified assertion outlives the proof stack that produced it.** At a proof boundary the verifier can keep the assertion, its scope information and a pointer into immutable source, then discard the local construction and interval evidence. A later request reconstructs the proof in its original context. Other theorems use its checked interface.

M0.7 verified all **48,699** proofs of one complete, unmodified [set.mm](https://github.com/metamath/set.mm/blob/6241819f34d2089c104734185c45139c45956fa9/set.mm) including the mathboxes, in declaration order. No preloaded answers, trusted theorem prefix or external verifier participate in Rust execution. The database supplies 3,094 `$a` statements as premises. This checks derivations relative to those premises and says nothing about their consistency.

## The policy is data

[The profile](data/lifecycle.schemeta) names three WD1 queries. [The package](packages/lifecycle/data/lifecycle-plan.schemeta) uses ordinary joins and differences. There are no new template operators.

~~~text
{relation:retain}｜{relation:release}｜{relation:restore}

retained
released
origin
~~~

[The lifetime relation](data/lifetimes.relation) assigns an expiry point to each part. Here is the whole policy in the original one-field-per-line spelling.

~~~text
{state:part}｜{lifetime:until}

assertion
database

proof-source
database

dependencies
database

proof-graph
theorem

stack
theorem

saved-steps
theorem
~~~

A `closing` row pairs the theorem label with each live resource. `durations` joins those rows to the lifetime table. The survivors are retained. `pinned` selects otherwise temporary proof graphs whose labels occur in [landmarks](data/landmarks.relation). `released` removes survivors and pinned graphs from the live inventory. To retain just one graph, append `axregszf` on a new data line in `landmarks.relation`. To discard the edge index, change the value after `dependencies` to `theorem`. Run `python3 -B stage.py` after editing source data.

| Resource | Default after a successful proof | Later access |
|---|---|---|
| Assertion, mandatory frame, original scope and active distinctness | Keep | Check every new application and its actual substitutions |
| Proof source | Keep byte range into a shared immutable input | Recover the exact original proof body |
| First-use direct dependencies | Keep | Read the index or reconstruct from a graph |
| Proof graph, occurrences, bindings and interval evidence | Release | Replay just the requested proof or read a pinned graph |
| Stack and live save slots | Release | Fresh per proof, including during replay |

The verifier checks the partition. Missing or conflicting rows, dropping mandatory facts or carrying stack authority across the boundary are errors. A pinned graph can show a historical save, but that save is inaccessible to subsequent proofs. An invalid proof never becomes an available assertion. The streaming observer may have seen a successful prefix when a later statement fails. The CLI only publishes a new TSV after success and refuses to overwrite an existing file.

## What is trusted

[Source linking](src/source.rs) reads one statement at a time from a borrowed ASCII buffer. It interns symbols, indexes prior declarations and filters mandatory `$f` and `$e` hypotheses in declaration order. It computes relevant `$d` pairs in the active scope. This avoids the M0.6 full-table scans for each assertion and per-assertion copies of every active hypothesis.

[The proof executor](src/proof.rs) is a specialized Rust implementation for this Metamath profile. It checks the compressed header even for unused references, label visibility, stack effects, typecodes, simultaneous substitution, actual distinct-variable conditions, essential hypotheses and the final claim. A compressed read refers to a local saved occurrence. [The interval executor](src/interval.rs) compiles the supported WD1 alignment and reuse plans to numeric rows. Ordered concatenations retain construction history. Equality uses exact interval rules. Witnesses and positions are rendered as WD1 rows on demand.

[The lifecycle queries](src/lifecycle.rs) execute in the ordinary L1 engine at every successful close. Rust enforces proof validity, indexing and physical reclamation. This is a new database execution path. Changing arbitrary legacy M0.1–M0.5 plans does not recompile it. The original template sampler and small example verifier still run through M0.6. M0.7 is isolated under `research/`.

## Following one proof after the database closes

Ask for `axregszf`, theorem 34,046, after the last theorem has been checked. Recovery reads the original 208-byte proof body at [34,050,362, 34,050,570) with its retained declarations, scope and distinctness conditions. This reconstructs 64 steps, 7 saves, 11 reads and 119 interval proofs.

- Step 5 applies `cv`. Save slot 1 points to this occurrence. Steps 10 and 54 read the slot at two separate positions.
- Step 64 applies `sylbi`. Essential hypotheses `sylbi.1` and `sylbi.2` come from `n0` at step 20 and `sylib` at step 63 respectively.
- The expected body is node 151 and the received body is node 139. Proof 119 splits their 17 tokens after token 8 and cites proofs 109 and 118 for the two parts.

The [export](reports/setmm/axregszf.json) contains all 13 tables. An [independent example checker](bench/witness.py) flattens just this small example and checks all 196 interval events and 119 proofs by direct token slicing. Run `python3 -B bench/viewer.py target/axregszf.html` for an offline bilingual explorer.

## Verification and replay

| Quantity | Full database |
| --- | ---: |
| Proved statements | 48,699 |
| Steps including recalls, excluding Z | 9,954,986 |
| Saves | 1,064,498 |
| Recalls | 3,727,313 |
| Direct edges | 1,541,519 |
| Essential and final checks | 1,953,230 |
| Interval events | 28,283,452 |
| Interval proofs | 16,232,284 |
| Most comparisons in one proof | 26,684 (`fourierdlem103`) |

The independent reference is [ProofScaffold 0.3.1](https://github.com/epistemic-frontier/proof-scaffold/blob/ae2bae2f984caf35765040ba9801d632e18b5109/src/skfd/verifier/mmverify.py). The unmodified CLI verified the same file. A separate run observed its decoder, recording each successful proof's label, step count, saves, reads and deduplicated direct `$a`/`$p` labels in first-use order. Rust matched all 48,699 rows byte for byte. The [compressed TSV](reports/setmm/proofs.tsv.gz) stores the actual rows. [Reference pin and totals](reports/reference/trace.json) · [Rust totals](reports/setmm/trace.json)

[Audit](reports/setmm/audit.json) rechecked every proof **after the last scope had closed**, using only the committed database, in an additional 9.522 s in one run including row construction. Counts and retained dependencies were checked for each proof. The resulting TSV again matched the reference. The Python comparison does not certify every internal interval edge.

[Restore](src/restore.rs) joins `requests-for-proof`, `established` and `proof-sources`. The source range is half-open, from the first proof token to the start of `$.`, in bytes. For an unpinned graph, the only proof executed is the requested one. Its antecedents must be earlier, established and in scope. Numeric handles are local to the explanation. The 13 exported tables cover the origin, declarations, steps, arguments, bindings, active and required distinctness pairs, saves, reads, sequences, demands, interval uses and equalities.

We compared those tables plus direct dependencies byte for byte for `idi`, `merco1lem13`, `axregszf`, `fourierdlem103`, `fouriersw`, `bdayfinbndlem1` and `young2d`. All three policies agreed.

| Policy | Retained edges | Retained graphs | Dependencies (ms) | Explanation (ms) |
| --- | ---: | ---: | ---: | ---: |
| Default | 1,541,519 | 0 | 0.847 | 54.903 |
| Release edges too | 0 | 0 | 13.599 | 51.566 |
| Pin seven graphs | 1,541,519 | 7 | 0.792 | 63.091 |

Times are single probes on `fourierdlem103`, including table construction, excluding serialization. Exporting 4,461,090 bytes of evidence can dominate the cost. Pinning a graph saves replay work but does not guarantee a faster rendered explanation. [Default](reports/setmm/default.json) · [Release edges](reports/setmm/release-edges.json) · [Seven pins](reports/setmm/landmarks.json)

We changed only the last theorem in two full copies. Both verifiers rejected `young2d` when its conclusion was changed from `A x. B` to `A x. A` or the last compressed character was replaced by `?`. Rust reported a mismatch at token 7 and a bad character at position 308 respectively. [Negative controls](reports/setmm/negative.json) · [Independent results](reports/reference/negative.json)

## Time and memory

Linux x86-64, Xeon Platinum 8573C, Rust 1.89 release, Python 3.12.16. Fresh processes on one logical CPU, three alternating rounds each, median wall time and median peak RSS via `wait4`. Timings include reading the file, setup, verification and exit. No proof exports. Python's normal progress stream went to a temporary file. This measures two concrete CLIs on a shared host, with other work sometimes running on different CPUs.

| Verifier | Three runs (s) | Median (s) | Peak RSS (MiB) |
| --- | ---: | ---: | ---: |
| OntoG M0.7 | 11.552 / 11.311 / 11.934 | 11.552 | 146.38 |
| ProofScaffold `mmverify.py` | 35.154 / 36.248 / 38.054 | 36.248 | 236.22 |

A [separate run](reports/setmm/residency.jsonl) rotated three retention policies on CPU 0. Medians of three full verifications per policy, no explanations requested.

| Policy | Wall (s) | Peak RSS (MiB) |
|---|---:|---:|
| Default, keep edges | 10.902 | 146.38 |
| Release edges | 10.585 | 128.81 |
| Keep edges and seven graphs | 10.771 | 161.89 |

All three runs used 28,283,452 interval events per verification. The direct index adds about 17.57 MiB and lets a client request antecedents without rerunning a proof. Keep it for interactive browsing. Release it for validation-only jobs.

[Three runs each](reports/setmm/runs.jsonl). M0.6 still stops at its global comparison limit on the full file. The [single failed run](reports/setmm/m06-full.json) took 275.58 s and peaked at 3.01 GiB. It cannot provide a whole-database speedup ratio. The next table isolates retention on the first 1,732 complete proofs (597,049 bytes), using the same input, suppressing JSON trace rendering, with three rotating runs on CPU 4.

| Mode | Events | Wall (s) | Peak RSS (MiB) |
| --- | ---: | ---: | ---: |
| M0.6 | 65,517 | 4.842 | 165.43 |
| M0.7 release graphs | 104,989 | 0.289 | 11.44 |
| M0.7 retain graphs | 104,989 | 0.339 | 38.34 |

The M0.6 request had 65,517 events and failed on extending to proof 1,733. M0.7 used 104,989 across the first 1,732 proofs. The higher count reflects rebuilding shared facts across proof boundaries. Within M0.7 the two policies did identical proof work. The comparison across versions also includes the new linker, numeric storage and specialized execution. [Prefix controls](reports/setmm/prefix.json)

## Sampling and MSE-12 × 5

[Sampling](tests/sampling.rs) compared the native draw, a positional sampler and the database verifier over 1,000 seeds. All 1,310 proposals retained their original multiplicity and whole-proposal rejection. First hits by row were 0, 332, 325 and 343. Entire RNG states and retry counts agreed. The 219 M0.6 databases matched the recorded independent verdicts (120 valid, 99 invalid), including all 30 first-difference positions.

| Arm | Total (s) | Median (ms) | P95 (ms) | Retained heap (KiB) | RSS delta (KiB) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Math alone | 33.605 | 2.479 | 144.788 | 0.00 | 24 |
| M0.6 | 32.183 | 2.370 | 137.331 | 296.97 | 1,758 |
| M0.7 | 32.090 | 2.439 | 141.956 | 340.17 | 1,848 |

| Stage totals (ms) | Construct | Parse | Solve | Answer | Verify |
| --- | ---: | ---: | ---: | ---: | ---: |
| Math alone | 14,033.26 | 99.09 | 2,856.39 | 10.57 | 16,601.38 |
| M0.6 | 13,717.60 | 93.83 | 2,686.87 | 10.05 | 15,672.16 |
| M0.7 | 13,669.13 | 97.68 | 2,574.43 | 8.38 | 15,736.82 |

The frozen math code ran alone or with one idle verifier warmed on the same small `test` proof. The full database was absent during these measurements. Each arm had 10 blocks of 12 warm-up and 120 timed cycles, with paired order alternated. M0.7 kept another 43.20 KiB of verifier heap. Total time changed by −0.29% against M0.6, with a +0.62% median paired change, five slower blocks and a leave-one-out range of −2.11% to +4.18%. No reliable speed change is evident. Stage totals exclude between-stage work. Median incremental peak heap was 33.36 KiB in each arm. All 240 warm allocation probes per arm agreed with the frozen control. The independent check covered 265,682 complete RNG states, 264,278 prefix cuts and 1,212 first hits. [Results](reports/mse/summary.json)

## Limits and reproduction

The original 65,536 events, 2,000,000 positioning iterations and 131,072 concatenations are now budgets **per proof**. Resource errors have no truth value. The input buffer, assertion interfaces and indexes still grow with the database. Large distinct-variable groups can generate quadratically many pairs. Retaining every graph can exhaust memory. Only a complete single ASCII file is supported. Includes, incomplete proofs and changing a variable's type across scopes remain outside this profile. The inherited M0.3 `retyped-variable` case is rejected here and accepted by ProofScaffold. Full agreement on this snapshot does not imply equivalence for every Metamath file.

Use 64-bit Linux, Rust with locked dependencies and Python 3.11+. The snapshot supplement `inputs/set.mm` is the unmodified CC0 input, outside the Git tree. With a Git checkout use the linked revision above. The verifier is external. Without the two variables the script runs the small cases and checks the recorded full results. With `SET_MM` it reruns Rust, replay, policy and corruption tests. Adding `PROOF_SCAFFOLD_MMVERIFY` also reruns the independent checks. The source and verifier SHA-256 pins are enforced by [the driver](bench/reference.py).

~~~bash
cd research/m07
sha256sum --quiet -c SHA256SUMS
bash check.sh
export SET_MM="$(realpath ../../inputs/set.mm)"
target/release/examples/stream target/deployment "$SET_MM"
target/release/examples/stream target/deployment "$SET_MM" deps axregszf
target/release/examples/stream target/deployment "$SET_MM" why axregszf >target/why.json
# Optional external verifier
export PROOF_SCAFFOLD_MMVERIFY=/absolute/path/to/mmverify.py
bash check.sh
~~~

Use fresh output directories for new measurements. The M0.6 full-file control is expected to run out of comparison events.

~~~bash
python3 -B bench/setmm.py measure target/new-mm
python3 -B bench/residency.py measure target/new-mm
python3 -B bench/baseline.py prefix target/new-mm
python3 -B bench/baseline.py full target/new-mm
python3 -B bench/setmm.py validate target/new-mm
python3 -B bench/setmm.py policies target/new-mm
python3 -B bench/setmm.py check target/new-mm
python3 -B bench/mse_m07.py measure target/new-mse
python3 -B bench/mse_m07.py check target/new-mse
~~~
