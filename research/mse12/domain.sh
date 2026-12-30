#!/usr/bin/env bash
# Keep Trial 10's runner and field names. In this directory full = Trial 8,
# rust = Trial 10 (propagation), relations = Trial 11 (domains).
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_ROOT ONTOG_PREFIX
mkdir -p target
tmp=$(mktemp -d "$PWD/target/domain.XXXXXXXX")
case "${1:-check}" in
    check) data=reports/domain ;;
    measure)
        if [[ $# != 3 ]]; then
            echo 'Usage: bash domain.sh measure /path/to/trial8 /path/to/trial10' >&2
            exit 2
        fi
        data=$tmp ;;
    *) echo 'Usage: bash domain.sh [check|measure]' >&2; exit 2 ;;
esac

export CARGO_TARGET_DIR="$PWD/target"
echo "Output directory $tmp"
sha256sum --quiet -c bench/mse5/frozen.sha256
cargo test --release --locked --bin mse5 -- --nocapture
cargo build --release --locked --bins --example mse5_heap
cargo build --manifest-path ../../Cargo.toml --release --locked -p ontog-wd1
python3 -B bench/mse5/propagate_controls.py target/release/mse5 target/release/ontog-wd1 > "$tmp/propagate-controls.json"
python3 -B bench/mse5/domain_controls.py target/release/mse5 target/release/ontog-wd1 > "$tmp/controls.json"
python3 -B bench/mse5/domain_join.py > "$tmp/join.json"
if [[ "$data" == "$tmp" ]]; then
    measure_version() (
        cd "$1/research/mse12"
        unset CARGO_TARGET_DIR
        cargo build --release --locked --bins --example mse5_heap
        bash bench/mse5/measure.sh "$tmp/$2"
    )
    measure_version "$2" full
    measure_version "$3" rust
    measure_version ../.. relations
    python3 -B bench/mse5/repeat_c2.py "$data" "$2" "$3" > "$tmp/repeated.json"
    python3 -B bench/mse5/triple.py "$2" "$3" > "$tmp/triples.jsonl"
    python3 -B bench/mse5/domain_cpu.py "$data" "$2" "$3" > "$tmp/cpu.json"
else
    python3 -B bench/mse5/domain_cpu.py "$data" > "$tmp/cpu.json"
fi

python3 -B bench/mse5/domain_summary.py "$data" "$tmp"
if [[ "$data" != "$tmp" ]]; then
    for report in cpu.json controls.json join.json propagate-controls.json repeated.json summary.tsv summary.json interleaved.json; do
        cmp "$data/$report" "$tmp/$report"
    done
fi
echo "Verified reusable domains, first witness, exact C2 continuation and unmodified sampling."
