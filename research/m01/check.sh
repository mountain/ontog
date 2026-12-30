#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_PREFIX ONTOG_ROOT CARGO_TARGET_DIR
python3 -B stage.py
cargo build --locked --release --examples
cargo test --locked --release -- --nocapture
python3 -B bench/controls.py >target/controls.json
cmp reports/controls.json target/controls.json
python3 -B bench/oracle.py --check
python3 -B bench/probe.py check reports/probe >target/probe.log
python3 -B bench/growth.py check reports/growth >target/growth.log
python3 -B bench/mse_m01.py check reports/mse >target/mse.log
echo 'Verified substitution, scope changes, policy controls, mmverify.py, sampling, measurements and MSE replays.'
