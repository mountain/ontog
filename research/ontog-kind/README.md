# OntoG as a kind · v0.0.2 experiment

[Follow-up experiment on composition and native I/O](FLOW.md) · [Execution policies as relations](TRANSITIONS.md) · [Action contracts and preflight](CONTRACTS.md)

[简体中文](README.zh-CN.md) · [Profile](examples/prelude.ontog) · [Consumer](examples/page.ontog) · [Executable tests](tests/program.rs)

**Status.** A research profile on the Rust WD1 engine at `207f076`. It does not install a new loader into the service, reserve an extension in WD1, or change the language specification.

One call chooses one world. A representation asks for part of that world. In [geometry](examples/geometry.ontog), the legs and drawing coordinates suffice for the question and the SVG. Only the solution asks for the unknown hypotenuse. Both languages share the computed value.

## Run

From this directory, use Rust 1.89 or newer and Python 3.10+ for the optional standalone preview. No service or remote data source is required.

~~~sh
./check.sh
cargo run --locked --release -- examples page.ontog bulletin.relation 42 headline,zh,en target/w city=hangzhou
cargo run --locked --release -- examples page.ontog station.relation 42 zh,en target/t minimum=17 maximum=31
cargo run --locked --release -- examples page.ontog exercise.relation 42 zh,svg target/g leg=5
cargo run --locked --release -- examples page.ontog exercise.relation 42 solution-en,svg,zh target/g leg=5
~~~

The check writes `target/preview.html` and samples under `target/out`. Open the HTML locally to inspect precomputed examples, full sources and traces. Each CLI invocation is a fresh session. The trace lists zero-based (index, size) decisions. Repeated reads in one session reuse the same output bytes. Source data are synthetic.

## One ordinary relation for the module

A module has a virtual WD1 table with header `{name:member}｜{name:origin}｜{kind:kind}`. For example, the row for `figure.article` records `geometry.ontog` and `article`. The host builds this catalog from definitions and their imports. `parts.schemeta` reads `ontog` as facts. `Module::members()` and `Module::facts()` let a caller inspect it without running an entry. A library may have no entry. The consumer is itself a data-only module.

`evaluation.schemeta` is the small bootstrap relation. Its row for the module kind locates five other relations by name.

| Relation | Question | Reading in these examples |
| --- | --- | --- |
| entry | What is selected? | One root and a reference to the laws in its rules column |
| inputs | How does a caller supply a binding? | Optional match on a typed column or a required bind to a new typed slot |
| outputs | What can be requested? | Output name, source relation, column and form |
| representations | How is a form presented? | Text or bytes, media type, paragraph breaks, lines or original join |
| providers | How is an absent binding obtained? | Slot kind selects a column in the entry, whose value names a WD1 law |

The profile uses existing WD1 choices, links and predicates. The host implements typed matching, binding, demand, caching, form conversion and the WD1 numeric backend. It knows no weather symbols, triangle roles, formulas, SVG elements or fixed program entry names. Changing a provider only routes a request to an existing solver. It cannot invent a new solver.

## One typed slot, two sources of input

[Weather](examples/weather.ontog) draws a city uniformly and then one observation position uniformly. An optional match restricts the input **before** the WD1 plan runs. This is conditional generation over the remaining table, with no implicit retries. Two identical Hangzhou rows retain separate positions. The unconditional chance of Hangzhou showers is 1/2 × 2/3 = 1/3. It is 2/3 with `city=hangzhou`.

[Station](examples/station.ontog) binds new temperatures to the same typed slots and selects a single fact without a draw. Both import [the same bulletin](examples/bulletin.ontog). The law states `low + span = high`. A headline never requests span. Numeric arguments use canonical positive i64 notation and the C7 solver requires a positive difference. The experiment does not cover zero, freezing temperatures or a nonpositive difference.

## Framing, scope and effects

* Explicit module loading accepts one or more `instance.kind {` blocks with an aligned closing brace on its own line. A common indentation prefix on body data is removed. Keep the WD1 header and record breaks. A deeper standalone closing brace is data. Prefix an aligned literal with one backslash. A run before this literal loses exactly one slash. The old WD1 hash escape remains in force.
* A top-level `{a.ontog}` merges local sibling definitions by logical name without executing the imported program. A diamond visits its shared origin once. Collisions, cycles, names outside WD1 N1, links, path components and deployment manifests in bodies are rejected. Imports are limited to 128 active modules. Only explicitly loaded files use this syntax. WD1 raw-byte lock equivalence is outside this experiment.
* In an explicitly requested host cell, `{(geometry.ontog):q}` selects text and `[(geometry.ontog):q]` selects bytes. A bare `[asset]` looks up opaque bytes supplied with `Library::asset`. No arbitrary path reads. A slot's output name comes from the consumer column. A session is one caller unit. The key is (module, role). Missing roles correspond to the single anonymous occurrence in each column. Conflicting inputs fail. Distinct invocations consume the random stream in first demand order.
* Loading indexes definitions and checks schemas eagerly. A scratch WD1 deployment is assembled per loaded module. Values are chosen once on first demand. Unfiltered entries use WD1 directly. Filtering scans the root and materializes the surviving rows. No product of choices is built. Laws are solved as a group only on the first missing slot of the configured kind. Deterministic projections cannot add random choices. A failed request closes that session. Demand can expose a bad projection or inconsistent constraint after another output has succeeded. There is no promise of prior global satisfiability.
* This profile supports one root row per invocation, one complete call per consumer cell and ordinary named slots in output templates. It supplies UTF-8 text and SVG bytes plus opaque host assets. It does not provide arbitrary inline program composition, recursive execution, raster codecs, inverse execution or portable RNG state. The sample SVG uses trusted numeric attributes from the selected record. There is no automatic escaping for arbitrary target languages.

## Evidence

Run `./check.sh`. The differential test calls the existing WD1 bundle on split sources, separately from the invocation layer. For seeds 0–9999 in each example it compares the entry witness and all 624 RNG words plus the cursor after every projection, then compares output bytes between forward and reverse request order. Its arithmetic checks use integer differences and known Pythagorean triples. A deliberate missing SVG binding must fail only on request. A 3,5 pair must fail the positive-integer hypotenuse constraint without drawing again. A routing test changes the slot type to length and restores its solver by editing only the provider relation. See [observations](reports/results.md).
