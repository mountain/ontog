# math/integer

[简体中文](README.zh-CN.md) · [Source](sources/NOTICE) · [Checks](../../../tests/lexicon.rs)

The `integer` vocabulary has three branches in order, zero, positive magnitude and negative magnitude. `magnitude` chooses one to three digits with a nonzero leading digit. `opposite` pairs each signed numeral with its additive inverse. No dependencies. The finite lexical profile covers −999 through 999, without a plus sign, leading zeros or negative zero. Anonymous inner slots allow two independent integer instances in one question under this Rust implementation. Uniform row choices give the numeral 0 mass 1/3 and the numeral 360 mass 1/8100. Run `bash replay.sh` at the root to verify all 1,999 pairs.
