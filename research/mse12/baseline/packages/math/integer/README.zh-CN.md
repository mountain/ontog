# math/integer

[English](README.md) · [来源](sources/NOTICE) · [核验](../../../tests/lexicon.rs)

`integer` 的三行依次表示零、正数和负数。`magnitude` 从一至三位数中选长度，首位非零。`opposite` 把两个互为相反数的词形配对。无外部依赖。范围 −999 至 999，拒绝正号、前导零和负零。内部使用匿名槽，避免当前 Rust 实现在同一问句里调用两次整数模板时拒绝同名内层槽。逐行等概率抽样时，0 的概率为 1/3，360 为 1/8100。从根目录运行 `bash replay.sh` 检验全部 1,999 对。
