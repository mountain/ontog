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
python3 tests/echo_cli.py
printf '3\n6\n5\n8\n' | "$bin" flow examples lines.ontog > target/areas.txt
printf '25\n100\n169\n289\n' | cmp - target/areas.txt
"$bin" flow examples diagram.ontog 42 > target/figure.svg
python3 -c 'import xml.etree.ElementTree as ET; assert ET.parse("target/figure.svg").getroot().tag == "{http://www.w3.org/2000/svg}svg"'
printf 'one\r\ntwo\n' | "$bin" flow examples first.ontog > target/first.txt
printf 'one\n' | cmp - target/first.txt
printf 'a\000\000b' | "$bin" flow examples zero.ontog > target/zero.bin
printf 'a||b|' | cmp - target/zero.bin
if [ -n "${ONTOG_BASELINE:-}" ]; then
    python3 tests/transition_diff.py "$ONTOG_BASELINE" "$bin"
fi
for example in complete broadcast multimodal; do
    "$bin" check examples "$example.ontog"
done
if "$bin" check examples double.ontog >target/double.out 2>target/double.err; then
    echo "expected rejection of output-only loop" >&2
    exit 1
fi
test ! -s target/double.out
grep -F 'present[idle,0] -> publish[publishing,2] -> again[publishing,1] -> present[idle,0]' target/double.err
if [ -n "${ONTOG_BASELINE:-}" ]; then
    python3 tests/contract_diff.py "$ONTOG_BASELINE" "$bin"
fi
