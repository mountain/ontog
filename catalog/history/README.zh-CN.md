# 早期 OntoG 程序

[English](README.md) · [程序目录](../README.zh-CN.md)

按 v0.0.2 布局，70 条定义收在 7 个模块中，4 份部署清单单列。各个程序分别部署。

| 程序 | 阅读入口 | 值得看的地方 |
|---|---|---|
| Schemeta R3 | [天气版次与几何练习单](schemeta-r3/r3.ontog) | 不同组的记录交错排列，各组内部保留顺序。天气简报先抽版次，再拼段落。练习单先抽题型，再联立求解。 |
| 第一版整数世界 | [题面](number-world/examples/questions/data/questions.ontog) · [正整数](number-world/packages/math/positive/data/positive.ontog) · [数位与符号](number-world/packages/math/integer/data/integer.ontog) · [布尔值](number-world/packages/logic/bool/data/bool.ontog) | 从 `evidence` 进入整除关系、计数转移和分类关系。正约数数到三个便不再递增，恰有两个的数归入质数。 |
| W1 之前的外科医生课例 | [题面](wino/lesson/lesson.ontog) · [推理](wino/reasons/reasons.ontog) | 顺着 `arrangements`、`resolve`、`diagnose` 读。Sarah 与 Maria 有两种分配方案。常规情境下，较简单的病例优先分给 Maria。轮班时，两人并列。 |

[整数世界的原始宿主](number-host/src/world.rs)负责三位数范围内的遍历和降序查找。只有 `build` 导出完整世界，问答过程不读取这些结果。外科医生课例复用[有限关系求解器](../../research/mse12/)及其[公共包](../sources/research/mse12/packages/)，权重只表示课程假设。原稿将例句归于 WinoGrande，复跑只检查给定模板，未评测整套数据。

## 复跑

在仓库根目录运行下面的命令。需要 Python 3.10 以上和带 Cargo 的 Rust 工具链。首次构建须能取得锁文件列出的依赖，也可使用已有缓存。

~~~sh
python3 -B catalog/history/replay.py
~~~

脚本在临时目录展开源码，先核对[原始 74 份文件的摘要](sources.sha256)，再对照[原始 16 份输出的摘要](outputs.sha256)，其中包括本次重新生成的整数世界。可用 `--layout PATH`、`--wd1 PATH`、`--number PATH` 或 `--finite PATH` 指定已有可执行文件。

- [R3 的 6 组对照](r3-reference.json)保留旧版在种子 42 和 0 下的选择与逐行输出。旧版每段都打印一次版次，WD1 每组只打印一次。核验时仅合并此列，逐字比较其余文本。给定 `a=4 b=9 c=5`，抽到相交弦应当返回 `Conflict`，不会重抽。另一个种子直接抽到高线，得到 `x=6`。
- [整数核验](oracle.py)独立枚举倍数、筛出质数，检查 64,980 条整除记录和 360 条分类记录。中英文都得到 360 的 24 个正约数、100 以内的最大质数 97。先抽整数、先抽真值各以种子 42 抽样 10,000 次，各做 1,080 次精确反查。两种顺序保留各自的原始概率分布。
- [外科医生核验](wino_controls.py)覆盖 72 对中英文题面和 6 组对照，区分并列、无可行分配和缺少模型等情形。换成未登记的代词时，精确匹配应当失败。选项和答案都不传给求解器。

按默认命令复跑后，可选一个新目录手工查询。`--stage` 只展开，不核对快照。整数世界原有的库摘要约束仍然生效。

~~~sh
bin="$PWD/target/catalog/history/release"
python3 -B catalog/history/replay.py --stage target/history-stage
ONTOG_ROOT=target/history-stage/r3 "$bin/ontog-wd1" run r3 east 42
ONTOG_ROOT=target/history-stage/r3 "$bin/ontog-wd1" run r3 practice 42 a=4 b=9 c=5
(cd target/history-stage/number-world && "$bin/number-world" ask zh '360的所有约数')
(cd target/history-stage/scene && "$bin/ontog-finite" ask zh '分配方式为轮班。小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。')
~~~

## 沿革

整数世界原用 [0f57fd7](https://github.com/mountain/ontog/tree/0f57fd73925e73f8ee63148e11aeb7e75af899d3)。两份 Rust 执行模块保留原文，命令行程序改为引用本仓库，省去依赖旧归档布局的测试模块。见[来源说明](NOTICE)。外科医生课例原用 [4952e10](https://github.com/mountain/ontog/tree/4952e108d57d27e38d4eb43269547f4b9f222c7c)，后续研究见 [W1](../sources/research/w1/)。

早期 Python 队列驱动依赖 0.11 服务，现可从[后继](../demos/data/examples/next/next.ontog)、[算术](../demos/data/programs/arithmetic/)和[纸带操作](../demos/data/programs/turing/)阅读其后续实现。schemeta R1 至 R4 中单独保留上述两个 R3 组合，由现行 [WD1 解释规则](../sources/wd1/profile/profile.ontog)和[几何词典](../demos/data/geometry/math/math.ontog)执行。名字空间和表征的现行示例见[一致性用例](../sources/research/mse12/spec/conformance/corpus/)。复跑无需旧版工具。

早期遍历、组合和汇总三张状态转移表已改名为 [walk、compose 和 fold](../sources/research/mse12/packages/mechanism/data/mechanism.ontog)。[执行快照](../sources/research/mse12/examples/snapshots/)采用现行[数据结构种类](../sources/research/mse12/packages/structure/data/structure.ontog)。
