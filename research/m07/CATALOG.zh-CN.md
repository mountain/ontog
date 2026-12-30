# M0.7 · v0.0.2 源码布局与证明生命周期

[English](CATALOG.md) · [M0.7 背景](README.zh-CN.md) · [全库实测](reports/catalog.json) · [独立计时](reports/catalog-cost.json)

合并源文件让程序更便于维护。现有适配器在执行前展开源码，旧版和 v0.0.2 的部署目录中 **119 个文件逐字节相同**，验证器需要完成的证明工作量也相同。独立的 [lifecycle.rs](src/lifecycle.rs) 改动能节省一部分重复劳动，让普通标签复用同一个保留策略的求解结果。

## 什么可以复用

加载器原来就会用空标签执行三个提交查询，检查保留与释放的资源是否恰好覆盖全部状态。这项检查仍然执行。L1 完成链接后，加载器从配置指定的保留、释放查询和 `pinned` 出发，按各条解释规则实际指定的操作追踪依赖，只收集可达基础关系中角色为 `theorem` 的常量。过程不枚举派生元组，也不预读将要验证的定理标签。

如果计划只包含基础事实、投影、自然连接、存在与不存在判断，那么交换常量集合之外的两个定理标签，每一次相等判断的结果都不变。L1 要求同名角色类型一致，投影保留角色。例如定理名恰好叫 `database`，也不会影响 `until` 列。元组相等与保留首次出现的去重结果随之保持。原解释路径的访问顺序、短路位置与访问次数因而相同。L1 每次查询都重新计数，机器使用固定的部署快照和访问预算。既然空标签已经通过检查，集合外的其他标签就能复用它的两个保留标志。复用时跳过计算，内部计数器也不会虚增。

- 在常量中出现的标签仍逐个执行原查询。若某个例外有冲突，验证器仍在提交该定理时拒绝。
- 若可达操作包含范围、数值守卫或无法识别的操作，分析失败，或常量中出现空标签，则停用复用。重建机器时重新分析。
- 这项改动不缓存断言检查、证明图或答案。按需恢复来源仍执行原查询，随机抽样和重复出现的权重保持原样。

## 全库实测

共享 Linux 主机，Intel Xeon Platinum 8573C，Rust 1.89.0 release，绑在 CPU 6。每次启动独立进程，三轮依次按 ABC、BCA、CAB 执行，各列分别取中位数。总耗时包含进程启停。CPU 为 `wait4` 记录的用户态与内核态之和，峰值 RSS 也来自该接口。准备阶段含加载机器和完整读取 `set.mm`，验证阶段含解析与检查。编译、源码展开和导出逐证明记录不计入本表。

| 条件 | 总耗时秒（范围） | CPU 秒 | 准备毫秒 | 验证秒 | 峰值 KiB |
|---|---:|---:|---:|---:|---:|
| A · 原版程序，分散源码 | 20.560（19.576–22.853） | 20.367 | 130.7 | 20.336 | 149,864 |
| B · 同一程序，v0.0.2 部署 | 18.316（17.774–34.910） | 18.219 | 91.5 | 18.090 | 149,908 |
| C · 复用策略，v0.0.2 部署 | 15.759（14.871–21.092） | 15.567 | 68.4 | 15.618 | 149,780 |

A、B 使用同一程序和相同内容，结果仍有很大波动。C 比 B 快两轮、慢一轮。可以确认局部花销明显减少，全库加速幅度仍无法可靠估计。峰值内存约 146 MiB。

**单独测量策略。** 在 CPU 1 上，同一进程一次加载计划，按两种先后顺序交替执行原解释路径和复用路径，遍历全部 48,699 个真实标签。默认配置中没有点名例外。一次遍历的中位耗时从 **1.823 秒降至 0.153 毫秒**。计时包括收集每个标签的两个标志，排除读取输入、证明检查和格式化。六份计时后写出的 TSV 与每个标签的预期决策逐字节一致，均保留依赖、释放证明图。SHA-256 为 `cc70fd61e22a5215269ca93e5540052a895ed4bc995b569f25288fa423ab9741`。这组数字只度量当前策略的查询成本。

### 同一份程序的配对复测

首轮对照的波动较大。第二次固定在 CPU 1 上，使用从目录版源码重新展开的**同一个**部署目录，只更换验证器。六组各起两个进程，依次按 AB、BA 交替，完整检查同一份数据库。[逐组记录](reports/catalog-pairs.json)保留全部十二次运行。

