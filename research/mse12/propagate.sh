#!/usr/bin/env bash
# Three builds, one seed sequence. A check never rewrites recorded evidence.
set -euo pipefail
cd "$(dirname "$0")"
unset ONTOG_ROOT ONTOG_PREFIX
mkdir -p target
tmp=$(mktemp -d "$PWD/target/propagation.XXXXXXXX")
export CARGO_TARGET_DIR="$PWD/target"
echo "Output directory $tmp"
sha256sum --quiet -c bench/mse5/frozen.sha256
cargo test --release --locked --bin mse5 -- --nocapture
cargo build --release --locked --bins --example mse5_heap
cargo build --manifest-path ../../Cargo.toml --release --locked -p ontog-wd1
python3 -B bench/mse5/propagate_controls.py target/release/mse5 target/release/ontog-wd1 > "$tmp/controls.json"
case "${1:-check}" in
    check) data=reports/propagate ;;
    measure)
        if [[ $# != 3 ]]; then
            echo 'Usage: bash propagate.sh measure /path/to/trial8 /path/to/trial9' >&2
            exit 2
        fi
        data=$tmp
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
        ;;
    *) echo 'Usage: bash propagate.sh [check|measure]' >&2; exit 2 ;;
esac
python3 -B bench/mse5/propagate_summary.py "$data" "$tmp"
python3 -B bench/mse5/triple_summary.py "$data" > "$tmp/interleaved.json"
if [[ "$data" != "$tmp" ]]; then
    python3 -B bench/mse5/repeat_c2.py "$data" > "$tmp/repeated.json"
    for report in repeated.json controls.json summary.tsv summary.json interleaved.json; do
        cmp "$data/$report" "$tmp/$report"
    done
fi
echo "Verified data-only policies, solver starts, first hits and complete bilingual cycles"
