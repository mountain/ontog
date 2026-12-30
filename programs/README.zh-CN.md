# 用关系写程序

[English](README.md) · [项目首页](../README.zh-CN.md) · [整数运算](arithmetic/README.zh-CN.md) · [纸带机](turing/README.zh-CN.md)

“浙江”能选出一张列举城市的词表。“求本位后继”同样能选出一张列举数码后继的词表。每条答案还指明下一步要求的关系，于是一次查询就能接着另一次查询。

| 从哪里读起 | 可以试什么 |
|---|---|
| [只用四张表求后继](../examples/next/) | 看清关系名怎样选中下一张表 |
| [整数运算](arithmetic/README.zh-CN.md) | 从进位、借位到加法与乘法 |
| [纸带机](turing/README.zh-CN.md) | 用同一个解释器移动读头、读写数字、向左扩展纸带 |

## 运行

在仓库根目录执行。两个输出目录需要尚不存在。改过源词表后，可换一个新的目标目录重新编译。

~~~sh
cargo build --release
target/release/compile_rules programs/arithmetic target/arithmetic
target/release/compile_rules programs/turing target/turing

target/release/ontog-service run target/arithmetic 求和 '123,456#'
target/release/ontog-service run target/arithmetic 求积 '123,456#'
target/release/ontog-service run target/turing 寻找个位 '/199#'
~~~

三次调用分别得到 `["ok","结果","579","107"]`、`["ok","结果","56088","299"]` 和 `["ok","结果","/200#","47"]`。末项是本次执行的队列步数。

## 读一条转移

先跟踪四个字符。这个入口按个位、十位、百位的顺序读写，所以 199 写成 `991#`，200 写成 `002`。

~~~sh
target/release/ontog-service trace examples/next 求本位后继 '991#'
~~~

| 现在求什么 | 从队首取出 | 下一步求什么 | 追加到队尾 | 剩下的队列 |
|---|---|---|---|---|
| 求本位后继 | 9 | 求本位后继 | 0 | `91#0` |
| 求本位后继 | 9 | 求本位后继 | 0 | `1#00` |
| 求本位后继 | 1 | 保留高位 | 2 | `#002` |
| 保留高位 | # | 结果 | 空串 | `002` |

每步只取一个字符，最多追加两个字符。`结果` 表示停机，队列中留下的就是答案。需要查看某一步的来由时，可直接反查双行模板。

~~~sh
target/release/ontog-service reverse examples/next dispatch zh '求本位后继｜1'
~~~

[关系名](../examples/next/relation.txt)的第二列给出 `successor-of-digit`。[选表模板](../examples/next/dispatch.txt) `{relation:r}｜{{r}-rule:t}` 随之找到 [successor-of-digit-rule.txt](../examples/next/successor-of-digit-rule.txt)，其中 `1` 对应 `保留高位｜2`。

## 编写和验证

算术和纸带机把重复的局部规则合并到源模板中。`compile_rules` 按以下约定把它们展开为和四表例子相同的结构。

- `relation.txt` 列举所有关系名和英文键。终点 `结果` 留给解释器。
- `*-patterns.txt` 存放有槽位的双行模板。上行是 `当前关系｜读入字符`，下行是 `下一关系｜追加字串`。两行同一个槽分别取同一词项的上、下两列。
- `*-facts.txt` 存放具体转移，例如读到进位边界时怎样处理。
- 其余词表给出槽位的候选词项。每个已定义的“关系、读入字符”组合须有唯一答案。

编译器只列举单条规则中的有限槽位组合，并用普通反查逐项核对。执行时只沿输入决定的一条路径前进。缺少必要转移会报错。步数预算耗尽则返回 `未完成`、当前所求、余下队列和已用步数，可以接着算。详见[纸带机的续跑示例](turing/README.zh-CN.md#分段执行)。

在根目录运行 `cargo test --test programs`，可从两份源词表重新编译，核对带符号整数运算、纸带内容、读头位置和分段执行。
