# 让 ontog 成为一种 kind

[后续实验 · 程序组合与原生读写](FLOW.zh-CN.md) · [用关系表达执行策略](TRANSITIONS.zh-CN.md) · [动作契约与执行前校验](CONTRACTS.zh-CN.md)

[English](README.md) · [解释规则](examples/prelude.ontog) · [调用页](examples/page.ontog) · [可执行用例](tests/program.rs)

这是基于 OntoG `207f076` 的 v0.0.2 研究原型。原有服务、WD1 加载器和规范均未修改。

**一次调用绑定一个实例。每次读取只要求其中一个表征。** 以直角三角形为例，两条直角边已经足够出题和绘图。直到请求解答，才需要斜边。不同语言的解答可以共享这个值。

## 如何复跑

在本目录运行，使用 Rust 1.89 或更新版本。生成双语预览另需 Python 3.10 或更新版本。

~~~sh
./check.sh
cargo run --locked --release -- examples page.ontog bulletin.relation 42 headline,zh,en target/w city=hangzhou
cargo run --locked --release -- examples page.ontog station.relation 42 zh,en target/t minimum=17 maximum=31
cargo run --locked --release -- examples page.ontog exercise.relation 42 zh,svg target/g leg=5
cargo run --locked --release -- examples page.ontog exercise.relation 42 solution-en,svg,zh target/g leg=5
~~~

打开 `target/preview.html`，可以切换样本、展开答案、查阅源码和求值记录。页面中的结果由 Rust 预先生成。程序逐项核对几次独立运行中重复请求的输出字节。原始示例输出位于 `target/out`。每次命令启动一个新会话，记录中的二元组依次是从零开始的位置和当次候选数。

## 一个模块怎样成为关系

加载器把可见定义整理为一张虚拟 WD1 关系。以几何模块中的一条记录为例。

~~~text
{name:member}｜{name:origin}｜{kind:kind}

figure.article
geometry.ontog
article
~~~

在 `parts.schemeta` 里，`ontog` 的读法是 `facts`。程序可通过 `Module::members()` 查询成员及其来源，通过 `Module::facts()` 读取事实。读取成员表不触发入口抽样。词表库可以没有入口。调用页本身也是一份纯数据模块。

`evaluation.schemeta` 按 kind 查出五张关系。Rust 只认这张起始表及各列的约定，具体表名可以更换。

| 关系 | 作用 |
| --- | --- |
| entry | 给出抽样根和可供求解的规则 |
| inputs | 把外部输入名映射到具名槽，指定匹配已有列或绑定新值 |
| outputs | 将调用方所求的列映射到源关系、源列和表征 |
| representations | 规定文本或字节、媒体类型、段落或行的连接方式 |
| providers | 指明哪种缺失的绑定应交给入口的哪一列求解 |

例如，`providers.schemeta` 的一条记录是 `n` 和 `rules`。请求 `{n:c}` 时若选中行已有 c，直接读取。若缺失，就找入口的 rules 列。天气程序的该列是 `change.law`，几何程序的是 `pythagoras.law`。两者都由 WD1 读作约束，调用原有正整数传播器。由关系指定路由不会自动产生新的算法。

## 外部数据有两种进入方式

[天气样例](examples/weather.ontog) 先均匀抽城市，再在该城市内均匀抽记录位置。传入 `city=hangzhou` 时，`match` 先按列限制记录，再按原规则读取。杭州的两条相同阵雨记录仍有两次机会。未限定城市时，杭州阵雨的概率为 1/2 × 2/3 = 1/3。限定杭州后为 2/3。这是对剩余表重新执行原有读法。

[外部输入样例](examples/station.ontog) 则用 `bind` 把给定温度直接绑定到新槽。两种入口引用[同一份简报](examples/bulletin.ontog)。温差来自 `最低温 + 温差 = 最高温`，无需为每对温度预编模板。只取标题不会触发求解。这里沿用 C7 正整数域，要求低温和温差均为正。零度、负温及等温须留待有符号数域处理。天气数据均为模拟值。

## 作用域与边界

- 只有显式的模块加载入口识别合并源码。定义以 `instance.kind {` 开始，以和定义行对齐、独占一行的右花括号结束。块内去除非注释正文的公共缩进。保留 WD1 的首行、字段换行和记录空行。缩进更深的独立右花括号是数据。要在同一缩进处保留它，可以写 `\}`，连续反斜杠只去掉一条。WD1 的行首井号规则仍然适用。
- 顶层 `{a.ontog}` 纳入同目录模块的可见定义，不执行其入口。同一来源经多条路径到达时只纳入一次。拒绝不同来源重名、循环引用、非法逻辑名、符号链接、路径穿越和块内的部署清单。引用深度上限为 128。本轮未定义合并源码与原始字节库锁之间的对应关系。
- 调用页中，`{(geometry.ontog):q}` 取文本，`[(geometry.ontog):q]` 取字节。输出名取自所在列。单独的 `[asset]` 只读取宿主登记的字节数据。普通数学及 SVG 字段不扫描调用表达式。
- 会话是调用者指定的一个模板单元。以模块名和角色共享调用。每列只有一个调用时，匿名槽按同一序号配对。同一角色不得更换输入。不同调用按首次请求次序消耗随机数。本轮验证的是同一调用各表征之间的次序无关性。
- 模块首次加载时会整理定义、检查表头和接口、建立临时 WD1 部署。输入匹配会扫描入口表并收集存活行。未枚举组合。首次缺少某类绑定时，求解该类对应的整组约束。未请求的模板不展开。请求失败后会话终止，不重抽。能得到题面并不保证其他表征都有解。
- 目前支持单行入口结果、调用页每格一个完整调用、输出模板的普通具名槽。SVG 是 UTF-8 编码的图形字节。图中坐标随选中记录提供，斜边由约束求出。尚未实现任意嵌入式调用、递归调用、程序反演、栅格编码或任意目标语言的自动转义。

验证数据见[实验记录](reports/results.md)。实验还包括缺失图形绑定、无整斜边、重复行、不同角色、纯数据模块、环和重名等对照。
