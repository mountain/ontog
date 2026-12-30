#!/usr/bin/env bash
# Keep stdout as reusable WD1. stderr contains counters for the same evaluation.
set -euo pipefail
out=$1
mkdir -p "$out"
capture() {
    local name="$1"
    shift
    target/release/ontog-finite "$@" > "$out/$name.relation" 2> "$out/$name.json"
}
capture divisors ask zh '360的所有约数'
capture count run divisor-count n=360
capture present run has-divisor n=360
capture greatest ask zh '求100以内最大的质数'
capture nearest run nearest-prime limit=100
capture primes run primes limit=100
capture count-primes run prime-count limit=100
capture from-file apply divisors "$out/greatest.relation"
capture recount reduce divisor-count "$out/from-file.relation"
capture composed run count-after-maximum limit=100
capture three run with-three-divisors limit=100
capture draw sample divisors 42 n=360
capture none run largest-prime limit=1
capture zero run prime-count limit=1
capture false run has-prime limit=1
cmp "$out/greatest.relation" "$out/nearest.relation"
cmp "$out/recount.relation" "$out/composed.relation"
capture descending-count run nearest-by-count limit=100
capture ascending-absence run largest-by-absence limit=100
cmp "$out/greatest.relation" "$out/ascending-absence.relation"
cmp "$out/greatest.relation" "$out/descending-count.relation"
