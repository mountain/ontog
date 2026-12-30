# OntoG local read-only service

[简体中文](service.zh-CN.md) · [Project home](../README.md) · [Template guide](templates.md) · [Demo guide](../demo/README.md)

## Starting the service

Build from the repository root. This example uses the bundled `demo/`. The directory you pass determines which vocabularies, relations and templates are available. The service loads and compiles the directory before it starts listening. Restart to pick up changes.

~~~sh
cargo build --release --locked --bin ontog-service
target/release/ontog-service serve demo
~~~

The first line prints the listening address. The default is `127.0.0.1:0` with VarInt + Bytes, which lets the operating system pick a port. To choose the port and protocol explicitly, run one of these commands.

~~~sh
target/release/ontog-service serve demo 127.0.0.1:8731 var
target/release/ontog-service serve demo 127.0.0.1:8731 net
target/release/ontog-service serve demo 127.0.0.1:8731 resp
~~~

This version is intended for trusted local processes. Connections share a read-only engine and have independent random generators. Each connection gets one thread. The server accepts up to 64 concurrent connections and closes excess connections. Reads and writes have a timeout of 120 seconds each. TLS, authentication, live updates and resource isolation are unavailable.

## Index policy and optional snapshots

~~~sh
cargo build --release --locked --bin build_case --bin ontog-service
target/release/build_case demo data.ogi
target/release/ontog-service serve-snapshot data.ogi 127.0.0.1:8731 var
~~~

`serve` loads a directory recursively using a temporary snapshot. `serve-snapshot` opens a local, precompiled `ONTOG03` snapshot. `build_case` prints the compilation time in microseconds. Use snapshots from a trusted compiler and keep them read-only. Never overwrite a memory-mapped file in place. Rebuild and restart after changing the vocabulary. Both modes use the same protocols and query semantics. The snapshot holds two hash indexes for each physical table. Demand counters and combined indexes live only for the lifetime of the current `Engine`.

A family consists of the distinct physical child tables selected by a given parent and child suffix. Let M be their count and N the total number of physical rows across them. Count a child table once even if several parent rows point to it. Templates using the same parent and suffix share the family. The `ONTOG_INDEX` environment variable sets the policy for the engine.

| Value | Behavior |
|---|---|
| `auto` (default) | Stay in mapped mode if M ≤ 4 or N exceeds the range of a `u32`. Otherwise build both language indexes at startup if M ≥ 512 and ⌊N/M⌋ ≤ 256. For all other families, track recent demand. |
| `mapped` | Use the existing per-table hash indexes alone. |
| `eager` | Build combined indexes for both languages of every family at startup. Each family's rows must fit in 32-bit row IDs. |

The threshold for an on-demand build is `ceil(N / (4 × (M − 2)))`, clamped to the range 8–4096. Demand is independent for Chinese and English. The engine's monotonic clock divides time into 30-second intervals. On a new request, halve the previous score once per elapsed interval, rounding down, then add one. A single `reverse` counts at most once per family and language. `related` counts the direction it probes. A `draw` or a statistics request adds nothing.

For N ≤ 1024, the call that reaches the threshold builds the index directly. A single worker thread per engine handles larger builds with up to 16 queued tasks. If the queue is full, queries continue on the existing indexes and a later request can retry. Each language's index becomes available independently, at most once per engine. It stays in memory until the engine exits and is lost on restart.

In Rust, `Engine::open` and `Engine::from_dir` use automatic mode. To set a policy, call `Engine::open_with_policy` or `Engine::from_dir_with_policy` with `IndexPolicy::Auto`, `IndexPolicy::Mapped` or `IndexPolicy::Eager`. The `Engine::index_stats()` method corresponds to the `index-stats` command below.

## Commands

Every request and response frame is an ordered sequence of UTF-8 strings, including seeds, counts and probabilities. Requests allow up to six fields including the command. The table uses spaces to separate fields. Text containing spaces is still one field. Omit shell quotes on the wire.

