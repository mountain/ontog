# OntoG

[English](README.md) · [v0.0.2 程序目录](catalog/README.zh-CN.md) · [六篇双语样稿](docs/samples.zh-CN.md) · [从零写模板](docs/templates.zh-CN.md) · [示例](demo/README.zh-CN.md) · [几何题库](geometry/README.zh-CN.md) · [用关系写程序](programs/README.zh-CN.md) · [服务接口](docs/service.zh-CN.md) · [MSE-12 × 5 数学实验](research/mse12/README.zh-CN.md)

**OntoG 是一个用 Rust 编写的模板引擎。** 用词表和模板写清事物之间的关系，就能按需生成双语文本，也能从完整文本反查每一处取值。

本仓库维护引擎、工具和教学示例。正式标准库由 [ontog-stdlib](https://github.com/mountain/ontog-stdlib) 仓库独立维护。[`demo/`](demo/README.zh-CN.md) 只收录足以讲清用法的词表，运行示例无需安装标准库。

苏州和宿州都写作 Suzhou。如果一份简历只留下英文地名 `Suzhou, Anhui`，怎样确定它指的是哪一座城？

[地名模板](demo/place/place.txt)只有两行。

~~~text
{province:p}{{p}-city:c}
{{p}-city:c}, {province:p}
~~~

选择“安徽”会得到英文值 Anhui，接着打开 [anhui-city.txt](demo/place/anhui-city.txt)。选择“江苏”则打开 [jiangsu-city.txt](demo/place/jiangsu-city.txt)。沿着同一组关系往回找，`Suzhou, Anhui` 只能解出“安徽宿州”。

这就是 OntoG 的本体化思路。**概念有自己的词表，关系决定能选什么，模板接近读者最后看到的文字。** 同一个人、一处地名或一个温度在文中出现多次，也只选一次。遇到不合常理的输出，可以沿着实际用到的词项逐一查回去。

## 先运行一篇简报

需要 Rust 和 Cargo。本项目在 Linux 上使用 Rust 1.89 验证，首次构建需下载依赖。以下命令在仓库根目录运行。

~~~sh
git clone https://github.com/mountain/ontog.git
cd ontog
cargo build --release --locked --workspace
target/release/ontog-service render demo weather-short 42
~~~

> **【模拟】绍兴今天北风增强　夜间气温将降至5℃以下**
>
> 今天（3月2日），浙江省绍兴受冷空气影响，北风加大，白天升温乏力，预计最高气温10℃，夜间最低气温3℃。

程序同时输出英文。`42` 是随机种子，省略后重新抽样。换成 `weather` 可读同一篇稿件的全文。把 `render` 换成 `explain`，就能看到每个选择对应的源文件、行号和双语词项。

~~~sh
target/release/ontog-service explain demo weather 42
target/release/ontog-service reverse demo place en 'Suzhou, Anhui'
target/release/ontog-service related demo city en Suzhou province
~~~

## 简历与天气示例

早期示例命令中的目录参数 `stdlib` 已改为 `demo`。如果沿用旧脚本，只需替换示例目录，模板写法不变。

| 想读的内容 | 模板入口 | 可以看见的关系 |
|---|---|---|
| [简历摘要](demo/resume/resume-short.article)和[完整简历](demo/resume/resume.article) | `resume-short`、`resume` | 学校决定专业范围，专业约束职位、项目和技能，转职年贯穿两份工作 |
| [城市短讯](demo/weather/weather-short.article)和[七段城市稿](demo/weather/weather.article) | `weather-short`、`weather` | 一次天气过程决定标题、观测对比、风力、气温、后续趋势和生活提示 |
| [全国天气要闻](demo/national/weather-national.txt) | `weather-national` | 冬季分述降雪与降温，夏季分述强降雨与高温。影响区域和关键数值在各节复用 |

天气示例参考[中国天气网资讯](https://news.weather.com.cn/)的报道结构。[写作说明](docs/weather.zh-CN.md)对照了城市稿和全国稿。**天气、履历与机构均为示例设定，天气稿不提供实时预报。**

~~~sh
target/release/ontog-service render demo resume 42
target/release/ontog-service render demo weather-national 5
~~~

普通 `.txt` 每对是一个候选，`.article` 每对是一段。写长文时各段共用同一组槽。可以先读[制图师简历](docs/samples.zh-CN.md)，再打开[地图学的项目词表](demo/resume/shiguang-college-cartography-project.txt)，加一对中英文项目经历。再次运行时，新项目就进入了候选范围。

## 同一组关系也能出几何题

圆内两条弦 AB、CD 相交于点 P。已知 PA = 4 cm，PB = 9 cm，PC = 3 cm。求 PD 的长。

| 学生题图 | 第一步，连接 AC 与 BD | 解答图 |
|---|---|---|
| ![标出三个已知长度和未知的 PD](docs/images/chords-student.svg) | ![增加辅助线和对应角](docs/images/chords-step1.svg) | ![标出相似三角形和 PD 的长度](docs/images/chords-answer.svg) |

[题面](geometry/templates/chords/q.txt)、[约束](geometry/templates/chords/law.txt)、[辅助线](geometry/templates/chords/figure/30-1.txt)和[解答](geometry/templates/chords/steps.txt)都用双行模板表达。两列既可以是中英文，也可以是一句作图说明和一段 SVG。

~~~sh
target/release/ontog-geo --out target/lesson bank
~~~

打开 `target/lesson/index.html`，即可离线使用四种题型、32 道示例，切换中英文、读图、逐步查看辅助线和解答。发给学生时只取 `student/`。完整题册包含答案。[怎样增加题型](geometry/README.zh-CN.md#增加题型)

## 关系也能决定下一步

[四张词表](examples/next/)足以从数码构造后继。“求本位后继”读到 9，写出 0，仍需求后继。读到 1，写出 2，此后只需保留高位。选择下一张表用的是同一个 `{{r}-rule:t}`。

~~~sh
target/release/ontog-service trace examples/next 求本位后继 '991#'
target/release/compile_rules programs/arithmetic target/arithmetic
target/release/compile_rules programs/turing target/turing
target/release/ontog-service run target/arithmetic 求和 '123,456#'
target/release/ontog-service run target/arithmetic 求积 '123,456#'
target/release/ontog-service run target/turing 寻找个位 '/199#'
~~~

加法得到 579，乘法得到 56088，纸带停在 `/200#`。编译器需要新的输出目录。算术和纸带共用一个逐字符执行器，具体步骤由[程序词表](programs/README.zh-CN.md)给出。纸带示例实现的是一台求十进制后继的图灵机。

## 用作服务或 Rust 库

~~~sh
target/release/ontog-service serve demo 127.0.0.1:8731 var
~~~

只读服务启动时加载目录，一次请求收发一组 UTF-8 字串。支持 VarInt + Bytes、Netstring 和 RESP2 子集。默认供可信本地客户端使用。详见[协议和预算](docs/service.zh-CN.md)、[Rust 调用](docs/templates.zh-CN.md#从-rust-调用)。

- [wd1](docs/wd1.zh-CN.md) 实现工作草案中的名字空间与库引用。用 `ontog-wd1` 运行挂载的项目。名字空间和完整文件名共同确定一个定义，子目录只整理文件。
- [core](core/src/) 实现编译、绑定、按需生成、精确反查、索引和队列执行。
- [src](src/) 提供本地命令、TCP 服务、快照和规则展开工具。
- [geometry](geometry/README.zh-CN.md) 在同一个内核上解释几何关系和图层，通用数学操作由 Rust 提供。

## 复验与参与

~~~sh
cargo test --workspace --release --locked
python3 tools/check_server.py
python3 tools/examples.py --check
python3 tools/check_docs.py
~~~

检查脚本只用 Python 自带的模块。运行时只需 Rust 构建出的程序和相应词表。欢迎从一个词项、一种句式或一条反例开始，详见[贡献指南](CONTRIBUTING.zh-CN.md)。

[MIT License](LICENSE) · 保留原 OntoG 项目的版权声明。
