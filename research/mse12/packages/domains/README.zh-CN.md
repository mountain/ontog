# 取值域

[English](README.md) · [C2 和实测](../../DOMAINS.zh-CN.md) · [kind 的解释](data/kinds.schemeta)

`domains` 名字空间用 WD1 记录保存整数约束。[parts.schemeta](data/parts.schemeta) 把这些记录暴露为普通事实。原有 `numbers` 空间中的 `interval` 仍描述一次遍历。新空间中的闭区间本身是一个值。

| kind | 字段 | 含义 |
|---|---|---|
| [interval](data/digits.interval) | lower, upper | 上下界之间的全部整数，包含两端 |
| [progression](data/evens.progression) | lower, upper, step | 包含两端的有限等差数列，步长为正 |
| [domain](../../reports/domain/chord.domain) | target, relative, lower, upper, step | 每行约束 target 减 relative，各行同时成立。保留 `zero` 表示常数零 |

空区间或空数列只写表头，非空时恰有一行记录。域可以包含多行约束。投影使用已有绑定和绝对范围。遇到依然悬而未决的变量联动时，结果可能包含无法补全的值。C2 的线性部分可精确投影，乘积仍由完整求解器检查。

## 运算也是记录

[提升策略](data/lifting.schemeta) 选择沿每个仿射方向[扩展范围](data/extend.relation)的规则、保留步长和放宽步长时采用的 kind，以及[反向投影](data/reflect.relation)。每个方向贡献一个有符号的宽度，变化量的最大公约数给出步长。所有变化均为零就得到单点。[正向投影](data/translate.relation) 加上已知的原点，反向投影从已知值依次减去上界和下界，两者都返回普通记录。

右侧是区间时，[clip](data/clip.relation) 在重叠范围内寻找首尾两个符合步长的值。两侧都有步长时，[meet](data/meet.relation) 先检验两个起点之差能否被步长的最大公约数整除，用整数系数找出公共余数，再按共同步长截取。[nonempty](data/nonempty.relation) 同时要求余数相容并且有限区间中有代表元。例如 {1,5} 和 {3,9} 的区间重叠，余数也相容，但延展后第一个公共值 9 已经超出重叠区间。

运算的每条记录将一个二元标量运算的结果绑定到一个名字。输入为 `lower`、`upper`、`step`、`zero`、`one`。扩展时还可用 `change`、`distance`，投影时用 `origin`，求交时用 `start`、`end` 和 `pitch`。输出为 `first`、`last`、`stride`，求交时还返回 `compatible`。目前每次计算留有 8 个输入位置，最多再绑定 24 个值。未绑定的输入、重复绑定或未知运算均无法通过检查。使用带溢出检查的 64 位有符号整数。显式查询的算术溢出报错，生成时不能据此剪枝。

## 范围与安全条件

第一次使用优化生成时，算术关系编译一次，各题型共享。每个题型的计划在首次用到时建立。内存中保留紧凑数值行，文件边界才做 WD1 文本转换。外部提供的域文件不会约束正常的随机生成。

[生成配置](../../bench/mse5/prefix-profile.schemeta) 固定了已经核验的算术包。上层传播策略仍可选择投影或减弱检查。新增读法并更新部署锁后可用于显式查询。如果固定包中的任何源文件有变化，生成器会关闭剪枝。重新核验算术规则并更新编译配置后才能重新启用。若部署锁本身过期，加载会报错。[对照实验](../../bench/mse5/domain_controls.py) 包含新增 kind 和修改判断条件两种情况。
