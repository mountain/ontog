# M0.7 · v0.0.2 source layout and proof lifetimes

[简体中文](CATALOG.zh-CN.md) · [M0.7 background](README.md) · [Full measurements](reports/catalog.json) · [Isolated decisions](reports/catalog-cost.json)

Packing the source changes how an author maintains the program. The current adapter expands it before execution. The split and v0.0.2 deployments had **119 byte-identical files**. No proof work is removed by repacking. A separate change in [lifecycle.rs](src/lifecycle.rs) avoids interpreting the same retention policy for every ordinary label.

## What the verifier may reuse

The existing loader evaluates all three commit queries on the empty theorem label and checks the complete partition of resources. This validation still runs. After L1 has linked the plan, the loader follows the configured retention and release queries and `pinned`. It resolves the *operation* of each reading and collects the literals in columns with role `theorem` in reachable base relations. It does not enumerate derived rows or upcoming theorem labels.

For base facts, projection, natural join, existence and absence, exchanging two theorem labels outside this finite set preserves every equality. L1 checks the type of each shared role and projection preserves roles. A label spelled `database` cannot thereby change a value of role `until`. Tuple equality and first-occurrence filtering are preserved. Consequently encounter order, short circuits and visit counts of the original evaluation are invariant under the exchange. Each query starts with a fresh L1 work counter, and the machine holds the same immutable deployment and visit budget throughout. Since the empty label already passed, its two decisions can be reused for any other label outside the set. The fast path skips visits and does not simulate internal work counters.

- A named exception still incurs ordinary evaluation when reached. A conflicting exception can still reject the proof at commit.
- A reachable range, guard, unrecognized operation, failed analysis or literal empty label disables sharing. Rebuilding the machine recomputes the analysis.
- No assertion check, proof graph or answer is cached by this optimization. Source recovery uses its original query. Occurrence sampling and random draws are unchanged.

## Full database

Fresh Linux processes, Rust 1.89.0 release, shared Intel Xeon Platinum 8573C, CPU 6. The order rotated ABC, BCA, CAB. Each cell reports an independent median of three trials. The wall interval includes process startup and teardown. CPU is user plus system time from `wait4`, which also supplies peak RSS. Setup includes machine loading and reading all of `set.mm`. Verification includes parsing and checking proofs. Catalog expansion, compilation and trace export are outside the timed runs.

| Arm | Wall s (range) | CPU s | Setup ms | Verify s | Peak KiB |
|---|---:|---:|---:|---:|---:|
| A · original binary, split sources | 20.560 (19.576–22.853) | 20.367 | 130.7 | 20.336 | 149,864 |
| B · same binary, v0.0.2 deployment | 18.316 (17.774–34.910) | 18.219 | 91.5 | 18.090 | 149,908 |
| C · policy sharing, v0.0.2 deployment | 15.759 (14.871–21.092) | 15.567 | 68.4 | 15.618 | 149,780 |

A and B are a control for host variation. Their distributions overlap widely. C was faster than B in two rounds and slower in one. The evidence supports a local saving, with too much variation to assign a reliable whole-database speedup. Peak memory stayed near 146 MiB.

**Isolating the policy.** One release test on CPU 1 loaded the same plan once, then alternated the original evaluator and the reuse path in both orders over all 48,699 actual labels. The default profile has no exceptions. The median time per complete label pass was **1.823 s versus 0.153 ms**. These intervals include collecting two flags per label. They exclude input, proof checking and output formatting. All six post-timing TSV files were byte-identical to the expected per-label decisions (retain dependencies, release graph). Their SHA-256 was `cc70fd61e22a5215269ca93e5540052a895ed4bc995b569f25288fa423ab9741`. This measures only the cost of a policy lookup on this profile.

### Paired runs with one deployment

Given the variation above, we repeated the full check on CPU 1. Both executables read **the same directory** expanded from the catalog. We alternated AB and BA for six pairs, each with two fresh processes. [All twelve runs](reports/catalog-pairs.json) include the verification counters.