| 中位数 | 原验证器 | 复用保留策略 |
|---|---:|---:|
| 墙钟时间 | 12.290 s | 10.140 s |
| CPU 时间 | 12.201 s | 10.069 s |
| 加载与读文件 | 50.06 ms | 49.24 ms |
| 解析与验算 | 12.175 s | 10.029 s |
| 峰值 RSS | 149,862 KiB | 149,690 KiB |

六组耗时均下降，按组计算降幅的中位数为 18.46%，范围 11.39% 至 22.56%。直接比较两列墙钟中位数得到 17.50%。两种统计量回答不同的问题。不同 CPU、不同轮次的绝对时间不能混算。这个结果只适用于此次硬件和默认策略。

## 正反例与独立对照

修改前已从 `91b2e0cc30bedf4fd332e901037b3273dc2c072c` 编译原版程序。九次计时均验证完整的固定版本 [set.mm](https://github.com/metamath/set.mm/blob/6241819f34d2089c104734185c45139c45956fa9/set.mm)，且每项验证计数与存档吻合。另用 A 和 C 各导出一份逐证明明细，与[存档](reports/setmm/proofs.tsv.gz)及本次独立重跑 [ProofScaffold 0.3.1](https://github.com/epistemic-frontier/proof-scaffold/blob/ae2bae2f984caf35765040ba9801d632e18b5109/src/skfd/verifier/mmverify.py) 得到的明细逐字节一致。Rust 验证过程没有读取对照结果。

明细覆盖 48,699 条定理、9,954,986 步、1,064,498 次保存、3,727,313 次引用和 1,541,519 条按首次使用排序的直接依赖边。[摘要记录](reports/reference/trace.json)标明输入与逐证明 TSV 的校验值。在最后一条定理 `young2d` 中分别改错结论、插入未完成的压缩证明，C 均拒绝。[Python 反例结果](reports/reference/negative.json)沿用先前存档。

15 个常规 Rust 测试通过，覆盖单个和冲突例外、投影和求交、范围操作回退、预算不足、按需恢复以及随机抽样。策略计时测试另行执行。控制实验还检查了八种非法策略、保留规则变化和精确恢复。M0.6 的 120 个正例和 99 个反例与 ProofScaffold 存档一致，包括 30 处首个差异位置。M0.3 的 33 个结果保持原样，仍有已知的 `retyped-variable` 分歧。固定版本的一致性无法证明对任意 Metamath 输入都等价。

## 复现

从 Linux 上的仓库根目录运行，目标路径应为空。离线包包含按原版本导出的 `research/m07-base`。在没有这个目录的 Git 工作树中，可将上述旧版本中 M0.7 的 `Cargo.toml`、`Cargo.lock`、`src`、`examples`、`packages` 和 `data` 提取到这个同级目录。本目录的 `SHA256SUMS` 已更新，历史校验表保存在上述提交中。

~~~sh
mkdir -p target/catalog research/m07/target
rustc --edition=2021 -O catalog/layout.rs -o target/catalog/layout
python3 -B catalog/assemble.py prepare target/catalog/project
cp -R target/catalog/project/research/m07/target/deployment research/m07/target/v002-deployment
cd research/m07
python3 -B ../m06/stage.py
python3 -B stage.py
cargo build --manifest-path ../m07-base/Cargo.toml --release --locked --example stream
cargo build --release --locked --example stream
cargo test --release --locked --lib --tests
python3 -B bench/controls.py
python3 -B bench/cases.py
python3 -B bench/catalog_cost.py --cpu 1
python3 -B bench/catalog_pairs.py "$SET_MM" ../m07-base/target/release/examples/stream target/release/examples/stream target/v002-deployment target/pairs.json --cpu 1
python3 -B bench/reference.py trace --set-mm "$SET_MM" --proof-scaffold "$MMVERIFY" --out target/reference
python3 -B bench/catalog.py "$SET_MM" ../m07-base/target/release/examples/stream target/check.json --cpu 6 --reference-tsv target/reference/proofs.tsv
~~~

把 `SET_MM` 和 `MMVERIFY` 设为两个固定版本文件的绝对路径。CPU 编号按可用设备调整，也可以省略 `--cpu`。若只核对存档，可去掉 Python 的 trace 命令与 `--reference-tsv`。计时脚本先检查每一个部署文件，计时后再核对逐证明明细并运行两个全库反例。