| Request | Response |
|---|---|
| `ping` | `ok pong` |
| `index-stats` | `ok` followed by 11 strings per family and language in the order given below |
| `stats` | `ok tables TABLE_COUNT rows PAIR_COUNT templates TEMPLATE_TABLE_COUNT relations RELATION_COUNT` |
| `draw TABLE [DECIMAL_SEED]` | `ok ZH EN` |
| `reverse TABLE LANG TEXT [EN_TEXT]` | `ok DERIVATIONS MASS ZH EN` followed by three strings per outer binding, `SLOT ZH EN` |
| `related SOURCE LANG TEXT [EN_TEXT] TARGET` | `ok COUNT` followed by two strings per result, `ZH EN`. The alias `neighbors` also works. |

Each `index-stats` group gives the parent table or parent suffix, child suffix, language, state, child table count, row count, threshold, requests before publication, bytes of published index arrays, build time in nanoseconds and build attempts. States are `mapped`, `adaptive`, `building` and `compact`. A zero threshold means demand tracking is off. The pre-publication counter covers on-demand families only and never decays. The running TCP service retains the demand score and indexes across calls. The score itself is absent from the statistics. Each CLI invocation starts a fresh engine and shows only the startup state.

Use `zh` or `en` with one text field. With `both`, supply Chinese first and English second. A reverse lookup of a template needs the full text. For `related`, you can swap source and target to follow a relation in either direction.

A seeded `draw` starts a separate `PyRandom` at that seed and leaves the connection's default random sequence untouched. Without a seed, sampling continues from the generator initialized when the connection opened.

The probability mass in a `reverse` reply sums all matching derivations and is an exact fraction or integer. If several match, the reply includes the first derivation's bilingual result and bindings. A miss yields `ok 0 0` for `reverse` or `ok 0` for `related`. Invalid arguments and unknown tables return `err DESCRIPTION`. You can continue sending commands on that connection.

## Local command line

Put the directory after the command name for a single local call. The CLI-only views `render` and `explain` break text into paragraphs at the fullwidth vertical bar `｜`. The latter also shows both source lines, the file and the first line number of each choice. Local `draw` and other query commands print a JSON array of strings. TCP uses the selected framing protocol.

~~~sh
target/release/ontog-service stats demo
target/release/ontog-service render demo weather 42
target/release/ontog-service explain demo resume 42
target/release/ontog-service draw demo place 42
target/release/ontog-service reverse demo place en 'Suzhou, Anhui'
target/release/ontog-service related demo city zh 杭州 province
target/release/ontog-service related demo sky zh 北风增强 high
~~~

## Framing and interoperability

| Option | Encoding |
|---|---|
| `var` | Field count, then each field's byte length and raw bytes. Use the shortest unsigned LEB128 encoding for counts and lengths. |
| `net` | Encode each field as a netstring, concatenate them and wrap the result in one outer netstring. |
| `resp` | A RESP2 array of non-null bulk strings. |

One port serves one protocol. Clients may pipeline independent frames. Replies arrive in request order on each connection. Each input frame may be at most 1 MiB. Output is limited to 65,536 fields and 32 MiB, counting 16 reserved bytes for each field and another 16 for the frame header. An undecodable frame closes the connection.

Run `python3 tools/check_server.py` to test all three protocols independently on a temporary directory. Its `pack` and `unpack` functions need no third-party Python packages. With `demo/` already running on `var`, try the following from the project root. Substitute the port printed on startup.

~~~python
import socket
from tools.check_server import pack, unpack

with socket.create_connection(("127.0.0.1", 8731)) as s, s.makefile("rb") as f:
    requests = [["ping"], ["related", "city", "zh", "杭州", "province"]]
    s.sendall(b"".join(pack("var", req) for req in requests))
    for req in requests:
        print(unpack("var", f))
~~~

Expect `['ok', 'pong']` followed by `['ok', '1', '浙江', 'Zhejiang']`.

## Startup checks

