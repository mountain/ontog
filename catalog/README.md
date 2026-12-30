# OntoG program catalog · v0.0.2 study

[简体中文](README.zh-CN.md) · [Example relation](index.ontog) · [Source layout](../research/ontog-kind/README.md) · [Metamath measurements](../research/m07/CATALOG.md)

Start with a question, open its source, then follow the relations to their interpreters. The [index](index.ontog) is itself an ordinary six-column relation. Each of the **72 invocations** records a name, a source to read first, a local host, arguments and two titles. Several invocations use the same program. The runner dispatches to the existing Rust tools.

## Try it

From a fresh repository root use Linux, Python 3.11+, Bash, Rust and Cargo (tested with 1.89). The offline archive supplies dependencies and the pinned database. Run `sh verify.sh` there. In a checkout use `sh catalog/check.sh` with Cargo dependencies available. Set `SET_MM` to the absolute path of the pinned database to include the full check. The default output is a new `target/catalog/project`. For another run, pass a fresh directory to the shell script and use `--project PATH` before the CLI verb.

~~~sh
python3 -B catalog/og.py list
python3 -B catalog/og.py source resume
python3 -B catalog/og.py run resume
python3 -B catalog/og.py run station
python3 -B catalog/og.py run C2
python3 -B catalog/og.py run m07
printf 'hello\n' | python3 -B catalog/og.py run echo
python3 -B catalog/browse.py target/catalog/reader.html
~~~

The reader embeds the sampled outputs, diagrams, paired timings and full source texts. Navigation is local and does not run the programs. The geometry examples expose the constraint bindings. Open `target/catalog/project/demos/bank/index.html` to see the complete bilingual workbook. To provide other host arguments replace the entire argument field, for example `python3 -B catalog/og.py run add run arithmetic 求和 '19,23#'`. Paths in arguments resolve in the host's working directory. For a large database use an absolute path.

## Reading guide

| Subject | Start here | Examples |
|---|---|---|
| Text | [Résumés](demos/data/text/resumes/resumes.ontog) · [Weather](demos/data/text/weather/weather.ontog) · [National outlook](demos/data/text/national/national.ontog) · [Places](demos/data/examples/address/address.ontog) | `resume`, `weather-national`, `located` |
| Geometry and queues | [Four constructions](demos/data/geometry/problems/) · [Drawing](demos/data/geometry/drawing/drawing.ontog) · [Arithmetic and tape](demos/data/programs/) | `chords`, `digit`, `multiply`, `turing` |
| Early programs | [R3, three-digit arithmetic and Wino-Case](history/README.md) | `issue`, `worksheet`, `number-world`, `wino` |
| Finite worlds | [Queries](sources/research/mse12/examples/queries/data/) · [Mechanism, primitives, structure and domains](sources/research/mse12/packages/) | `divisors`, `stack`, `sixth-prime`, `composite-at-prime` |
| MSE-12 × 5 | [Questions and answers](sources/research/mse12/examples/questions/data/) · [Catalan](sources/research/mse12/examples/queries/data/mse-C/catalan.ontog) | `P1`–`P3`, `C1`–`C3`, `L1`–`L3`, `D1`–`D3`, `domain` |
| Commonsense and finite sets | [W1](sources/research/w1/data/w1.ontog) · [L1](sources/research/l1/data/) | `ward`, `shifts`, `night`, `common`, `suzhou` |
| Metamath | [Substitution](sources/research/m01/packages/substitution/data/substitution.ontog) · [Intervals](sources/research/m06/packages/interval/data/interval.ontog) · [Lifetimes](sources/research/m07/packages/lifecycle/data/lifecycle.ontog) | `m01`–`m07`, `dv`, `premise`, `scope` |
| Native modules | [Programs and I/O](../research/ontog-kind/examples/) · [Execution and contracts](../research/ontog-kind/profile/) | `echo`, `broadcast`, `multimodal`, `double` |

## What the edition preserves

The public specification at the time of this study is WD1. Here v0.0.2 refers to the implemented [experimental framing](../research/ontog-kind/src/source.rs). Engine versions and pinned package identities keep their original values. No new template syntax is introduced. The compilation unit follows the local namespace. Sibling definitions share a file, independent programs and library mounts keep their boundaries. The three reserved deployment filenames stay external. Raw Metamath databases, host code and external assets keep their formats.

| Source area | Modules | Definition blocks | External manifests |
|---|---:|---:|---:|
| [Repository programs, profiles and controls](sources/) | 77 | 847 | 39 |
| [Demos](demos/README.md) | 19 | 209 | 13 |
| [Recovered programs](history/) | 7 | 70 | 4 |
| [Existing native programs and profiles](../research/ontog-kind/) | 23 | 82 | 0 |
| Total, excluding the index | **126** | **1,208** | **56** |

The 847 include 482 application blocks, 146 library blocks, 110 baseline blocks, 32 checkpoint blocks, 26 conformance blocks, 50 expected outputs and one control. The twelve original uppercase answer filenames are restored only on export. Expected answers are compared after evaluation. Archived iterations with an equivalent successor are cross-referenced in [lineage](history/README.md#lineage). This catalog covers maintained programs and distinct recovered cases. It does not copy every historical driver or frozen executable.

[layout.rs](layout.rs) calls the existing Rust parser. `pack` checks exact byte recovery and rejects a lossy conversion. `expand` materializes all definitions for mounted WD1 hosts. It rejects conflicting exports, invalid names, missing siblings, cycles and overwrites. The native host loads individual entry modules with its own import graph. The catalog preserves two distinct levels of reuse.

- Native source can call other programs directly. Template expansion, selection and I/O remain demand-driven.
- Older programs use the same storage layout. [Preparation](assemble.py) expands them **before** the build because several Rust hosts embed tables with `include_str!`. It mounts the libraries again, replays W1 to supply L1 snapshots and uses projections for the geometry and queue compilers. This adds a preparation pass. It does not make these hosts interchangeable.

The edition leaves the original split files available as independent references. To experiment after editing a module use `python3 -B catalog/assemble.py prepare NEW_DIRECTORY` and `sh catalog/build.sh NEW_DIRECTORY` after compiling the layout utility. For demos use the [prepare-only command](demos/README.md), and for early cases the [stage command](history/README.md). Intentional semantic edits should fail the frozen audit. Importing old sources requires an explicit `import` into a new directory. Replaying never regenerates the edited catalog.

## Checks and costs

The [replay](replay.py) includes rejection cases, 48 WD1 vectors, 17 finite queries, five Fibonacci results, domain projection and intersection, and all five MSE stages with independent replay of seeds 0, 1 and 42. The [demo checks](demos/check.py) compare seeded draws, RNG state, reverse probabilities, queue compilations and the whole workbook. The [history suite](history/replay.py) checks early outputs and source digests. Only R3's repeated edition labels require output normalization. The worksheet conflict must still fail without redrawing.

The [full set.mm study](../research/m07/CATALOG.md) separates source layout from reuse of equal retention decisions. Both timed builds in the paired follow-up used exactly the same expanded directory. Median wall time fell from 12.290 s to 10.140 s. All 48,699 proof rows matched an independent ProofScaffold run. The offline replay compares a newly produced trace against the pinned TSV. Fresh Python comparison requires the separately identified verifier. The known M0.3 scope disagreement is documented in the study.
