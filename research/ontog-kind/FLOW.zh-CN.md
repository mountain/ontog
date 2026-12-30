# 程序怎样相连，读写何时发生

[English](FLOW.md) · [上一轮模块研究](README.zh-CN.md) · [Rust 实现](src/flow/) · [验证用例](tests/flow.rs) · [用关系表达执行策略](TRANSITIONS.zh-CN.md)

本页记录 `8225542` 的原始实现。当前版本的执行策略与实测数据见上方的后续研究。

本轮在 v0.0.2 研究原型 `1f66f90` 上继续实验。原有 WD1 及服务不变。Rust 提供读写，echo 的全部行为由下面两张关系给出。

~~~text
flow.schemeta {

    {relation:entry}｜{reading:mode}

    echo.relation
    chunks
}

echo.relation {

    {port:from}｜{port:to}

    [_get:stdin]
    [_put:stdout]
}
~~~

## 复跑

在本目录用 Rust 1.89 或更新版本构建。另行运行完整检查需要 POSIX 环境和 Python 3.10 或更新版本。

~~~sh
cargo build --locked --release
bin=target/release/ontog-kind
printf '你好，OntoG\n' | "$bin" flow examples echo.ontog
printf '3\n6\n5\n8\n' | "$bin" flow examples lines.ontog
printf 'hangzhou\nnanjing\n' | "$bin" flow examples broadcast.ontog 42
"$bin" flow examples diagram.ontog 42 > target/triangle.svg
"$bin" examples page.ontog squared.relation 42 question,figure target/q leg=5
"$bin" examples page.ontog squared.relation 42 area,zh,en target/a leg=5
sh check.sh
~~~

## 一条记录连接两个端口

只有在 `flow.schemeta` 指定的连接关系中，`{实例名:端口名}` 才有端口含义。花括号引用文本，方括号引用字节。默认实例名就是同目录模块的名字。可选的 instances 列指定一张实例命名表，允许同一个程序在一条连接链上拥有多个独立的绑定环境。

[几何组合](examples/squared.ontog) 中最关键的一条记录是

~~~text
{geometry:hypotenuse}
{area:side}
~~~

上行取斜边，下行把它交给正方形的边长槽。给定 AC 为 5，先从词表选中另一条直角边 12。只请求题面和图形时不求斜边。请求面积时才求得 13，再得到 169。这个组合本身仍可以用 `{(squared.ontog):q}` 和 `[(squared.ontog):q]` 调用，也可以交给[逐行执行的程序](examples/lines.ontog)。输入四个已有样本的直角边 3、6、5、8，得到 25、100、169、289。

[天气简报](examples/broadcast.ontog) 把城市名交给天气程序。中文列传给[简报包装程序](examples/notice.ontog)，英文列直接输出。两种语言共享同一份观测。输入文字始终按数据绑定，即使内容看起来像源码，也不会再次执行。

## 四种读法

| mode | 行为 |
| --- | --- |
| program | 用 input 和 output 命名接口。由所求输出向前寻找所需的程序，无权读写 |
| chunks | 每次读取至多 16 KiB，逐字节传递，适合 echo |
| lines | 每轮读一行 UTF-8，去掉 LF 或 CRLF，每个输出值追加一个 LF |
| once | 无须输入，执行一次，原样写出结果，适合 SVG |

宿主显式调用 `Library::run_io`，并提供一个读端和一个写端。命令行把它们接到标准输入和标准输出。普通求值接口没有这两个句柄，也不能通过嵌套调用获得它们。端口不能访问任意文件或执行系统命令。

同一轮内所有 `_get` 引用共享当前记录。每条 `_put` 记录都按出现顺序写出并刷新。两条完全相同的写入仍然执行两次。读到 EOF 结束。文本模式的空行是一条有效记录，最后一行可以没有换行，含分隔符的最大长度为 1 MiB。字节模式的块边界由读取决定，没有业务上的分段含义。

先求出本轮所有待写值，再进行写入。约束冲突不会留下本轮的部分答案。已经消耗的输入、先前成功的输出和底层写入故障留下的前缀无法撤回。失败后停止，不重新抽样、不自动重放。跨进程的恰好一次交付仍需要外部协议。

## 边界与验证

加载时检查引用、类型、重名、环和输入的唯一来源。执行时仅访问所需程序。一个程序被调用时，会求出接到它的所有输入。每轮释放调用绑定和缓存，保留模块及连续前进的随机数状态。程序的读取顺序和历史输出不会保存在内存里。普通 WD1 叶程序仍收文本参数。字节可在组合接口与原生端口之间原样传递，见[两次独立转发](examples/relay.ontog)。当前不支持通用递归、并发调度、反向执行和跨记录事务。单条连接链和模块递归加载分别有 64 层保护。

新增 9 项 Rust 测试。上一轮天气和几何各 10,000 个种子的对照仍通过。另用 10,000 条连续天气记录核对同一条随机数流。独立的[管道测试](tests/echo_cli.py)覆盖空输入、空字节、拆开的 UTF-8、CRLF、全部字节值及不关闭输入的 16 MiB 交互。

在 Linux 下执行 `python3 tests/stream_memory.py` 可复核[内存记录](reports/stream-memory.tsv)。每个程序各启动一次，每次发送 4 KiB 并逐字节核对回写。流过 1、16、64 MiB 时，echo 进程的 VmHWM 均为 2,576 KiB，经过两次纯程序转发时均为 2,700 KiB。这是本次实测，其他程序的峰值还取决于单条记录及其待写结果。
