#!/bin/sh
# Usage: sh catalog/check.sh [fresh-directory]  (run at the repository root)
set -eu
unset ONTOG_ROOT ONTOG_PREFIX CARGO_TARGET_DIR PYTHONOPTIMIZE
base="$PWD/target/catalog"
out=${1:-"$base/project"}
case "$out" in /*) ;; *) out="$PWD/$out";; esac
if test -e "$out"; then
    echo "Choose a fresh destination with sh catalog/check.sh NEW_DIRECTORY" >&2
    exit 2
fi
mkdir -p "$base"
rustc --edition=2021 --test catalog/layout.rs -o "$base/layout-tests"
"$base/layout-tests"
rustc --edition=2021 -O catalog/layout.rs -o "$base/layout"
python3 -B catalog/assemble.py audit
python3 -B catalog/assemble.py prepare "$out"
sh catalog/build.sh "$out"
for name in m07 ontog-kind; do
    cargo test --locked --release --manifest-path "$out/research/$name/Cargo.toml" \
        --target-dir "$out/target" --lib --tests
done
python3 -B "$out/research/ontog-kind/tests/echo_cli.py"
python3 -B catalog/demos/check.py --layout "$base/layout" --bin "$out/target/release" --out "$out/demos"
python3 -B catalog/history/replay.py --layout "$base/layout" --finite "$out/bin/ontog-finite" \
    --number "$out/bin/number-world" --wd1 "$out/bin/ontog-wd1"
python3 -B catalog/history/replay.py --layout "$base/layout" --stage "$out/history"
python3 -B -u catalog/replay.py "$out"
