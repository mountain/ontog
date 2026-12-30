# Connecting OntoG programs and streaming values

[简体中文](FLOW.zh-CN.md) · [Module profile](README.md) · [Implementation](src/flow/) · [Tests](tests/flow.rs) · [Execution policies as relations](TRANSITIONS.md)

This page describes the original driver at `8225542`. See the transition study above for the current implementation and measurements.

This experiment extends the v0.0.2 research branch at `1f66f90`. It keeps the WD1 loader, ordinary field syntax and original service unchanged. There is no native echo operation. The whole echo program is [echo.ontog](examples/echo.ontog).

~~~text
flow.schemeta {

    {relation:entry}｜{reading:mode}

    echo.relation
    chunks
}

echo.relation {

    {port:from}｜{port:to}

    [_get:stdin]
    [_put:stdout]
}
~~~

## Run

Use Rust 1.89+ in this directory. The optional tests also need Python 3.10+ on a POSIX host. The offline replay includes Cargo dependency sources.

~~~sh
cargo build --locked --release
bin=target/release/ontog-kind
printf 'hello\n' | "$bin" flow examples echo.ontog
printf '3\n6\n5\n8\n' | "$bin" flow examples lines.ontog
printf 'hangzhou\nnanjing\n' | "$bin" flow examples broadcast.ontog 42
"$bin" flow examples diagram.ontog 42 > target/triangle.svg
"$bin" examples page.ontog squared.relation 42 question,figure target/q leg=5
"$bin" examples page.ontog squared.relation 42 area,zh,en target/a leg=5
~~~

Run `sh check.sh` for both generations of the prototype. Use `python3 tests/stream_memory.py` for the separate Linux memory probe.

## The relation and its interpretation

The profile names an entry relation and a reading. Each row of the entry connects one output to one input. A port is meaningful only in this table. Its first component names an instance and the second names a port. Curly braces carry text, square brackets carry bytes. A program with a text input can receive the literal string `{(echo.ontog)}` without invoking echo.

Each instance defaults to its sibling file of the same stem. An optional instances column in the profile names a relation mapping local instances to module filenames. See [relay](examples/relay.ontog) for two calls to [identity](examples/identity.ontog) with separate scopes. No other paths or shell commands are available to a relation.

| Reading | Input | Output |
| --- | --- | --- |
| program | Named input ports | Demand an output by name, no native handles |
| chunks | One nonempty read of at most 16 KiB | One verbatim write per sink row |
| lines | One UTF-8 line, with LF or CRLF removed | One UTF-8 value and LF per sink row |
| once | None | Evaluate once and emit the requested representations without extra separators |

The pure [squared](examples/squared.ontog) program links a selected triangle to another program by the rows `{geometry:hypotenuse}` and `{area:side}` in one record. The public input leg is connected to geometry's leg. Requesting question and figure performs one WD1 selection and solves no law. Asking for area also solves the hypotenuse and square once each. The same program can be called from a [template page](examples/page.ontog) or a [line reader](examples/lines.ontog). The input series 3, 6, 5, 8 selects the four existing triangles and produces 25, 100, 169, 289.

The [weather example](examples/broadcast.ontog) sends one Chinese observation to [notice](examples/notice.ontog), then prints that notice and the original English bulletin in order. Both use the same weather instance. The [diagram example](examples/diagram.ontog) writes SVG bytes without inspecting the standard input.

## Which effects can be shared?

* A pure caller can only request pure modules. Even a nested native flow requires a separate explicit host invocation. Reading the source and checking the interfaces consumes no stdin and no user RNG draws.
* The host grants one reader and one writer via `Library::run_io`. They default to stdin and stdout at the CLI. A get denotes the current record. All references share it. EOF produces no record. Empty lines count in lines mode. A final unterminated line counts, and the limit is 1 MiB including delimiters. A chunk boundary has no message semantics.
* Resolve all output values of the current record before the first write. Each put occurrence performs its own ordered write and flush, including identical occurrences. End the record by releasing bindings and values. Keep the module plans and advance the existing random generator. A series of identical random requests is a series of independent invocations.
* Stop on error. An already consumed input cannot be put back. A failed constraint in a later projection does not publish the first projection of that record. Short writes are completed if possible. A fatal write failure may leave a prefix on the wire. There is no automatic replay, rollback or cross-process exactly-once guarantee.

## Boundaries and checks

The profile statically resolves every referenced module and rejects cycles, duplicate input producers and incompatible representations before reading. A called instance resolves all its declared incoming edges before selecting its row. Independent unused branches stay idle. Text values are bound as single strings. Opaque bytes can travel through graph ports and native handles. The older WD1 leaf binders still require text. There is no byte-to-text coercion, file access from a port, concurrent scheduling, general recursion, inverse execution or multi-record transaction. Acyclic paths and nested flow loads have depth guards of 64. Use trusted immutable source directories, as in the original prototype.

Nine flow tests cover signal sharing, independent writes, two pure byte relays, lazy projections, a broken output stream, refusal of malformed plans before input, no partial publication on a solve error, a single SVG and a 10,000-record comparison to one advancing PyRandom stream. The earlier weather and geometry differential tests still cover 10,000 seeds each. The standalone [pipe test](tests/echo_cli.py) includes split UTF-8 and CRLF, zero and invalid bytes, empty input, and a 16 MiB exchange without a newline or EOF.

[Memory probe](reports/stream-memory.tsv) records the child's Linux VmHWM in KiB after 1, 16 and 64 MiB of verified data. One process per program exchanged distinct 4 KiB messages synchronously. In this run the readings stayed at 2,576 KiB for echo and 2,700 KiB for relay. This observation does not bound the memory of arbitrary programs. Each record can contain multiple values and all its requested results.
