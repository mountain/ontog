#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_PREFIX ONTOG_ROOT CARGO_TARGET_DIR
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
python3 -B bench/scope.py check reports/scope
python3 -B bench/mse_m03.py check reports/mse >target/mse.log
python3 -B bench/mse_m03.py check reports/repeat >target/repeat.log
echo 'Verified M0.3 scope, provenance, policy controls, comparison reports and MSE replay.'
