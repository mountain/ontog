# W1 · Who gets the easier cases?

[Shared scopes, dated exceptions and measurements](SCOPES.md) extend the single-inquiry experiment documented below.

[简体中文](README.zh-CN.md) · [Five snapshots](reports/trace.jsonl) · [Dependencies](data/dependencies.schemeta) · [Bilingual reasons](data/reasons.relation) · [Measurements](MEASUREMENTS.md)

W1 is a research deployment on [OntoG Trial 11](https://github.com/mountain/ontog/commit/c4c557704543f338d3205c95d7103c474992e44e). It introduces a small Rust adapter and an ordinary WD1 data package. It leaves the service, syntax, generator, finite interpreter and MSE fixtures untouched. The supplied English example was attributed to WinoGrande. This is one controlled interpretation, with no dataset score or claim about actual clinical practice.

> Sarah was a much better surgeon than Maria so _ always got the easier cases.

Hold that sentence fixed. Suppose two distinct people split two cases, one difficult and one easy. Relative skill sets a preference over allocations. A rotation policy suspends the preference. An actual roster constrains allocations. We model one representative assignment, with no temporal quantification over “always” or causal interpretation of “so”.

| Evidence in this scope | Best candidates | Unique conclusion | Decisive support |
|---|---|---|---|
| None | Maria | Maria | Preference P, no recorded exception |
| Rotation | Sarah, Maria | — | P suspended, tied feasible worlds |
| Also Maria on hard duty | Sarah | Sarah | Roster entry |
| Remove duty | Sarah, Maria | — | Rotation still present |
| Remove rotation | Maria | Maria | P applies again |

## Read the model

The [prompt](lesson/prompt.vocabulary) uses ordinary slots. The underscore is literal text. Neither a winner nor an option number occurs in the question. Exact reverse lookup supplies the two identities, comparison, profession and clue. The scope comes from the caller. Each inquiry owns one concrete fact map and its own derived tables.

1. Read [feasible-steps.stack](data/feasible-steps.stack) from the bottom. [Perspective](data/perspective.relation) flips the order for the second person. Check both capacity bounds before ranking. Higher and lower capacities are 4 and 3 in the base hypothesis. Case loads are 3 and 1. The candidate role identifies an entire paired allocation.
2. [Defeats](data/defeats.relation) maps an event to the rule it disables. An empty set of applicable exceptions enables this single preference. The closed assumption is local to this register. A missing roster assigns nobody. [Duties](data/duties.relation) and [allocation](data/allocation.relation) independently determine which worlds violate each assignment. Conflicting rosters can remove every world.
3. The [weights](data/priorities.relation) and [law](data/allocation-value.law) score feasible worlds by the sum of weight times load for each person. The default weights are 2 and 1 for the higher and lower ranks. Rotation makes both 1. These are illustrative orderings. Ties are preserved. The [maximum](data/best.maximum) is joined back to the scored rows. Count distinct people after projection. `answers` includes all top candidates. `conclusion` requires a singleton. `no-model` and `infeasible` are different results.
4. [Dependencies](data/dependencies.schemeta) declares each result, reading, input and second input or descriptor. Its records drive both evaluation and cache invalidation. `apply` and `reduce` call the existing finite evaluator. `unpivot` uses WD1. The adapter supplies typed natural join, anti-join (`without`) and distinct projection. A header must share role names for matching. A scalar can attach to all rows. An unkeyed product of two multirow sources fails. Negative cycles and positive cycles both fail at load time.
5. [Reasons](data/reasons.relation) renders proof rows into a further relation with premise, claim, basis, Chinese and English. A single feasible identity needs no preference. A roster can be decisive even when it agrees with the default. The strongest score, the identity count, a defeating report and a violated duty remain separately queryable. Presentation is computed only on request. Text must be kept consistent with any change of policy or objective.

`observations.map` uses source ID as its key. Replacing a source moves or revises the fact. Independent IDs remain separate. Missing deletions and identical updates are no-ops. Editing a relevant scope invalidates all cached descendants of `evidence`, including negative dependencies. Edits perform no solving. The next query reuses the unchanged feasibility and lexical results. An empty anti-join input skips its right branch. Earlier returned tables are immutable snapshots.

**Limits.** The adapter materializes reached tables, scans the observation map and uses small nested joins. This is dependency-based recomputation at relation granularity. Even an irrelevant event in the same scope can invalidate a derived table. The data model assumes one active preference family, two distinct people, a single query per scope snapshot and a finite acyclic plan. The bounded graph supports up to 128 derived relations. Source IDs identify hypothetical observations. There is no source trust ranking, automatic knowledge acquisition, general pronoun parsing or probability calibration. Shared sampling and belief confidence are independent.

## Replay

Use Linux, Rust 1.89 and Python 3.12. The archive adds only `research/w1`. Extract it at the root of a clean checkout of the commit above. From `research/w1` run the following commands.

~~~bash
bash check.sh
bash replay.sh
target/release/ontog-w1 ward en 'Sarah was a much better surgeon than Maria so _ always got the easier cases.' examples/none.relation explain
target/release/ontog-w1 sample ward 42
~~~

`stage.py` rebuilds only `target/scene` with the frozen packages and the W1 tables. The runner takes a scope, language, text, [edit log](examples/revisions.relation) and optional goals. Each JSON line contains the requested relations, current status, candidates and conclusion. `finite_work` counts finite-machine operations only. `computed` lists newly produced tables. Use `get` on a single goal in Rust to avoid other CLI output. The [checks](tests/w1.rs) compare incremental evaluation with a fresh inquiry on just the current evidence. [Sampling tests](tests/sampling.rs) compare first hits, the full RNG state and next draw with an independently filtered sequence of native OntoG proposals. A raw draw can match itself or lack a skill comparison. Conditional generation consumes entire proposals until a unique answer is found or a budget is exhausted.

## What the controls establish

[Changing the data alone](bench/change_data.py) moves the exception from rotation to another event, switches maximum to minimum, tightens the capacity threshold, duplicates a proof and introduces a negative cycle. Only one person remains feasible under the tighter threshold, even during rotation. A duplicate proof retains a unique identity. Cycles are rejected. The controls test execution and selected support rows. They do not re-author the prose for a changed experiment.

Code and authored data follow the repository MIT license.
