# 几何题库

[English](README.md) · [项目首页](../README.zh-CN.md) · [在模板里画图](PROJECTIONS.zh-CN.md)

一道题有多种读法。学生能读中英文题面，也能从图中读出长度。老师可以沿着解题步骤逐层显示辅助线。作者则可以直接打开图层和约束，检查某个数怎样进入了句子、算式和图形。

题册默认显示英文。选择 **中文** 阅读中文版，选择 **Bilingual** 或 **中英对照** 同时查看两种语言。

## 生成一本题册

在仓库根目录运行以下命令。

~~~sh
cargo build --release --locked -p ontog-geo
target/release/ontog-geo list
target/release/ontog-geo --out target/lesson bank
~~~

用浏览器打开 `target/lesson/index.html`。选「相交弦」，勾选「仅从图中读取数据」。试着从图上的 4、9、3 算出 PD 的长度，再逐步看解答。点击「换一幅图」，交角变了，长度关系依然成立。点击「查看模板」能读到这次生成所用的原文。

| 题型 | 命令中的名称 | 已知量 | 所求 |
|---|---|---|---|
| [斜边上的高](templates/altitude) | `altitude` | AD、DB | CD |
| [切线与割线](templates/tangent) | `tangent` | PA、PB | PT |
| [相交弦](templates/chords) | `chords` | PA、PB、PC | PD |
| [长方形的对角线](templates/rectangle) | `rectangle` | AB、BC | AC |

每类附 8 组示例。`bank` 按 [samples.txt](templates/chords/samples.txt) 中的输入出题，`one` 可另给数据，`sample` 按种子抽样，`zh`、`en`、`both` 可用精确的完整题面找回对应题型和数值。以下命令依次给出 91 cm、一道随机题和 12 cm。

~~~sh
target/release/ontog-geo --out target/rect one rectangle 84 35
target/release/ontog-geo --out target/random sample 42
target/release/ontog-geo --out target/back zh '圆内两条弦 AB、CD 相交于点 P。已知 PA = 4 cm，PB = 9 cm，PC = 3 cm。求 PD 的长。'
~~~

### 分享题目

**仅给学生发题时，单独取 `student/` 目录。** 里面只有题图和 `questions.jsonl`，所求长度用问号表示。`step1/`、`step2/` 存放中间步骤，`answer/` 存放终图和双语解答 `solutions.jsonl`。`bank.json` 和可离线打开的 `index.html` 都包含答案和源模板。

缺省输出目录是当前工作目录下的 `target/lesson`。同名文件会被覆盖，其他文件会保留。不同题册请选不同目录，避免混入上次生成的图片。

## 一个量怎样贯穿全题

相交弦例子里，`{n:a}`、`{n:b}` 和 `{n:c}` 是已知长度，`{n:x}` 是所求。先读 [题面](templates/chords/q.txt)，再读 [约束](templates/chords/law.txt) 中的两条关系。

~~~text
{n:a} 与 {n:b} 的积为 {n:m}。
{n:a} × {n:b} = {n:m}

{n:c} 与 {n:x} 的积为 {n:m}。
{n:c} × {n:x} = {n:m}
~~~

两行共用一次绑定。OntoG 在 [乘积词表](dictionary/product.txt) 里联合反查这两行，找到三个有顺序的量。第一条由 4 和 9 得到积 36，第二条由 3 和 36 反求 12。整数无法整除时，这组输入不出题。

[构造](templates/chords/construction.txt) 借用同一组长度定位各点，再检验它们是否共圆。第一步要连接 AC，因此 [第一个辅助图层](templates/chords/figure/30-1.txt) 里有这样一对模板。

~~~text
连接 {p:A} 与 {p:C} 作辅助线。
<path d="M{p:A} L{p:C}" stroke="#1b3548" stroke-width="2.2" stroke-dasharray="7 6"/>
~~~

