# OntoG 本地只读服务

[English](service.md) · [项目首页](../README.zh-CN.md) · [模板指南](templates.zh-CN.md) · [示例导读](../demo/README.zh-CN.md)

## 启动

在项目根目录构建。这里用随附的 `demo/` 启动。传入的目录决定可用词表、关系和模板。服务先完成加载与编译，再开始监听。目录发生变化后，重启才会使用新内容。

~~~sh
cargo build --release --locked --bin ontog-service
target/release/ontog-service serve demo
~~~

首行会打印实际监听地址。缺省绑定 `127.0.0.1:0`，由操作系统选择端口，使用 VarInt + Bytes。另可显式指定端口和协议。下列命令任选一条运行。

~~~sh
target/release/ontog-service serve demo 127.0.0.1:8731 var
target/release/ontog-service serve demo 127.0.0.1:8731 net
target/release/ontog-service serve demo 127.0.0.1:8731 resp
~~~

本版供可信的本地进程使用。各连接共享同一个只读引擎，采样状态彼此独立。每个连接一个线程，最多同时接受 64 个连接，超出的连接关闭。一次读写等待上限 120 秒。未实现 TLS、鉴权、在线更新和资源隔离。

## 索引策略与可选的快照启动

~~~sh
cargo build --release --locked --bin build_case --bin ontog-service
target/release/build_case demo data.ogi
target/release/ontog-service serve-snapshot data.ogi 127.0.0.1:8731 var
~~~

`serve` 递归加载目录，使用临时快照。`serve-snapshot` 直接打开本机已编译的 `ONTOG03` 快照。`build_case` 的输出为编译耗时的微秒数。快照应来自受信任的编译器并保持只读，不能就地改写正在映射的文件。若词库发生变动，重新构建并重启。目录和快照模式使用相同的协议和查询语义。快照保留每张物理表的两份散列索引，热度和联合索引存活于当前 `Engine`。

设 M 为某个父表及子表后缀对应的不同物理子表数，N 为这些表的物理行数之和。相同父行反复指向同一子表时，该表只计一次。一个给定的父族与后缀在不同模板间共用。环境变量 `ONTOG_INDEX` 控制同一个引擎的策略。

| 取值 | 行为 |
|---|---|
| `auto`，缺省 | M ≤ 4 或 N 超过 u32 范围时保持 mapped。其余若 M ≥ 512 且 ⌊N/M⌋ 不超过 256，启动时双语预建。其他按近期需求计数 |
| `mapped` | 使用现有物理表散列索引，无附加联合索引 |
| `eager` | 启动时为每个族建双语联合索引，单个族须能用 32 位行号表示 |

按需建索引的阈值为 `ceil(N / (4 × (M − 2)))`，限制在 8 到 4096 之间。中英文独立，按引擎单调时钟每 30 秒进入下一时段。在有新请求时，把旧分数按跨过的时段次数减半并向下取整，再加一。一次 `reverse` 中同一族同一语言只记一次。`related` 按它实际探测的方向记录。`draw` 和查看统计不计数。

N ≤ 1024 时，达到阈值的调用直接构建。更大的族交给本引擎的一条工作线程，最多排队 16 项。排队已满则保留原查询方式并在后续访问重试。各语言建成后分别发布，一次引擎生命周期内只发布一份，不自动回收或跨重启持久化。

Rust 的 `Engine::open` 和 `Engine::from_dir` 使用自动模式。显式策略使用 `Engine::open_with_policy` 或 `Engine::from_dir_with_policy`，传入 `IndexPolicy::Auto`、`IndexPolicy::Mapped` 或 `IndexPolicy::Eager`。`Engine::index_stats()` 对应下表中的 `index-stats` 命令。

## 命令

每个请求帧和响应帧都是一串按顺序排列的 UTF-8 字串，包括种子、计数和概率。每个请求至多六个字段，含命令名。下表用空格分开字段，包含空格的文本仍为单个字段。线上不需要命令行的引号。

