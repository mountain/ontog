#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_ROOT
export CARGO_TARGET_DIR="$PWD/target"
cargo build --release --locked --bins --examples
tmp=$(mktemp -d target/fibonacci.XXXXXXXX)
python3 -B checks/linear.py "$tmp/linear"
python3 -B checks/fib_meter.py "$tmp/linear" "$tmp/meter"
cat "$tmp/meter/summary.tsv"
