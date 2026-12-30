# Conformance / 核验

Run `bash check.sh` in `research/l1`. The [controls](../../../../bench/controls.py) mount this package unchanged with a second host and no math or application files. They check column permutations, duplicate rows on both sides, empty relations, invalid inputs, and two isolated changes to the reading table. The [Rust tests](../../../../tests/) check binding, short circuits, exact draws, caller-supplied relations and agreement with original producers.

在 `research/l1` 执行 `bash check.sh`。独立部署不含数学包和应用数据，核对换列、重复、空集、错误输入及两次更改读法的后果。Rust 测试另核对绑定、提前停止、抽样状态、动态输入和原程序输出。
