# Namespaces and library imports in WD1

[简体中文](wd1.zh-CN.md) · [Project home](../README.md) · [Language draft](https://github.com/mountain/ontog-spec) · [Library conventions](https://github.com/mountain/ontog-stdlib)

The template still reads like an address.

~~~text
{province:p}{{p}-city:c}{{c}-district:d}
~~~

The [service](service.md) loads a single dataset of paired lines. The [WD1 crate](../wd1/) reads files with a header describing each record and supports multiple namespaces in a deployment. Its command-line tool is `ontog-wd1`. Rust callers can use `ontog_wd1::Bundle::load(path)`. The default interpretation profile ships with the crate.

## Follow a name to a file

In the [example deployment](https://github.com/mountain/ontog-spec/tree/main/conformance/corpus), the weather package imports `province` in `reports/imports.schemeta`. Here is the relevant record with its header.

~~~text
{name:local}｜{name:source}

province
geo/cn/province.vocabulary
~~~

The deployment's `mounts.schemeta` maps `geo/cn` to `labels`. That mount contains `regions/province.vocabulary`. The folder `regions` helps the author organize files. The namespace and filename supply the full name `geo/cn/province.vocabulary`.

A choice of Jiangsu followed by Suzhou selects `geo/cn/jiangsu-suzhou-district.vocabulary`. The province and city keys come from the selected English values. The district table belongs to the same namespace as the province vocabulary, even when the caller has its own city table.

| Path within a mount | Local definition |
| --- | --- |
| `jiangsu-suzhou-district.vocabulary` | `jiangsu-suzhou-district.vocabulary` |
| `districts/jiangsu-suzhou-district.vocabulary` | `jiangsu-suzhou-district.vocabulary` |
| `jiangsu/suzhou/district.vocabulary` | `district.vocabulary` |

The first two rows are alternative locations for one definition. Keeping both causes a duplicate-name error. If an older layout supplied prefixes through directories, rename each file to include the full instance name. The optional [library lock](https://github.com/mountain/ontog-spec/blob/main/spec/libraries.md) covers logical names and exact source bytes. Moving an unchanged file within its mount preserves its digest.

## Run the examples

From the repository root, build the tool. For these examples place a checkout of [ontog-spec](https://github.com/mountain/ontog-spec) beside this repository. Set `ONTOG_ROOT` to the deployment directory. It defaults to the current directory.

~~~sh
cargo build --release --locked -p ontog-wd1
export ONTOG_ROOT=../ontog-spec/conformance/corpus
target/release/ontog-wd1 where weather province
target/release/ontog-wd1 run weather place 42
target/release/ontog-wd1 reverse weather place zh 江苏苏州姑苏区
target/release/ontog-wd1 run proof problem 42 a=4 b=9 c=3
~~~

The lookup shows the full name and source location. With seed 42 this example generates `江苏苏州姑苏区` and `Gusu, Suzhou, Jiangsu`. The reverse query finds one path with mass 1/4. The geometry example imports two product constraints and gives `m = 36` and `x = 12`.

Run the specification's cases against the same executable. The runner supplies a fresh deployment for each case.

~~~sh
python3 ../ontog-spec/conformance/check.py --adapter target/release/ontog-wd1
~~~