Run `target/release/ontog-service stats demo` to check the directory before listening. Dynamic selection looks up the English value in the parent row. For instance, `Zhejiang` selects `zhejiang-city.txt`. If the English name is missing, a legacy Chinese filename works at this first level. Further selections require all ancestor keys in the filename, as in `jiangsu-suzhou-district.txt`. Loading fails if both filenames exist, distinct parent entries claim the same derived name or a referenced child table is missing. A selector resolves the English name automatically. To query a child table directly, give its full name without the extension.

The loader recognizes `.txt`, `.ontog` and `.article` files and ignores symbolic links. Each table takes its name from the filename without the extension. The service rejects duplicate names across the entire dataset, even in separate subdirectories. If you relied on directory names to supply prefixes, put those prefixes in the filenames, rebuild any saved snapshots from source and restart the service. Existing snapshots retain the names recorded at compilation.

## Cascading selections

Start this separate example with `target/release/ontog-service serve examples/address`. Send the fields shown below.

~~~text
draw address 42
reverse address zh 江苏苏州姑苏区
reverse district-only zh 埇桥区
related city en Suzhou district
related district zh 姑苏区 city
~~~

`related` follows one edge between adjacent levels. If the same value appears on several branches, it returns their union with duplicates removed. Use `reverse` on a template to check a complete path. The `district-only` template hides the province and city in its text. Reverse lookup still recovers those bindings and the probability mass.

## Relation-driven execution

A program puts a single template pair in `dispatch.txt`, with `{relation:r}｜{{r}-rule:t}` on each line. This exact shape activates execution, including the slot names `r` and `t`. Other templates keep their ordinary sampling and reverse lookup behavior. In the two-column `relation.txt`, the first column gives unique labels. The compiler derives rule filenames from the English keys in the second column. Refer to the next relation by its exact first-column label. Reserve `结果` for the terminal state and leave it out of the vocabulary. The fullwidth vertical bar `｜` in a pair is ordinary text to the template parser. The executor uses it to separate fields.

| Request | Response fields |
|---|---|
| `program-stats` | `ok relations COUNT transitions COUNT table_bytes BYTES` |
| `run RELATION QUEUE [BUDGET]` | `ok 结果 FINAL_QUEUE STEPS` or `ok 未完成 NEXT_RELATION CURRENT_QUEUE STEPS` |
| `trace RELATION QUEUE [BUDGET]` | Same reply, then three fields per step giving the previous relation, the character read and `NEXT_RELATION｜TEXT_TO_APPEND` |

Each step consumes one Unicode scalar value from the front of the queue. The dynamically selected rule table specifies zero, one or two scalar values to append. An undefined transition or an empty queue when another step is needed causes an error. The input queue is literal text. Budgets travel as strings. For `run` the default is 1,000,000 steps and the maximum is 10,000,000. For `trace` the default is 2,048 and the maximum is 8,192. Both the network and CLI require at least one step. Trace log field contents are limited to 16 MiB in total. Network framing limits also apply. For an unfinished run the server returns an error if the queue and next relation together exceed 1 MiB of UTF-8 after adding a 256-byte allowance. Use the local Rust API for larger computations.

Start the [digit successor example](../examples/next/) with `target/release/ontog-service serve examples/next`. Send `run 求本位后继 991# 2` to get `ok 未完成 求本位后继 1#00 2`. Then send `run 求本位后继 1#00 2` to get `ok 结果 002 2`. These calls take four steps in total. To resume you need the same vocabulary version, the relation and the queue. The server stores no computation between calls. Results can contain empty strings, so use the field lengths when reading replies.

`Engine::program()?.run(entry, word, budget)` executes with pre-resolved child tables. `Program::interpret` calls ordinary reverse lookup at each step. `Engine::memoized_feedback()?` gives the caller a cache that runs ordinary reverse lookup only on the first encounter with each relation and character pair. These last two methods support comparison tests. The cache and general reverse lookup can reuse existing indexes. `Program::verify` checks each compiled transition against ordinary reverse lookup. The byte count in `program-stats` covers transition vector capacity and row descriptors. It excludes vocabularies, names, hash tables, allocator overhead and the execution queue. The `relations` field in `stats` counts explicit relations and dynamic table families together.
