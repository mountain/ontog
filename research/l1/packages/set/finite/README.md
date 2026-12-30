# set/finite · Candidate readings

[简体中文](README.zh-CN.md) · [Implementation](../../../src/) · [Tests](tests/README.md)

Mount only `data/` as `set/finite`. The sole public definition is `set/finite/readings.schemeta`. The package contains no domain facts, application plans, imports, external dictionaries or randomness. It targets the L1 research reader on WD1 and OntoG 0.13.0. It has not been admitted to the standard library.

A finite set identifies members by all their typed, named columns. File order and duplicate occurrences are retained separately. Changing encounter order can change both a first witness and seeded draws. A field type must match across a shared role. Values compare as exact strings.

| Reading | Producer | Column constraint | Occurrences |
|---|---|---|---|
| `project` | Select columns in a typed header | Source | All |
| `distinct` | Same projection | Source | First per resulting tuple |
| `intersect` | Require a right witness | Same typed roles in either order | First left occurrence |
| `join` | Produce matching pairs | Shared typed roles | All |
| `without` | Require absence of a right witness | Shared typed roles | All surviving left occurrences |
| `range` | Read one inclusive pair of integer bounds and optional carried fields | Source | All |
| `where` | Check an imported positive-integer WD1 law | Source | All successes |

A host can omit all arithmetic inputs. `range` and `where` are optional paths. Range descriptors are static. Guard inputs use canonical positive decimals, and WD1 C7 must be able to decide the guard. An unresolved guard is an error. `without` refers only to the named finite inputs. Selecting a different projection or testing absence does not assert completeness about an external world.

See [the deployment](../../../data/sets.schemeta) for explicit selection, [the host](../../../README.md) for sampling and limits and [source notes](sources/NOTICE) for provenance.
