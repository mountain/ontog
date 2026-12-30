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
bash shifts.sh >target/shifts.jsonl
cmp target/shifts.jsonl reports/shifts.jsonl
python3 -B bench/extent_controls.py >target/extent-controls.json
cmp target/extent-controls.json reports/extent-controls.json
python3 -B bench/calendar.py >target/calendar.json
cmp target/calendar.json reports/scope/calendar.json
python3 -B bench/scope.py --check reports/scope >target/scope.log
python3 -B bench/scoped_mse.py check reports/scope-mse >target/scoped-mse.log
echo "W1 scoped rules, shift edits, lazy calendar, generation and five-stage regression passed."
