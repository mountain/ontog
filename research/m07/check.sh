#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_ROOT ONTOG_PREFIX CARGO_TARGET_DIR
python3 -B ../m06/stage.py
python3 -B stage.py
cargo build --release --locked --examples
cargo test --release --locked --lib --tests -- --nocapture
python3 -B bench/controls.py
python3 -B bench/cases.py
python3 -B bench/reference.py check
python3 -B bench/setmm.py check reports/setmm
python3 -B bench/residency.py check reports/setmm
python3 -B bench/witness.py
python3 -B bench/mse_m07.py check reports/mse >target/mse.log
if [[ -n "${SET_MM:-}" ]]; then
    dest=$(mktemp -d target/replica.XXXXXXXX)
    if [[ -n "${PROOF_SCAFFOLD_MMVERIFY:-}" ]]; then
        for action in measure trace negative; do
            python3 -B bench/reference.py "$action" --out "$dest/reference" \
                --set-mm "$SET_MM" --proof-scaffold "$PROOF_SCAFFOLD_MMVERIFY"
        done
        python3 -B bench/reference.py check --out "$dest/reference"
    else
        echo 'No PROOF_SCAFFOLD_MMVERIFY. Using recorded verifier rows.'
    fi
    python3 -B bench/setmm.py validate "$dest"
    gzip -dc "$dest/proofs.tsv.gz" > "$dest/proofs.tsv"
    python3 -B bench/reference.py compare --rust "$dest/proofs.tsv" --out "$dest/reference"
    python3 -B bench/setmm.py policies "$dest"
    python3 -B bench/setmm.py check-replay "$dest"
else
    echo 'No SET_MM. Full-database checks used the archived results only.'
fi
echo 'M0.7 checks passed.'
