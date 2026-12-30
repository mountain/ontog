#!/usr/bin/env bash
# Work in a fresh directory. Never overwrite published measurements.
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_ROOT ONTOG_PREFIX
export CARGO_TARGET_DIR="$PWD/target"
sha256sum --quiet -c bench/mse5/frozen.sha256
cargo test --release --locked --bin mse5 -- --nocapture
cargo build --release --locked --bins --example mse5_heap --example mse5_pair
out=$(mktemp -d target/prefix.XXXXXXXX)
echo "Writing to $out"
case "${1:-check}" in
  check) data=reports/prefix ;;
  measure)
    # With no historical checkout, use the same binary with pruning off.
    data=$PWD/$out
    if [[ -n "${ONTOG_BASELINE:-}" ]]; then
      (cd "$ONTOG_BASELINE/research/mse12"
       unset CARGO_TARGET_DIR
       cargo build --release --locked --bins --example mse5_heap
       bash bench/mse5/measure.sh "$data/old")
    else
      ONTOG_PREFIX=off bash bench/mse5/measure.sh "$data/old"
    fi
    bash bench/mse5/measure.sh "$data/new"
    target/release/examples/mse5_pair > "$data/pairs.jsonl"
    ;;
  *) echo "Usage: bash prefix.sh [check|measure]" >&2; exit 2 ;;
esac
python3 -B bench/mse5/compare_prefix.py "$data" > "$out/comparison.json"
python3 -B bench/mse5/paired.py "$data" > "$out/paired.json"
python3 -B bench/mse5/prefix_oracle.py "$data/new/cycles.jsonl" > "$out/oracle.json"
if [[ "${1:-check}" == check ]]; then
    for file in comparison paired oracle; do cmp "$out/$file.json" "$data/$file.json"; done
fi
python3 - "$out" <<'PY'
import json, sys
from pathlib import Path
out = Path(sys.argv[1])
read = lambda key: json.loads((out/(key+".json")).read_text(encoding="utf-8"))
diff, check = read("comparison"), read("oracle")["warm_replay"]
old, new = (diff[side]["warm"]["C2"] for side in ["old","new"])
if not (old["entered"] == check["positive_pairs"]
        and new["skipped_slots"] == check["first_cut"]
        and new["prefix_cuts"] == check["first_cut"] + check["second_cut"]
        and new["entered"] == check["accepted"] + check["overflow"]):
    raise ValueError("C2 guard disagrees with whole-trace replay")
print("C2 solver starts", old["entered"], "->", new["entered"])
print("Results in", out)
PY
