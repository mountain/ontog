# Domains

[简体中文](README.zh-CN.md) · [C2 and measurements](../../DOMAINS.md) · [Kind readings](data/kinds.schemeta)

The `domains` namespace stores integer constraints in ordinary WD1 records. [parts.schemeta](data/parts.schemeta) exposes the rows as facts. An existing `numbers` interval still describes a walk. In this separate namespace, a closed interval is a value.

| Kind | Columns | Semantics |
|---|---|---|
| [interval](data/digits.interval) | lower, upper | All integers from lower to upper inclusive |
| [progression](data/evens.progression) | lower, upper, step | Both endpoints belong to the progression. The step is positive. |
| [domain](../../reports/domain/chord.domain) | target, relative, lower, upper, step | Each row constrains target minus relative. All rows must hold. The constant `zero` is reserved. |

An empty interval or progression has just its header. A nonempty one has exactly one record. A domain holds several constraints. Projection uses known endpoints and absolute bounds. It can leave unresolved dependencies, so the result encloses the possible values. For C2 the linear projection is exact. The subsequent product test still belongs to the complete solver.

## Operations as records

[The lifting policy](data/lifting.schemeta) selects the [extension](data/extend.relation) of a support along each affine direction, the kind carrying a stride, the relaxed kind and the [reverse projection](data/reflect.relation). Each direction contributes a signed width and a divisor to the stride. If every change is zero the result is a singleton. The [forward projection](data/translate.relation) adds the bound origin. Reverse projection subtracts the opposite endpoints. Both return ordinary rows.

When the right input is an interval, [clip](data/clip.relation) finds the first and last aligned values within the common bounds. For two progressions [meet](data/meet.relation) tests divisibility of the origin difference by the greatest common divisor, aligns the first shared residue using an integer coefficient, and clips at the common stride. [nonempty](data/nonempty.relation) requires a shared residue and a representative within the finite bounds. Example sets {1,5} and {3,9} have overlapping bounds and compatible residues. Their first common extension is 9, outside the common bounds.

Each row in these operations binds one result of a binary scalar operation to a name. The available inputs are `lower`, `upper`, `step`, `zero` and `one`, plus `change` and `distance` for lifting, `origin` for projection or `start`, `end` and `pitch` for intersection. Outputs are `first`, `last`, `stride` and, for intersection, `compatible`. There are 24 single-assignment slots beyond the eight input slots. An unknown operand, duplicate binding or unsupported operation fails linking. Arithmetic uses checked signed 64-bit integers. An overflow is an error for explicit queries and cannot justify a random cut.

## Scope and safety

The same arithmetic is linked once on the first optimized draw and shared by the exercise plans. Only the requested plan is built. It keeps compact numeric rows in memory. WD1 text conversion is needed only at the file boundary. No domain file from the caller can constrain an ordinary random draw.

The [generation profile](../../bench/mse5/prefix-profile.schemeta) pins the reviewed arithmetic package. The higher-level propagation policy can still select projections and weaken tests. A new reading can be used for explicit queries after renewing the deployment lock. Changing even one source in the pinned package disables generation pruning until the new arithmetic is reviewed and the compiled profile renewed. A stale deployment lock fails loading. [Controls](../../bench/mse5/domain_controls.py) exercise both a new kind and a changed predicate.