左栏读作点名，右栏取画布坐标。`30-1.txt` 中 30 决定图层的先后，1 表示从解题第一步开始显示。将它改名为 `30-2.txt`，整个图层便推迟一步。要只改一条线，可把它移入新文件并相应调整 [解答文字](templates/chords/steps.txt)。详见 [SVG 槽位与图层](PROJECTIONS.zh-CN.md)。

## 增加题型

先复制一个题型作为起点。下面的自定义题库只有一类题，名为 `diagonal`。

~~~sh
mkdir -p target/my-templates
cp -R geometry/templates/rectangle target/my-templates/diagonal
target/release/ontog-geo --templates target/my-templates --out target/test-book one diagonal 12 5
~~~

可以先改标题或表述，再修改长度关系和构造。每份 UTF-8 文件按双行配对，词项之间空一行。`--templates` 读取指定目录下的直接子目录，题型名称来自目录名，可用字母、数字、汉字、连字符和下划线。每个题型应有可区分的题面，两个题型若同时解释同一题面会报错。只移动可执行文件时，可加 `--assets PATH` 指向含 `dictionary/`、`paper.txt` 和 `templates/` 的几何资源目录。默认使用编译时的 geometry 源目录。

| 题型文件 | 写什么 |
|---|---|
| `title.txt`、`q.txt`、`read.txt` | 各一对中英标题、含已知量的题面、读图题面 |
| `target.txt` | 两行相同，例如 `PD = {n:x}` |
| `samples.txt` | 每组两行相同，按中文题面中输入槽首次出现顺序填写整数 |
| `law.txt` | 整数关系和比例、取值范围等条件 |
| `construction.txt` | 按顺序作点、检验几何条件、设置画布变换 |
| `steps.txt` | 每个双行词项对应一步双语解答 |
| `figure/序号-步骤.txt` | 每对由作图说明与 SVG 片段构成。第 0 步是题图。图层按文件名字典序叠加 |
| `order.txt` | 可选，两行相同的排序整数 |
| `defaults/参数.txt` | 可选，两行相同的图形参数，例如交角 |
| `alternates/参数.txt` | 可选，两行相同的已知量及替代参数。替代值只能改变图形，题面、步骤和答案必须保持一致 |

## 能力与边界

[关系词表](dictionary) 提供 16 个基础操作的可读表达。每个约束须唯一匹配一个操作。增加同义句可以编辑词表，组合已有的构造可以只增加题型文件。全新的几何运算需扩展 [通用运算](src/math.rs) 或 [投影](src/paint.rs)。

| 操作 | 含义 |
|---|---|
| `product`、`sum`、`square` | 正整数乘积、和、平方，可从足够的已知量反求余项，开方只取正整数根 |
| `range`、`ratio` | 整数闭区间、百分比范围 |
| `xy`、`move`、`mid` | 按坐标、方向和距离取点，或取中点。画布向右为 0°，向下为 90° |
| `center`、`cross` | 三点外心、两圆上方交点 |
| `perp`、`parallel`、`dist`、`equidistant` | 核验垂直、平行、距离或等距 |
| `fit`、`fitbox` | 按锚点或边界框选择画面中心，统一缩放和平移 |

当前示例求一个以厘米计的正整数长度，给定长度限 1 至 99。数值由整数关系传播求出，几何部分使用浮点构造并复核条件。作者负责几何思路、证明文字和标注布局。只加载可信的模板，SVG 片段按原文输出。

随机模式先等概率选一个题型，再在该题型的输入域内独立试取，最多尝试 50,000 次。指定输入和随机抽取都无需遍历整个题库。`audit` 单独提供有界穷举，每组可行输入向标准输出写一行 JSON，增加输入维度前要考虑组合数。

在仓库根运行 `cargo test --locked -p ontog-geo`。测试会从导出的 SVG 坐标独立核算长度比例，检查已知量、目标标签、答案时机、双语反查和不合法输入，并验证新目录可在不修改 Rust 的情况下加入题型。
