# Geometry exercises

[简体中文](README.zh-CN.md) · [Project home](../README.md) · [Drawing in templates](PROJECTIONS.md)

The workbook opens in English. Choose **中文** for Chinese or **Bilingual** for both languages.

A student can read a question in Chinese or English, or take the measurements directly from the diagram. A teacher can reveal auxiliary lines with each step of the solution. An author can open the layers and constraints to trace a length through the wording, the equations and the drawing.

## Generate a workbook

Run these commands from the repository root.

~~~sh
cargo build --release --locked -p ontog-geo
target/release/ontog-geo list
target/release/ontog-geo --out target/lesson bank
~~~

Open `target/lesson/index.html` in a browser. Choose **English**, select **Chords** and check **Read values from diagram**. Use the labels 4, 9 and 3 to find PD, then step through the solution. **Alternate diagram** changes the angle of intersection while preserving the length relation. **Templates** shows the source used to generate the exercise.

| Family | Command name | Given | Find |
|---|---|---|---|
| [Altitude to the hypotenuse](templates/altitude) | `altitude` | AD, DB | CD |
| [Tangent and secant](templates/tangent) | `tangent` | PA, PB | PT |
| [Intersecting chords](templates/chords) | `chords` | PA, PB, PC | PD |
| [Diagonal of a rectangle](templates/rectangle) | `rectangle` | AB, BC | AC |

Each family has eight examples. `bank` reads the inputs from each family's [samples.txt](templates/chords/samples.txt). Use `one` to supply values or `sample` to draw an exercise with a seed. The `zh`, `en` and `both` commands recover the family and numbers from the exact, complete question in one or both languages. The following commands produce an exercise with answer 91 cm, a random exercise and one with answer 12 cm.

~~~sh
target/release/ontog-geo --out target/rect one rectangle 84 35
target/release/ontog-geo --out target/random sample 42
target/release/ontog-geo --out target/back en 'Chords AB and CD intersect at P inside a circle. Given PA = 4 cm, PB = 9 cm and PC = 3 cm, find PD.'
~~~

### Share questions

**To give students the questions alone, share only `student/`.** This directory contains the initial diagrams and `questions.jsonl`. A question mark stands for the unknown length. Intermediate diagrams go in `step1/` and `step2/`. The `answer/` directory holds the final diagrams and bilingual solutions in `solutions.jsonl`. Both `bank.json` and the offline viewer `index.html` include answers and source templates.

Output goes to `target/lesson` under the current working directory by default. A new run overwrites files with the same names and leaves other files in place. Use a separate directory for each workbook to keep older diagrams out of the new set.

## Trace a length through an exercise

In the chords example, `{n:a}`, `{n:b}` and `{n:c}` are given lengths. The unknown is `{n:x}`. Read the [question](templates/chords/q.txt), then look for two relations in the [constraints](templates/chords/law.txt).

~~~text
{n:a} 与 {n:b} 的积为 {n:m}。
{n:a} × {n:b} = {n:m}

{n:c} 与 {n:x} 的积为 {n:m}。
{n:c} × {n:x} = {n:m}
~~~

Each pair describes one product in words and symbols. Both lines share their bindings. OntoG matches the two lines together against the [product table](dictionary/product.txt) to recover three arguments in order. The first relation gives a product of 36 from 4 and 9. The second uses 3 and 36 to solve for 12. If the division leaves a remainder, the generator rejects those inputs.

The [construction](templates/chords/construction.txt) uses the same lengths to position the points, then checks that they lie on one circle. The first step calls for drawing AC. The [first auxiliary layer](templates/chords/figure/30-1.txt) contains this pair.

~~~text
连接 {p:A} 与 {p:C} 作辅助线。
<path d="M{p:A} L{p:C}" stroke="#1b3548" stroke-width="2.2" stroke-dasharray="7 6"/>
~~~

