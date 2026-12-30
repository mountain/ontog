# 一份可以手工改写的词表

OntoG 里最小的知识单位是一对可以互相对应的字串。城市的中文与英文、一个数码和它的后继、作图指令和 SVG 图元，都可以写成这样的对子。每个文件还给这一类对子起了名字。

## 从零写一个例子

建一个空目录 `demo`。下面是四份文件的全部内容。普通词表中每对两行，记录之间空一行，使用 UTF-8。文件名去掉扩展名就是词表名。

`province.txt`

~~~text
浙江
Zhejiang

江苏
Jiangsu
~~~

`zhejiang-city.txt`

~~~text
杭州
Hangzhou

绍兴
Shaoxing
~~~

`jiangsu-city.txt`

~~~text
南京
Nanjing
~~~

`where.txt`

~~~text
{{p}-city:c}位于{province:p}。
{{p}-city:c} is in {province:p}.
~~~

下面的命令可生成一句话、把英文完整还原为中文，或者查出浙江有哪些城市。

~~~sh
target/release/ontog-service explain demo where 42
target/release/ontog-service reverse demo where en 'Shaoxing is in Zhejiang.'
target/release/ontog-service related demo province zh 浙江 city
~~~

试着在对应城市表加入一对词项，再运行。模板和代码都不必动。词表与带槽模板要分开存放。`.txt` 与 `.ontog` 都可用，子目录下同名文件会被视作重名。只有根目录下 `@/` 内的目录名参与表名拼接，`@/zhejiang/city.txt` 等价于 `zhejiang-city.txt`。

## 读懂槽位

| 写法 | 含义 |
|---|---|
| `{city}` | 一个独立的选择。同类匿名槽按两行中各自出现的次序配对 |
| `{province:p}` | 从 province 选一对，命名为 p。同一规则中重复引用同类型、同名槽时复用这对值 |
| `{{p}-city:c}` | 用 p 的英文键选一张城市表，从中选一对，记为 c |
| `{{c}-district:d}` | 继续用 c 和它的祖先路径选择区表 |
| `{{{province:p}-city:c}-district:d}` | 只输出区，省和城市仍然参与约束、概率和反查 |

两个语言可以换序，但必须用到同一组槽位。子模板拥有自己的绑定范围。把一个子模板的内部变量写进外部模板并不能跨层引用。普通模板引用最多四条边。单个表达式最多嵌套三层花括号，连续的级联不受三层限制。普通引用和选表依赖都不能构成环。需要重复计算时使用[显式的队列和步数预算](../programs/)。

英文键保留 ASCII 字母和数字，字母转小写，连续分隔符归为一个短横线。选表的父项与子表都是普通词项。下级名称带上完整的英文祖先路径，所以江苏苏州与安徽宿州即使英文均为 Suzhou，也会进入不同的表。见[地址例子](../examples/address/)。

~~~sh
target/release/ontog-service explain examples/address district-only 42
target/release/ontog-service related examples/address city en Suzhou district
target/release/ontog-service reverse examples/address address zh 江苏苏州姑苏区
~~~

## 长文本

`.article` 中每对是一个段落。加载时，把所有上行和所有下行分别用全角竖线 `｜` 连接，得到一对普通模板。各段共享同一组槽，标题也可以先用正文稍后才出现的绑定。源段落中不要另写全角竖线。每种完整文章可以有自己的文件，另用普通模板表选择篇章，如[全国天气](../stdlib/national/weather-national.txt)。

`render` 按段显示双语结果，`explain` 再显示抽样来源。`draw` 给出原始字串。用 `reverse` 查找长文时原样传入完整字段，包括分隔符。反查接受中文、英文或两者，返回推导数量、精确概率质量和首条推导的绑定。它不对任意自然语言做模糊推断。

## 为什么南京的概率是绍兴的两倍

在开头的例子中，两省各占一半。浙江有两个候选，江苏只有一个。所以抽到南京的概率为 1/2，抽到绍兴的概率为 1/4。引擎只走选中的分支，重复物理行仍各自占一个选择位置。反查会把所有相容推导的概率相加。多解时可在 Rust 中用 `Forest::sample` 按条件概率抽样。词表行序、候选数和首次绑定顺序都会影响固定种子的输出。

## 什么时候单列事实

若两张已存在的表形成多对多关系，可以另写 `rel-X.txt` 和 `facts-X.txt`。前者只有一对模板，用同一角色的两个不同叶子类型，后者列出符合这对模板的双语事实。比如两张已有的 school 和 major 词表，可以加如下两份文件。

~~~text
{school:row}开设{major:row}。
{school:row} offers {major:row}.
~~~

~~~text
拾光学院开设地图学。
Shiguang College offers Cartography.
~~~

加载时先用双语反查确认事实的两个端点。采样从有邻居的左端记录开始，再在该记录的所有邻居中选择。此处假设两张独立叶表已包含相应词项。标准库简历用学校直接选专业子表，更适合按学校分开维护。两种写法不能同时占用同一个槽。

## 从 Rust 调用

依赖本仓库的 `core` 包。把示例放在工作区根目录的 Rust 程序中，从仓库根运行。

~~~rust
use ontog::{Engine, PyRandom};

fn main() -> std::io::Result<()> {
    let e = Engine::from_dir("stdlib")?;
    let id = e.id("place")?;
    let ([zh, en], trace) = e.traced(id, &mut PyRandom::new(42));
    let answers = e.reverse(id, Some(&zh), Some(&en))?;
    assert!(answers.has(&trace));
    for choice in e.explain(id, &trace) {
        println!("{} {} {:?}", choice.table, choice.line(), choice.source);
    }
    Ok(())
}
~~~

只需要生成时用 `draw` 即可。追踪时才额外保存选择路径。`render`、`bindings` 和 `explain` 的输入路径应当来自同一引擎、同一张表。
