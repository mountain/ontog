# Writing your first vocabulary and template

[简体中文](templates.zh-CN.md) · [Project home](../README.md) · [Demo guide](../demo/README.md) · [Service reference](service.md)

The smallest unit of knowledge in OntoG is a pair of strings. A pair might give the Chinese and English names of a city, a digit and its successor, or a drawing instruction and an SVG element. The file gives a name to the kind of pair it contains.

## Start with four files

From the repository root, build the program and create an empty directory for this exercise. Keep it separate from the bundled `demo/`.

~~~sh
cargo build --release --locked --bin ontog-service
mkdir -p target/first-tables
~~~

Save these four files under `target/first-tables/`. Use UTF-8 and write each pair on two lines, with one blank line between records. The filename without its extension is the table name.

`province.txt`

~~~text
浙江
Zhejiang

江苏
Jiangsu
~~~

`zhejiang-city.txt`

~~~text
杭州
Hangzhou

绍兴
Shaoxing
~~~

`jiangsu-city.txt`

~~~text
南京
Nanjing
~~~

`where.txt`

~~~text
{{p}-city:c}位于{province:p}。
{{p}-city:c} is in {province:p}.
~~~

Generate a sentence and inspect its sources, recover the Chinese sentence from the English one, or look up cities in Zhejiang.

~~~sh
target/release/ontog-service explain target/first-tables where 42
target/release/ontog-service reverse target/first-tables where en 'Shaoxing is in Zhejiang.'
target/release/ontog-service related target/first-tables province zh 浙江 city
~~~

Add a city to its province's table and run the commands again. The template and code can stay as they are. Keep vocabulary pairs and templates with slots in separate files. Both `.txt` and `.ontog` work. Subdirectories only organize files. Moving `zhejiang-city.txt` into `places/` keeps its name `zhejiang-city`. A file named `zhejiang/city.txt` defines `city`. A second `city.txt` anywhere in this dataset would cause a duplicate-name error. See [the WD1 guide](wd1.md) for projects with multiple namespaces.

## Reading slots

| Syntax | Meaning |
|---|---|
| `{city}` | Make an independent choice. Anonymous slots of the same type pair up in order of occurrence on each line. |
| `{province:p}` | Choose a pair from `province` and name it `p`. Repeating the same named slot of the same type in this rule reuses that pair. |
| `{{p}-city:c}` | Select a city table using the English key of `p`, then choose a pair and name it `c`. |
| `{{c}-district:d}` | Continue to a district table using `c` and the path of its ancestors. |
| `{{{province:p}-city:c}-district:d}` | Show only the district. The hidden province and city still contribute to constraints, probabilities and reverse lookup. |

The two lines may put the slots in different orders. They must use the same set of slots. Each subtemplate has its own scope. A parent cannot refer to a binding inside its child. Ordinary template references may span at most four edges. One expression can nest up to three brace levels. A cascade of separate selections can go further. Template references and table selection dependencies must be acyclic. For repeated computation, use [an explicit queue and a step budget](../programs/README.md).

An English key keeps ASCII letters and digits, lowercases the letters and folds runs of separators into a single hyphen between words. Both the parent and child tables used for dynamic selection contain plain vocabulary entries. The full English path distinguishes 苏州 in Jiangsu from 宿州 in Anhui. Although both cities are called Suzhou in English, each has its own district table. Try the [address example](../examples/address/).

~~~sh
target/release/ontog-service explain examples/address district-only 42
target/release/ontog-service related examples/address city en Suzhou district
target/release/ontog-service reverse examples/address address zh 江苏苏州姑苏区
~~~

## Long documents

In an `.article` file, each pair is a paragraph. At load time, OntoG joins the first lines with the fullwidth vertical bar `｜` and does the same with the second lines. The result is one ordinary template pair. All paragraphs share bindings, so the headline may use a value whose source slot appears later in the story. Reserve `｜` for the loader. Give each article its own file and use a regular template table to choose among articles, as in the [national weather demo](../demo/national/weather-national.txt).

`render` shows bilingual paragraphs and `explain` adds the source of each choice. `draw` returns the raw strings. To look up a document with `reverse`, pass the complete raw fields, including the separators. The engine accepts Chinese, English or both. It returns the number of matching derivations, their exact probability mass and bindings for the first derivation. Matching is exact.

## Why Nanjing is twice as likely as Shaoxing

In the first example, each province has probability 1/2. Zhejiang offers two cities and Jiangsu offers one. Nanjing therefore has probability 1/2 and Shaoxing has probability 1/4. Generation follows only the selected branch. Duplicate rows still occupy separate positions in a draw. Reverse lookup sums the probabilities of all compatible derivations. If there are several, Rust callers can use `Forest::sample` to sample from the conditional distribution. Row order, the number of choices and the order in which slots are first bound can all change the output for a fixed seed.

## When to list facts separately

For a many-to-many relation between two existing tables, add `rel-X.txt` and `facts-X.txt`. The first holds a single template pair whose two distinct leaf types share a named role. The second lists bilingual facts matching that template. Suppose separate `school` and `major` tables already contain the following entries. Add these two files.

`rel-study.txt`

~~~text
{school:row}开设{major:row}。
{school:row} offers {major:row}.
~~~

`facts-study.txt`

~~~text
拾光学院开设地图学。
Shiguang College offers Cartography.
~~~

At load time, bilingual reverse lookup identifies both endpoints of every fact. Sampling starts with a left-hand row that has neighbors, then chooses among its neighbors. The [résumé demo](../demo/resume/resume.article) lets the school select a table of majors directly. This works well when schools maintain separate lists. A single slot cannot participate in both methods at once.

## Using OntoG from Rust

The root package already depends on the `ontog` crate in `core/`. Save this program as `examples/inspect.rs` and run it from the repository root. It reads the bundled `demo/` independently of the four files from the first exercise.

~~~rust
use ontog::{Engine, PyRandom};

fn main() -> std::io::Result<()> {
    let e = Engine::from_dir("demo")?;
    let id = e.id("place")?;
    let ([zh, en], trace) = e.traced(id, &mut PyRandom::new(42));
    let answers = e.reverse(id, Some(&zh), Some(&en))?;
    assert!(answers.has(&trace));
    for choice in e.explain(id, &trace) {
        println!("{} {} {:?}", choice.table, choice.line(), choice.source);
    }
    Ok(())
}
~~~

~~~sh
cargo run --release --locked -p ontog-service --example inspect
~~~

Use `draw` for generation alone. Tracing also records the path of choices. Pass `render`, `bindings` and `explain` a path from the same engine and table.
