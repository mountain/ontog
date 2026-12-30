# Who decides what happens after a write?

[简体中文](TRANSITIONS.zh-CN.md) · [Default relations](profile/streams.ontog) · [Ports and effects](FLOW.md) · [Tests](tests/flow/transitions.rs) · [Action contracts and preflight](CONTRACTS.md)

This v0.0.2 experiment starts from `8225542`. It changes only the research crate. Existing source files and WD1 syntax stay unchanged.

## Change one fact

In [first.ontog](examples/first.ontog), the final record of `transitions.relation` reads

~~~text
    print
    end-with-lf
    done
    stop
~~~

Change the last field to `collect` to continue after the first line. The same executable, mode name, input port, output port and seed now process the whole stream. The test checks both the output and the unread bytes in the caller's buffered reader. A lower-level device may have read ahead.

~~~sh
cargo build --release --locked
bin=target/release/ontog-kind
printf 'one\r\ntwo\n' | "$bin" flow examples first.ontog
printf 'a\000\000b' | "$bin" flow examples zero.ontog
~~~

The first command with input writes `one` followed by LF. [zero.ontog](examples/zero.ontog) writes `a||b|`. It preserves the empty middle record, accepts arbitrary bytes and finishes an unterminated tail. Both policies are supplied by the caller's source files.

## The interpreter contract

`flow.schemeta` still selects the dataflow relation and the mode. The latter is a key in an ordinary table. The five default blocks are bundled as source and parsed with the existing reader. A block supplied locally or through a sibling import replaces the entire corresponding default table. There is no per-row precedence. To experiment with the standard policies without rebuilding, copy [streams.ontog](profile/streams.ontog) beside an existing flow and import it with a top-level `{streams.ontog}`. Reload the library after editing. The test does this with the original `chunks` key, a three-byte limit and a different exit.

| Table | Meaning |
| --- | --- |
| drivers.schemeta | Mode selects a start state and input and output representations. The pure interface grants no handles. |
| reads.schemeta | Action name, optional delimiter byte, maximum record size including delimiter |
| projections.schemeta | Action name and optional single trailing byte to trim before binding |
| writes.schemeta | Action name and optional byte to append to each output |
| transitions.relation | From state, action, observed event, destination |

For a state \(s\), the relation determines one action \(a(s)\). For every possible outcome \(e\) of that action it determines exactly one successor \(t(s,e)\). One step performs the action **once** and follows its observed event. Scanning alternative rows never repeats I/O or consumes a random choice. The [compiler](src/flow/machine.rs) indexes the relation once per plan. [Execution](src/flow/stream.rs) visits only the path requested. `stop` terminates the path.

| Default | What decides the next step? |
| --- | --- |
| once | Start at projection. After the last publication, stop. No input is touched. |
| chunks | Project one available span of at most 16 KiB. Publish verbatim, then read again. OS read sizes can vary. |
| lines | Accumulate pieces up to 1 MiB. A delimiter permits trimming one CR. A tail at EOF preserves a bare CR. Empty EOF stops without creating a record. |

The three policies use 16 transition records. In the following observed trace, a single Hangzhou request to [broadcast.ontog](examples/broadcast.ontog) produces two publications from one evaluation. These are the four fields reported by `Library::run_io_observed` with the input available in one span.

| from | apply | on | to |
| --- | --- | --- | --- |
| collect | through-lf | boundary | terminated |
| terminated | resolve-without-cr | ready | print |
| print | end-with-lf | more | print |
| print | end-with-lf | done | collect |
| collect | through-lf | eof | stop |

The callback receives completed steps, without retaining history. Bindings and projected values belong to a single evaluation. Resolve every requested sink in occurrence order before publishing any of them. A later constraint failure suppresses that record. A failed write may have published a prefix and is never replayed. The random generator advances across evaluations. Neither plan checking nor event routing draws from it.

## How small is the native boundary?

Only the host reader and writer cross the external boundary. There are **three** Rust action families in this driver.

* Get takes one available read or one bounded span through a byte. It reports piece, boundary, tail or eof as applicable.
* Resolve calls the existing pure evaluator, checks the representation and stages the ordered output queue. It reports ready.
* Put writes one value and flushes the writer. It reports more or done.

Rust also implements byte scanning, one-byte trimming and suffixes, UTF-8 checks, a 16 MiB host input ceiling, the event vocabulary, resource validation and fail-stop errors. The profile cannot add a new action family. It cannot express arbitrary parsers, speculative effects or rollback. Counting physical lines including comments and blanks, `src/flow` grew from 524 to 839, including 273 for the loader, index and checks. No Rust branch dispatches on any of the three strategy names. Minimality remains open.

Before granting effects the checker explores reachable pairs of state and resource status. A queued resource carries the exact number of remaining sinks. This matters for a two-output, input-free program where a first write takes the more edge, a second write returns to projection, yet the first write's done edge would halt. The regression test accepts the one-output version and refuses the two-output cycle before any write. Input cycles require a consuming read, or progress towards draining the finite queue. This does not guarantee that a blocking device responds.

## Checks and cost

`sh check.sh` runs 29 regular tests and the CLI probes. The optional full-checkout framing audit passed for 908 source bodies under a neutral name in both layouts. Twelve historical uppercase names still fail WD1 N1 as expected. The regular tests include 10,000 seeds each for weather and geometry against split WD1 sources, a 10,000-record continuous RNG comparison, fragmented input, failure boundaries and malformed graphs. The [CLI differential](tests/transition_diff.py) compared 57 cases to the previous release-mode binary, including 9 expected errors. Exit success or failure and 767,415 stdout bytes agreed. It does not compare diagnostic wording.

Linux, Rust 1.89.0, release, seed 42. [Wall times](reports/transition-time.tsv) include spawn, loading, execution and regular-file I/O. One warm-up pair was discarded. Order alternated over 21 pairs for the diagram and 11 for each other task. The script also compares every output byte.

| Workload | Previous median, ms | Relation median, ms |
| --- | ---: | ---: |
| One SVG | 3.337 | 3.700 |
| Echo 16 MiB | 20.723 | 20.993 |
| 10,000 geometry lines | 571.405 | 576.285 |
| 10,000 weather requests | 795.378 | 788.352 |

The samples vary too much to infer small speed differences. The [old](reports/transition-old-memory.tsv) and [new](reports/transition-new-memory.tsv) child VmHWM probes use a single process per program and version with synchronous 4 KiB exchanges. At each of 1, 16 and 64 MiB the readings in KiB were 2,516 and 2,796 for echo, 2,728 and 2,832 for the double relay. These are whole-process observations. They cannot isolate allocation cost or bound arbitrary projections.

~~~sh
# In the offline replay, after running verify.sh from the archive root
cd research/ontog-kind
old=../baseline/target/release/ontog-kind
new=target/release/ontog-kind
python3 tests/transition_diff.py "$old" "$new"
python3 tests/transition_bench.py "$old" "$new"
python3 tests/stream_memory.py "$old"
python3 tests/stream_memory.py "$new"
~~~

A useful next experiment is to move the relation between an action, its incoming resources, its possible events and its outgoing resources into ordinary facts. Keep an independent check that the resulting contract matches actual reads and writes. A program must never be able to grant itself a new handle by editing a table.
