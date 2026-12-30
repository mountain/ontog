# structure

[English](README.md) · [操作表](data/operations.relation) · [改表实验](../../checks/rules.py) · [Rust 接口测试](../../tests/operations.rs)

在 `items.stack` 里，扩展名选择读法，首行描述字段。读法是一条普通关系记录，五个角色引用同一命名空间中操作表的名字。

| 读法 | 装入 | 遍历 | 查找 | 写入 | 删除 |
|---|---|---|---|---|---|
| [list](data/list.relation) | append | first | first | append | take |
| [set](data/set.relation) | add | first | member | add | discard |
| [map](data/map.relation) | insert | first | lookup | put | delete |
| [stack](data/stack.relation) | push | top | top | push | pop |

[操作表](data/operations.relation)的一行说明按什么条件选择记录，以及命中和未命中时分别做什么。WD1 多字段记录按列竖写。例如 `put` 在键存在时替换，键不存在时追加。

~~~text
{operation:name}｜{selector:select}｜{effect:hit}｜{effect:miss}

put
key
replace
append
~~~

有限求解器在启动时绑定操作名。可以选择首项、末项、整行或键。查找和删除命中分别返回或移除该项，未命中返回空。写入命中时可追加、保留、替换、拒绝，未命中时可追加或拒绝。装入时未命中必须追加，命中不能替换。映射遇到重键只允许拒绝或保留首项，更新已有键不能追加。这样静态索引只需引用原始行号。测试用同一个二进制新增了 `remember` 和 `revise` 两个操作，并将操作表作为普通事实查询。

## 读取源文件

可以像 [primitives](../primitives/data/imports.schemeta) 那样导入 [parts](data/parts.schemeta) 和 [readings](data/readings.schemeta)，也可以参考[联合登记表](../logic/finite/data/)单独导入读法。基础 WD1 读取器保留全部物理记录，有限求解器按结构建立读法。集合在投影前按完整记录去重，保留首次出现顺序。栈按从底到顶的顺序存放，读取不破坏原文件。映射默认使用 `key` 角色，显式[键声明](../../examples/queries/data/keys.schemeta)优先，按声明顺序组成键。字符串精确比较。完整键二分查找，部分键或反查按遍历顺序过滤。输入唯一性在启动时检查，列表和栈的遍历只需要游标。

## 操作工作副本

~~~rust
let mut cities = p.collection("numbers", "cities.map")?;
let key = ["jiangsu", "Suzhou"];
let r = vec!["jiangsu".into(), "Suzhou".into(), "苏州市".into()];
assert!(cities.insert(r.clone()).is_err());
cities.write(r)?;
assert_eq!(cities.find(&key).unwrap()[2], "苏州市");
assert_eq!(cities.remove(&key).unwrap()[2], "苏州市");
assert_eq!(cities.find(&["anhui", "Suzhou"]).unwrap()[2], "宿州");
~~~

`Program::collection` 按存储顺序复制经装入规则过滤的记录。副本沿用原规则，修改仅在本副本有效。`insert` 使用装入规则，`write` 使用更新规则，都返回是否执行了写入。`find` 和 `remove` 接受键元组、整行，首尾操作传 `&[]`，未命中返回 `None`。表和 `Program::bundle()` 只对外提供只读引用。工作副本按键线性查找，静态数据有单独的索引。执行状态从空原型开始。