| 请求 | 响应 |
|---|---|
| `ping` | `ok pong` |
| `index-stats` | ok，随后每个表族每种语言追加 11 个字串，字段顺序见下文 |
| `stats` | `ok tables 表数 rows 双语行对数 templates 模板表数 relations 关系数` |
| `draw 表名 [十进制种子]` | `ok 中文 英文` |
| `reverse 表名 语言 文本 [英文]` | `ok 推导数 概率质量 中文 英文`，随后为每个外层绑定追加三个字串 `槽位 中文 英文` |
| `related 来源表 语言 文本 [英文] 目标表` | `ok 结果数`，随后为每个结果追加两个字串 `中文 英文`。也可把命令名写成 `neighbors` |

每组统计字段依次为父表或父后缀、子后缀、语言、状态、子表数、行数、阈值、发布前计数、已发布索引数组字节数、建造耗时纳秒数、建造尝试次数。状态为 mapped、adaptive、building 或 compact。阈值为零表示没有按需计数。发布前计数只统计按需族的访问，不随热度衰减。运行中的 TCP 服务会保留前面请求积累的热度和索引。统计中不直接显示热度分数。命令行每次都新建引擎，只显示启动状态。

语言填 `zh` 或 `en` 时只给一个文本，填 `both` 时依次给中文和英文。模板反查需要完整文本。`related` 用于从某个词条查到对应的其他词条，可以交换来源和目标。

`draw` 显式传入种子时，用独立的 PyRandom 从该种子开始抽样，不推进连接的默认随机序列。省略时，用连接建立时初始化的随机数发生器继续抽样。

`reverse` 的概率质量为所有匹配推导的概率之和，以精确分数或整数表示。多解时返回首条推导的双语结果和绑定。无解时只返回 `ok 0 0`。未找到关联项返回 `ok 0`。参数错误、未知词表等返回 `err 错误说明`，可继续发送下一条命令。

## 本地命令行

把目录放在命令名之后即可单次执行。`render` 和 `explain` 在本地将全角竖线分成段落，后者还会显示两列原文、所选文件和首行行号。这两个阅读视图不作为网络命令。`draw` 及其他命令输出 JSON 字串数组，TCP 使用选定的分帧协议。

~~~sh
target/release/ontog-service stats demo
target/release/ontog-service render demo weather 42
target/release/ontog-service explain demo resume 42
target/release/ontog-service draw demo place 42
target/release/ontog-service reverse demo place en 'Suzhou, Anhui'
target/release/ontog-service related demo city zh 杭州 province
target/release/ontog-service related demo sky zh 北风增强 high
~~~

## 分帧和互通测试

| 选项 | 编码 |
|---|---|
| `var` | 先写字段数量，再依次写各字段的字节长度和原始字节。数量与长度用最短无符号 LEB128 编码 |
| `net` | 每字段一个 Netstring，拼接后再包装为一个外层 Netstring |
| `resp` | RESP2 数组，元素都是非 null 的 bulk string |

一个端口使用一种协议。支持连续发送多个独立帧，服务端按同一连接内的请求顺序依次回复。输入每帧最多 1 MiB。输出上限 65,536 个字段，按每字段及帧头各预留 16 字节计算，总计不超过 32 MiB。无法继续解码的帧将导致连接关闭。

执行 `python3 tools/check_server.py` 可在临时目录上独立验证三种协议。脚本内的 `pack` 与 `unpack` 只依赖 Python 自带模块。若已用 `var` 启动了 `demo/` 服务，可在项目根目录用下列片段访问它，端口替换为启动时打印的端口。

~~~python
import socket
from tools.check_server import pack, unpack

with socket.create_connection(("127.0.0.1", 8731)) as s, s.makefile("rb") as f:
    requests = [["ping"], ["related", "city", "zh", "杭州", "province"]]
    s.sendall(b"".join(pack("var", req) for req in requests))
    for req in requests:
        print(unpack("var", f))
~~~

应当依次收到 `['ok', 'pong']` 和 `['ok', '1', '浙江', 'Zhejiang']`。

## 启动校验

