# logic/finite · Finite query readings

[简体中文](README.zh-CN.md) · [Imports](data/imports.schemeta) · [Kinds](data/readings.schemeta) · [Actions](data/folds.schemeta) · [Tests](../../../checks/reconfigure.py)

This package connects thirteen query kinds to five transition relations from [mechanism](../../mechanism/). It imports the graphs and the predicate dictionaries from `math/positive` under explicit names. [parts.schemeta](data/parts.schemeta) lets WD1 read the query descriptors as facts. The experimental finite evaluator resolves the selected graph in the namespace of `readings.schemeta`, the input relations in the query's namespace, and the actions in the namespace of `folds.schemeta`.

| Kind | Graph | Meaning |
|---|---|---|
| `scan` | `accumulate` | Use a seed for the first input, solve and carry the new tuple on each subsequent input. Stop locally on a failed guard. |
| `once` | `take-one` | Emit the entire first matching row, including its index and any witnesses. |
| `interval` | `walk` | Visit an inclusive positive interval with a checked unit step in the declared direction. |
| `collect` | `compose` | Pass the bindings through each part in declaration order, preserving repeated matches. |
| `count` | `fold` | Start at 1 for the first row, increment for each later row and return 0 for empty input. |
| `exists` | `fold` | Return true at the first row, even when its contents say false. Return false on empty input. |
| `maximum` | `fold` | Keep the greatest positive integer. Empty input yields no row. |
| `first` | `fold` | Copy the first occurrence and stop. Empty input yields no row. |
| `length`, `null` | `fold` | Count rows or stop at the first row to test for emptiness. |
| `head`, `last` | `fold` | Take the first or last occurrence. An empty source yields no row. |
| `minimum` | `fold` | Take the smallest positive integer. An empty source yields no row. |

The same registry assigns `list`, `set`, `map` and `stack` to policies from [structure](../../structure/). [Cross checks](../../../checks/prelude.py) keep the fold fixed and replace its input kind.

The [divisor count](../../../examples/queries/data/divisor-count.count) names its source, item and result. Its source, [divisors](../../../examples/queries/data/divisors.collect), joins [trials](../../../examples/queries/data/trials.interval) with a divisibility law. The query files never need to name the graphs.

In a fold, `empty`, `first` and `later` select a template or a C7 law for the next value. A failed update guard keeps the previous value. A `stop` of true ends just the current input after the first accepted row. Changing the [publication edges](../../../examples/variations/running.relation) can expose intermediate counts or maxima. The [nested test](../../../checks/nested.py) checks that a local stop leaves an outer count intact.

The deterministic readings make no random choices. A caller may explicitly sample a completed result through [occurrence.vocabulary](data/occurrence.vocabulary). Each row position has equal weight, including repeated values.

The five live tables use their file kinds directly. `tasks.stack` records pending work, `bindings.map` and `registers.map` scope values, `returns.map` connects children to their readers, and `results.list` preserves the output prefix. The [restart test](../../../checks/live.py) queries a copy of the register map by its composite key, `owner` and `role`.

A `collect` can refer to a structured table of `part` names through `{relation:steps}`. Resolve the names in that table's namespace and scan order. In [the second question](../../../examples/queries/data/fibonacci/counterexamples.stack) the last line runs first. Reading the stack as data still yields rows.
