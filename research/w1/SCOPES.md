# W1 · Where does a rule apply?

[简体中文](SCOPES.zh-CN.md) · [Single inquiry](README.md) · [Trial 11 base](https://github.com/mountain/ontog/commit/c4c557704543f338d3205c95d7103c474992e44e) · [Snapshots](reports/shifts.jsonl)

The day shift and December 29 overlap in one shift. Neither contains the other. A small set of relations with common coordinates expresses both extents. A fact and a standing rule can refer to the same extent. **Applicability and precedence are independent decisions.**

## One question, six shifts

> Xiao Zhang is a much better surgeon than Xiao Li, so _ always gets the easier cases.

Parse the prompt once. For each shift at the central hospital on December 28–30, 2026, the same two people split one hard and one easy case. Both can take either case. Each assignment represents one local context for “always”. Skill-based allocation is a hypothetical preference for this experiment. The west hospital on December 29 is a seventh, negative control.

Names in the table identify who gets the **easy** case. Duty records specify who takes the **hard** case. Read the edits in order.

| December 29 | Day | Night | Cached views invalidated |
|---|---|---|---|
| Skill by day, rotation at night, no roster | Li | Both tied | Initial read |
| Li covers the hard day case | Zhang | Both tied | Day |
| Remove day cover | Li | Both tied | Day |
| Regular night duty for Zhang | Li | Li | Night |
| Li covers for Zhang at night | Li | Zhang | Night |
| Remove night cover | Li | Li | Night |
| Remove regular duty | Li | Both tied | Night |
| Add rotation for the whole date | Both tied | Both tied | Both |
| Remove date-wide rotation | Li | Both tied | Both |

The regular roster survives the cover. Removing the cover restores the same bilingual justification row for row. A rotation policy on its own says nothing about whose turn it is. Adding a second basis for rotation changes the night explanation while both candidates stay tied.

Finally, withdraw and restore the daytime policy. Only the three central day shifts lose and regain their unique answer. Across [ten edits](examples/scope-edits.relation) and seven views, 54 of 70 reads reuse the very same conclusion and explanation objects. Of the 16 invalidations, 14 change the unique conclusion. The [trace](reports/shifts.jsonl) records changed conclusions, actual invalidations and new explanations. Null explanations indicate reuse.

## What the data specifies

[scope.schemeta](data/scope.schemeta) selects the calendar, selectors, seed register, evaluation plan, event domain and explanation relation. A selector names a relation, its scope ID column and the coordinates to match. This excerpt comes from [extents.schemeta](data/extents.schemeta).

~~~text
{relation:source}｜{role:key}｜{template:match}

shifts
scope
{hospital:hospital}｜{shift:shift}

dates
scope
{hospital:hospital}｜{date:date}

calendar
scene
{hospital:hospital}｜{date:date}｜{shift:shift}
~~~

Project a [calendar row](data/calendar.relation) onto the selected columns. Match on type, role and value. The row `day-2` belongs to `central`, `days`, `date-2` and `day-2`. Its night counterpart shares the hospital and date. Scope names uniquely identify selector rows across the deployment. Unknown coordinates and duplicate exact coordinates fail at load time.

[schedule.map](data/schedule.map) gives the initial source-keyed records.

~~~text
{source:id}｜{scope:scope}｜{event:event}｜{string:person}

day-policy
days
skill
team

night-policy
nights
rotation
team
~~~

[scope-plan.schemeta](data/scope-plan.schemeta) extends the original dependency graph with existing readings, including join, distinct projection, anti-join and reduction.

1. `claims` contains every record whose extent matches the requested scene.
2. [overrides.relation](data/overrides.relation) lets a cover displace regular duty. The graph retains `displaced` for inspection and passes `effective` to the next steps. Two incompatible covers make the assignment infeasible. A narrower scope has no implicit priority.
3. [licenses](data/licenses.relation) maps skill to the matching preference. [defeats](data/defeats.relation) lets rotation suspend it. The plan uses `exists`, `null` and [activation](data/activation.relation) to require a license and no recorded defeat. Without a license the weights are equal.
4. Reuse W1 feasibility, duty constraints, ranking and projection. `answers` includes all top candidates. `conclusion` requires a singleton. [Scope reasons](data/scope-reasons.relation) and [allocation reasons](data/reasons.relation) render a bilingual relation on demand.

[Data-only controls](reports/extent-controls.json) remove the hospital coordinate from shift matching, extending the rule to the west hospital, move the date to December 30, narrow the skill license to one day shift and remove cover precedence. The last change makes conflicting regular and cover duties infeasible. Each control uses the same executable.

## Demand, revision and sampling

The [Rust adapter](src/scope.rs) keeps `Lab::ask` for isolated inquiries. A shared board parses once and indexes mutable records by ID and scope. With a loaded `lab` the following calls reproduce the night cover.

~~~rust
let mut b = lab.board("en", "Xiao Zhang is a much better surgeon than Xiao Li, so _ always gets the easier cases.")?;
b.put("normal", "night-2", "regular", "Xiao Zhang")?;
let first = b.explain("night-2")?;
b.put("temp-night", "night-2", "cover", "Xiao Li")?;
assert_eq!(b.get("night-2", "conclusion")?.column("answer")?, ["Xiao Zhang"]);
b.delete("temp-night")?;
assert_eq!(first, b.explain("night-2")?);
~~~

Subscribe to matching scopes on the first read that needs `claims`. Empty lookups subscribe too, so a first record can invalidate an absence. Edits invalidate cached descendants of `claims` in subscribed views, including negative dependencies. Moves visit both old and new scopes. Missing deletes and identical replacements do nothing. Previously returned tables remain immutable. `touched()` reports invalidations on the last successful edit. Recalculation is lazy and works at relation granularity.

- [Overlapping records](tests/scopes.rs). Two prompts in two languages, all 16 subsets of four records, then a return to the initial state. All 476 snapshots match independent answer conditions and fresh replay in the other language. No solving on 64 writes. All 448 post-edit inspections reuse their feasible worlds. In 208 unaffected inspections all five tables retain object identity, with zero additional finite work.
- [Large calendar](reports/scope/calendar.json). Declare 10,000 shifts and cache 1, 8, 64 or 256 day shifts. Reading back a local cover costs 40 finite operations, its deletion 59. A daytime change invalidates 1, 8, 64 or 256 views respectively. Reading just one costs 67 operations each time. Including two probes, only 258 scenes ever open. These counts exclude index maintenance and presentation. Calendar storage scales with explicit rows, and broad edits must visit subscribers.
- [Sampling](tests/scope_sampling.rs). Keep full proposals and accept the first with a unique answer. For 1,000 seeds and 1,907 whole proposals, daytime first hits, attempts, RNG states and subsequent draws agree with isolated W1. A night without a roster exhausts its 32-proposal budget with the same RNG state as 32 independent draws. Ties never trigger a random choice.

## Cost of a revision

Linux x86_64, Xeon Platinum 8573C, Rust 1.89.0 release, Python 3.12. Measure 21 cold processes, 200 warm timing pairs in alternating order and 20 separate warm heap samples. Edit a day cover, then read status, candidates and conclusion for all six central shifts. Rebuilding starts with the same loaded program, reparses the question and installs the same live facts. Measure explanations separately.

| Operation | Median µs | P95 µs | Median extra peak heap KiB |
|---|---:|---:|---:|
| Six cached reads | 4.18 | 5.66 | 0 |
| Insert cover and read six | 178.24 | 1,202.60 | 12.23 |
| Rebuild with cover | 4,075.44 | 7,573.91 | 237.92 |
| Delete cover and read six | 363.80 | 1,952.22 | 0.92 |
| Rebuild without cover | 4,269.15 | 8,011.88 | 228.94 |

Rebuild medians were 22.9 and 11.7 times the local medians. Local revision won 199 and 197 of 200 pairs. The edits alone took 18.28 and 17.83 µs. First bilingual explanations after reading the result took another 166.45 and 165.31 µs. Cold load took 10.923 ms and first six queries another 7.645 ms, with median RSS of 3,528 then 3,908 KiB. A new warm six-scene board retained about 227.44 KiB. Peak increments use the live heap at operation entry as baseline. Releasing old tables offsets new allocations. Deletion still allocated 109.62 KiB cumulatively. [Measurements](reports/scope/)

## MSE-12 × 5 regression

Use one executable and the same static deployment. Keep six isolated W1 inquiries with explicit night rotation or one shared board with equivalent results resident and idle during math. Alternate arm order across ten blocks, warming up at the start of each block. This comparison does not exercise concurrent edits.

| Metric | Six isolated | Shared scopes |
|---|---:|---:|
| Median six-view setup | 4.316 ms | 4.746 ms |
| Median RSS increment after loading | 262 KiB | 368 KiB |
| Process high water | 5,708 KiB | 5,820 KiB |
| 1,200 warm cycles | 31.325 s | 31.164 s |
| Median / P95 | 2.361 / 141.897 ms | 2.330 / 134.477 ms |
| Child CPU with startup and checks | 35.054 s | 35.090 s |
| Construct median | 427.94 µs | 422.81 µs |
| Parse median | 56.64 µs | 56.95 µs |
| Remaining solve median | 16.29 µs | 15.15 µs |
| Answer median | 3.69 µs | 3.64 µs |
| Verify median | 1,224.90 µs | 1,234.05 µs |

Each arm matched the frozen Trial 11 results for 12 problems × 101 seeds, including checks on repeated block boundaries, and passed independent sampling replay. Warm runs covered 652 distinct questions and 2,980 output rows. Construction already obtains a witness. Stage medians are nonadditive. Total time changed by −0.51%, with four slower blocks and +0.10% CPU. This provides no consistent evidence of a speedup.

Separately, 240 warm allocator probes on the unchanged math program matched Trial 11 counts, bytes and peaks. Median extra peak was 33.36 KiB, maximum 74.47 KiB. All twelve cold peaks differed by −2 bytes. RNG checks covered 265,682 full states and 264,278 prefix cuts. [Summary](reports/scope-mse/summary.json) · [Raw runs](reports/scope-mse/runs.jsonl)

## Reproduce

Extract `OntoG-W1-Scopes.zip` at the root of a clean checkout of the Trial 11 commit linked above. It includes the full `research/w1` directory. The first commands check the manifest, run tests, replay traces, recompute the stored summaries and display the shift sequence. The last two commands optionally collect fresh measurements in new directories.

~~~bash
cd research/w1
sha256sum --quiet -c SHA256SUMS
bash check.sh
bash shifts.sh
python3 -B bench/scope.py target/new-scope
python3 -B bench/scoped_mse.py measure target/new-mse
~~~

The research package leaves WD1 syntax, the core interpreter, service and math implementation unchanged. Rust supplies projection matching, indexing, subscriptions and dependency execution. The experiment supports one prompt per board, a finite acyclic plan, static scope definitions and a single level of explicit precedence. Policies and facts can move between declared scopes at runtime. Time intervals, arbitrary priority chains and learning the policies remain open. A useful next test would retain surviving proofs within a single shift when one source is withdrawn.
