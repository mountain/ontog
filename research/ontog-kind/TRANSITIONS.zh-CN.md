# 写完以后，谁决定下一步？

[English](TRANSITIONS.md) · [默认关系](profile/streams.ontog) · [端口与读写](FLOW.zh-CN.md) · [验证用例](tests/flow/transitions.rs) · [动作契约与执行前校验](CONTRACTS.zh-CN.md)

本轮从 `8225542` 继续。改动限于 v0.0.2 研究原型，原有示例不需要改写，WD1 的语法和服务程序保持原样。

## 先改一条事实

看 [first.ontog](examples/first.ontog) 中 `transitions.relation` 的最后一条记录。

~~~text
    print
    end-with-lf
    done
    stop
~~~

这一条说，处于 `print` 状态时，写出一个结果并补上换行。若待写队列已经空了，就停下。把最后一个字段从 `stop` 改成 `collect`，它就会接着读下一行。程序名、端口、随机种子和可执行文件都可以保持原样。

验证时，我们给读端同一份 `a\r\nb\n`。第一版写出 `a\n`，调用者还能从同一个缓冲读端取得完整的 `b\n`。第二版写出 `a\nb\n`，读端已经空了。这里检查的是缓冲读端的消费位置，底层设备可能已经预读。

~~~sh
cargo build --release --locked
bin=target/release/ontog-kind
printf 'one\r\ntwo\n' | "$bin" flow examples first.ontog
printf 'a\000\000b' | "$bin" flow examples zero.ontog
~~~

第一例只打印一行 `one`。第二例 [zero.ontog](examples/zero.ontog) 用零字节分段，每段写完追加 `|`，输出 `a||b|`。它保留空段，接受任意字节，也会交付最后一个没有分隔符的片段。

## 从关系到执行

`flow.schemeta` 仍然给出连接关系和读法。读法是查表的键。五张默认表以 OntoG 源码随程序提供，复用原有加载器。模块自己给出的同名表，或从同目录导入的同名表，整张替换相应默认表。要改动现有策略，可以把 [streams.ontog](profile/streams.ontog) 复制到程序旁边，在程序顶层写 `{streams.ontog}`。修改后重新加载即可。测试沿用原来的 `chunks` 名称，把上限改成三个字节，读完一段就停。

| 表 | 表达的关系 |
| --- | --- |
| drivers.schemeta | 读法、初态、输入和输出的表征。纯程序不取得读写权 |
| reads.schemeta | 读取动作、可选的分隔字节、包含分隔符的记录上限 |
| projections.schemeta | 求值动作、绑定前可去掉的一个尾字节 |
| writes.schemeta | 写出动作、可在结果后追加的一个字节 |
| transitions.relation | 当前状态、动作、实际发生的事件、下一状态 |

每个状态 \(s\) 确定唯一动作 \(a(s)\)。对动作每种可能的返回事件 \(e\)，关系又唯一确定后继 \(t(s,e)\)。求解器只执行一次动作，获得事件以后再沿对应关系前进。候选转移行不参加随机抽样，也不会为试探路径而重复读写。[编译器](src/flow/machine.rs) 为每份计划建立一次索引，[运行时](src/flow/stream.rs) 只走实际发生的路径，抵达 `stop` 即结束。

| 原有读法 | 关系如何决定后继 |
| --- | --- |
| once | 从求值开始，最后一个结果写完即停，不接触输入 |
| chunks | 每次取得不超过 16 KiB 的可用字节，直接求值，原样写完再读。一次实际读取的长度可变 |
| lines | 片段未结束则继续累积，上限 1 MiB。见 LF 才允许去掉前面的一个 CR。无换行的尾段保留末尾 CR。空缓冲遇 EOF 直接停 |

三种策略共 16 条转移。下面是 [broadcast.ontog](examples/broadcast.ontog) 输入一段完整的 `hangzhou\n` 时，测试通过 `Library::run_io_observed` 收到的五步记录。

| 当前状态 | 动作 | 事件 | 下一状态 |
| --- | --- | --- | --- |
| collect | through-lf | boundary | terminated |
| terminated | resolve-without-cr | ready | print |
| print | end-with-lf | more | print |
| print | end-with-lf | done | collect |
| collect | through-lf | eof | stop |

