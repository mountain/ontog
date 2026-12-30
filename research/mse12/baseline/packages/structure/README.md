# structure

[简体中文](README.zh-CN.md) · [Rules](data/operations.relation) · [Tests](../../checks/rules.py) · [Rust API tests](../../tests/operations.rs)

In a WD1 name such as `items.stack`, the kind selects a reading. The header describes fields. The reading is itself a one-row relation. It binds five roles to names in the operation relation in the reading's own namespace.

| Reading | load | scan | find | write | remove |
|---|---|---|---|---|---|
| [list](data/list.relation) | append | first | first | append | take |
| [set](data/set.relation) | add | first | member | add | discard |
| [map](data/map.relation) | insert | first | lookup | put | delete |
| [stack](data/stack.relation) | push | top | top | push | pop |

Each [operation](data/operations.relation) selects a row and says what happens on a hit and on a miss. WD1 writes a multi-field record vertically. For example, the following extract says that an existing key can be revised while a new one can be appended.

~~~text
{operation:name}｜{selector:select}｜{effect:hit}｜{effect:miss}

put
key
replace
append
~~~

The finite evaluator resolves names once per deployment. It supports endpoints (`first` and `last`), the whole `row` and a `key` projection. Read and erase use `yield` and `remove` on a hit, `none` on a miss. A write can `append`, `keep`, `replace` or `reject` on a hit, and `append` or `reject` on a miss. Loading accepts append on a miss and disallows replacement. Keyed inputs can reject duplicates or retain the first one. A keyed write cannot append on a hit. These constraints let the reader keep physical offsets in the source. To define a new policy, name a legal combination, then reference it in a reading. The tests add `remember` and `revise` using the same executable. They also query the operation rows as ordinary facts.

## Reading a source

Import [parts](data/parts.schemeta) and [readings](data/readings.schemeta) as [primitives](../primitives/data/imports.schemeta) does, or import the individual readings through a [combined registry](../logic/finite/data/). An unextended WD1 reader sees physical facts in all four files. The finite evaluator builds a view. It retains the first occurrence of each complete row in a set, before any projection. A stack is stored bottom to top. Source traversal never changes a row. A key role named `key` is the default for a map. Explicit [key roles](../../examples/queries/data/keys.schemeta) override that default in declaration order. String comparisons are exact. A full map key uses binary search. With a partial or inverse key, a cursor filters in scan order. Input uniqueness is checked at program load. List and stack traversal needs only an offset.

## Operating on a working copy

~~~rust
let mut cities = p.collection("numbers", "cities.map")?;
let key = ["jiangsu", "Suzhou"];
let r = vec!["jiangsu".into(), "Suzhou".into(), "苏州市".into()];
assert!(cities.insert(r.clone()).is_err());
cities.write(r)?;
assert_eq!(cities.find(&key).unwrap()[2], "苏州市");
assert_eq!(cities.remove(&key).unwrap()[2], "苏州市");
assert_eq!(cities.find(&["anhui", "Suzhou"]).unwrap()[2], "宿州");
~~~

`Program::collection` constructs a detached working copy in storage order, including any load-time filtering. The copy has the same rules as the source. `insert` uses the load rule, `write` uses the update rule. Both return whether a write occurred. `find` and `remove` accept the key tuple, the full row, or `&[]` for an endpoint. No match yields `None`. The public table reference is read-only. Use `Program::bundle()` to inspect the immutable deployment. Mutable working copies use linear scans for keyed access. Their cost is distinct from the indexed immutable source. The live machine starts from empty prototypes.
