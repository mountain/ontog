#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_ROOT ONTOG_PREFIX CARGO_TARGET_DIR
python3 -B ../m03/stage.py
python3 -B stage.py
cargo build --locked --release --examples
cargo test --locked --release -- --nocapture
python3 -B bench/controls.py >target/controls.json
cmp reports/controls.json target/controls.json
if [[ -n "${PROOF_SCAFFOLD_MMVERIFY:-}" ]]; then
    python3 -B bench/oracle.py --check --proof-scaffold "$PROOF_SCAFFOLD_MMVERIFY"
else
    python3 -B bench/oracle.py --check
fi
python3 -B bench/sharing.py check reports/sharing >target/sharing.log
python3 -B bench/formula.py check reports/formula >target/formula.log
python3 -B bench/mse_m04.py check reports/mse >target/mse.log
echo 'Verified M0.4, policy controls, saved traces and MSE-12 × 5 replay.'
