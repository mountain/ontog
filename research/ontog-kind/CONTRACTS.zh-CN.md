# 在第一次读写之前验证程序

[English](CONTRACTS.md) · [动作契约](profile/contracts.ontog) · [控制转移](profile/streams.ontog) · [校验器](src/flow/check.rs)

本轮从 `ea8af30` 继续，仍属 v0.0.2 研究原型。原有程序沿用原样。WD1 语法、规范和服务程序均未修改。

## 从双输出循环说起

~~~sh
cargo build --release --locked
bin=target/release/ontog-kind
"$bin" check examples double.ontog
"$bin" check examples complete.ontog
"$bin" check examples broadcast.ontog
"$bin" check examples multimodal.ontog
printf 'hangzhou\nnanjing\n' | "$bin" flow examples broadcast.ontog 42
~~~

第一条检查会按预期失败。[double.ontog](examples/double.ontog) 要求连续发布两次同一张图。第一个写动作在队列清空时结束，有剩余时转到第二个写动作。第二个写完又回到求值。以下是校验器找到的反例。

| 当前状态 | 资源 | 待写数 | 事件 | 下一状态 |
| --- | --- | ---: | --- | --- |
| present | idle | 0 | ready | publish |
| publish | publishing | 2 | more | again |
| again | publishing | 1 | done | present |

起点和终点的状态、资源、待写数完全相同。中间没有消费外部输入。这条循环在抽样、画图和写出之前就被拒绝。删去一个输出，同一控制程序就能通过。两条相同的输出记录必须按出现次数计数。

## 动作能做什么，也用关系描述

上一轮的转移表决定每个事件通往哪里。这一轮加入动作的前置条件、可能发生的事件、后置条件和资源消耗。下面摘自 `outcomes.relation`。

~~~text
{resource:before}｜{action:apply}｜{event:on}｜{resource:after}｜{cost:effect}

publishing
write
more
publishing
deliver

publishing
write
done
idle
finish
~~~

[contracts.ontog](profile/contracts.ontog) 中的 `verification.schemeta` 根据输入表征选择初始资源、动作关系、收支关系和合法终态。宿主只报告三种原始观察，即未消费输入、读到非空片段、读到了分隔符。空输入结束和未换行的末尾余段都没有消费新的字节，两者的区别取决于先前是否已经积累了片段。写操作也没有消费输入，写完后是 `more` 还是 `done`，取决于写之前的待写数。

| 收支项 | 动作前允许的待写数 | 消耗 | 产生 | 输入观察 |
| --- | --- | ---: | ---: | --- |
| observe | 0 | 0 | 0 | none |
| advance | 0 | 0 | 0 | span |
| delimit | 0 | 0 | 0 | delimiter |
| stage | 0 | 0 | sinks | none |
| deliver | 2 至 sinks | 1 | 0 | none |
| finish | 1 | 1 | 0 | none |

