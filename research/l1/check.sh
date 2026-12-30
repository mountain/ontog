#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_PREFIX ONTOG_ROOT CARGO_TARGET_DIR
python3 -B ../w1/stage.py
python3 -B stage.py
cargo build --locked --release --examples
target/release/examples/export_w1
cargo test --locked --release -- --nocapture
python3 -B bench/controls.py >target/controls.json
cmp target/controls.json reports/controls.json
python3 -B bench/sets.py check reports/sets >target/sets.log
python3 -B bench/mse_l1.py check reports/mse >target/mse.log
echo 'Verified L1, bilingual W1, sampling, data controls, measurements and both MSE replays.'
