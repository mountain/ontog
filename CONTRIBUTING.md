# Contributing to OntoG

[简体中文](CONTRIBUTING.zh-CN.md) · [Project home](README.md) · [Template guide](docs/templates.md)

This repository contains the engine, tools, documentation and small, readable examples. The standard library has a separate repository, `ontog-stdlib`. When adding an example here, use the smallest set of entries that illustrates the relation. Explain which real-world constraints you left out.

## Add a fact to a demo

Start with a sentence you want the engine to generate and a plausible one that reverse lookup should reject. For example, 江苏苏州 is a valid place name in the demo, while 安徽苏州 is not. These two cases often explain a relation more clearly than a discussion of syntax.

1. Look for the concept in the [demo tables](demo/README.md). Reuse existing bindings across paragraphs where appropriate.
2. Keep entries, templates and program rules separate. Use UTF-8 and separate pairs of lines with a blank line. When adding a table in a subdirectory, check for duplicate names throughout the directory being loaded.
3. Supply both languages and a reproducible seed. If you change the sampling order, check that the short and long forms still share the intended facts.
4. Keep positive and negative cases in [tests](tests/). For geometry, verify length constraints, canvas coordinates and the differences between student and solution diagrams. For programs, test halting, budget exhaustion and resumption.
5. Supply original work or material you can distribute under the project's MIT license. Use fictional personal details and label simulated weather reports. Link to external reporting when citing a model.

## Keep both languages in sync

English is the primary language of the project. Write the English guide in `name.md` and its Simplified Chinese translation in `name.zh-CN.md`. Update both in the same change. Link to the other language beneath each title. Use equivalent commands, the same seeds and consistent expected results in both versions. When linking to other pages, keep readers in their chosen language where possible.

[tools/examples.py](tools/examples.py) generates both sample pages from the same output. To change a story, edit its template, source entries or the generator.

## Verify your changes

Run these commands from the repository root.

~~~sh
cargo fmt --all -- --check
cargo build --workspace --release --locked
cargo test --workspace --release --locked
python3 tools/check_server.py
python3 tools/examples.py --check
python3 tools/check_docs.py
~~~

If the output changes intentionally, regenerate the sample pages and diagrams with `python3 tools/examples.py` and review the diff. Keep `target/`, snapshots, secrets, real résumés, build dependencies and expanded program tables out of commits. Describe the new relation, any uncovered cases and how to reproduce your checks in the pull request.
