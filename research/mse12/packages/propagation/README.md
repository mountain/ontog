# Propagation

[简体中文](README.zh-CN.md) · [Measurements](../../PROPAGATION.md)

The WD1 deployment mounts this directory's `data` folder as `propagation`. Every file is an ordinary facts table. The experimental MSE adapter uses [readings.schemeta](data/readings.schemeta) to select three relations from the kind of the leading, mandatory eligibility goal. All names are local to the package. None is a new grammar production.

| Column | Meaning | Example |
|---|---|---|
| `bindings` | Partial bindings of the free coordinates, in range declaration order | [plane](data/plane.relation) |
| `projections` | Which differences to test when a slot is being drawn, in template order | [relative](data/relative.relation) |
| `pruning` | The necessary checks before a prefix may continue | [supported](data/supported.relation) |

### From bindings to a support interval

`lower` is the lower endpoint of an integer range. `next` is its successor. The first row is the lower corner. Each later row moves one coordinate by one. Every coordinate must move exactly once. The probes bind only the independent coordinates. The original WD1 law solves the rest. This works because the linker admits only sums and positive literal multiples. It checks that the original input roles can determine the reverse bindings too. A few probes alone cannot certify an arbitrary function.

For a projected value $z$ let $z_0$ be its value at the lower corner. Write $d_i$ for its change on step $i$ and $s_i$ for that coordinate's upper minus lower bound. The enclosing range is

$$
[z_0+\sum_i\min(0,d_i s_i),\quad z_0+\sum_i\max(0,d_i s_i)].
$$

All admissible values are congruent to the lower bound modulo $\gcd_i |d_i|$. For a constant use a singleton with step one. A projection subtracts an already bound slot or zero. This subtraction cancels shared terms before computing the range. The compiler calculates the signed range once, then intersects it with each decimal prefix during generation.

### Reading the choices

[relative](data/relative.relation) checks the first slot, the second slot and the second minus the first. [independent](data/independent.relation) omits only the last check. [supported](data/supported.relation) requires overlap and a compatible residue. [overlap](data/overlap.relation) admits all overlapping ranges. The linker accepts a finite conjunction ending in `keep`. Only a failed necessary test may lead to `cut`. A weaker policy increases the number of candidates sent to the original solver.

The current profile supports one or two positive decimal inputs and a direct range law or a two-law composed guard. The linker declines to specialize uncertain profiles. The ordinary evaluator retains all answers, errors and attempt limits. The query RNG never supplies choices to the deterministic probes. Unrelated exercise plans remain uninitialized. See [the data-only controls](../../bench/mse5/propagate_controls.py) for isolated edits, lock renewal and exact replay.
