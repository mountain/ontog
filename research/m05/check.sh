#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_ROOT ONTOG_PREFIX CARGO_TARGET_DIR
python3 -B ../m04/stage.py
python3 -B stage.py
cargo build --locked --release --examples
cargo test --locked --release -- --nocapture
python3 -B bench/controls.py >target/controls.json
cmp reports/controls.json target/controls.json
python3 -B bench/shift.py >target/shift.json
cmp reports/shift.json target/shift.json
if [[ -n "${PROOF_SCAFFOLD_MMVERIFY:-}" ]]; then
    python3 -B bench/oracle.py --check --proof-scaffold "$PROOF_SCAFFOLD_MMVERIFY"
else
    python3 -B bench/oracle.py --check
fi
python3 -B bench/growth.py check reports/growth >target/growth.log
python3 -B bench/mse_m05.py check reports/mse >target/mse.log
echo 'Verified M0.5, expression controls, proof traces, formula growth and MSE-12 × 5 replay.'
