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
python3 -B bench/probe.py check reports/probe >target/probe.log
python3 -B bench/demand.py check reports/demand >target/demand.log
python3 -B bench/reuse.py check reports/reuse >target/reuse.log
for run in mse repeat; do
    python3 -B bench/mse_m02.py check "reports/$run" >"target/$run.log"
done
echo 'Verified M0.2 semantic tests, controls, oracle report, measurements and both paired MSE replays.'