这条轨迹中，天气只求值一次，先发布中文通知，再发布共享同一选择的英文简报。观察回调逐步收到结果，解释器不保存整段历史。同一记录的所有输出先按出现顺序求值，再逐项发布。后续约束失败，整条记录都不会发布。写故障可能留下已经写出的前缀，不做重试回放。每次求值释放本次绑定，保留连续前进的随机数状态。计划检查和转移选择均不取随机数。

## 原生边界还有多大

对外只有读、写两个端口。Rust 调度器还识别三类动作。

* Get 取一次可用输入，或在一个缓冲片段内查找指定的分隔字节。返回片段、遇到边界、末尾余段或输入结束。
* Resolve 调用现有纯求值器，核对表征，按顺序准备待写结果。返回就绪。
* Put 写出队首的一个结果并刷新。返回还有结果或已经写完。

Rust 还负责字节扫描、去除或追加一个字节、UTF-8 检查、16 MiB 的宿主输入上限、事件定义、资源校验和故障停止。目前还不能仅靠关系添加任意解析器、新动作、推测读写或回滚。按含注释和空白的物理行统计，`src/flow` 从 524 行增至 839 行，其中 273 行用于读表、建索引和校验。Rust 中已无按三种策略名称分派的分支，内核的最小性仍待研究。

执行前检查器遍历可达的“状态与资源”对，待写队列记录准确的剩余项数。这个数字能识别一个特殊的循环。假设第一个写动作的 `done` 通往结束，`more` 通往第二个写动作，第二个写完又回到求值。对于无输入的程序，一个输出时能结束，两个输出时会无限重复。回归用例确认前者可执行，后者在首次写入前被拒绝。需要读取的循环必须实际消费输入，或消耗有限的待写项。检查器无法保证外部设备及时响应。

## 验证与开销

`sh check.sh` 执行 29 项常规测试及命令行验证。完整仓库另跑历史源文件检查，908 份正文在两种布局下换成中性名称均原样保留，12 个原有大写名称仍按 WD1 N1 拒绝。天气和几何分别用 10,000 个种子对照拆分文件版 WD1，另有一条 10,000 次连续抽样的随机流对照。测试还覆盖分片、空行、错误和不合法转移。[新旧程序对照](tests/transition_diff.py) 共 57 组，含 9 组预期失败。成败状态和 767,415 字节标准输出全部吻合，未比较诊断措辞。

Linux，Rust 1.89.0，release，种子 42。[计时原始样本](reports/transition-time.tsv) 包含进程启动、加载、求值和普通文件读写。各丢弃一对预热，交替新旧次序。单幅图测 21 对，其余各测 11 对。逐次比对输出字节。

| 任务 | 旧版中位数，毫秒 | 关系版中位数，毫秒 |
| --- | ---: | ---: |
| 单幅 SVG | 3.337 | 3.700 |
| 回显 16 MiB | 20.723 | 20.993 |
| 10,000 条几何输入 | 571.405 | 576.285 |
| 10,000 条天气输入 | 795.378 | 788.352 |

样本波动较大，小幅差异不足以判定快慢。[旧版](reports/transition-old-memory.tsv) 与[关系版](reports/transition-new-memory.tsv) 的内存探针对每个程序各启动一个子进程，以 4 KiB 同步往返，核对全部字节。在 1、16 和 64 MiB 三处，echo 的 VmHWM 旧版均为 2,516 KiB，新版均为 2,796 KiB。两级转发分别为 2,728 和 2,832 KiB。这些数值是进程峰值，无法单独归因于解释器，也不构成任意程序的内存上界。

~~~sh
# 在离线包根目录运行 sh verify.sh 后
cd research/ontog-kind
old=../baseline/target/release/ontog-kind
new=target/release/ontog-kind
python3 tests/transition_diff.py "$old" "$new"
python3 tests/transition_bench.py "$old" "$new"
python3 tests/stream_memory.py "$old"
python3 tests/stream_memory.py "$new"
~~~

下一步可以把“动作需要什么资源、能产生哪些事件、事件发生后留下什么资源”也写成普通关系，并独立核对这套声明与实际读写的一致性。修改一张表不能使程序自行取得新端口。
