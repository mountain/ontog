# Observation log · v0.0.2 research profile

Rust 1.89.0, Linux, release build. Engine base `207f076d839d192de3ec8ae64698b9d6efbd77c9`, specification fixtures `263835f4e555187520faa3ce5b46b61f79aa3c94`. See [test source](../tests/program.rs) and [observed traces](traces.txt).

| Request with seed 42 | Entry draws (index, size) | Laws | Expanded outputs |
| --- | --- | --- | --- |
| Weather, city=hangzhou | (0,1) (0,3) | none | headline |
| Same inputs, both languages | (0,1) (0,3) | change once | headline, zh, en |
| New inputs 17 and 31 | none | change once | zh, en |
| Geometry, leg=5 | (0,1) | none | zh |
| Same, with figure | (0,1) | none | zh, svg |
| Complete | (0,1) | pythagoras once | zh, en, solution-zh, solution-en, svg |

For both anonymous and named references, one invocation retains one row. A cache hit returns the same allocation. With the binding for SVG height deliberately broken, the question still renders. Only SVG fails. Changing the legs to 3 and 5 leaves the question readable, then the integer constraint fails. Neither path retries. This is a limit on claims of solvability.

## Sampling control

For each of 10,000 integer seeds per program, load the same definitions as individual WD1 sources, run the WD1 entry directly and compare its draws and entire RNG state with the session after **each** output request. Compare the actual output bytes across opposite request orders. Both routes use the original WD1 implementation. This tests the wrapper and does not independently verify the underlying WD1 solver.

| Entry | Position or path | Theoretical mass | Observed |
| --- | --- | ---: | ---: |
| Weather | Hangzhou, showers, first occurrence | 1/6 | 1,639 |
| Weather | Hangzhou, showers, second occurrence | 1/6 | 1,658 |
| Weather | Hangzhou, clear | 1/6 | 1,725 |
| Weather | Nanjing, cloudy | 1/2 | 4,978 |
| Geometry | 3,4 | 1/4 | 2,531 |
| Geometry | 6,8 | 1/4 | 2,491 |
| Geometry | 5,12 | 1/4 | 2,437 |
| Geometry | 8,15 | 1/4 | 2,541 |

Zero witness, RNG-state or order-dependent byte mismatches. The comparison covers these programs and seeds. Distribution follows the WD1 plan, not the observed frequencies.

## Controls and scope

The profile mutation test renames the entry, removes the city grouping and changes layout in data. One draw from four positions replaces the two-stage city/position draw. Another test renames outward geometry slots to length. Without a provider the question succeeds and the solution fails. Routing length to rules restores the result 13 with the same C7 constraints. No recompilation of the interpreter is required to load these changes.

The unchanged engine workspace passed 76 tests. The WD1 adapter verified five library digests and passed 48 conformance checks. These test existing WD1 behavior separately. The new crate passed 3 framing unit tests and 10 integration tests. A separate full-checkout audit round-tripped 908 source bodies under neutral legal names in both layouts. With original names it accepted 896. The other 12 are uppercase MSE report exports, rejected by WD1 N1. This is a framing test on the checked-in UTF-8 fixtures, not arbitrary byte preservation or a new locking scheme.
