# primitives

[English](README.md) · [验证](tests/check.py) · [来源](sources/NOTICE)

包内只保存五个空原型，通过 [structure](../structure/) 取得结构的读法。一次会话拥有自己的记录，写出的[快照](../../examples/snapshots/divisors/)留在包外。不同会话不会改变源包摘要。[键声明](data/keys.schemeta)给出每张映射的键。

| 原型 | 含义 |
|---|---|
| [tasks.stack](data/tasks.stack) | 底部在前，末行是下一条任务。编号是连续的位置。 |
| [bindings.map](data/bindings.map) | 任务号和角色决定私有绑定。 |
| [registers.map](data/registers.map) | 调用号和角色决定共享的累积值。 |
| [returns.map](data/returns.map) | 子调用决定读取者、逐行去向和耗尽去向。 |
| [results.list](data/results.list) | 保留输出前缀的每一次出现。表头参数 `columns` 取根查询声明的结果表头。 |

启动时核对调度器所需的角色顺序、键和结构，并要求初始记录为空。真实表头和快照后缀从原型读取。[操作表](../structure/data/operations.relation)决定实际操作。任务使用 push、top、pop。绑定和返回使用 insert 和 lookup，新分配的任务号与不重复的角色保证插入走未命中分支。寄存器使用 lookup 和 put，结果使用 append。退出作用域时按同一组键的前缀成批删除。调度器负责分配编号、修改程序位置和游标、决定何时返回。若写入策略要求保留旧寄存器，解释器即时报错，避免游标停滞。更新寄存器会替换原值，任何时刻一个键至多对应一行。恢复时拒绝重复键。

另有三张普通关系表 `control.relation`、`counts.relation` 和 `sources.relation`，记录进度、统计和部署身份。快照作为可信数据使用，需要另行加载相同的部署。本轮的快照标识为 `wd1-execution-2`。
