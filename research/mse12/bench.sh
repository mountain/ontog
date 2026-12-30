#!/usr/bin/env bash
# Linux only. Optional taskset pinning can be applied to this script.
set -euo pipefail
cd "$(dirname "$0")"
unset CARGO_TARGET_DIR ONTOG_ROOT
bash checks/prepare.sh
cargo build --release --locked --bins --examples
(cd target/old && cargo build --release --locked --bins --examples)
out=$(mktemp -d target/meter.XXXXXXXX)
python3 -B checks/compare.py target/old . "$out"
if command -v nm >/dev/null; then python3 -B checks/size.py "$out"; fi
target/release/examples/checkpoint > "$out/checkpoints.tsv"
cat "$out/load.tsv" "$out/queries.tsv"
