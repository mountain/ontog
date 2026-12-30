# 从一个地名到一篇双语简报

[English](README.md) · [项目首页](../README.zh-CN.md) · [模板入门](../docs/templates.zh-CN.md) · [六篇样稿](../docs/samples.zh-CN.md)

`demo/` 是随引擎附带的一组示例，便于逐行阅读、修改和试验。正式标准库由独立仓库 `ontog-stdlib` 维护。运行这些示例只需要当前仓库。

每条记录占两行，中文在前，英文在后，记录之间留一空行。一个普通 `.txt` 文件只写词项，或者只写带槽的模板，每条记录都是一个候选。子目录方便归类，词表和模板的名称在整个加载目录中唯一。运行时加载整个 `demo` 目录，这样简历和天气都能引用同一份地名。

**这里的履历和气象内容全部为模拟。** 姓名、学校与工作经历是写作示例。天气稿里的日期、气温、风力和趋势来自示例词表，未接入实况或预报数据。

在项目根目录执行以下命令。

~~~sh
cargo build --release --locked --workspace
target/release/ontog-service render demo resume 42
target/release/ontog-service render demo resume-short 42
target/release/ontog-service explain demo weather 42
target/release/ontog-service render demo weather-short 42
target/release/ontog-service render demo weather-national 42
~~~

`.article` 文件每对中英文是一段，按原顺序组合成一篇，共用同一组绑定。加载时以全角 `｜` 分段，`render` 把这些分隔符显示为空行。`explain` 还会列出每个槽选中的文件和行号。要拿原文做反查，请使用 `draw` 返回的整段字串，保留竖线和原有空格。

## 看懂地名

[place.txt](place/place.txt) 只有一对模板。

~~~text
{province:p}{{p}-city:c}
{{p}-city:c}, {province:p}
~~~

在 [province.txt](place/province.txt) 中选到“安徽”和 Anhui，就从 [anhui-city.txt](place/anhui-city.txt) 选择一个城市。两行虽然词序不同，省和市各选一次。`p` 和 `c` 分别记住省和城市。

~~~sh
target/release/ontog-service related demo city en Suzhou province
target/release/ontog-service reverse demo place en 'Suzhou, Anhui'
~~~

前一条得到江苏和安徽。后一条问的是完整地名，得到“安徽宿州”。把 Anhui 换成 Jiangsu，便得到“江苏苏州”。

## 从履历中找到约束

[简历](resume/resume.article) 的开头先给出职业，教育经历里才出现学校和专业。以下是种子 42 的[短版](resume/resume-short.article)。

> 【模拟简历】陈砚秋 · 浙江绍兴 · 制图师
>
> 教育　拾光学院，地图学专业。

确定“制图师”这个职业之前，引擎先为 `{school:school}` 选定“拾光学院”。由此找到 [专业词表](resume/shiguang-college-major.txt)，选到地图学后再进入三个不同的子表。

| 槽 | 选中的表 | 在文中的用途 |
|---|---|---|
| `{{degree}-role:job}` | [职业](resume/shiguang-college-cartography-role.txt) | 标题和现职使用同一个称谓 |
| `{{degree}-project:work}` | [项目](resume/shiguang-college-cartography-project.txt) | 具体说明做过什么 |
| `{{degree}-skill:tools}` | [技能](resume/shiguang-college-cartography-skill.txt) | 与专业方向相符的技能 |

毕业年份也会选表。2018 年毕业的人可在 [2020 或 2021 年](resume/2018-transition.txt) 转职。上份工作的终点和现职的起点共用 `{{grad}-transition:move}`。这些是样例的设定，换一份学校、专业和职业的对应表就可以构造别的履历。

## 从天气过程写出城市简报

[城市短讯](weather/weather-short.article) 写标题和导语。[城市长稿](weather/weather.article) 再添五段，依次写昨日对比、今天白天与夜间、明天、后天和生活提醒。它直接引用省市槽，让标题只写城市，导语补上省份。

[天气过程](weather/sky.txt) 是这篇稿子的共同依据。下面三个种子可以分别读到三种过程。

| 种子 | 过程 | 适合查看的词表 |
|---:|---|---|
| 3 | 雨后转晴 | [昨天的雨](weather/rain-clearing-observed.txt) 和 [今天的风向、云量](weather/rain-clearing-day.txt) |
| 42 | 北风增强 | [昨天的温度](weather/cold-front-observed.txt)、[今天的最高温度](weather/cold-front-high.txt) 和 [降温幅度](weather/cold-front-contrast.txt) |
| 19 | 午后阵雨增多 | [明天](weather/showers-tomorrow.txt)、[后天](weather/showers-later.txt) 和 [出行提醒](weather/showers-advice.txt) |

以北风增强为例，昨日高温为 20.3℃ 或 21℃，今日高温为 10℃ 或 11℃。最小降幅也有 9.3℃，所以每个组合都符合“下降 9℃ 以上”。导语和分时预报用同一个 `{{process}-high:hi}`，抽到 10℃ 就会两处都写 10℃。前一类约束靠词表作者把关，后一类由绑定保证。编辑数值时要一起检查比较句和后续趋势。

[全国天气要闻](national/weather-national.txt) 有两条候选，分别引用两篇长稿。[冬季](national/winter-outlook.article)写降雪和降温，[夏季](national/summer-outlook.article)写强降水和高温。地点、强度和时段在标题、导语及分区细报之间复用。更多结构与写作示例见[天气简报](../docs/weather.zh-CN.md)。

## 自己扩写一段

例如在 [demo/resume](resume/) 下新建 `profile.article`，写入以下两段，就能复用整个短版和一段现场工作经历。

~~~text
{resume-short:profile}
{resume-short:profile}

实地工作　{fieldwork:visit}
Fieldwork · {fieldwork:visit}
~~~

再执行 `target/release/ontog-service render demo profile 42`。这里复用的是短版模板，外层模板会改变抽样顺序，所以种子 42 生成的人物也可能随之改变。新增的现场工作不依赖上文的专业，可以独立选择。若要引用简历里的同一专业，就要像长版那样，在声明 `degree` 的同一篇模板中引用它。子模板内的槽有自己的作用域。

用同一个种子分别生成简历或城市天气的长短稿，短稿对应长稿的前两段。两版刻意保持开头的抽样顺序。调整词表行序、添加候选或改变槽的先后次序都可能改变结果。运行 `cargo test --release --locked --test demo` 检查双语往返、地名消歧、长短版对照、年份和气温趋势。测试也会有意改错其中一次职业或气温，确认反查拒绝矛盾文本。
