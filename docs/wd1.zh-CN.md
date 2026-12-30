# WD1 的名字空间与库引用

[English](wd1.md) · [项目首页](../README.zh-CN.md) · [语言草案](https://github.com/mountain/ontog-spec/blob/main/README.zh-CN.md) · [库的目录约定](https://github.com/mountain/ontog-stdlib/blob/main/README.zh-CN.md)

地址模板仍然按省、市、区的顺序写。

~~~text
{province:p}{{p}-city:c}{{c}-district:d}
~~~

[服务程序](service.zh-CN.md)每次加载一个采用双行格式的数据集。[WD1 包](../wd1/)读取用首行描述记录的文件，同一次部署可以有多个名字空间。命令行工具叫 `ontog-wd1`，Rust 程序可调用 `ontog_wd1::Bundle::load(path)`。包中内置默认解释规则。

## 从名字找到文件

在[示例部署](https://github.com/mountain/ontog-spec/tree/main/conformance/corpus)中，天气库包用 `reports/imports.schemeta` 导入 `province`。以下摘录首行及对应记录。

~~~text
{name:local}｜{name:source}

province
geo/cn/province.vocabulary
~~~

部署根目录的 `mounts.schemeta` 将 `geo/cn` 挂载到 `labels`。其中有一份文件 `regions/province.vocabulary`。`regions` 只用于整理文件，名字空间与文件名共同给出全名 `geo/cn/province.vocabulary`。

先抽到江苏再抽到苏州，下一步就会选择 `geo/cn/jiangsu-suzhou-district.vocabulary`。省、市两级的键取自已选中的英文值。即使调用方有自己的城市表，区县表仍在省份词表所属的空间查找。

| 挂载根下的相对路径 | 本地定义 |
| --- | --- |
| `jiangsu-suzhou-district.vocabulary` | `jiangsu-suzhou-district.vocabulary` |
| `districts/jiangsu-suzhou-district.vocabulary` | `jiangsu-suzhou-district.vocabulary` |
| `jiangsu/suzhou/district.vocabulary` | `district.vocabulary` |

前两行给出同一定义的两种存放位置，同时保留两份会报重名。旧布局若依靠目录补全前缀，请把完整实例名写入文件名。可选的[版本锁定表](https://github.com/mountain/ontog-spec/blob/main/spec/libraries.zh-CN.md)对逻辑全名和源文件原始字节计算摘要。在同一挂载根内移动文件，保持文件名和内容不变，摘要也不变。

## 运行示例

从仓库根目录构建工具。运行以下示例时，请把 [ontog-spec](https://github.com/mountain/ontog-spec) 放在本仓库的同级目录。环境变量 `ONTOG_ROOT` 指定部署根目录，缺省时使用当前目录。

~~~sh
cargo build --release --locked -p ontog-wd1
export ONTOG_ROOT=../ontog-spec/conformance/corpus
target/release/ontog-wd1 where weather province
target/release/ontog-wd1 run weather place 42
target/release/ontog-wd1 reverse weather place zh 江苏苏州姑苏区
target/release/ontog-wd1 run proof problem 42 a=4 b=9 c=3
~~~

第一次调用显示定义全名与文件位置。使用种子 42，第二次调用得到 `江苏苏州姑苏区` 和 `Gusu, Suzhou, Jiangsu`。第三次反查找到一条路径，概率为 1/4。最后一道几何题导入两条乘积约束，求得 `m = 36` 和 `x = 12`。

用同一程序运行规范库的一致性用例。脚本会为每一项用例单独准备部署目录。

~~~sh
python3 ../ontog-spec/conformance/check.py --adapter target/release/ontog-wd1
~~~
