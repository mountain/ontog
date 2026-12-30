#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_ROOT ONTOG_PREFIX CARGO_TARGET_DIR
python3 -B ../m05/stage.py
python3 -B stage.py
cargo build --locked --release --examples
cargo test --locked --release -- --nocapture
python3 -B bench/controls.py >target/controls.json
cmp reports/controls.json target/controls.json
python3 -B bench/certificates.py >target/certificates.json
cmp reports/certificates.json target/certificates.json
if [[ -n "${PROOF_SCAFFOLD_MMVERIFY:-}" ]]; then
    python3 -B bench/oracle.py --check --proof-scaffold "$PROOF_SCAFFOLD_MMVERIFY"
else
    python3 -B bench/oracle.py --check
fi
python3 -B bench/growth.py check reports/growth >target/growth.log
python3 -B bench/policy.py check reports/policy >target/policy.log
python3 -B bench/rotation.py check reports/rotation >target/rotation.log
python3 -B bench/mse_m06.py check reports/mse >target/mse.log
echo 'Verified M0.6, interval controls, proof traces, formula growth and MSE-12 × 5 replay.'
