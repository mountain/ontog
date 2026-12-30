# Teaching programs in OntoG v0.0.2

[简体中文](README.zh-CN.md) · [WD1 namespaces](../../docs/wd1.md) · [Materialized file inventory](sources.tsv)

Read the [address](data/examples/address/address.ontog) first. Three roles connect a province, a city and a district. The two cities named Suzhou keep distinct district vocabularies. The [national outlook](data/text/national/national.ontog) makes one choice between two whole articles. Each article shares bindings across paragraphs and languages.

The four deployments contain 209 definitions in 19 modules. The 13 separate files declare mounts, imports and library pins. Each deployment has its own root. Each block keeps its WD1 header, rows, order and multiplicity.

| Deployment | Start here | Entry and runner | Reference |
|---|---|---|---|
| text · 90 definitions | [Places](data/text/places/places.ontog) | `ontog-wd1 run geo/cn place` | [Province and city](../../demo/place) |
| text | [CVs](data/text/resumes/resumes.ontog) | `cv` · `resume`, `resume-short` | [CVs](../../demo/resume) |
| text | [Local forecasts](data/text/weather/weather.ontog) | `weather` · `weather`, `weather-short` | [Local bulletins](../../demo/weather) |
| text | [National forecasts](data/text/national/national.ontog) | `outlook` · `weather-national`, `winter-outlook`, `summer-outlook` | [National bulletins](../../demo/national) |
| examples · 12 definitions | [Addresses](data/examples/address/address.ontog) | `address` · `address`, `located`, `district-only` | [Cascade and nesting](../../examples/address) |
| examples | [Digit successor](data/examples/next/next.ontog) | `ontog-service run` · `求本位后继` | [Little-endian queue](../../examples/next) |
| programs · 47 definitions | [Arithmetic](data/programs/arithmetic/arithmetic.ontog) · [transitions](data/programs/arithmetic/transitions/transitions.ontog) | `compile_rules` then `ontog-service run` · `求后继`, `求和`, `求差`, `求积` | [Signed decimal integers](../../programs/arithmetic) |
| programs | [Turing machine](data/programs/turing/turing.ontog) · [transitions](data/programs/turing/transitions/transitions.ontog) | Same runners · `寻找个位`, resume with `判断是否读完` | [Decimal tape](../../programs/turing) |
| geometry · 60 definitions | [Altitude](data/geometry/problems/altitude/altitude.ontog) · [tangent](data/geometry/problems/tangent/tangent.ontog) · [chords](data/geometry/problems/chords/chords.ontog) · [rectangle](data/geometry/problems/rectangle/rectangle.ontog) | `ontog-wd1` for laws, `ontog-geo` for questions, solutions and SVG | [Workbook](../../geometry) |

## Build and replay

From the repository root, use a fresh output directory. The Rust dependencies must be available to Cargo.

~~~sh
mkdir -p target/catalog
rustc --edition=2021 -O catalog/layout.rs -o target/catalog/layout
cargo build --release --locked --workspace
python3 catalog/demos/check.py --out target/demos
~~~

If the catalog host build already exists, pass `--bin target/catalog/project/target/release` to use its binaries, libraries and dependencies. The optional `--prepare-only` builds the workbook and queue programs from the modules without loading the reference datasets or checking the inventory. WD1 still enforces the [library pins](data/text/libraries.schemeta) of the text deployment.

~~~sh
d=target/demos
b=target/release
ONTOG_ROOT=$d/wd1/text $b/ontog-wd1 run cv resume 17
ONTOG_ROOT=$d/wd1/text $b/ontog-wd1 run outlook weather-national 42
ONTOG_ROOT=$d/wd1/examples $b/ontog-wd1 reverse address address zh 安徽宿州埇桥区
ONTOG_ROOT=$d/wd1/geometry $b/ontog-wd1 run geometry/chords conditions 42 a=4 b=9 c=3
$b/ontog-service run $d/pairs/next 求本位后继 '991#'
$b/ontog-service run $d/arithmetic 求积 '123,456#'
$b/ontog-service run $d/turing 寻找个位 '/199#'
~~~

The reverse lookup returns one path of mass 1/2. The intersecting chords give `m = 36` and `x = 12`. The queues end at `002`, `56088` and `/200#`. Open `target/demos/bank/index.html` for the bilingual workbook.

## What the replay establishes

- [check.py](check.py) expands the modules and compares all 222 files against the SHA-256 inventory. The text, geometry and programs follow the earlier WD1 migrations. The two small examples add WD1 headers to the repository pairs.
- [bridge.rs](bridge.rs) loads all four deployments through the WD1 reader. It checks all 102 text and example tables against the original pairs. For 12 entries, seeds 0–255 reproduce both languages, the ordered row choices and the final random state. For seeds 0–7 the Chinese, English and joint reverse queries also preserve path membership, count and probability mass.
- The geometry and queue compilers still take pairs. The bridge projects named columns from the expanded modules, preserving the order of records. It checks the geometry input domain 1–99 and places the supplementary angle law before its first use. WD1 solves all 32 exercises. Its bindings match the geometry runner. The entire workbook, including 132 SVG files and the alternate chord drawing, matches the original byte for byte.
- Arithmetic and tape share the [digit tables](data/programs/digits/digits.ontog). The compiler expands finite transition patterns offline. Its 2,806 arithmetic and 298 tape transitions pass reverse checks and match the original compiled files. Nine queue runs check the result and step count. These tests cover the teaching data and documented hosts. The external benchmark dictionaries are separate.
