# logic/finite · 有限域查询的读法

[English](README.md) · [导入](data/imports.schemeta) · [类别](data/readings.schemeta) · [动作](data/folds.schemeta) · [验证](../../../checks/reconfigure.py)

这个包把十三种查询交给 [mechanism](../../mechanism/) 的五张转移表处理。转移表和 `math/positive` 的谓词词典都通过显式导入取得本地名。[parts.schemeta](data/parts.schemeta) 让 WD1 把查询描述读作事实。有限域实验解释器在 `readings.schemeta` 所在的名字空间查找转移表，在查询所在的名字空间查找输入关系，在 `folds.schemeta` 所在的名字空间查找计算动作。

| 类别 | 转移表 | 含义 |
|---|---|---|
| `scan` | `accumulate` | 第一行取初值，以后按转移关系同时更新多个字段，逐项发出。条件失败则停止本层。 |
| `once` | `take-one` | 取第一条匹配的完整记录，保留下标和见证等字段。 |
| `interval` | `walk` | 按指定方向遍历含两端的正整数区间，每步核对是否恰好前进一步。 |
| `collect` | `compose` | 按声明顺序将绑定交给各项关系，保留重复出现的匹配。 |
| `count` | `fold` | 首行记 1，此后每行加 1。空输入返回 0。 |
| `exists` | `fold` | 只要有一行就返回真，即使该行的内容是假。空输入返回假。 |
| `maximum` | `fold` | 保留最大的正整数。空输入不返回记录。 |
| `first` | `fold` | 取首行后停止。空输入不返回记录。 |
| `length`、`null` | `fold` | 计算行数，或只读首行以判断是否为空。 |
| `head`、`last` | `fold` | 取首项或末项，空表返回零行。 |
| `minimum` | `fold` | 取最小正整数，空表返回零行。 |

同一份声明还把 `list`、`set`、`map`、`stack` 交给 [structure](../../structure/) 的四种读法。[交叉测试](../../../checks/prelude.py)保持汇总规则不变，改用不同结构的输入。

[约数计数](../../../examples/queries/data/divisor-count.count)只写来源、要读取的项和结果。它的来源是[约数](../../../examples/queries/data/divisors.collect)，由[候选数](../../../examples/queries/data/trials.interval)与整除关系共同求解。写查询时无需知道转移表的名称。

汇总时，`empty`、`first` 和 `later` 分别指定用哪张模板或哪条 C7 约束求下一值。更新条件不成立时保留原值。`stop` 为真表示处理第一条匹配记录后就结束本层输入。改变[发出结果的时机](../../../examples/variations/running.relation)，可以逐行看到当前计数或最大值。[嵌套测试](../../../checks/nested.py)核对内层提前结束时外层计数是否仍然完好。

这些读法都不消耗随机数。需要抽样时，对求解结果显式使用 [occurrence.vocabulary](data/occurrence.vocabulary)。每个行位置等权，相同值出现多次就占据多个位置。

五张运行表的文件后缀直接标明各自的结构。`tasks.stack` 保存待办任务，`bindings.map` 和 `registers.map` 按作用域保存绑定与累积值，`returns.map` 记录子调用与读取者之间的对应关系，`results.list` 保留已经发出的记录。[恢复测试](../../../checks/live.py)还会复制寄存器表，用 `owner` 和 `role` 组成的键查出当前值。

`collect` 也可以通过 `{relation:steps}` 引用一张带 `part` 列的结构表。步骤依照被引用表的遍历顺序绑定。在[第二题](../../../examples/queries/data/fibonacci/counterexamples.stack)里，最后一行先执行。单独读取栈仍然只得到记录。
