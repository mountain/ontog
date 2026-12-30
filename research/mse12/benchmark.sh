#!/usr/bin/env bash
# Run the twelve MSE problems without compiling the historical control.
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_ROOT
export CARGO_TARGET_DIR="$PWD/target"
sha256sum --quiet -c bench/frozen.sha256
cargo build --release --locked --bins
bin=target/release/ontog-finite
out=$(mktemp -d target/mse.XXXXXXXX)
python3 -B bench/run.py --binary "$bin" --out "$out" --repeats 7
diff -qr reports/mse/relations "$out/relations"
cmp reports/mse/verified.json "$out/verified.json"
python3 -B bench/controls.py "$bin" > "$out/controls.txt"
cmp reports/mse/controls.txt "$out/controls.txt"
cat "$out/controls.txt"
echo "Fresh MSE-12 run in $out"
