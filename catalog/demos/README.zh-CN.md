# 用 OntoG v0.0.2 编排的教学程序

[English](README.md) · [WD1 名字空间](../../docs/wd1.zh-CN.md) · [物化文件清单](sources.tsv)

可以从[地址](data/examples/address/address.ontog)读起。三个角色串起省、市、区。苏州与宿州都写作 Suzhou，所属省份决定各自的区表。再看[全国简报](data/text/national/national.ontog)，只抽一次便选定夏季或冬季整篇报道，全文和两种语言共享绑定。

四个部署根目录下，19 个模块收纳 209 个定义。另有 13 份清单，分别声明挂载、导入和库版本。每个块都保留 WD1 表头、记录顺序及重复项。

| 部署 | 从这里读 | 入口和运行工具 | 对照材料 |
|---|---|---|---|
| text · 90 个定义 | [省市](data/text/places/places.ontog) | `ontog-wd1 run geo/cn place` | [省市](../../demo/place) |
| text | [简历](data/text/resumes/resumes.ontog) | `cv` 下的 `resume`、`resume-short` | [长短简历](../../demo/resume) |
| text | [地方简报](data/text/weather/weather.ontog) | `weather` 下的 `weather`、`weather-short` | [地方简报](../../demo/weather) |
| text | [全国简报](data/text/national/national.ontog) | `outlook` 下的 `weather-national`、`winter-outlook`、`summer-outlook` | [全国简报](../../demo/national) |
| examples · 12 个定义 | [省市区](data/examples/address/address.ontog) | `address` 下的 `address`、`located`、`district-only` | [级联与嵌套](../../examples/address) |
| examples | [数位后继](data/examples/next/next.ontog) | `ontog-service run` 从 `求本位后继` 开始 | [低位在前的队列](../../examples/next) |
| programs · 47 个定义 | [算术](data/programs/arithmetic/arithmetic.ontog) · [转移](data/programs/arithmetic/transitions/transitions.ontog) | 先用 `compile_rules` 编译，再用 `ontog-service run` 执行 `求后继`、`求和`、`求差`、`求积` | [有符号十进制整数](../../programs/arithmetic) |
| programs | [图灵机](data/programs/turing/turing.ontog) · [转移](data/programs/turing/transitions/transitions.ontog) | 同上，从 `寻找个位` 开始，也可从 `判断是否读完` 恢复 | [十进制纸带](../../programs/turing) |
| geometry · 60 个定义 | [斜边上的高](data/geometry/problems/altitude/altitude.ontog) · [切线与割线](data/geometry/problems/tangent/tangent.ontog) · [相交弦](data/geometry/problems/chords/chords.ontog) · [长方形](data/geometry/problems/rectangle/rectangle.ontog) | `ontog-wd1` 求解约束，`ontog-geo` 生成题面、解答与 SVG | [几何题库](../../geometry) |

## 构建与复核

从仓库根目录运行。输出目录须为新目录，Cargo 需能取得 Rust 依赖。

~~~sh
mkdir -p target/catalog
rustc --edition=2021 -O catalog/layout.rs -o target/catalog/layout
cargo build --release --locked --workspace
python3 catalog/demos/check.py --out target/demos
~~~

已经构建整套目录时，传入 `--bin target/catalog/project/target/release` 即可复用已有程序、库和依赖。加上 `--prepare-only` 则可直接从模块生成题库和队列程序，跳过清单校验和原始数据对照。WD1 仍会校验文本部署的[库版本与摘要](data/text/libraries.schemeta)。

~~~sh
d=target/demos
b=target/release
ONTOG_ROOT=$d/wd1/text $b/ontog-wd1 run cv resume 17
ONTOG_ROOT=$d/wd1/text $b/ontog-wd1 run outlook weather-national 42
ONTOG_ROOT=$d/wd1/examples $b/ontog-wd1 reverse address address zh 安徽宿州埇桥区
ONTOG_ROOT=$d/wd1/geometry $b/ontog-wd1 run geometry/chords conditions 42 a=4 b=9 c=3
$b/ontog-service run $d/pairs/next 求本位后继 '991#'
$b/ontog-service run $d/arithmetic 求积 '123,456#'
$b/ontog-service run $d/turing 寻找个位 '/199#'
~~~

地址反查得到唯一路径，概率质量为 1/2。相交弦的解为 `m = 36`、`x = 12`。三个队列的最终内容依次为 `002`、`56088` 和 `/200#`。打开 `target/demos/bank/index.html` 阅读双语题库。

## 复核范围

- [check.py](check.py) 展开模块，逐一核对 222 份文件的 SHA-256。文本、几何和程序沿用之前的 WD1 改写。两个小例直接给仓库的原始双列表补上 WD1 表头。
- [bridge.rs](bridge.rs) 使用 WD1 读取四套部署，对照原始双列表逐行核对全部 102 张文本与示例表。12 个入口分别用种子 0 至 255 比较双语文本、选择行序及最后的随机数状态。种子 0 至 7 还分别用中文、英文和双语反查，确认原路径在解集中，并核对路径数与概率质量。
- 几何和队列编译器仍接收双列表。适配器按列名投影展开后的模块，保留记录顺序。几何输入域须为 1 至 99，相交弦的角度关系在首次引用前插回构造步骤。32 道题全部由 WD1 再求解一次，逐一核对绑定。整套题库包括相交弦的另一种画法，共 132 份 SVG，连同网页、题面与解答均与原输出逐字节一致。
- 算术与纸带程序共用[数位表](data/programs/digits/digits.ontog)。编译器离线展开有限的转移模式。算术的 2,806 条转移和纸带的 298 条转移均通过反查，编译文件与原程序一致。另用九次队列运行核对结果与步数。复核范围限于教学数据和表中列出的执行程序，外部压力测试词库另计。
