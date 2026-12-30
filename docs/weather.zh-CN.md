# 如何写一篇天气新闻

[English](weather.md) · [项目首页](../README.zh-CN.md) · [示例导读](../demo/README.zh-CN.md) · [六篇样稿](samples.zh-CN.md)

[随引擎附带的示例](../demo/README.zh-CN.md)用同一组城市天气事实生成两段短讯和七段长稿，另有两篇全国专题，展示如何组织多个地区的报道。模板参考[中国天气网资讯](https://news.weather.com.cn/)的报道结构，措辞和数据均为项目自行编写的模拟材料。样例中的今天、明天相对稿内日期而言。示例未接入实况数据或预报模型，生成的稿件仅供演示。

## 从一条标题往回读

> 【模拟】绍兴今天北风增强　夜间气温将降至5℃以下

打开[城市稿第一段](../demo/weather/weather.article)，对照这条标题。

~~~text
【模拟】{{p}-city:c}今天{sky:process}　{{process}-impact:hook}
[Simulated] {sky:process} in {{p}-city:c} today · {{process}-impact:hook}
~~~

省份的绑定 `{province:p}` 写在第二段，标题已经引用了 `p`。求解器先绑定浙江，才能用 [zhejiang-city](../demo/place/zhejiang-city.txt) 选出绍兴。`process` 指的是一次完整的天气过程。它取“北风增强”时，英文值 Cold front 派生出 `cold-front`，随后按同一前缀分别查找标题后半句、分时天气、温度和影响。

| 城市稿的部分 | 读者要知道什么 | 例子中约束这一段的词表 |
|---|---|---|
| 标题与导语 | 何时、何地、最重要的变化 | [过程](../demo/weather/sky.txt)、[影响](../demo/weather/cold-front-impact.txt)、[日期](../demo/weather/cold-front-date.txt) |
| 昨日实况 | 和昨天相比变化多大 | [模拟观测](../demo/weather/cold-front-observed.txt)、[对比](../demo/weather/cold-front-contrast.txt) |
| 白天与夜间 | 云量、风向风力、高低温 | [白天](../demo/weather/cold-front-day.txt)、[夜间](../demo/weather/cold-front-night.txt)、[最高温](../demo/weather/cold-front-high.txt)、[最低温](../demo/weather/cold-front-low.txt) |
| 后续趋势 | 转折在哪一天 | [明天](../demo/weather/cold-front-tomorrow.txt)、[后天](../demo/weather/cold-front-later.txt) |
| 提醒 | 这次变化对出行和生活有什么影响 | [建议](../demo/weather/cold-front-advice.txt) |

在仓库根目录按[示例说明](../demo/README.zh-CN.md)构建后，运行以下命令。

~~~sh
target/release/ontog-service render demo weather-short 42
target/release/ontog-service explain demo weather 42
target/release/ontog-service related demo sky zh 北风增强 high
~~~

第一条只给出标题和导语。第二条展示长稿及其实际使用的每张词表。第三条返回允许的最高温 10 和 11。导语和细报都写 `{{process}-high:hi}`，同一篇稿里只选一次。若把导语中的 10 改成 11 而正文仍是 10，两处各自都符合词表，整篇反查却没有解。

**约束有两种来源。** 值是否相同由绑定控制。气温下降是否超过 9℃ 则取决于作者放入的候选值。当前昨日最高温至少 20.3℃，今天至多 11℃，所以最小降幅为 9.3℃。若要加入更暖的候选，需同时调整对比句，或把该过程分成更细的情形。可在[一致性测试](../tests/demo.rs)中增加约束。

## 从一座城扩到多个区域

全国稿把两类天气过程放进[同一张选题表](../demo/national/weather-national.txt)。作者先决定哪几件事要一起讲，再在该情形允许的范围内改变地区、时段和强度。每篇有标题、导语、两个小标题及各自的细报、出行提醒，共八段。

| 种子 | 选题 | 跨段约束 |
|---:|---|---|
| 42 | [冬季降雪和降温](../demo/national/winter-outlook.article) | 降雪区在标题、导语和两天的分区预报中共用。降幅在导语和气温小节共用 |
| 5 | [夏季强降雨和高温](../demo/national/summer-outlook.article) | 主雨区与雨强峰值时段分别绑定。高温区使用另一组地名，导语与小节复用局地最高温 |

~~~sh
target/release/ontog-service render demo weather-national 42
target/release/ontog-service render demo weather-national 5
~~~

[读完整样稿](samples.zh-CN.md)。想增加一个新的报道主题，可以另写一份双行段落文件，给 `weather-national.txt` 添一对引用。程序无需认识“雨带”或“寒潮”这样的新词。

## 写作参照与数据边界

- [城市预报报道](https://news.weather.com.cn/2026/12/4914805.shtml)用昨日实况交代变化，随后分白天和夜间，逐日展开。
- [省区天气报道](https://news.weather.com.cn/2026/12/4915202.shtml)按地区区分不同强度，并把影响落到具体城市。
- [全国要闻](https://news.weather.com.cn/2026/12/4914532.shtml)把降水和冷暖变化分节处理，各节都有自己的时间顺序。

模板不抓取、转载或署名为上述媒体。项目的 MIT 许可只覆盖本项目内容。若应用接入真实预报，应把一次发布的时间、地区、观测与预报作为有来源的一组输入，交给对应的模板表达。示例的随机抽样只用于模拟和测试。
