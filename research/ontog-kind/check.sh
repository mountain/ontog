#!/bin/sh
# Run from the research crate. Only the Git corpus audit needs full checkouts.
set -eu
cd "$(dirname "$0")"
cargo test --locked --release -- --nocapture
if [ -e ../../.git ] && [ -e ../m07/data/source.relation ]; then
    cargo test --locked --release --test framing -- --ignored --nocapture
fi
cargo build --release --locked
bin=target/release/ontog-kind
"$bin" examples page.ontog bulletin.relation 42 headline,zh,en target/out/weather city=hangzhou
"$bin" examples page.ontog station.relation 42 headline,zh,en target/out/station minimum=17 maximum=31
"$bin" examples page.ontog exercise.relation 42 zh target/out/problem leg=5
"$bin" examples page.ontog exercise.relation 42 zh,en,solution-zh,solution-en,svg target/out/geometry leg=5
cmp target/out/problem/zh.txt target/out/geometry/zh.txt
python3 preview.py target/preview.html
