# Early OntoG programs

[简体中文](README.zh-CN.md) · [Catalog](../README.md)

The v0.0.2 layout preserves seven modules with 70 definitions. Four deployment files stay separate. The programs use separate deployments.

| Program | Start here | What to look for |
|---|---|---|
| Schemeta R3 | [Weather editions and geometry worksheets](schemeta-r3/r3.ontog) | Interleaved records keep their order within a group. An issue chooses an edition before joining paragraphs. A worksheet chooses a problem before solving its constraints. |
| Number World, trial 1 | [Questions](number-world/examples/questions/data/questions.ontog) · [Positive integers](number-world/packages/math/positive/data/positive.ontog) · [Digits and signs](number-world/packages/math/integer/data/integer.ontog) · [Booleans](number-world/packages/logic/bool/data/bool.ontog) | `evidence` chooses a witness relation, a counting transition and a classification. The count stops changing at three. Exactly two positive divisors identify a prime. |
| Wino-Case, before W1 | [Questions](wino/lesson/lesson.ontog) · [Reasoning](wino/reasons/reasons.ontog) | Follow `arrangements`, `resolve` and `diagnose`. Sarah and Maria give two allocations. The ordinary frame favors Maria for the easier cases. Rotation leaves both roles tied. |

The [original number host](number-host/src/world.rs) controls iteration and descending search within a three-digit world. Only `build` exports the world. The query path reads no exported answers. Wino-Case runs on the [finite evaluator](../../research/mse12/) with its [common packages](../sources/research/mse12/packages/). The preference weights express assumptions for this lesson. The supplied sentence is a single example attributed to WinoGrande. The checks cover exact templates and do not score a dataset.

## Replay

From the repository root with Python 3.10+ and Rust with Cargo, run the following. Cargo uses the lock files. A first build needs the dependencies or a populated cache.

~~~sh
python3 -B catalog/history/replay.py
~~~

The script expands into a temporary directory and verifies [74 original file digests](sources.sha256) before evaluation. It then checks [16 output digests](outputs.sha256) from the original releases, including the regenerated world. Use `--layout PATH`, `--wd1 PATH`, `--number PATH` or `--finite PATH` to supply existing binaries.

- [Six R3 references](r3-reference.json) preserve the original choices and output lines for seeds 42 and 0. WD1 prints the edition once per group. The check collapses that repeated key and compares the remaining text verbatim. With `a=4 b=9 c=5`, the chord problem returns `Conflict` and an independent draw of the altitude problem gives `x=6`. The conflict never triggers a redraw.
- [Number checks](oracle.py) enumerate multiples and sieve primes independently. They cover 64,980 divisibility rows and 360 classifications. Both languages give 24 divisors of 360 and 97 as the largest prime through 100. Each of the two sampling orders gets 10,000 draws at seed 42 and 1,080 exact reverse checks. The orders have different distributions by design.
- [Wino checks](wino_controls.py) compare 72 bilingual pairs and six controls, including ties, infeasible allocations and missing models. An unseen pronoun must fail exact matching. No answer or option enters the query.

For manual queries after a default replay, choose a fresh directory. Staging skips the snapshot checks. The original Number World library pins remain in effect.

~~~sh
bin="$PWD/target/catalog/history/release"
python3 -B catalog/history/replay.py --stage target/history-stage
ONTOG_ROOT=target/history-stage/r3 "$bin/ontog-wd1" run r3 east 42
ONTOG_ROOT=target/history-stage/r3 "$bin/ontog-wd1" run r3 practice 42 a=4 b=9 c=5
(cd target/history-stage/number-world && "$bin/number-world" ask en 'All divisors of 360')
(cd target/history-stage/scene && "$bin/ontog-finite" ask en 'Sarah was a much better surgeon than Maria so _ always got the easier cases.')
~~~

## Lineage

Number World originally used [0f57fd7](https://github.com/mountain/ontog/tree/0f57fd73925e73f8ee63148e11aeb7e75af899d3). The two Rust execution modules are unchanged. The CLI now builds against this checkout and omits the archive-specific test module. See the [notice](NOTICE). Wino-Case originally used [4952e10](https://github.com/mountain/ontog/tree/4952e108d57d27e38d4eb43269547f4b9f222c7c). Its later descendants include [W1](../sources/research/w1/).

The older Python queue driver for the 0.11 service is historical. Its successors cover [increment](../demos/data/examples/next/next.ontog), [arithmetic](../demos/data/programs/arithmetic/) and [tape operations](../demos/data/programs/turing/). Of the older schemeta R1–R4 prototypes, only the two R3 compositions above are replayed directly. WD1 supplies their [readings](../sources/wd1/profile/profile.ontog) and the [geometry dictionaries](../demos/data/geometry/math/math.ontog) supply the predicates. For namespace and representation examples, see the [conformance fixtures](../sources/research/mse12/spec/conformance/corpus/). No archived drivers are required.

The early enumeration, composition and summary transitions live on as [walk, compose and fold](../sources/research/mse12/packages/mechanism/data/mechanism.ontog). The [execution snapshots](../sources/research/mse12/examples/snapshots/) use the [structure kinds](../sources/research/mse12/packages/structure/data/structure.ontog).
