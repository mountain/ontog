# OntoG MSE-12 · 从数学问题看关系的表达力

第七轮实验 · 2026-12-30 · [双语题面](bench/questions.md) · [English](MSE12.md)

**12 道主例和 36 组变参全部通过。** 这轮固定了上一轮斐波那契实验的 Rust 引擎、语法和包，先用原来的可执行文件跑新关系，再离线重编译复跑。每组输入还各走一遍中文和英文模板反查，96 次都与直接调用的输出和执行计数一致。

最值得读的是 C2、L3、D2。C2 的问题结构几乎能逐行读出来。L3 用两行的先后次序改变了求解代价。D2 的数学式很短，保存它需要的历史却占去不少篇幅。

## 选题与结果

每组取三则不同的 [Mathematics Stack Exchange](https://math.stackexchange.com/) 帖子。7 题保留原题或题中实例的数值目标，C3 和 L1 至 L3 做有限范围检验，D3 沿用原帖回答中的 40。题号可直达原帖。四位上界施加在指定的数列项上，具体输入范围见后文。

| 原题 | 本轮任务 | 主例结果 | 表达力考点 |
|---|---|---|---|
| [P1](https://math.stackexchange.com/questions/2878989) | 每位都是质数的最大三位质数 | 773 | 降序找首解 |
| [P2](https://math.stackexchange.com/questions/1672226) | 小于 100 且为两个质数平方和的最大质数 | 53 = 2² + 7² | 约束组合与取最大 |
| [P3](https://math.stackexchange.com/questions/4673943) | 哪些两位数拆成两个质数之和的无序分法最多？允许相等。 | 90，共 9 对 | 分组编号，保留并列 |
| [C1](https://math.stackexchange.com/questions/1131049) | 用 1 至 5 各作一次键，可构成多少棵二叉搜索树？ | 42 | 按下标取项 |
| [C2](https://math.stackexchange.com/questions/2565257) | 圆周 24 个点按序编号，固定弦 1–10，有几种不交叉完全配对？ | C₄ C₇ = 14 × 429 = 6006 | 拆分、两次调用同一关系 |
| [C3](https://math.stackexchange.com/questions/2135251) | 正下标且 Cᵢ ≤ 9999 时，何时 gcd(Cᵢ+1, Cᵢ−1) > 1？ | i = 1, 3, 7 | 把条件化为奇偶性 |
| [L1](https://math.stackexchange.com/questions/1166269) | 围坐一圈，任选互不相邻的椅子。按第一席选与否分两类，核对总数。 | 17 行，如 L₈ = 13 + 34 = 47 | 对齐两个数列 |
| [L2](https://math.stackexchange.com/questions/4247252) | Lᵢ ≤ 9999 时，哪些卢卡斯数减一后是质数？ | 3−1 = 2, 4−1 = 3, 18−1 = 17 | 变换后筛选 |
| [L3](https://math.stackexchange.com/questions/2196760) | i 为偶数且 3 ∤ i，求 Lᵢ ≤ 9999 时每项模 4 余 3 的最小质因子。 | (i → p) 2→3, 4→7, 8→47, 10→3, 14→3, 16→2207 | 下标筛选与构造见证 |
| [D1](https://math.stackexchange.com/questions/2293589) | 分拆 8，分别限任意个、至少三个、至多三个正部件，以及恰好三个非负部件。 | 22, 17, 10, 10 | 同一对象的四种计数 |
| [D2](https://math.stackexchange.com/questions/33300) | 把 13 分拆为每项都不小于 3 的数，允许单项 13。 | 10 | 复用四个历史项 |
| [D3](https://math.stackexchange.com/questions/45496) | 把 40 分拆成五个互异质数，列出全部答案。 | 共 4 组，见下文 | 严格递增枚举见证 |

P3 的九对是 (7,83)、(11,79)、(17,73)、(19,71)、(23,67)、(29,61)、(31,59)、(37,53)、(43,47)。上限改为 14 时，10 和 14 都有两种分法。若只找第一个最大值，就会漏掉一个答案。

D3 的四行是 (2, 3, 5, 7, 23), (2, 3, 5, 11, 19), (2, 3, 5, 13, 17), (2, 3, 7, 11, 17)。把总和改为 53，会多出一种值得检查的情形。此时 (5,7,11,13,17) 也成立。五个相异质数都至少为 5 时，这是最小的和。程序逐级选递增的部件，由余数解出末项，第一项同样接受质性检验。

## 两段可以直接读的程序

### C2 把一个圆切成两侧

[完整的 catalan-chord-goals.stack](examples/queries/data/mse-C/catalan-chord-goals.stack) 如下。

~~~text
{relation:part}

catalan-combine

catalan-right-region

catalan-left-region

catalan-split
~~~

从上往下读问题，从下往上执行。固定 1 号和 10 号后，弦的一侧剩 8 个点，另一侧剩 14 个。两侧分别需要 4 对和 7 对。各自调用同一条卡特兰关系，最后把两侧的选择相乘。输出保留 (4,7,14,429,6006) 五个值，能检查分区是否算对。

[卡特兰递推](examples/queries/data/mse-C/catalan-next.law) 从 C₁ = 1 出发，以 (i+1)Cᵢ = (4i−2)Cᵢ₋₁ 求下一项。C3 用到 gcd(Cᵢ+1,Cᵢ−1) = gcd(Cᵢ−1,2)。因此只需判奇偶。结果中的三个下标与 2ᵏ−1 相符，尚不能推出一般规律。

### L3 先选下标，再找见证

[完整的 lucas-factor-goals.stack](examples/queries/data/mse-L/lucas-factor-goals.stack) 只有三个目标。

~~~text
{relation:part}

lucas-witness

lucas-eligible-index

lucas-numbers
~~~

卢卡斯数和斐波那契数共用 `advance-pair`。以 (L₁,L₂) = (1,3) 起步，筛出偶数且不能被 3 整除的下标，再按升序试除，遇到第一个满足 p ≡ 3 (mod 4) 的质因子就停。以 L₁₆ = 2207 为例，最小见证就是 2207 本身。

| 操作次序 | 输出 | 尝试的候选因子 | 引擎工作量 |
|---|---:|---:|---:|
| 先选下标，再找因子 | 6 行 | 2,270 | 19,491 |
| 先找因子，再选下标 | 同样 6 行 | 15,998 | 130,648 |

[对照脚本](bench/controls.py) 在副本中交换前两行目标，逐字节核对结果。先选下标少试了约 86% 的候选因子。另一次对照只把 L2 的种子换成 (1,1)，相同的“减一后为质数”关系就找到了 F₄ = 3 和 F₆ = 8。

L1 取 L₀ = 2，F₀ = 0，F₁ = 1。对 i = 3 至 19，第一席选与不选分别给出 Fᵢ₋₁ 和 Fᵢ₊₁，两者之和为 Lᵢ。空集计入。独立检查器枚举每个环上的全部子集，直接检查首尾相邻的限制。

## 分拆数暴露的表达成本

令 p(0) = 1，负下标取 0。p(32) = 8349，p(33) = 10143。[分拆数关系](examples/queries/data/mse-D/part-memory.scan) 用[欧拉五边形数递推](https://dlmf.nist.gov/27.14)生成前缀。到 32 为止，正项滞后 1、2、12、15 步，负项滞后 5、7、22、26 步。没有预存答案表。

D2 去除含 1 或 2 的分拆，用容斥得到

$$
q(n)=p(n)-p(n-1)-p(n-2)+p(n-3).
$$

因此 q(13) = 101−77−56+42 = 10。D1 的“至多三个正部件”与“恰好三个非负部件”之间有一个直接双射，补足零即可。检查器分别用按长度计数的动态规划和有序约束下的三元组枚举验证这两列。

这里的工程代价相当具体。当前正整数求解器需要把历史项编码成 p(j)+1，分拆数递推要在 `scan` 中传递 26 个具名位置，并在 [part-pentagonal.law](examples/queries/data/mse-D/part-pentagonal.law) 中显式约束中间项。D1 和 D2 在 3 至 32 的每个输入上都通过了独立核验。输入为 1、2 时，零计数仍会变成空关系。**下一轮最值得练的是把“过去第 k 项”和“计数为零”写得自然。** 可以用这 12 题观测新写法是否更短，是否改变求解代价。

## 如何计分

[题单](bench/cases.json) 固定来源、两种语言的模板、输入域、三组变参及有序输出列。[检查器](bench/run.py) 检查完整 WD1 表头、行序、重数与空表。12 道主例共 40 行。48 组输入里有 6 组结果为空。96 次问句检查复用同一批输入，单列统计。另查 90 的九个见证、C₁ 至 C₉、L₁ 至 L₁₉ 和 p(1) 至 p(32)，共四张表。

[独立答案程序](bench/oracle.py) 用筛法和枚举核验质数，用根节点分解数二叉树，用环上子集与组合求和核验卢卡斯数，用动态规划和质数组合核验分拆。执行查询时只挂载 OntoG 数据。题目、算法与用例一同设计，属于公开的回归基准。给定问句按模板精确反查。一般命题的证明、任意自然语言理解和未见题目的解题能力都在本次评分范围之外。

| 题号 | OntoG 查询 | 三组变参 | 行数 | 工作量 | CLI 中位数（ms） |
|---|---|---|---:|---:|---:|
| P1 | `prime-digits` | 222, 223, 772 | 1 | 1,276 | 28.91 |
| P2 | `prime-squares` | 12, 13, 52 | 1 | 2,953 | 34.59 |
| P3 | `prime-goldbach` | 14, 70, 89 | 1 | 447,697 | 367.27 |
| C1 | `catalan-trees` | 1, 6, 9 | 1 | 55 | 17.15 |
| C2 | `catalan-chord` | 8 / 4, 12 / 6, 10 / 5 | 1 | 132 | 29.52 |
| C3 | `catalan-gcd` | 4, 428, 429 | 3 | 114 | 36.15 |
| L1 | `lucas-seats` | 3, 47, 322 | 17 | 1,677 | 22.08 |
| L2 | `lucas-shift` | 2, 17, 18 | 3 | 2,094 | 35.53 |
| L3 | `lucas-factor` | 7, 123, 2206 | 6 | 19,491 | 47.81 |
| D1 | `partition-profile` | 3, 7, 12 | 1 | 1,095 | 36.17 |
| D2 | `partition-large` | 3, 10, 32 | 1 | 134 | 22.31 |
| D3 | `partition-primes` | 27, 28, 53 | 4 | 7,734 | 34.27 |

工作量取引擎的 `work` 计数。时间是 7 次独立启动命令行进程的中位数，包含装载、求解和序列化。共享 Linux x86-64 主机，Intel Xeon Platinum 8573C，Rust 1.89.0 release。首次加载成本会掩盖小查询的差异。P3 先求最高分再找全部并列者，90 个候选数共访问 180 次。可优先研究共享这一段求解结果。[逐次时间](reports/mse/timings.json)和[各题记录](reports/mse/verified.json)均随包提供。

### 边界与维护量

- P1 的上限在 100 至 999 之间，P2 为 1 至 99，P3 为 10 至 99。P3 要求 p ≤ q，允许 p = q。超出题域的参数不保证被拒绝。
- C1 支持 1 至 9 个键。C2 的两侧各须剩下 2 至 18 个点，均为偶数且配对总数至多 9999 时输出一行。奇数侧没有匹配，返回空表。尚未覆盖相邻端点所需的 C₀ = 1。
- C3 和 L 组的上限为项值。C₉ = 4862，C₁₀ = 16796。L₁₉ = 9349，L₂₀ = 15127。递推中间量可以超过四位。D1、D2 取 3 至 32，D3 测试总和 27、28、40、53。
- 四个新查询目录共 123 个小文件，合计 13,989 字节，其中有 15 份 `.stack`、42 份 `.law`。另有 12 份双语题面、映射和输出声明。只读顶层栈会低估维护成本。D3 还需要为五个变量分别转交同一个判质条件。

## 从仓库复跑

从仓库根目录进入 `research/mse12`。需 Bash、Rust 和 Cargo、Python 3.10 以上、GNU coreutils 及 diff。首次编译需获取锁定的 Cargo 依赖。

~~~bash
bash benchmark.sh
bin=target/release/ontog-finite
"$bin" run catalan-chord points=24 partner=10
"$bin" run lucas-factor limit=9999
"$bin" run partition-numbers total=32
"$bin" ask zh '把40写成五个互异质数之和，按递增次序列出所有分拆。'
"$bin" ask en 'List every partition of 40 into five distinct primes, writing each in increasing order.'
~~~

`bash replay.sh` 还会编译历史对照，运行 WD1 一致性、随机抽样、暂停恢复及斐波那契回归。保存的输出在 `reports/mse`，复跑写到新的 `target` 子目录。对另一部署可执行 `python3 -B bench/run.py --root PATH --binary BIN --out NEW`。`bench/frozen.sha256` 核验未改动的研究和引擎源码。

## 来源

新题面根据以下原帖中的数学问题重新编写。题面的参数化、输出列与有界版本由本实验定义。原帖与回答的署名及许可见各链接。项目代码沿用 MIT，上游组件保留各自许可。基于 [OntoG](https://github.com/mountain/ontog/tree/0f57fd73925e73f8ee63148e11aeb7e75af899d3) 和 [WD1](https://github.com/mountain/ontog-spec/tree/263835f4e555187520faa3ce5b46b61f79aa3c94) 的研究版本。

| 原帖 | 提问者 | 日期 | 取题方式 |
|---|---|---|---|
| [P1](https://math.stackexchange.com/questions/2878989) | A.Rin | 2018-08-11 | 数值目标 |
| [P2](https://math.stackexchange.com/questions/1672226) | Mathinator06 | 2016-02-25 | 数值目标 |
| [P3](https://math.stackexchange.com/questions/4673943) | user874087 | 2023-04-06 | 数值目标 |
| [C1](https://math.stackexchange.com/questions/1131049) | user180834 | 2015-02-02 | 数值目标 |
| [C2](https://math.stackexchange.com/questions/2565257) | zipzip12 | 2017-12-13 | 数值目标 |
| [C3](https://math.stackexchange.com/questions/2135251) | Mare | 2017-02-08 | 有界改编 |
| [L1](https://math.stackexchange.com/questions/1166269) | dosmath | 2015-02-26 | 有界改编 |
| [L2](https://math.stackexchange.com/questions/4247252) | dodicta | 2021-09-11 | 有界改编 |
| [L3](https://math.stackexchange.com/questions/2196760) | Student | 2017-03-21 | 有界改编 |
| [D1](https://math.stackexchange.com/questions/2293589) | user448692 | 2017-05-23 | 数值目标 |
| [D2](https://math.stackexchange.com/questions/33300) | Losy | 2011-04-16 | 数值目标 |
| [D3](https://math.stackexchange.com/questions/45496) | Alexandros Marinos | 2011-06-15 | 采用 Henry 回答中的输入 |
