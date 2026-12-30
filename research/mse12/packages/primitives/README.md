# primitives

[简体中文](README.zh-CN.md) · [Contract tests](tests/check.py) · [Provenance](sources/NOTICE)

This package imports two declarations from [structure](../structure/) and holds five empty prototypes. A session owns the live occurrences. A checkpoint is saved outside the package and never changes its digest. [Example](../../examples/snapshots/divisors/) · [Keys](data/keys.schemeta).

| Prototype | Interpretation |
|---|---|
| [tasks.stack](data/tasks.stack) | Pending tasks, bottom first. The last record runs next. IDs are dense positions. |
| [bindings.map](data/bindings.map) | A task ID and role identify one private value. |
| [registers.map](data/registers.map) | An owner and role identify one shared register. |
| [returns.map](data/returns.map) | A child identifies its reader and both continuation targets. |
| [results.list](data/results.list) | The output prefix preserves every occurrence. Its header parameter `columns` is bound to the declared result header of the root query. |

Load checks the scheduler's role order, key roles, traversal and empty initial state. The program takes the actual headers and file kinds from these declarations. The [operation table](../structure/data/operations.relation) controls the live operations. Tasks use push, top and pop. Bindings and returns use insert and lookup. A new task ID and unique role prove that insertion takes the miss branch. Registers use lookup and put. Results use append. Scope exit deletes rows by a prefix of the same declared key. The scheduler still assigns IDs, edits the program counter and cursor, and decides when to unwind. A register write that leaves the old value by policy fails immediately to prevent a stalled cursor. Live maps contain at most one row per key. Updating a register replaces its value, while duplicate rows in a saved map are invalid. Source templates and snapshots have different lifetimes.

The three additional tables, `control.relation`, `counts.relation` and `sources.relation`, describe progress, counters and deployment identity. Read a checkpoint with a matching program. It contains trusted data and does not include the source deployment. The checkpoint profile remains `wd1-execution-2`.
