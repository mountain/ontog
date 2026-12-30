# L1 · Two cities called Suzhou

The three provinces and nine cities in [data/geo](data/geo/) follow the order and bilingual labels in the [place demo](../../demo/place/) at [Trial 11](https://github.com/mountain/ontog/tree/c4c557704543f338d3205c95d7103c474992e44e/demo/place). The [repository license](../../LICENSE) applies. The fixture covers just the listed pairs. Its local IDs follow the English ancestor path used by the [WD1 examples](../../docs/wd1.md).

- The extension in `geo-pairs` lists the nine ordered pairs of province ID `p` and city ID `c`.
- To compute the same relation, join `geo-provinces` to `geo-cities` on `p`, then project `p,c`. Removing a province from the first input removes its three pairs from the computed result. The independent extension stays fixed.
- Intersecting with `geo-selection` gives 杭州, 苏州 and 宿州, in that order. Joining `geo-cities` with `geo-suzhou` on `cityEn` finds two IDs. They are `jiangsu-suzhou` (苏州) and `anhui-suzhou` (宿州). Pairing Jiangsu with the Anhui ID must fail.
- Projecting all nine pairs to `p` yields three distinct provinces, in the order of `geo-ids`. Each occurs three times before deduplication. Projecting all nine city rows to English yields eight distinct spellings. Under uniform occurrence sampling, Suzhou has mass 2/9. Under uniform sampling of distinct spellings it has mass 1/8.

The original `place` generator calls `below(1)` for the template, `below(3)` for the province and `below(3)` for the selected child table. A single `below(9)` has the same pair probabilities here because the three child tables have equal length. It consumes a different random stream. With seed 42, the hierarchical path selects 浙江绍兴 and the flat draw selects 浙江宁波. If the branch sizes differ, the original probability of each pair in branch `p` is 1/(3 × size of that branch).

## 两个 Suzhou

[省市示例](../../demo/place/)取自[第 11 轮主线](https://github.com/mountain/ontog/tree/c4c557704543f338d3205c95d7103c474992e44e/demo/place)，沿用[仓库许可](../../LICENSE)。三个省、九个城市的顺序和双语名称均与原表一致。这里只讨论列出的九对记录。城市标识沿用 [WD1 示例](../../docs/wd1.zh-CN.md) 中的英文祖先路径。

- 外延表 `geo-pairs` 逐行给出省标识 `p` 与城市标识 `c`。
- 内涵定义将 `geo-provinces` 和 `geo-cities` 按 `p` 连接，再投影到 `p,c`。若从第一张表移去一省，内涵求解时该省的三个城市随之消失，单独保存的外延表仍有九行。
- 与 `geo-selection` 求交，依次得到杭州、苏州和宿州。按 `cityEn` 连接 `geo-cities` 和 `geo-suzhou`，可得 `jiangsu-suzhou`（苏州）与 `anhui-suzhou`（宿州）。若把江苏与安徽宿州的标识配对，成员判断应为假。
- 九对记录投影到省标识，按首次出现顺序得到 `geo-ids` 中的三个省。去重前每省各出现三次。九个城市投影到英文名称，共八种拼写。按出现位置等权抽取，Suzhou 的概率为 2/9，按不同拼写等权抽取则为 1/8。

原来的 `place` 先用 `below(1)` 选择模板，再用 `below(3)` 选省，最后用 `below(3)` 选该省的城市。这里恰好每个省有三个城市，因此一次 `below(9)` 也能得到相同的省市对分布，但会改变随机数序列。种子 42 下，逐层选择得到浙江绍兴，单次抽取得到浙江宁波。若各省城市数不同，原来的抽法让每个省市对的概率等于三分之一再除以所属省的城市数。
