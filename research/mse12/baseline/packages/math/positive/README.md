# math/positive

[简体中文](README.zh-CN.md) · [Source](sources/NOTICE) · [Checks](../../../checks/oracle.py)

The C7 relation `divides` pairs a Chinese statement with `d × q = n`. With both `d` and `n` bound to positive integers, there is at most one positive quotient. A conflict contributes no row. Insufficient information is an error. `successor` advances a positive interval. `eligible` requires n ≥ 2. `nontrivial` also requires 2 ≤ d ≤ q for a factor pair. These laws consume no draws. The candidate enumeration and the two definitions of primality are in `examples/queries/data`. Run `bash replay.sh` from the project root.