`sinks` 是接线表中输出端的出现次数。校验器核对 \(n'=n-\mathrm{take}+\mathrm{give}\)，检查下溢、上溢和容量上限。当前原生动作每步只改变一个方向，禁止同一步同时消耗和产生待写项，避免用相互抵消的数额虚报消耗。停止时必须匹配指定终态，待写数也必须为零。

## 为什么能在执行前判断

1. 先连接接口并检查数据依赖。从初态出发，只访问可达的“控制状态、资源、待写数”三元组。无需枚举词项、种子或可能的输入流。
2. 对每个可达三元组，将动作与满足前置条件的契约记录连接。每一种宿主观察必须恰好对应一条路径。以事件名查询控制转移，核对新资源和终态。缺项和歧义均拒绝。
3. 每类原生动作都只有一种不消费外部输入的观察。从所有可达节点出发检查这种边，包括先读过输入才能到达的节点。当前路径上的重访给出循环证据，汇入已检查完的路径则安全。图是有限的。若这类边没有环，任何无限执行路径都必须持续消费外部输入。
4. 将检验通过的后继保存在计划中。运行时只跟随实际观察，每一步核对真实队列长度。验证关系的行不参加随机抽样。业务数据和绑定仍由原求值器按需产生。

若控制状态数为 \(S\)，资源名有 \(R\) 个，输出端有 \(N\) 个，宿主校验图至多有 \(S R (N+1)\) 个非终止节点。只建立可达部分，查环时间与图的规模成线性关系。附加校验可以再细分资源。流过更多记录不会扩大计划。

## 程序能否给自己加一条要求

[complete.ontog](examples/complete.ontog) 的正文只有两条引入。

~~~text
{echo.ontog}
{exhaust.ontog}
~~~

[exhaust.ontog](examples/exhaust.ontog) 沿用原有动作和收支关系，另选一张只允许 `ended, 0` 的终态表。完整 echo 通过。如果换成 [first.ontog](examples/first.ontog)，校验器会发现它可能提前退出，即使某一次实际输入只有一行，也不能保证程序在所有路径上读到 EOF。将 `waiting, 0` 加入合法终态即可放行，无需重新编译。

基础契约由宿主随程序提供，必须通过。模块自己的 `verification.schemeta` 会触发一次附加校验。它可以细分资源、收紧终态，且须对每种原始观察给出与宿主相符的事件和余额。运行时只执行宿主核对过的计划。程序不能自行取得新端口，也不能宣称写操作消费了输入。纯程序只检查接口和依赖，若声明 I/O 校验要求会明确拒绝。

## 原生边界

Rust 仍负责原始观察、端口类型、读取上限、字节处理、实际读写及调用纯求值器。有限图遍历、计数运算、分支完备性检查和查环也仍在 Rust 中。基础契约必须忠实描述宿主动作。预检不能保证未来用户输入的城市或几何参数一定合法，无法保证设备及时响应，也无法撤销已经写出的前缀。

Rust 的 flow 源码中已没有七个事件名和七个资源名。按含注释和空行的物理行数统计，`src/flow` 从 839 行增至 1,089 行。新增校验器占 285 行，余下部分从 839 行减至 804 行。业务语义已进一步移出 Rust，完整实现的代码量仍有增长。

## 验证证据

- 常规测试 34 项通过。完整仓库另跑 908 份历史文件的布局检查，中性导出名下两种布局均原样保留正文。原来 12 个大写名称的限制没有变化。
- [独立枚举](reports/contract-diff.txt) 覆盖两个小程序族的四个可变后继，共 1,280 个控制图。两版与独立判定都放行 130 个、拒绝 1,150 个，每个程序的退出状态、实际输入消费量和输出字节均一致。每版比对 247,440 字节。穷举范围仅限这两个族。既有 57 组命令行差分也全部通过。
- 天气和几何各保留 10,000 个种子的 WD1 对照，另有连续 10,000 条随机输入的对照。[五输出实验](tests/multimodal.rs) 对 256 个种子逐项核对中英文题面、中英文解答、SVG 字节和每次刷新的边界。每题只抽样一次、求解一次。五个值之间没有新增分帧格式。
- 预检 API 不接收输入句柄或随机种子。通过的计划直接供执行复用，失败的计划不会当作成功缓存。[回归测试](tests/flow/transitions.rs) 覆盖伪造收支、掩盖循环、终态不合规、错误观察、未知城市和重复检查。
- [改名实验](reports/contract-rename.txt) 把七个事件名和七个资源名全部换掉，重新打包默认表，保持 Rust 源码不变。五个正例逐字节一致。双输出反例仍被拒绝，证据包含新资源名。

## 实测开销

Linux，Rust 1.89，release，种子 42。[配对试验](reports/contract-cost.tsv) 各丢弃一对预热，交替先后测 31 对，表中每格为旧版与新版的中位数。用小型 C 程序测派生进程到退出的墙钟时间，以 wait4 取得子进程 CPU 时间和峰值 RSS，包含普通文件读写，逐字节对照在计时外完成。

| 任务 | 墙钟毫秒 | CPU 毫秒 | 峰值 KiB |
| --- | ---: | ---: | ---: |
| Echo 16 MiB | 17.367 → 19.393 | 16.977 → 19.045 | 2,696 → 2,772 |
| 天气简报 10,000 条 | 760.487 → 650.369 | 760.312 → 646.214 | 2,828 → 2,908 |
| 几何面积 10,000 条 | 516.807 → 519.004 | 510.421 → 518.854 | 2,824 → 2,948 |
| 单幅 SVG | 3.824 → 3.272 | 3.495 → 3.163 | 2,692 → 2,896 |
| 单题五输出 | 4.028 → 4.177 | 3.608 → 3.983 | 2,828 → 2,912 |

[首轮](reports/contract-cost-pilot.tsv) 单次调用测 21 对、流式调用测 11 对。因波动较大，统一扩大到 31 对并补测 CPU。天气和 echo 的快慢排序都发生反转，五项任务配对墙钟变化的四分位区间均跨过零，无法据此认定稳定提速。进程峰值中位数增加 76 至 204 KiB。[旧版](reports/contract-memory-before.tsv) 与[新版](reports/contract-memory-after.tsv) 另做同步管道测量，在 1、16、64 MiB 三处各自的 VmHWM 均保持不变。Echo 两版分别为 2,732 和 2,840 KiB，两级转发分别为 2,796 和 2,808 KiB。

[单独测计划](reports/contract-plan.tsv) 调用两版相同的内部 plan 方法，不执行业务。交替启动 11 对进程。每进程先测第一次调用，再测共享进程内默认表的 15 个新 Library，最后在同一个 Library 上测 20,000 次缓存命中。下表是跨进程中位数，包含相关模块的加载、接线和校验，不含进程启动。

| 程序 | 首次计划，毫秒 | 同进程新 Library，毫秒 | 新版缓存命中，纳秒 |
| --- | ---: | ---: | ---: |
| Echo | 0.575 → 0.720 | 0.246 → 0.270 | 50 |
| 天气简报 | 1.904 → 2.078 | 1.574 → 1.549 | 54 |
| 几何五输出 | 1.353 → 1.727 | 1.067 → 1.040 | 48 |
| 双输出循环拒绝 | 1.488 → 1.616 | 1.122 → 1.090 | 不缓存 |

在离线包根目录执行 `sh verify.sh`。以下可选测量需要 Linux、Python 3.10 以上、C 编译器和干净的 release 目录。计划探针给两版临时 crate 根文件补上绝对模块路径和计时入口，链接相同的 release 依赖，不改项目源文件。

~~~sh
cd research/ontog-kind
old=../baseline/target/release/ontog-kind
new=target/release/ontog-kind
python3 tests/contract_diff.py "$old" "$new"
python3 tests/contract_bench.py "$old" "$new" --pairs 31
python3 tests/preflight_bench.py ../baseline
python3 tests/stream_memory.py "$old"
python3 tests/stream_memory.py "$new"
python3 tests/rename_events.py
~~~
