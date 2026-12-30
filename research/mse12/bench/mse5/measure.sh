#!/usr/bin/env bash
# Measures a fixed seed sequence. Compilation, validation and process output are untimed.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset ONTOG_ROOT
bin=target/release/mse5
out=$1
mkdir -p "$out"
for ((i=0;i<21;i++)); do "$bin" load; done > "$out/startup.jsonl"
"$bin" baseline > "$out/baseline.jsonl"
for id in P1 P2 P3 C1 C2 C3 L1 L2 L3 D1 D2 D3; do
  "$bin" bench 0 1 "$id"
done > "$out/first.jsonl"
"$bin" bench 0 101 > "$out/cycles.jsonl"
python3 -B bench/check_sampling.py "$out/cycles.jsonl"
target/release/examples/mse5_heap 21 > "$out/allocations.jsonl"
python3 -B bench/mse5/summary.py "$out"
