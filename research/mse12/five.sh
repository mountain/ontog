#!/usr/bin/env bash
# Functional run. "measure" runs the complete timing and allocation probes.
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_ROOT
export CARGO_TARGET_DIR="$PWD/target"
sha256sum --quiet -c bench/mse5/frozen.sha256
cargo build --release --locked --bins --example mse5_heap
out=$(mktemp -d target/five.XXXXXXXX)
case "${1:-check}" in
   measure) bash bench/mse5/measure.sh "$out" ;;
   check)
      target/release/mse5 bench 0 2 > "$out/cycles.jsonl"
      python3 -B bench/check_sampling.py "$out/cycles.jsonl"
      python3 -B bench/check_sampling.py reports/mse5/cycles.jsonl
      python3 -B bench/guard_tests.py
      python3 -B bench/mse5/check.py
      ;;
   *) echo 'Use bash five.sh [check|measure]' >&2; exit 2 ;;
esac
echo "Fresh files in $out"
