# logic/bool

[简体中文](README.zh-CN.md) · [Source](sources/NOTICE) · [Checks](../../../tests/lexicon.rs)

The fact dictionary `bool.relation` has IDs `false` and `true`, in that order. The relations `and`, `or` and `not` bind the inputs `x`, optionally `y`, and output `out` by matching sentences to this dictionary. Select exactly one row per complete key. Missing or duplicate rows are errors. These deterministic facts consume no draws and require no imported definitions. Run `bash replay.sh` from the experiment root.
