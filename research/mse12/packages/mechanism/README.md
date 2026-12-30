# mechanism

[简体中文](README.zh-CN.md) · [Test](tests/check.py) · [Provenance](sources/NOTICE)

Five immutable relations describe how to consume an ordered stream. Each record names a state, an action and two destinations. The WD1 facts reader can inspect every record. The experimental finite interpreter follows these edges when a query selects the graph.

| Relation | Order of operations | Example |
|---|---|---|
| [accumulate](data/accumulate.relation) | Start with a seed, advance the tuple, emit each state. | Consecutive terms, ranks, candidate factors. |
| [take-one](data/take-one.relation) | Publish the first matching row and close its input. | A requested rank or a factor and quotient. |
| [walk](data/walk.relation) | Check the bounds, emit one member and advance only when asked for another. | Visit 1 through 360. |
| [compose](data/compose.relation) | Pass each binding to the next part. Emit the surviving rows in encounter order. | Try a candidate, then solve for a quotient. |
| [fold](data/fold.relation) | Handle an empty input, initialize from the first row, then update the accumulator. A stop condition may end this input early. | Count divisors or return the first prime in a descending stream. |

## Reading a transition

The first record of `fold.relation` reads

```text
{state:from}｜{relation:action}｜{state:yes}｜{state:no}

start
read
observe
finish
```

Each accepted row resumes at `observe`. Exhaustion resumes at `finish`. The row has its own bindings and shares the reader's accumulator. The terminal `done` returns from a branch or call. A local `cut` ends the matching input, allowing its caller to continue. The terminal `fail` aborts evaluation.

Mount the `data/` directory as `mechanism`. These graphs have no imports. A consumer can import any graph under a local name. [logic/finite](../logic/finite/) selects them by file kind and supplies the actions for specific folds. The interpreter provides the effect implementations, scope and budget. No graph samples or removes duplicate occurrences. Reordering a walk or publishing earlier can change both the answer and a subsequent seeded draw.

From the project root, run `python3 -B packages/mechanism/tests/check.py target/release/ontog-wd1` to check the five graphs in isolation. Run `python3 -B checks/reconfigure.py target/release/ontog-finite` to check that edits to the first three graphs affect execution.
