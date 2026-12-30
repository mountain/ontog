# Checking a flow before its first effect

[简体中文](CONTRACTS.zh-CN.md) · [Action contracts](profile/contracts.ontog) · [Control transitions](profile/streams.ontog) · [Verifier](src/flow/check.rs)

This v0.0.2 experiment builds on `ea8af30`. Existing flows and WD1 syntax still work. The service and the language specification are unchanged.

## Try it

~~~sh
cargo build --release --locked
bin=target/release/ontog-kind
"$bin" check examples double.ontog
"$bin" check examples complete.ontog
"$bin" check examples broadcast.ontog
"$bin" check examples multimodal.ontog
printf 'hangzhou\nnanjing\n' | "$bin" flow examples broadcast.ontog 42
~~~

The first check deliberately fails. The [program](examples/double.ontog) asks for two publications of one SVG. Its first writer stops on done. With two sinks it takes more instead. The second writer returns to projection, recreating the initial configuration.

| State | Resource | Pending | Next observed event | Successor |
| --- | --- | ---: | --- | --- |
| present | idle | 0 | ready | publish |
| publish | publishing | 2 | more | again |
| again | publishing | 1 | done | present |

The witness is returned before any SVG rendering, sampling or writing. Delete one sink row and the same controller becomes legal. Counting two identical occurrences separately is essential.

## One relation describes control, another describes what an action can do

The previous study defined transitions on states. Each new contract adds a precondition, an observable event, a postcondition and a named resource change. Here are two actual rows, under the header of `outcomes.relation`.

~~~text
{resource:before}｜{action:apply}｜{event:on}｜{resource:after}｜{cost:effect}

publishing
write
more
publishing
deliver

publishing
write
done
idle
finish
~~~

In [contracts.ontog](profile/contracts.ontog), `verification.schemeta` selects the initial phase, action relation, costs and acceptable exits by input form. The names of resources and all seven events are facts. The three native action families report only whether they consumed no external input, a nonempty span, or a delimiter with its optional prefix. EOF and an unterminated tail give the same raw observation. The incoming phase distinguishes them. The same observation after a write means more or done depending on the count before that write.

| Cost | Enabled for old count | Spend | Produce | Input observation |
| --- | --- | ---: | ---: | --- |
| observe | 0 | 0 | 0 | none |
| advance | 0 | 0 | 0 | span |
| delimit | 0 | 0 | 0 | delimiter |
| stage | 0 | 0 | sinks | none |
| deliver | 2 through sinks | 1 | 0 | none |
| finish | 1 | 1 | 0 | none |

