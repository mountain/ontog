#!/usr/bin/env bash
# Run from an extracted research/w1 on the Trial 11 repository tree.
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_PREFIX ONTOG_ROOT CARGO_TARGET_DIR
python3 -B stage.py
cargo test --locked --release -- --nocapture
cargo build --locked --release --bins --examples
python3 -B bench/change_data.py >target/controls.json
cmp target/controls.json reports/controls.json
bash replay.sh >target/trace.jsonl
cmp target/trace.jsonl reports/trace.jsonl
python3 -B bench/w1.py --check reports/w1 >target/w1.log
python3 -B bench/mse.py check reports/mse
python3 -B bench/resident.py check reports/resident >target/resident.json
echo "W1 functional replay, evidence, sampling and paired MSE checks passed."
