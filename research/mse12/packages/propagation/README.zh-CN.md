# 约束传播

[English](README.md) · [实测报告](../../PROPAGATION.zh-CN.md)

`data` 挂载为 `propagation`。文件都是普通 WD1 事实表。MSE 适配程序取求解栈首个必须满足的资格条件，按它的 kind 查 [readings.schemeta](data/readings.schemeta)，得到三份关系。文件名在包内解析，语法不变。

| 列 | 决定什么 | 例子 |
|---|---|---|
| `bindings` | 按范围声明的顺序，为自由变量提供部分绑定 | [plane](data/plane.relation) |
| `projections` | 按题面里的槽位顺序，选择要检查的量及其参照 | [relative](data/relative.relation) |
| `pruning` | 前缀要通过哪些必要检查 | [supported](data/supported.relation) |

### 从部分绑定到可行区间

`lower` 表示下界，`next` 表示下界的后继。首行绑定所有下界。随后每行只把一个变量增加一，每个变量都必须恰好移动一次。其余变量由原 WD1 约束关系求出。只有加法和正整数常量乘法构成的仿射方程才允许这样处理。编译时还要反向核对原始输入能否确定这些绑定。仅凭少量样本无法证明任意函数的性质。

设观察量为 $z$，各变量取下界时得到 $z_0$。第 $i$ 个变量增加一时，记观察量的变化为 $d_i$，该变量上界减下界为 $s_i$。所有可行值都在下列区间中

$$
[z_0+\sum_i\min(0,d_i s_i),\quad z_0+\sum_i\max(0,d_i s_i)].
$$

所有可行值与区间下界模 $\gcd_i |d_i|$ 同余。常量用步长为一的单点区间表示。先对两个观察量作差，再算区间，可以消去共享的变量。首次使用时算好这些有符号区间，抽样时只需与十进制前缀所允许的范围相交。

### 如何改变策略

[relative](data/relative.relation) 检查第一项、第二项和第二项减第一项。[independent](data/independent.relation) 省去最后一项。[supported](data/supported.relation) 检查区间重叠和同余，[overlap](data/overlap.relation) 只检查重叠。编译器允许一条有限的必要条件链，全部通过才到 `keep`，只有必要条件失败才允许到 `cut`。放宽检查后，原求解器会收到更多候选。

当前实现适用于一至两个正整数槽位。前置约束为单个范围关系，或一条方程关系接一条范围关系。无法确认安全时恢复原先的完整抽样。编译时的试算不消耗出题随机数，未请求的题型不建立计划。参见[只改数据的对照](../../bench/mse5/propagate_controls.py)，包括隔离修改、重新锁定和逐种子核对。
