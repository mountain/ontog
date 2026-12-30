# OntoG 程序目录 · v0.0.2 研究版

[English](README.md) · [示例关系表](index.ontog) · [源文件布局](../research/ontog-kind/README.zh-CN.md) · [Metamath 实测](../research/m07/CATALOG.zh-CN.md)

从一个问题出发，先读源码，再沿关系找到解释它的程序。[目录本身](index.ontog)也是一张六列的普通关系表。每行记下入口名、建议先读的文件、宿主、参数和中英文标题。**72 个调用示例**可以分别运行，同一个程序也可以有多个示例。

## 动手试试

在仓库根目录运行。测试环境为 Linux、Python 3.12、Bash、Rust 和 Cargo 1.89。建议 Python 3.11 以上。离线包内已有依赖和固定版本的数据库，执行 `sh verify.sh` 即可。在 Git 工作树中执行 `sh catalog/check.sh`，需事先备好 Cargo 依赖。用环境变量 `SET_MM` 指定固定版本数据库的绝对路径，即可加测全库。默认构建目录为 `target/catalog/project`。再次构建时，给脚本传入一个新目录，查询时在子命令前加 `--project 目录`。

~~~sh
python3 -B catalog/og.py list
python3 -B catalog/og.py source resume
python3 -B catalog/og.py run resume
python3 -B catalog/og.py run station
python3 -B catalog/og.py run C2
python3 -B catalog/og.py run m07
printf 'hello\n' | python3 -B catalog/og.py run echo
python3 -B catalog/browse.py target/catalog/reader.html
~~~

离线网页可查看完整源码、预先算好的示例、图和计时数据，不在浏览器内执行程序。几何题入口显示约束解，整套中英文题面、解答和图在 `target/catalog/project/demos/bank/index.html`。要试别的输入，可以替换整行宿主参数，例如 `python3 -B catalog/og.py run add run arithmetic 求和 '19,23#'`。相对路径以宿主的工作目录为准。运行完整数据库时宜用绝对路径。

## 阅读路径

| 主题 | 建议先读 | 示例 |
|---|---|---|
| 文本 | [简历](demos/data/text/resumes/resumes.ontog) · [天气简报](demos/data/text/weather/weather.ontog) · [全国展望](demos/data/text/national/national.ontog) · [省市区](demos/data/examples/address/address.ontog) | `resume`、`weather-national`、`located` |
| 几何与队列 | [四类构造](demos/data/geometry/problems/) · [绘图](demos/data/geometry/drawing/drawing.ontog) · [算术与纸带](demos/data/programs/) | `chords`、`digit`、`multiply`、`turing` |
| 早期实验 | [版次与题组、三位数世界、外科医生原题](history/README.zh-CN.md) | `issue`、`worksheet`、`number-world`、`wino` |
| 有限世界 | [查询](sources/research/mse12/examples/queries/data/) · [机制、原语、结构和取值域](sources/research/mse12/packages/) | `divisors`、`stack`、`sixth-prime`、`composite-at-prime` |
| MSE-12 × 5 | [问答](sources/research/mse12/examples/questions/data/) · [卡特兰数](sources/research/mse12/examples/queries/data/mse-C/catalan.ontog) | `P1`–`P3`、`C1`–`C3`、`L1`–`L3`、`D1`–`D3`、`domain` |
| 常识与集合 | [W1](sources/research/w1/data/w1.ontog) · [L1](sources/research/l1/data/) | `ward`、`shifts`、`night`、`common`、`suzhou` |
| Metamath | [同时代换](sources/research/m01/packages/substitution/data/substitution.ontog) · [区间](sources/research/m06/packages/interval/data/interval.ontog) · [生命周期](sources/research/m07/packages/lifecycle/data/lifecycle.ontog) | `m01`–`m07`、`dv`、`premise`、`scope` |
| 原生模块 | [程序与输入输出](../research/ontog-kind/examples/) · [执行与契约](../research/ontog-kind/profile/) | `echo`、`broadcast`、`multimodal`、`double` |

## 收录边界

整理时，公开规范仍是 WD1。这里的 v0.0.2 指研究分支已经实现的[源码布局](../research/ontog-kind/src/source.rs)。保留原来的引擎版本和固定库标识。没有增加模板符号。按局部名字空间收拢同一目录的定义，独立程序与库之间仍以挂载边界区分。三种保留名称的部署清单留在文件外。Metamath 数据库、宿主代码和外部素材保留原格式。

| 来源 | 模块 | 定义块 | 外置清单 |
|---|---:|---:|---:|
| [主仓库程序、库与对照](sources/) | 77 | 847 | 39 |
| [演示程序](demos/README.zh-CN.md) | 19 | 209 | 13 |
| [找回的早期程序](history/) | 7 | 70 | 4 |
| [已有的原生模块及执行规则](../research/ontog-kind/) | 23 | 82 | 0 |
| 合计，另有目录本身 | **126** | **1,208** | **56** |

主仓库的 847 个定义块包括 482 个应用定义、146 个库定义、110 个基线定义、32 个检查点、26 个一致性用例定义、50 个预期输出和 1 个对照。十二个大写的历史答案文件名在导出时恢复。程序求值后才拿结果和预期答案比较。旧版本中已有对应后继的实验见[沿革](history/README.zh-CN.md)。本次保留各代仍有独立意义的程序，未逐版复制驱动和编译产物。

[布局工具](layout.rs)直接使用现有 Rust 解析器。打包时立即验证每个原件能否逐字节恢复。展开挂载目录时，重名、非法名称、缺失引用、循环引用和写入已有目录都会报错。不同入口各有自己的引用图。

- 原生入口可直接调用其他模块，沿用按需展开、抽样和输入输出机制。
- 旧程序采用相同的源码布局。有些表由 Rust 的 `include_str!` 嵌入，因此[准备阶段](assemble.py)在编译前先展开，再装配各自的库。L1 的病房快照要先重放 W1。几何和队列编译器还需要把关系投影到双列表。各宿主仍然承担不同的求值工作。

旧版分散文件留作独立对照。修改源码后，先编译布局工具，再执行 `python3 -B catalog/assemble.py prepare 新目录` 和 `sh catalog/build.sh 新目录`。演示程序可用[只构建模式](demos/README.zh-CN.md)，早期实验可[单独展开](history/README.zh-CN.md)。有意修改语义时，冻结对照会报告不同。只有显式执行 `import` 才会从旧文件生成另一个新目录，复算不会覆盖已编辑的源码。

## 验收与开销

[复算](replay.py)包括预期拒绝的反例、48 个 WD1 一致性检查、17 个有限查询、5 个四位数斐波那契查询、取值域投影和求交。MSE-12 五环节使用种子 0、1、42，按完整抽样过程独立复核。[演示对照](demos/check.py)还核对随机数状态、反查概率、队列编译和整套几何题。[早期对照](history/replay.py)核对文件与输出摘要。R3 只合并旧版逐段重复输出的版次列，抽中无解题必须直接报冲突。

[完整 set.mm 实测](../research/m07/CATALOG.zh-CN.md)将文件布局与保留策略复用分别测量。配对复测时两个版本读取同一个展开目录，整库用时中位数从 12.290 秒降到 10.140 秒。48,699 条证明记录与独立运行的 ProofScaffold 一致。离线复算会生成新记录，与固定的 TSV 对照。另行重跑 Python 需取得文中指定的校验器。报告也保留了 M0.3 的一个已知分歧。
