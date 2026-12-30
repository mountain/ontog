# math/positive

[English](README.md) · [来源](sources/NOTICE) · [核验](../../../checks/oracle.py)

C7 关系 `divides` 将中文句子同 `d × q = n` 配对。给定正整数 d 和 n，正商至多一个。约束冲突不产生记录，条件不足则报错。`successor` 取正整数后继，`eligible` 要求 n ≥ 2，`nontrivial` 要求因子对满足 2 ≤ d ≤ q。这些约束不消耗随机数。遍历范围和两种质数定义在 `examples/queries/data` 中。从项目根目录运行 `bash replay.sh` 复验。
