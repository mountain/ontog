# OntoG

[中文](README.md) · [Generated examples](docs/samples.md) · [Standard library](stdlib/) · [Geometry](geometry/) · [Programs](programs/)

OntoG is a Rust template engine for readable relationships. It generates paired text and recovers the choices that could have produced an exact input.

Two Chinese cities share the English name Suzhou. Given **Suzhou, Anhui**, which city did the writer mean? The [place template](stdlib/place/place.txt) is two lines long.

~~~text
{province:p}{{p}-city:c}
{{p}-city:c}, {province:p}
~~~

The province selects a city table. Anhui leads to [宿州](stdlib/place/anhui-city.txt) and Jiangsu to [苏州](stdlib/place/jiangsu-city.txt). The two lines share one binding despite their different word order. A repeated named slot reuses its value across a document.

## Run the examples

From the repository root, with a recent stable Rust toolchain (tested with Rust 1.89 on Linux), run the following commands.

~~~sh
cargo build --workspace --release --locked
target/release/ontog-service reverse stdlib place en 'Suzhou, Anhui'
target/release/ontog-service render stdlib resume 42
target/release/ontog-service explain stdlib weather 42
target/release/ontog-service render stdlib weather-national 5
~~~

`render` prints both languages. `explain` adds the source file, line and bilingual record for each choice. `draw` returns the exact strings for use with `reverse`. Each pair in a `.txt` file is an alternative. Each pair in a `.article` file is a paragraph, compiled into a single template. The same seed reproduces the same choices for the same ordered library.

Try [a résumé](stdlib/resume/resume.article) or [a weather story](stdlib/weather/weather.article). People and forecasts are fictional. The [weather examples](docs/weather.md) follow the editorial structure of China Weather news. They do not retrieve live forecasts.

## Geometry and computation

~~~sh
target/release/ontog-geo --out target/lesson bank
target/release/compile_rules programs/arithmetic target/arithmetic
target/release/compile_rules programs/turing target/turing
target/release/ontog-service run target/arithmetic 求和 '123,456#'
target/release/ontog-service run target/arithmetic 求积 '123,456#'
target/release/ontog-service run target/turing 寻找个位 '/199#'
~~~

Open `target/lesson/index.html` for 32 bilingual exercises with progressive SVG diagrams. The student folder omits the answers. The full gallery includes them. The geometry adapter implements the mathematical primitives. A new problem expressible with those primitives can be added using templates alone.

Use fresh output directories for both calls to `compile_rules`. Both programs use the same character queue. The examples produce 579, 56088 and the final tape `/200#`. Use `trace` in place of `run` to see each step.

## Verification

~~~sh
cargo test --workspace --release --locked
python3 tools/check_server.py
python3 tools/examples.py --check
~~~

The optional Python checks use only the standard library. The [local read-only service](docs/service.md) supports three string-only wire formats. It is intended for trusted clients. See the [MIT license](LICENSE).