The first line names the points to connect. The second uses their canvas coordinates. In `30-1.txt`, 30 sets the stacking order and 1 makes the layer appear at the first solution step. Rename it to `30-2.txt` to delay the whole layer by one step. To delay just one line, move its pair to a separate file and update the [solution text](templates/chords/steps.txt). See [SVG slots and layers](PROJECTIONS.md).

## Add an exercise family

Copy an existing family first. This custom collection contains one family called `diagonal`.

~~~sh
mkdir -p target/my-templates
cp -R geometry/templates/rectangle target/my-templates/diagonal
target/release/ontog-geo --templates target/my-templates --out target/test-book one diagonal 12 5
~~~

Start with a new title or wording, then change the length relations and construction. Each UTF-8 file holds pairs of lines separated by a blank line. The `--templates` option reads immediate subdirectories and takes the family name from each directory name. Names may contain letters, digits, Chinese characters, hyphens and underscores. Give each family a distinct question. A reverse lookup fails if two families can explain the same question.

If you move the executable, use `--assets PATH` to specify the geometry directory containing `dictionary/`, `paper.txt` and `templates/`. The default is the `geometry` source directory recorded at build time.

| File in a family | Contents |
|---|---|
| `title.txt`, `q.txt`, `read.txt` | One Chinese–English pair per file for the title, question with givens and question that asks the reader to use the diagram, respectively |
| `target.txt` | Two identical lines, e.g. `PD = {n:x}` |
| `samples.txt` | Each example repeats the same line of integers twice, in the order the input slots first appear in the Chinese question |
| `law.txt` | Integer relations and conditions such as ratios and ranges |
| `construction.txt` | Ordered instructions to construct points, check geometry and set the canvas transform |
| `steps.txt` | One bilingual pair for each solution step |
| `figure/ORDER-STAGE.txt` | Drawing instructions paired with SVG fragments. Stage 0 is the student diagram. Layers stack in lexicographic filename order |
| `order.txt` | Optional sort key, one integer repeated on two lines |
| `defaults/PARAMETER.txt` | Optional drawing parameter such as the angle of intersection, repeated on two lines |
| `alternates/PARAMETER.txt` | Optional pairs of identical lines, each listing the givens followed by a replacement parameter. Only the drawing may change. The question, steps and answer must stay the same |

## Capabilities and limits

The [relation tables](dictionary) provide readable forms for 16 basic operations. Each constraint must match exactly one operation. You can add synonyms in the tables and combine existing constructions in new family files. A new geometric primitive requires an extension to the [math operations](src/math.rs) or [drawing projections](src/paint.rs).

| Operations | Meaning |
|---|---|
| `product`, `sum`, `square` | Multiply, add or square positive integers. Solve for a missing value when enough inputs are known. Square roots must be positive integers |
| `range`, `ratio` | Inclusive integer intervals and percentage bounds |
| `xy`, `move`, `mid` | Set a point by coordinates, direction and distance, or midpoint. On the canvas, 0° points right and 90° points down |
| `center`, `cross` | Circumcenter of three points and upper intersection of two circles |
| `perp`, `parallel`, `dist`, `equidistant` | Check perpendicularity, parallelism, distance or equal distances |
| `fit`, `fitbox` | Center the view on an anchor or bounding box, then scale uniformly and translate |

The examples ask for one positive integer length in centimetres. Input lengths range from 1 to 99. The solver propagates integer relations to obtain the values, then uses floating-point geometry to construct and check the diagram. Authors supply the geometric reasoning, proof text and label placement. Load only trusted templates. SVG fragments pass directly into the output.

Random generation chooses a family uniformly, then independently draws inputs within that family's domain for up to 50,000 attempts. Both direct and random generation work without enumerating the entire collection. The separate `audit` command exhaustively checks the bounded domains and writes one JSON line to standard output for each admissible input tuple. Consider the number of combinations before adding more input dimensions.

Run `cargo test --locked -p ontog-geo` from the repository root. The tests independently compute length ratios from the exported SVG coordinates. They check the givens, target labels, timing of the answer, bilingual reverse lookup and invalid inputs. They also verify that adding a directory can introduce a new family without changes to Rust.
