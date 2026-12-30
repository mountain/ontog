#!/bin/sh
# Compile only from the prepared tree. Keep identically named examples distinct.
set -eu
cd "$1"
export CARGO_TARGET_DIR="$PWD/target"
dest=$PWD/bin
mkdir -p "$dest"
build() {
    crate=$1
    shift
    cargo build --locked --release --manifest-path "$crate/Cargo.toml" "$@"
}
build . --workspace
build catalog/history/number-host --bin number-world
build research/mse12 --bins
build research/w1 --bin ontog-w1 --example shifts
cp target/release/examples/shifts "$dest/"
build research/l1 --example export_w1
(cd research/l1 && "$CARGO_TARGET_DIR/release/examples/export_w1")
for item in l1 m01 m02 m03 m04 m05 m06; do
    build "research/$item" --example query
    cp target/release/examples/query "$dest/$item"
done
build research/m07 --example stream
cp target/release/examples/stream "$dest/m07"
build research/ontog-kind --bin ontog-kind
for tool in number-world ontog-kind ontog-wd1 ontog-finite ontog-w1 mse5; do
    cp "target/release/$tool" "$dest/"
done
# The original shell checks look for binaries in their own release directory.
for pair in 'mse12 ontog-finite' 'ontog-kind ontog-kind'; do
    set -- $pair
    mkdir -p "research/$1/target/release"
    cp "$dest/$2" "research/$1/target/release/"
done
