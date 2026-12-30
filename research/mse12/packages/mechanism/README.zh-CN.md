# mechanism

[English](README.md) · [验证](tests/check.py) · [来源](sources/NOTICE)

五张不可变关系表描述如何逐条处理输入。每条记录给出当前状态、动作和两个去向。WD1 可以把这些记录作为事实读出。有限域实验解释器在查询选中某张表后，按表中给出的顺序执行。

| 关系 | 处理顺序 | 例子 |
|---|---|---|
| [accumulate](data/accumulate.relation) | 首行装入初值，求出后续状态，逐行发出。 | 相邻数对、素数序号、试除候选数。 |
| [take-one](data/take-one.relation) | 发出首条匹配记录，停止读取这个来源。 | 第六个素数项、最小非平凡因子与商。 |
| [walk](data/walk.relation) | 检查边界，发出当前值。只有需要下一项时才前进一步。 | 从 1 走到 360。 |
| [compose](data/compose.relation) | 每得到一组绑定，就交给下一项关系继续求解，按遇到的顺序发出满足条件的记录。 | 逐个取候选数，再求整除时的商。 |
| [fold](data/fold.relation) | 分别处理空输入、第一条记录和后续记录。达到停止条件时可提前结束本层输入。 | 数约数，或在倒序输入中取首个质数。 |

## 如何读一条转移

`fold.relation` 的第一条记录如下。

```text
{state:from}｜{relation:action}｜{state:yes}｜{state:no}

start
read
observe
finish
```

每得到一行，沿 `observe` 继续。读完输入，沿 `finish` 继续。每行有自己的绑定，与读取者共享累积值。`done` 从当前分支或调用返回。`cut` 只结束这次读取，外层仍可继续。`fail` 终止求解并报错。

将 `data/` 挂载为 `mechanism`。这五张表不依赖其他包。使用者可以给导入的关系取本地名。[logic/finite](../logic/finite/) 按文件类别选图，并指定每种汇总的动作。解释器负责执行动作、隔离作用域和检查预算。五张表均不抽样，也不自动去重。修改遍历顺序或发出记录的时机会影响结果，进而可能影响后续固定种子的抽样。

从项目根目录运行 `python3 -B packages/mechanism/tests/check.py target/release/ontog-wd1` 可单独验证五张表。运行 `python3 -B checks/reconfigure.py target/release/ontog-finite` 可验证修改前三张转移表如何改变求解过程。
