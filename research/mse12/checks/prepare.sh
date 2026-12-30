#!/usr/bin/env bash
# Reconstitute the historical evaluator with the exact shared WD1 and question data.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/old/{examples,packages/logic,packages/math}
dest=target/old
cp Cargo.lock "$dest/"
sed 's|path = "../../|path = "../../../../|g' Cargo.toml > "$dest/Cargo.toml"
cp -r baseline/* "$dest/"
(cd "$dest" && sha256sum -c --quiet reference.sha256)
for item in examples/probe*.rs examples/lockstep.rs; do
    if [[ -f "$item" ]]; then cp "$item" "$dest/examples/"; fi
done
