# Programming with relations

[简体中文](README.md) · [Project home](../README.en.md) · [Arithmetic](arithmetic/README.en.md) · [Tape machine](turing/README.en.md)

“Zhejiang” selects a table of cities. In the same way, `求本位后继` (“increment this digit”) selects a table of digit successors. Each answer also names the relation to solve next, so one lookup leads to another.

| Start here | What to try |
|---|---|
| [Successor in four tables](../examples/next/) | Follow a relation name to the next table |
| [Integer arithmetic](arithmetic/README.en.md) | Build addition and multiplication from carries and borrows |
| [Tape machine](turing/README.en.md) | Use the same interpreter to move a head, read and write digits and extend a tape to the left |

## Run the examples

Run these commands from the repository root. Both output directories must be new. After editing the source tables, choose fresh output directories to compile again. The Chinese relation names are literal inputs to the programs.

~~~sh
cargo build --release
target/release/compile_rules programs/arithmetic target/arithmetic
target/release/compile_rules programs/turing target/turing

target/release/ontog-service run target/arithmetic 求和 '123,456#'
target/release/ontog-service run target/arithmetic 求积 '123,456#'
target/release/ontog-service run target/turing 寻找个位 '/199#'
~~~

Addition, multiplication and the tape machine return `["ok","结果","579","107"]`, `["ok","结果","56088","299"]` and `["ok","结果","/200#","47"]`, respectively. The final string counts the queue steps in that run.

## Read a transition

Start by tracing four characters. This entry point reads and writes units first, then tens and hundreds. It represents 199 as `991#` and 200 as `002`.

~~~sh
target/release/ontog-service trace examples/next 求本位后继 '991#'
~~~

| Current relation | Take from front | Next relation | Append to back | Queue after step |
|---|---|---|---|---|
| 求本位后继 | 9 | 求本位后继 | 0 | `91#0` |
| 求本位后继 | 9 | 求本位后继 | 0 | `1#00` |
| 求本位后继 | 1 | 保留高位 | 2 | `#002` |
| 保留高位 | # | 结果 | Empty string | `002` |

Each step consumes one character and appends at most two. `保留高位` means “keep the higher digits”. `结果` (“result”) halts the program with the answer left in the queue. To see where a step came from, run a reverse lookup on the two-line template.

~~~sh
target/release/ontog-service reverse examples/next dispatch zh '求本位后继｜1'
~~~

The second column of the [relation table](../examples/next/relation.txt) supplies the key `successor-of-digit`. The [dispatch template](../examples/next/dispatch.txt) `{relation:r}｜{{r}-rule:t}` selects [successor-of-digit-rule.txt](../examples/next/successor-of-digit-rule.txt), where `1` maps to `保留高位｜2`.

## Write and verify a program

The arithmetic and tape examples group recurring local rules into source templates. `compile_rules` expands them into the same structure as the four-table example.

- `relation.txt` lists relation names and their English keys. The interpreter reserves the final state `结果`.
- `*-patterns.txt` contains pairs of lines with slots. The first line reads `current relation｜input character`. The second reads `next relation｜string to append`. A shared slot uses the first and second columns of a single entry on the respective lines.
- `*-facts.txt` provides individual transitions, such as the rule for a carry past the leading digit.
- The remaining tables supply the possible values for slots. Each defined combination of relation and input character must have a unique answer.

The compiler enumerates the finite combinations of slots within each rule and checks each transition by ordinary reverse lookup. Execution follows one path determined by the input. A missing required transition raises an error. When the step budget runs out, the program returns `未完成` (“unfinished”), the current relation, the remaining queue and the steps used. You can resume from that state. See [running the tape machine in stages](turing/README.en.md#pause-and-resume).

From the repository root, `cargo test --test programs` recompiles both sets of source tables and checks signed arithmetic, tape contents, head positions and resumed execution.
