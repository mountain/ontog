# OntoG

[简体中文](README.zh-CN.md) · [v0.0.2 program catalog](catalog/README.md) · [Six bilingual examples](docs/samples.md) · [Write a template](docs/templates.md) · [Demo](demo/README.md) · [Geometry](geometry/README.md) · [Programs](programs/README.md) · [Service API](docs/service.md) · [MSE-12 × 5](research/mse12/README.md)

**OntoG is a template engine written in Rust.** Describe how concepts relate in ordinary text files. The engine can generate bilingual text on demand or work backwards from an exact input to recover the choices that produced it.

This repository contains the engine, tools and teaching examples. The **standard library** has its own repository, [ontog-stdlib](https://github.com/mountain/ontog-stdlib). The small tables in [`demo/`](demo/README.md) illustrate how the engine works. You can run every example here without installing the standard library.

Two Chinese cities share the English name Suzhou. If a résumé says only `Suzhou, Anhui`, how do we tell whether the author meant 苏州 or 宿州?

The [place template](demo/place/place.txt) takes just two lines.

~~~text
{province:p}{{p}-city:c}
{{p}-city:c}, {province:p}
~~~

Choosing 安徽 gives the English value Anhui, which selects [anhui-city.txt](demo/place/anhui-city.txt). Choosing 江苏 selects [jiangsu-city.txt](demo/place/jiangsu-city.txt). Follow the same relations in reverse and `Suzhou, Anhui` has just one Chinese rendering, 安徽宿州.

This is how OntoG represents an ontology. **Each concept has a table. Relations constrain the choices. Templates read like the text they produce.** A named slot can refer to the same person, place or temperature throughout a document. If an output looks wrong, trace it back to the entries that supplied it.

## Generate a weather brief

You need Rust and Cargo. We tested with Rust 1.89 on Linux. The first build downloads dependencies. Run the remaining commands from the repository root.

~~~sh
git clone https://github.com/mountain/ontog.git
cd ontog
cargo build --release --locked --workspace
target/release/ontog-service render demo weather-short 42
~~~

> **[Simulated] Cold front in Shaoxing today · Temperatures to fall below 5°C overnight**
>
> Shaoxing, Zhejiang · March 2 · A cold front will bring stronger northerly winds and little daytime warming. The daytime high will be 10°C and the overnight low 3°C.

The command prints Chinese first, then English. `42` is the random seed. Omit it for a fresh draw. Use `weather` for the full story. Replace `render` with `explain` to see the source file, line number and bilingual entry behind each choice.

~~~sh
target/release/ontog-service explain demo weather 42
target/release/ontog-service reverse demo place en 'Suzhou, Anhui'
target/release/ontog-service related demo city en Suzhou province
~~~

## Résumé and weather demos

If you have an older example script, change its directory argument from `stdlib` to `demo`. The template syntax is unchanged.

| What to read | Entry point | What ties it together |
|---|---|---|
| [Short résumé](demo/resume/resume-short.article) and [full résumé](demo/resume/resume.article) | `resume-short`, `resume` | The school determines the available majors. A major constrains roles, projects and skills. One year connects the two jobs. |
| [City brief](demo/weather/weather-short.article) and [seven-paragraph story](demo/weather/weather.article) | `weather-short`, `weather` | The weather pattern informs the headline, observations, wind, temperatures, outlook and advice. |
| [National outlook](demo/national/weather-national.txt) | `weather-national` | Winter stories cover snow and cooling. Summer stories cover heavy rain and heat. Each section reuses the relevant regions and figures. |

The [weather guide](docs/weather.md) compares city and national stories modelled on the reporting structure of [China Weather](https://news.weather.com.cn/). **The weather data, résumés and institutions are fictional. These examples do not provide live forecasts.**

~~~sh
target/release/ontog-service render demo resume 42
target/release/ontog-service render demo weather-national 5
~~~

In a `.txt` file, each pair of lines is an alternative. In an `.article` file, each pair is a paragraph. Paragraphs share named slots. Read the [cartographer’s résumé](docs/samples.md), then add a bilingual pair to the [list of cartography projects](demo/resume/shiguang-college-cartography-project.txt). The new project is now eligible for sampling.

## Build geometry exercises

Chords AB and CD intersect at P inside a circle. Given PA = 4 cm, PB = 9 cm and PC = 3 cm, find PD.

| Student diagram | Step 1, join AC and BD | Solution |
|---|---|---|
| ![Three known lengths and the unknown PD](docs/images/chords-student.svg) | ![Auxiliary segments and corresponding angles](docs/images/chords-step1.svg) | ![Similar triangles and the length of PD](docs/images/chords-answer.svg) |

The [question](geometry/templates/chords/q.txt), [constraints](geometry/templates/chords/law.txt), [construction](geometry/templates/chords/figure/30-1.txt) and [solution](geometry/templates/chords/steps.txt) all use paired lines. A pair can hold Chinese and English, or a drawing instruction and its SVG.

~~~sh
target/release/ontog-geo --out target/lesson bank
~~~

Open `target/lesson/index.html` offline. Switch languages and reveal construction lines and explanations step by step across 32 exercises in four families. Share only `student/` with students. The full gallery contains answers. [Add an exercise family](geometry/README.md#add-an-exercise-family)

## Let a relation choose the next step

[Four tables](examples/next/) suffice to increment a decimal number. At 9, 求本位后继 (increment this digit) writes 0 and carries into the next digit. At 1, it writes 2 and switches to 保留高位 (copy higher digits). The same `{{r}-rule:t}` pattern selects the next table.

~~~sh
target/release/ontog-service trace examples/next 求本位后继 '991#'
target/release/compile_rules programs/arithmetic target/arithmetic
target/release/compile_rules programs/turing target/turing
target/release/ontog-service run target/arithmetic 求和 '123,456#'
target/release/ontog-service run target/arithmetic 求积 '123,456#'
target/release/ontog-service run target/turing 寻找个位 '/199#'
~~~

The sum is 579, the product is 56088 and the decimal successor Turing machine halts with `/200#` on its tape. Give each compiler invocation a new output directory. Both arithmetic and tape operations use the same character queue. The [program tables](programs/README.md) specify each transition.

## Use the service or the Rust library

~~~sh
target/release/ontog-service serve demo 127.0.0.1:8731 var
~~~

The read-only service loads a directory at startup and exchanges lists of UTF-8 strings over VarInt + Bytes, Netstring or a subset of RESP2. It is intended for trusted local clients. See [protocols and limits](docs/service.md) and [using OntoG from Rust](docs/templates.md#using-ontog-from-rust).

- [wd1](docs/wd1.md) implements the working draft's namespaces and library imports. Use `ontog-wd1` to run a mounted project. Each definition takes its name from the namespace and the complete filename. Subdirectories only organize files.
- [core](core/src/) compiles tables and handles bindings, on-demand generation, exact reverse lookup, indexes and queue execution.
- [src](src/) provides the CLI, TCP service, snapshot tools and rule compiler.
- [geometry](geometry/README.md) interprets geometric relations and drawing layers on the same engine. Rust supplies general mathematical operations.

## Verify and contribute

~~~sh
cargo test --workspace --release --locked
python3 tools/check_server.py
python3 tools/examples.py --check
python3 tools/check_docs.py
~~~

The checks use only modules shipped with Python. Running an example takes the compiled binary and its tables. A new entry, a sentence pattern or a counterexample is a good first contribution. See [Contributing](CONTRIBUTING.md).

[MIT License](LICENSE) · Includes the original OntoG copyright notice.
