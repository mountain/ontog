# OntoG M0.2 · One assertion application

[简体中文](README.zh-CN.md) · [Research package](packages/assertion/README.md) · [Base commit](https://github.com/mountain/ontog/commit/c4c557704543f338d3205c95d7103c474992e44e) · [Metamath §4.1.4](https://us.metamath.org/downloads/metamath.pdf#page=133)

**A candidate conclusion can match even when the step deriving it is invalid.** The reader builds one simultaneous substitution from the stack. It checks every required hypothesis and distinct-variable obligation before changing the stack. One rejected step leaves the entire input in place.

M0.2 is a Rust research crate using WD1 records. It reuses the actual `.stack` and `.map` operations from the integer work, L1 finite relations and the M0.1 checked substitution. The template syntax, core, WD1 and MSE sources are unchanged. The package has not been published to the standard library.

## The counterexample

Use modus ponens. Both inputs have exactly the same floating entries. The candidate conclusion is `|- w` in both cases.

| Mandatory position, bottom first | Schema | Good stack | Bad stack |
|---|---|---|---|
| 1 · `$f` wp | `wff P` | `wff u` | `wff u` |
| 2 · `$f` wq | `wff Q` | `wff w` | `wff w` |
| 3 · `$e` premise | `\|- P` | `\|- u` | `\|- u` |
| 4 · `$e` implication | `\|- ( P -> Q )` | `\|- ( u -> w )` | `\|- ( v -> w )` |
| Result | `\|- Q` | Push `\|- w` | Reject at `v` |

The good input consumes four entries and pushes one. The bad input yields `essential-mismatch` at hypothesis `implication` in mandatory slot 4. Token 2, counting the typecode as token 0, should be `u` and is `v`. The conclusion is never expanded in the failing branch. See [the stack](proof/input-mp-wrong.stack) and [the independent proof](reports/oracle.json).

The critical detail is that `P` occurs only in the premises. Inferring a signature from the conclusion alone loses `P`, the information necessary to detect this error. It would also discard the `$d P Q` obligation in the separate restricted variant.

## Reading an assertion

The [registry](data/assertions.relation) maps a name to an ordered hypothesis relation and a named conclusion. The [formulas](data/patterns.relation) still look like the text they produce.

~~~text
{pattern:name}｜{reading:reading}｜{template:expression}

antecedent
slots
|- {wff:P}

conditional
slots
|- ( {wff:P} -> {wff:Q} )

consequent
slots
|- {wff:Q}
~~~

The [hypotheses](data/inference.relation) are ordinary rows of `kind, label, body`. The [marker table](packages/assertion/data/markers.schemeta) reads `$f` as a binding and `$e` as a required match. These strings are data. The [stage table](packages/assertion/data/steps.schemeta) chooses how to read the records.

~~~text
{operation:operation}｜{relation:source}

bind
assignments

distinct
mandatory-pairs

match
mismatch

conclude
conclusion
~~~

1. **Link.** Gather the typed variables from the conclusion and every active essential hypothesis. The L1 `mandatory` join keeps the relevant floating declarations. Reconstruct the mandatory order by declaration position, including interleaved hypotheses and repeated essential expressions. Intersect each assertion-side distinct group with the mandatory variables. Current scope declarations remain separate.
2. **Bind.** Read the required suffix, rejecting underflow. Join the positions of mandatory floating hypotheses with typed stack entries and project the substitution into the linked `.map`. M0.1 checks the map once, separating typecodes from bodies and checking the alphabet. The binding table in a rejection report is diagnostic input only.
3. **Check.** For each required pair, M0.1 looks for a missing license or a shared variable. For each essential hypothesis, instantiate the original template once and compute the difference between the expected singleton and the received singleton. Compare whole token sequences with normalized ASCII whitespace. Stop on the first counterexample. The policy accepts either check order.
4. **Commit.** Instantiate the conclusion once with the same map. Use `Collection::remove` for each top entry and `Collection::write` for the result. The prefix stays in place. A zero-hypothesis axiom just pushes. A successful `wi` result can serve immediately as an input to the next step.

The [L1 plan](packages/assertion/data/application-plan.schemeta) defines the joins, projection and difference. The [Rust linker](src/link.rs) resolves names and checks shapes. The [step reader](src/step.rs) takes positions, dispatches the stages, compares a failing pair of strings for diagnostics and commits the stack transition. M0.1 now exposes reusable binding, expansion and distinctness operations. The interpreter still supplies the stage semantics. Arbitrary new primitive operations require code.

## What the two Python verifiers found

The [offline comparison](bench/oracle.py) uses an independently written, complete uncompressed proof for each case. The primary reference is [ProofScaffold 0.3.1](https://github.com/epistemic-frontier/proof-scaffold/blob/ae2bae2f984caf35765040ba9801d632e18b5109/src/skfd/verifier/mmverify.py). The earlier M0.1 reference is retained. These two scripts share code ancestry. Neither is called by the Rust implementation.

All three agree on 15 common cases. Seven pass and eight fail for the expected reason, covering wrong premises, swapped premises, a wrong final claim, wrong type, short stack and two distinctness errors. Valid cases include self-reference, an explicitly justified empty body, a syntax constructor and a zero-arity axiom.

| Extra comparison | M0.2 | ProofScaffold | Earlier mmverify.py |
|---|---|---|---|
| Interleaved declarations, stack in declaration order | Accept | Accept | Type mismatch |
| Same declarations, floating entries moved to the front | Type mismatch | Type mismatch | Accept |
| Both `$d` and `$e` violated | Distinctness | Distinctness | Essential premise |

Metamath requires the stack to follow the order of mandatory hypotheses. The first two differences affect acceptance. The third only changes which counterexample is seen first. Reversing the two check records reproduces the earlier diagnostic without recompilation. [Pins and replay instructions](vendor/README.md) · [All 18 results](reports/oracle.json).

## More checks

- [7,080 finite applications](tests/properties.rs) use independently constructed strings and occurrence masks. Of these, 572 pass and 6,508 fail. Every test checks the complete resulting stack, including unchanged prefixes on failure.
- [Deployment edits](reports/controls.json) introduce a rule with an unused `$f`, two equal `$e` expressions, a premise-only variable and a three-variable restriction with one optional variable. The same binary consumes four mandatory entries and checks one pair. Repeated essential hypotheses occupy distinct positions. Replacing pop by FIFO removal fails at load.
- [Sampling](tests/step.rs) starts with the native WD1 vocabulary. One selection produces an entire candidate stack in a single lane, split at the existing field separator. Both lanes in these examples carry identical formulas. Failed proposals consume their draws. Across 1,000 seeds per sampler, `mp` needed 1,000 proposals, `separate` needed 1,989, and `guess` with an independently drawn antecedent needed 5,444. The first hit, bindings, full RNG state and following draw match an independent occurrence calculation and the native trace. The two equal `v` rows retain their weights. Deterministic checks do not draw.
- [Scope controls](bench/controls.py) add and remove the missing reverse declaration and recover the original witness. A 10,000-entry stack prefix survives a failed application and a successful retry under a different scope.

## Time and memory

Linux, Xeon Platinum 8573C, Rust 1.89.0 release and Python 3.12.16. Each timed run uses a single logical CPU. Timings and requested heap bytes use separate executables. Peaks are incremental live bytes above the call baseline, including the returned report. RSS also includes code, mappings and allocator effects.

[Single checks](reports/probe/profile.tsv) use 21 new processes for cold probes with the OS file cache intact. The warm probes rotate 12 operations over 360 timing rounds and 48 allocator rounds. The M0.1 references use explicit maps for the same output. M0.2 named cases also copy the small fixture stack and extract bindings from it.

| Operation | Median µs | P95 µs | Extra peak B |
|---|---:|---:|---:|
| M0.2 load | 6,119.970 | 9,013.571 | 406,907 |
| First MP after load | 33.217 | 40.134 | 3,742 |
| M0.1 conclusion only | 4.741 | 5.475 | 2,261 |
| M0.2 complete MP | 9.591 | 13.009 | 3,742 |
| Wrong first premise | 8.630 | 9.910 | 3,742 |
| Wrong second premise | 9.716 | 12.235 | 3,742 |
| MP plus valid `$d` | 15.956 | 19.839 | 5,325 |
| Missing active pair | 13.032 | 16.167 | 5,125 |
| M0.1 syntax substitution | 6.136 | 6.792 | 2,463 |
| M0.2 syntax step | 8.171 | 9.872 | 3,629 |

The current loader links the substitution and finite readers separately before retaining the needed collections. It reads the entire deployment and retains 210,440 heap bytes. Median stand-alone RSS rose from 1,560 to 3,648 KiB. A warm MP check made 319 allocations totaling 12,185 B.

[Demand experiment](reports/demand/summary.json). Synthetic assertions repeat a short essential expression under distinct labels. Each cell measures 31 in-place steps. Input construction is outside the timer.

| Required premises | First wrong µs | Last wrong µs | All valid µs | Peak B |
|---:|---:|---:|---:|---:|
| 2 | 8.110 | 8.801 | 8.689 | 3,457 |
| 16 | 8.153 | 18.139 | 18.129 | 3,457 |
| 256 | 12.406 | 182.441 | 190.398 | 3,457 |

The first failure takes 113 L1 visits for every size. All 256 premises take 1,388. The peak excludes the already stored stack and the linked declaration. Immediately after building a 16,384-entry prefix, success took 28.362 µs, compared to 8.689 µs with no prefix. [Reusing live stacks](reports/reuse/summary.json) over 256 interleaved trials gave 9.017 vs 9.042 µs with the same 118 visits. Successful calls leave their conclusions in place. These results distinguish a freshly populated stack from a sustained workload. They do not isolate a hardware cause.

## MSE-12 × 5

[First run](reports/mse/summary.json) · [Repeat](reports/repeat/summary.json). The same executable runs arithmetic alone or with M0.2 resident after seven checks. The arithmetic verifier is unchanged. These experiments measure coexistence. They do not turn MSE answers into Metamath proofs.

Each run interleaves ten pairs of processes on CPU 8. Each arm checks 1,212 task/seed pairs and 108 repeated boundary cases. Excluding each process's first 12 cycles leaves 1,200 warm observations per arm per run. The two runs share a frozen standalone control covering 265,682 complete RNG states, 264,278 cuts and 1,212 first hits. Both reproduce Trial 11 results, including 652 distinct warm questions and 2,980 answer rows.

| Phase median µs | Math 1 | Resident 1 | Math 2 | Resident 2 |
|---|---:|---:|---:|---:|
| Construct | 516.656 | 466.056 | 481.923 | 446.729 |
| Parse | 58.944 | 59.172 | 57.872 | 59.856 |
| Remaining solve | 16.703 | 15.982 | 15.659 | 15.836 |
| Answer | 3.181 | 3.337 | 3.145 | 3.353 |
| Verify | 1,322.392 | 1,256.699 | 1,281.844 | 1,280.669 |

| Metric | Math 1 | Resident 1 | Math 2 | Resident 2 |
|---|---:|---:|---:|---:|
| Warm total s | 35.946 | 33.140 | 32.509 | 33.018 |
| Cycle median ms | 2.627 | 2.532 | 2.509 | 2.456 |
| Cycle P95 ms | 145.684 | 152.431 | 139.895 | 146.229 |
| Maximum process HWM KiB | 4,920 | 5,356 | 4,924 | 5,364 |

Total time changed by −7.81% and +1.57%. The median paired changes were +0.12% and +0.59%, with five slower pairs out of ten each time. No stable speedup follows. P95 rose about 4.5% in both runs and merits a longer test. Setup took 7.12 and 7.60 ms, retaining 205.51 KiB of heap. The 240 warm heap profiles per arm matched the frozen reference in each phase. Median and maximum incremental peaks were 33.36 and 74.47 KiB.

## Trust boundary and replay

`Machine::apply` consumes an ordered, pre-resolved frame and an already established stack. It checks a single inference. `check` runs a named case on a private stack copy. `verify` additionally requires a singleton final stack and exact token agreement with the claim. A failed final claim can follow a valid transition on that private copy. The reader trusts the deployment, scope resolution, original stack provenance and policy. It does not parse a complete `.mm` file or validate label history, nested source scopes, compressed proof decoding or earlier derivations. L1 budgets still apply per query. Invalid deployments and exhausted budgets are errors.

Extract `OntoG-M02.zip` over the linked base commit. It includes the four local research directories `w1`, `l1`, `m01` and `m02` under `research`. Use Linux, Rust and Python 3.11+. To rerun all three programs, point the variable at a checkout of the pinned ProofScaffold script. Without it, the script reruns Rust and the bundled earlier verifier and only checks the stored ProofScaffold results.

~~~bash
cd research/m02
sha256sum --quiet -c SHA256SUMS
export PROOF_SCAFFOLD_MMVERIFY=/path/to/proof-scaffold/src/skfd/verifier/mmverify.py
bash check.sh
target/release/examples/query target/deployment examples verify mp-wrong '|- w'
target/release/examples/query target/deployment examples check mixed
target/release/examples/query target/deployment examples draw guess 42
bash ../m01/check.sh
~~~

The checks recompute the summaries from recorded measurements. Use new directories for fresh measurements.

~~~bash
python3 -B bench/probe.py measure target/new-probe
python3 -B bench/demand.py measure target/new-demand
python3 -B bench/reuse.py measure target/new-reuse
python3 -B bench/mse_m02.py measure target/new-mse
~~~

Authored code and data follow the project MIT license. [External verifier sources and licenses](vendor/README.md).
