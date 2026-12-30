#!/usr/bin/env bash
# Stable comparisons use fresh outputs only. The reference tables are not mounted.
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_ROOT
sha256sum --quiet -c bench/frozen.sha256
export CARGO_TARGET_DIR="$PWD/target"
mkdir -p target
tmp=$(mktemp -d target/check.XXXXXXXX)
bin=target/release/ontog-finite
wd1=target/release/ontog-wd1
cargo build --release --locked --bins --examples
cargo build --manifest-path ../../Cargo.toml --release --locked -p ontog-wd1
python3 -B spec/conformance/check.py --adapter "$wd1"
cargo test --release --locked
# Keep the two target directories distinct even when this script is called by CI.
bash checks/prepare.sh
(cd target/old && unset CARGO_TARGET_DIR && cargo build --release --locked --bins --examples)
python3 -B checks/parity.py target/old .
python3 -B checks/lockstep.py target/old .
python3 -B checks/rules.py "$bin"
python3 -B checks/test_oracle.py
python3 -B checks/reconfigure.py "$bin"
python3 -B checks/resume.py "$bin"
python3 -B checks/nested.py "$bin"
python3 -B checks/live.py "$bin"
python3 -B packages/primitives/tests/check.py "$bin"
python3 -B packages/structure/tests/check.py "$bin"
python3 -B packages/mechanism/tests/check.py "$wd1"
python3 -B checks/prelude.py "$bin"
bash checks/cases.sh "$tmp/answers"
diff -qr reports/answers "$tmp/answers"
"$bin" ask en 'All divisors of 360' > "$tmp/div.relation" 2> "$tmp/div.json"
cmp "$tmp/div.relation" "$tmp/answers/divisors.relation"
"$bin" ask en 'Find the largest prime at most 100' > "$tmp/max.relation" 2> "$tmp/max.json"
cmp "$tmp/max.relation" "$tmp/answers/greatest.relation"
"$bin" ask zh '360有多少个正约数？' > "$tmp/count.relation" 2> "$tmp/count.json"
cmp "$tmp/count.relation" "$tmp/answers/count.relation"
"$bin" ask zh '8是360的约数吗？' > "$tmp/exact.relation" 2> "$tmp/exact.json"
grep -qx true "$tmp/exact.relation"
"$bin" ask en 'Is 7 a divisor of 360?' > "$tmp/no.relation" 2> "$tmp/no.json"
grep -qx false "$tmp/no.relation"
if "$bin" ask zh '00的所有约数' > "$tmp/bad" 2> "$tmp/err"; then exit 1; fi
test ! -s "$tmp/bad"
mkdir -p "$tmp/world/data"
# Only the signed lexicon and the earlier sampling fixtures come from the reference deployment.
for source in examples/world/data/*; do
  case "$(basename "$source")" in
    factors.relation|primality.relation|divisibility.relation) continue ;;
  esac
  cp "$source" "$tmp/world/data/"
done
for pair in 'flags primality' 'witnesses factors' 'checks divisibility'; do
  read -r query file <<< "$pair"
  "$bin" run "$query" limit=360 > "$tmp/world/data/$file.relation" 2> "$tmp/$file.json"
  cmp "$tmp/world/data/$file.relation" "examples/world/data/$file.relation"
done
python3 -B checks/verify.py "$tmp/world" reports/baseline.json
python3 -B checks/oracle.py "$tmp/world" 360 > "$tmp/oracle.json"
cmp reports/oracle.json "$tmp/oracle.json"
echo "Bilingual queries, fresh relation files, counters and baseline checks passed."
echo "New files in $tmp"
python3 -B checks/fib_oracle.py "$bin" >"$tmp/oracle-fib.txt"
cmp "$tmp/oracle-fib.txt" reports/fibonacci/oracle.txt
cat "$tmp/oracle-fib.txt"
python3 -B checks/fib.py "$bin"
python3 -B bench/run.py --binary "$bin" --out "$tmp/mse" --repeats 3
diff -qr reports/mse/relations "$tmp/mse/relations"
cmp reports/mse/verified.json "$tmp/mse/verified.json"
echo "MSE-12 exact answers and work counters reproduced. Fresh timings in $tmp/mse"
python3 -B bench/controls.py "$bin" > "$tmp/controls.txt"
cmp reports/mse/controls.txt "$tmp/controls.txt"
cat "$tmp/controls.txt"