用 `target/release/ontog-service stats demo` 可在监听前单独检查数据目录。动态选表按父行英文值查找。例如 `Zhejiang` 对应 `zhejiang-city.txt`。这一步若找不到新名，旧中文文件名仍可用。继续级联时，文件名必须包含全部祖先的英文键，例如 `jiangsu-suzhou-district.txt`。新旧两份同时存在、不同父词条占用同一个派生名、或缺失被引用的子表，均会让加载失败。英文名由模板内选择器自动解析。若直接用命令查询子表，填入完整表名，不带扩展名。

加载器识别 `.txt`、`.ontog`、`.article` 三种文件，忽略符号链接。文件名去掉扩展名就是表名。同一数据集内，即使分属不同子目录，表名重复也会报错。若过去依靠目录名补全表名前缀，请将前缀写进文件名，用源文件重新构建已保存的快照，再重启服务。旧快照保留编译时的表名。

## 级联示例

以 `target/release/ontog-service serve examples/address` 启动独立样例。请求字段如下。

~~~text
draw address 42
reverse address zh 江苏苏州姑苏区
reverse district-only zh 埇桥区
related city en Suzhou district
related district zh 姑苏区 city
~~~

`related` 只查相邻两级。同一个输入值出现在不同分支时，返回各个分支去重后的并集。若需核对整个路径，使用 `reverse` 查询模板。省市未显示的 `district-only` 模板也能返回隐藏绑定及其概率。

## 关系反馈

单个程序在 `dispatch.txt` 放一对模板，两行均为 `{relation:r}｜{{r}-rule:t}`。此版本用这个确切形状选择执行入口，槽名 r 和 t 也是约定的一部分。其他模板继续使用普通抽样和反查。`relation.txt` 为双列词表，每个第一列名唯一，第二列沿用英文键派生。程序文件由编译器按英文键命名。下一关系用第一列原文引用。“结果”为保留终点，不登记进词表。双列词表中的 `｜` 是全角竖线，模板解析器把它当普通文字，反馈执行器以它分隔字段。

| 请求 | 返回的字串序列 |
|---|---|
| `program-stats` | `ok relations 数量 transitions 数量 table_bytes 字节数` |
| `run 关系 队列 [预算]` | `ok 结果 终局队列 本次步数` 或 `ok 未完成 下一关系 当前队列 本次步数` |
| `trace 关系 队列 [预算]` | 同上，后接每一步的三个字串，依次为原关系、读到的字符、`下一关系｜写回串` |

每一步从队首读一个 Unicode 标量，按照原动态选表指向的词表，追加零至两个标量。未定义转移或需要继续时队列已空会报错。输入队列不解释为模板。预算数值也按字串传递。run 默认 100 万、上限 1000 万步，trace 默认 2048、上限 8192 步，命令行与网络下限都是 1。trace 还限制日志字段内容总长 16 MiB。网络帧另受原协议限制，未完成队列与下一关系的 UTF-8 总字节数加上预留的 256 字节超过 1 MiB 时网络端报错，较大的计算可使用本地 Rust API。

以[数码后继示例](../examples/next/)为例，先运行 `target/release/ontog-service serve examples/next`。请求 `run 求本位后继 991# 2` 后得到 `ok 未完成 求本位后继 1#00 2`。再请求 `run 求本位后继 1#00 2`，得到 `ok 结果 002 2`。两次共四步。续跑只需同版本的词表、关系和队列，服务器不保存会话计算。结果可能包含空串，请按字段长度处理。

`Engine::program()?.run(entry,word,budget)` 用预先解析的子表执行。`Program::interpret` 每步调用普通反查。`Engine::memoized_feedback()?` 建立调用方持有的按需缓存，首次遇到一对关系与字符才做一次普通反查。后两项用于对照实验。缓存和通用反查可共用已有索引。`Program::verify` 逐条比较编译结果与普通反查。`program-stats` 中的字节数只计转移向量容量和各行描述，未计词表、名称、哈希表、分配器及运行队列。`stats` 中的 `relations` 统计显式关系与动态选表族的总数。
