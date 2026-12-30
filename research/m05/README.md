# OntoG M0.5 · Shared expressions and local occurrences

[简体中文](README.zh-CN.md) · 2026-12-30 · follows [M0.4](../m04/README.md) · Rust research prototype

**Store an equal token sequence once. Compute a substitution once when its inputs agree. Check each use in its own context.** These rules give separate identities to a value, an expansion and an occurrence in a proof. M0.5 uses ordinary WD1 relations, natural joins and projections. It leaves the template grammar, random generator and MSE math program unchanged.

## A proof small enough to check by hand

In the [example](examples/double.mm), `a` produces `wff A` and `dup` doubles its body. The essential hypothesis of `drop` requires the second stack item to equal the first before returning the small conclusion `wff A`.

~~~text
$c wff A $.
$v x $.
fx $f wff x $.
a $a wff A $.
dup $a wff x x $.
${
  hx $e wff x $.
  drop $a wff A $.
$}
test  $p wff A $= ( a dup drop ) ABBBZDC $.
again $p wff A $= ( a dup drop ) ABBBABBBC $.
~~~

Verify each goal separately so that node numbers start at 1. In `test`, step 4 derives eight copies of `A`. The letter `Z` saves that node. Step 5, encoded as `D`, pushes its result again. In `again` the two derivations finish at nodes 4 and 8. Each request needs only five sequence nodes for the empty body and the bodies of length 1, 2, 4 and 8.

| Token | Path | Template positions at the three `dup` steps | Initial producer |
|---|---|---|---|
| First `A` in `test` node 5 | 5 → 4 → 3 → 2 → 1 | 1, 1, 1 | 1 |
| Last `A` in `test` node 5 | 5 → 4 → 3 → 2 → 1 | 2, 2, 2 | 1 |
| Last `A` in `again` node 8 | 8 → 7 → 6 → 5 | 2, 2, 2 | 5 |

Both occurrences of `x` in `dup` share the current binding. Each has an output span. A second application obtains its own arguments from the stack, even on a cache hit. This lets us ask which occurrence of `A` came from the second derivation. [Recorded traces](reports/controls.json)

## What the relations do

Each column of the [deployment profile](data/expression.schemeta) selects a query from the [expression package](packages/expression/data/expression-plan.schemeta).

~~~text
{relation:assemble}｜{relation:reuse}｜{relation:explain}｜{relation:inspect}

pieces
reusable
origins-of-slots
result-structure
~~~

Two records suffice to recover the current producer of each substituted position.

~~~text
slot-uses
join
expansions
sites

origins-of-slots
join
slot-uses
local-bindings
~~~

| Relations | Role |
|---|---|
| `symbol-names`, `sequence-nodes`, `typed-values` | A body is empty, one symbol or the concatenation of two bodies. Its typecode and body together identify the formula. |
| `terms`, `fragments`, `pieces` | Join template positions to literal or argument bodies and to sequence nodes for their widths. Keep order and multiplicity. Never rescan an inserted image. The join receives at most 64 original positions per batch. |
| `wanted`, `known`, `reusable` | Use the pattern label and the body IDs of its own parameters in signature order. An index offers at most one candidate. The relation decides whether to reuse it. Types and signature have already been checked in this invocation. |
| `sites`, `expansions`, `local-bindings` | A site stores a formal position and a half-open span within an instance. Each application points to its instance and its actual producers. Position 0 holds the typecode. The body starts at 1. Empty images keep zero-width spans. |
| `origins-of-slots`, `result-structure` | Run these full joins only on request. A single `trace` query searches ordered records along one path, leaving siblings unexpanded. |

Changing only `reusable` to `rebuild` takes `again` from six builds and four hits to ten builds. Both runs retain five sequence nodes, thirteen formal occurrences and identical proof edges and stack behavior. Selecting `brief-origins` and `result-lengths` projects just the requested columns. An incompatible plan fails at link time. [Controls with one binary](bench/controls.py)

### Rust responsibilities

- M0.2 through M0.4 expose a trusted expression interface with the original text implementation as default. M0.5 uses the same scopes, stack, compressed reader and assertion checks. Values and substitution indexes are local to each replay. Construction indexes are discarded at completion. Column five in `nodes` holds a value ID in this mode. IDs are local to a report.
- The [arena](src/arena.rs) fixes the split by token count. For a body longer than one, the left width is the largest power of two strictly smaller than its length. Joining can split and reassemble existing pieces. Ordered maps compare exact pairs of child IDs. Regrouping concatenations preserves identity while `A B` and `AB` remain distinct. Subexpressions here are substitution fragments and sequence subtrees. No unique abstract syntax tree is assumed.
- The [substitution backend](src/store.rs) rechecks `$f`, `$e` and `$d` on each application. Linking checks the alphabet and the stack holds only values constructed from checked fragments. For `$d`, collect the set of variables in each image by visiting distinct sequence nodes. No authorization to apply an assertion is cached. On a failed essential check, `attempted-node` can identify an attempted expansion that never committed to the stack or successful node log.
- `token` follows child widths. `render` requires an explicit token limit and costs at least the size of the output. The `mm` command returns text only for combined traces up to 100,000 tokens. `graph` returns IDs and relations. `trace` follows a single token. Loading still reads and indexes the source.