| Median | Original | Shared policy |
|---|---:|---:|
| Wall | 12.290 s | 10.140 s |
| CPU | 12.201 s | 10.069 s |
| Setup and input | 50.06 ms | 49.24 ms |
| Parse and verify | 12.175 s | 10.029 s |
| Peak RSS | 149,862 KiB | 149,690 KiB |

All six pairs took less time with sharing. The median of the six relative reductions is 18.46% (range 11.39%–22.56%). Comparing the two wall-time medians directly gives 17.50%. These are different statistics. Keep the CPU 6 and CPU 1 series separate. The effect size is specific to this machine and the default policy.

## Verification and controls

The original executable came from commit `91b2e0cc30bedf4fd332e901037b3273dc2c072c`, built before editing the verifier. Each timed run checked the complete pinned [set.mm](https://github.com/metamath/set.mm/blob/6241819f34d2089c104734185c45139c45956fa9/set.mm) and matched the archived verification counters. Two extra runs exported all successful proofs from A and C. The TSV bytes matched each other, the [archive](reports/setmm/proofs.tsv.gz) and a fresh, independent decoder trace from [ProofScaffold 0.3.1](https://github.com/epistemic-frontier/proof-scaffold/blob/ae2bae2f984caf35765040ba9801d632e18b5109/src/skfd/verifier/mmverify.py). No reference result enters Rust verification.

The rows cover 48,699 theorems, 9,954,986 steps, 1,064,498 saves, 3,727,313 reads and 1,541,519 first-use direct dependency edges. The [pinned digests](reports/reference/trace.json) identify the inputs and the exact TSV. Changing the last theorem `young2d` to claim the wrong result or contain an unfinished compressed proof was rejected in C. [Python negative verdicts](reports/reference/negative.json) are archived from the earlier run.

Fifteen regular Rust tests passed, including named and duplicate exceptions, projection and intersection, a range fallback, insufficient budget, replay and sampling. The optional policy timing test ran separately. The controls also checked eight invalid policies, retention changes and exact reconstruction. The 120 valid and 99 invalid M0.6 controls agreed with archived ProofScaffold results, including 30 mismatch positions. The 33 M0.3 decisions were preserved, including the known `retyped-variable` disagreement. Agreement on the pinned snapshot does not establish equivalence on arbitrary input.

## Reproduce

Run the following from the repository root on Linux, with fresh destination paths. The offline edition provides `research/m07-base` from the original revision. In a Git checkout without that directory, extract its `Cargo.toml`, `Cargo.lock`, `src`, `examples`, `packages` and `data` from the revision above into this sibling directory. This directory’s `SHA256SUMS` includes the new measurements. The original manifest remains at the revision above.

~~~sh
mkdir -p target/catalog research/m07/target
rustc --edition=2021 -O catalog/layout.rs -o target/catalog/layout
python3 -B catalog/assemble.py prepare target/catalog/project
cp -R target/catalog/project/research/m07/target/deployment research/m07/target/v002-deployment
cd research/m07
python3 -B ../m06/stage.py
python3 -B stage.py
cargo build --manifest-path ../m07-base/Cargo.toml --release --locked --example stream
cargo build --release --locked --example stream
cargo test --release --locked --lib --tests
python3 -B bench/controls.py
python3 -B bench/cases.py
python3 -B bench/catalog_cost.py --cpu 1
python3 -B bench/catalog_pairs.py "$SET_MM" ../m07-base/target/release/examples/stream target/release/examples/stream target/v002-deployment target/pairs.json --cpu 1
python3 -B bench/reference.py trace --set-mm "$SET_MM" --proof-scaffold "$MMVERIFY" --out target/reference
python3 -B bench/catalog.py "$SET_MM" ../m07-base/target/release/examples/stream target/check.json --cpu 6 --reference-tsv target/reference/proofs.tsv
~~~

Set `SET_MM` and `MMVERIFY` to absolute paths for the pinned files. Select available CPU numbers or omit `--cpu`. To compare only against the archived trace, omit the Python trace command and `--reference-tsv`. The driver checks every deployed file before timing, then compares the proof rows and runs both full-database negative cases.