`sinks` counts ordered output occurrences in the linked flow. Costs update one bounded count, \(n'=n-\mathrm{take}+\mathrm{give}\), with checked arithmetic. Spending and producing in a single step is excluded, since it could mask a fictitious spend. A successful stop must match the selected exit relation and have no pending outputs.

### Why the check works

1. Link module interfaces and the acyclic data dependencies. From the selected start, discover reachable triples of control state, resource and pending count. No value combinations, words, seeds or input streams are enumerated.
2. Join each action to its enabled contract rows. Require exactly one route for every possible raw observation. Follow the named event in the control table. Check resource bounds and exits. A missing or ambiguous route is an error.
3. Every native action has exactly one possible observation consuming no input. Follow these edges from **every reachable vertex**, including vertices reached after reads. A repeated vertex on the current walk gives a counterexample. Reaching a previous completed walk is safe. In a finite graph, absence of such cycles forces every infinite model path to consume unbounded external input.
4. Retain the checked routes in the plan. The runtime follows the observed route and checks the actual queue length after each action. It never selects or samples among verification rows. Values and choices are still created on demand by the existing evaluator.

For \(S\) control states, \(R\) resource labels and \(N\) sinks, the host graph has at most \(S R (N+1)\) nonterminal vertices. Only reachable ones are built. The cycle pass takes linear time in that graph. An additional observer can further split states. A long stream does not extend the plan.

### A stronger obligation supplied by a program

[complete.ontog](examples/complete.ontog) consists of two imports.

~~~text
{echo.ontog}
{exhaust.ontog}
~~~

[exhaust.ontog](examples/exhaust.ontog) selects the ordinary contracts with a stricter exit table containing only `ended, 0`. Echo passes. Substitute [first.ontog](examples/first.ontog) for echo and preflight refuses a possible early exit, even on a particular input that would contain only one line. Adding `waiting, 0` permits that exit. No compiler rebuild is required.

The host contract is mandatory and bundled as trusted data. A local `verification.schemeta` triggers a second check in lockstep. It may refine phases or exclude exits. It must agree on the event and remaining queue for every physical observation. Only the host graph executes. An untrusted program cannot obtain handles, suppress the host check or declare that a write consumed input. Pure flows receive interface checks only and reject an I/O verification declaration.

## What remains native

Rust still links actions to physical observations, enforces port types and input bounds, performs I/O and calls the pure evaluator. It supplies finite traversal, checked arithmetic, totality checks and cycle detection. The trusted tables must describe the implementations faithfully. Preflight cannot prove that an arbitrary future city or triangle is valid, that a device will respond, or that an external write can be rolled back.

The seven event names and seven resource names have disappeared from the Rust flow sources. The implementation is larger overall. The original 839 physical lines in `src/flow` became 1,089 including the new 285-line checker, comments and blank lines. Outside the checker the count fell to 804. This separates the fixed protocol rules from Rust without proving that the remaining implementation is minimal.

## Evidence

* 34 regular tests passed. The full Git checkout also passed the separate 908-body historical layout check. The 12 existing uppercase names still require a neutral export name.
* [Independent exhaustive checks](reports/contract-diff.txt) cover all 1,280 graphs in two small families with four variable destinations. Both drivers matched the oracle on 130 acceptances and 1,150 rejections, input consumption and 247,440 output bytes each. This is exhaustive only for those families. The earlier differential still agrees on all 57 cases.
* Weather and geometry each retain 10,000 WD1 seed comparisons. A 10,000-record stream matches one advancing random generator. The [five-output test](tests/multimodal.rs) also checks 256 seeds, every flush position, both questions, both solutions and the SVG. Each question uses one choice and one solve. The stream has no extra framing between values.
* The preflight API takes no user input handle and no seed. The cached plan is the one used by `run_io`. Failed plans are never cached as successes. The [tests](tests/flow/transitions.rs) exercise forged costs, concealed cycles, skipped exits, invalid observations, unseen values and repeated checks.
* [Renaming all seven events and seven resource names](reports/contract-rename.txt) in the data and rebuilding the bundled tables with identical Rust sources preserves five positive cases byte for byte. The negative example still fails, with the new labels in its witness.

## Cost

The [paired benchmark](reports/contract-cost.tsv) compared release builds on Linux with Rust 1.89 and seed 42. Each row reports medians from 31 pairs after a warm-up pair, alternating order. A small C launcher timed fork to exit, recorded process CPU and peak RSS using wait4, and used regular files. The Python harness compared all output bytes outside the timed interval. Each cell lists the previous driver then the relation driver.

| Task | Wall ms | CPU ms | Peak KiB |
| --- | ---: | ---: | ---: |
| Echo 16 MiB | 17.367 → 19.393 | 16.977 → 19.045 | 2,696 → 2,772 |
| Weather, 10,000 inputs | 760.487 → 650.369 | 760.312 → 646.214 | 2,828 → 2,908 |
| Geometry, 10,000 areas | 516.807 → 519.004 | 510.421 → 518.854 | 2,824 → 2,948 |
| One SVG | 3.824 → 3.272 | 3.495 → 3.163 | 2,692 → 2,896 |
| Five outputs, one question | 4.028 → 4.177 | 3.608 → 3.983 | 2,828 → 2,912 |

The [pilot](reports/contract-cost-pilot.tsv) used 21 pairs for individual calls and 11 for each stream. Because the pilot was noisy we repeated all workloads with 31 pairs and added CPU time. The apparent direction changed for both weather and echo. The middle half of paired wall-time changes includes zero for all five workloads. No stable throughput improvement is established. Whole-process peak medians increased by 76–204 KiB. In separate synchronous pipe probes, each child's VmHWM was unchanged at 1, 16 and 64 MiB of verified output. Echo measured 2,732 → 2,840 KiB and the two-hop relay 2,796 → 2,808 KiB. See [before](reports/contract-memory-before.tsv) and [after](reports/contract-memory-after.tsv).

[Plan-only timing](reports/contract-plan.tsv) uses the same internal plan method in both revisions without executing the program. In 11 paired processes, time the first request, then the median of 15 more plans with fresh libraries and shared process defaults, then 20,000 cache hits in one library. These medians include loading the referenced modules, linking and checking. They exclude process launch.

| Program | First plan, ms | Fresh library, ms | New cache hit, ns |
| --- | ---: | ---: | ---: |
| Echo | 0.575 → 0.720 | 0.246 → 0.270 | 50 |
| Weather | 1.904 → 2.078 | 1.574 → 1.549 | 54 |
| Five outputs | 1.353 → 1.727 | 1.067 → 1.040 | 48 |
| Rejected cycle | 1.488 → 1.616 | 1.122 → 1.090 | Uncached |

### Reproduce

Run `sh verify.sh` at the root of the offline replay. For measurements use Linux, Python 3.10+, a C compiler and a clean release directory. The preflight timing harness uses the two crate roots with absolute module paths, the same release dependencies and an appended timing main. It does not edit the source trees.

~~~sh
cd research/ontog-kind
old=../baseline/target/release/ontog-kind
new=target/release/ontog-kind
python3 tests/contract_diff.py "$old" "$new"
python3 tests/contract_bench.py "$old" "$new" --pairs 31
python3 tests/preflight_bench.py ../baseline
python3 tests/stream_memory.py "$old"
python3 tests/stream_memory.py "$new"
python3 tests/rename_events.py
~~~