## Independent checks and sampling

The pinned [ProofScaffold 0.3.1 mmverify.py](../m02/vendor/README.md) at `ae2bae2f984caf35765040ba9801d632e18b5109` was checked by SHA-256 and run separately. Both implementations read the same complete databases. All 157 decisions agreed, with 90 compressed and 67 expanded inputs, 92 accepted and 65 rejected. We also checked labels, intermediate expressions and reconstructed origins for 46 valid pairs against written-out proofs. Python doubling depths were 0, 4, 8 and 12. Deeper cases use Rust assertions and independent length formulas. [Cases and results](reports/oracle.json)

- Two scopes license the same `$d` application. A third omits the required declaration and fails despite identical arguments. Replacing only the essential premise with `B` fails even though the conclusion would still be `A`.
- A negative case has a common prefix of $2^{60}$ copies of `A`. The checker locates the mismatch at position 1,152,921,504,606,846,977, expecting `C` and receiving `B`. An unrelated proof exceeding the length bound does not prevent verification of a small target.
- The [vocabulary](data/choice.vocabulary) keeps two identical candidate occurrences. Across 1,000 seeds there were 1,310 attempts and 0, 332, 325 and 343 accepted samples by row. Native drawing, independent occurrence sampling and M0.5 agreed on first hits, counts and full RNG states. Rejection resamples the entire script. Verification consumes no randomness.

## Doubling the intermediate

Let $S_0=A$ and $S_{i+1}=S_i S_i$. The body has $2^d$ tokens at depth $d$. Each probe checks the large intermediate with `drop` before returning `wff A`. The proof has $d+3$ nodes with `Z` or $2d+3$ when both derivations run. The body graph of this family has exactly $d+2$ nodes including the empty sequence.

Linux, Xeon Platinum 8573C, Rust 1.89.0 release, one logical CPU. The M0.4 arm uses the text backend in this same source tree. Medians over seven rotated rounds after one discarded round. Load starts with the source text in memory and includes parsing and linking. First and warm refer to requests one and five with fresh substitution caches. Incremental peak requested heap includes the report and is measured separately from time. JSON, explanation joins and explicit output are outside verification. [Samples](reports/growth/runs.jsonl) · [Summary](reports/growth/summary.json)

The last three columns show time in milliseconds and incremental peak heap in KiB. A saved proof uses one derivation.

| Depth | Engine | Saved | Load | First | Warm |
|---:|---|:---:|---:|---:|---:|
| 0 | M0.4 | Yes | 6.623 / 430.69 | 0.110 / 8.14 | 0.060 / 8.14 |
| 0 | M0.5 | Yes | 7.215 / 501.10 | 0.160 / 13.67 | 0.080 / 13.67 |
| 4 | M0.4 | Yes | 6.332 / 430.70 | 0.160 / 11.72 | 0.143 / 11.72 |
| 4 | M0.5 | Yes | 7.121 / 501.10 | 0.198 / 19.32 | 0.174 / 19.32 |
| 8 | M0.4 | Yes | 5.819 / 430.70 | 0.360 / 49.83 | 0.279 / 49.83 |
| 8 | M0.5 | Yes | 6.999 / 501.11 | 0.322 / 25.56 | 0.205 / 25.56 |
| 12 | M0.4 | Yes | 6.217 / 430.70 | 2.092 / 635.99 | 2.092 / 635.99 |
| 12 | M0.5 | Yes | 7.001 / 501.11 | 0.348 / 32.62 | 0.353 / 32.62 |
| 12 | M0.4 | No | 6.416 / 430.71 | 3.166 / 650.04 | 2.968 / 650.04 |
| 12 | M0.5 | No | 7.033 / 501.12 | 0.719 / 42.28 | 0.570 / 42.28 |
| 14 | M0.4 | Yes | 6.383 / 430.71 | 8.071 / 2515.54 | 6.627 / 2515.54 |
| 14 | M0.5 | Yes | 7.083 / 501.11 | 0.431 / 35.22 | 0.352 / 35.22 |
| 14 | M0.4 | No | 6.187 / 430.72 | 11.964 / 2554.16 | 11.189 / 2554.16 |
| 14 | M0.5 | No | 7.107 / 501.13 | 0.631 / 45.91 | 0.518 / 45.91 |
| 20 | M0.5 | Yes | 7.157 / 501.12 | 0.541 / 46.47 | 0.469 / 46.47 |
| 40 | M0.5 | Yes | 7.871 / 501.14 | 0.824 / 79.44 | 0.967 / 79.44 |
| 60 | M0.5 | Yes | 7.416 / 501.16 | 1.379 / 105.61 | 1.262 / 105.61 |
| 60 | M0.5 | No | 7.939 / 501.22 | 1.967 / 154.68 | 1.914 / 154.68 |

Short formulas pay extra for the tables and provenance. At depth 14 with `Z` the M0.4 warm time is 18.8 times the M0.5 time and its incremental peak is 71.4 times as large. The ratios are specific to this input.

At depth 60 the 63 proof steps use 62 body nodes. Reading the last token took about 135 ns per lookup over a batch of 128 with no heap allocations. Recovering its 62-row path took 81.61 µs and 21.47 KiB of incremental peak heap. At depth 20, rendering 2,097,155 bytes took 8.808 ms and 2.000 MiB of incremental peak heap. The entire output was then checked. At depths 40 and 60 no full string was requested.

### A counterexample to general compression

Double `A` for $k$ steps, append a single `B`, then double the result for another $k$ steps. The result is $(A^{2^k}B)^{2^k}$. Its period is one token longer than an aligned block. The position of `B` shifts from block to block. At width $2^k$ alone there are at least $2^k$ distinct blocks. This rules out a general linear bound in proof steps for this representation.

| $k$ | Aligned nodes | Nodes after inserting `B` |
|---:|---:|---:|
| 4 | 10 | 79 |
| 6 | 14 | 319 |
| 8 | 18 | 1,279 |
| 10 | 22 | 5,119 |
| 12 | 26 | 20,479 |
| 14 | 30 | Budget reached |

The prototype limits the combined number of pair, join and cut index entries to 131,072 per request. Exhaustion or a length overflow returns a resource error and leaves the proof undecided. Optional full explanations are also subject to the L1 visit budget. [Shift probes](reports/shift.json)

## MSE-12 × 5 regression

The same frozen math program ran alone or with a warmed M0.4 or M0.5 instance resident. Each arm has ten matched blocks. In each block the first twelve cycles are checked but excluded from timing, leaving 120 cycles per block and 1,200 per arm. The verifier is idle during math. This tests co-residency and semantic regression. Cycle totals include work between phases. [Summary](reports/mse/summary.json)

| Arm | Total s | Median ms | P95 ms | Verifier setup ms | Retained KiB | RSS change KiB |
|---|---:|---:|---:|---:|---:|---:|
| Math alone | 34.699 | 2.631 | 168.732 | — | 0.00 | 4 |
| With M0.4 | 35.397 | 2.600 | 160.302 | 7.983 | 222.98 | 1,388 |
| With M0.5 | 34.067 | 2.545 | 154.681 | 9.686 | 259.65 | 1,646 |

| Phase totals, ms | Construct | Parse | Solve | Answer | Verify |
|---|---:|---:|---:|---:|---:|
| Math alone | 14,421.23 | 100.75 | 2,875.01 | 7.12 | 17,291.19 |
| With M0.4 | 15,068.23 | 106.12 | 2,737.67 | 9.35 | 17,472.05 |
| With M0.5 | 14,244.21 | 96.24 | 2,827.95 | 6.87 | 16,889.01 |

M0.5 retained 36.67 KiB more heap than M0.4. Total time changed by -3.76%, the median paired change was -2.61%, and 4 of ten pairs were slower. Median changes were +0.28% when M0.5 ran earlier and -5.15% when it ran later. The median incremental cycle peak was 33.36 KiB in all three arms. Timing depends on order and process variability. We infer no math speedup.

Independent sampling controls compared 265,682 full RNG states, 264,278 prefix cuts and 1,212 first hits. Each arm's 240 warm allocation samples matched the frozen reference on incremental phase peaks, net bytes, traffic and allocation counts.

## Reproduction and scope

Start at the root of the unpacked snapshot on 64-bit Linux with Python 3.11+, Rust and the locked Cargo dependencies. Set `PROOF_SCAFFOLD_MMVERIFY` to the pinned file to rerun the external verifier. It is excluded from the distribution. Without it, the check explicitly skips Python verification and compares a fresh Rust run to recorded outcomes.

~~~bash
cd research/m05
sha256sum --quiet -c SHA256SUMS
bash check.sh
target/release/examples/query target/deployment examples graph examples/double.mm again
target/release/examples/query target/deployment examples trace examples/double.mm test 5 8
target/release/examples/query target/deployment examples draw test 42
~~~

To retime, run these commands sequentially with fresh output directories.

~~~bash
python3 -B bench/growth.py measure target/new-growth
python3 -B bench/mse_m05.py measure target/new-mse
~~~

Input uses the M0.4 single-file ASCII subset and requires complete proofs. Includes and `?` are unsupported. No full `set.mm` run is claimed. A useful next experiment would keep the original concatenation graph and align local spans only when different structures must be compared. The shifted-period example should be a required control.
