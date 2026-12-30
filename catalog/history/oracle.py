"""Audit the finite WD1 number world independently of the Rust evaluator.

Usage: python3 oracle.py DATA_DIRECTORY 360
Only the standard library is used. This checks a test fixture. It never writes
relations, invokes the production generator or supplies answers to the engine.
"""

import argparse
import json
import re
from math import isqrt
from pathlib import Path

DIV = "{integer:n}｜{integer:d}｜{bool:divides}"
PRIME = "{integer:n}｜{bool:prime}"


def blocks(path):
    """Minimal C1 reader for field records in the test fixture."""
    row = []
    with path.open(encoding="utf-8-sig") as stream:
        for line_no, raw in enumerate(stream, 1):
            text = raw.rstrip("\n")
            if text.lstrip(" \t").startswith(("# ", "#\t")):
                continue
            if not text.strip():
                if row:
                    yield start, row
                    row = []
                continue
            if not row:
                start = line_no
            row.append(text)
        if row:
            yield start, row


def rows(path, header):
    source = blocks(path)
    if next(source, (0, []))[1] != [header]:
        raise ValueError(f"{path}: expected header {header!r}")
    width = header.count("｜") + 1
    for start, fields in source:
        at = f"{path}:{start}"
        if len(fields) != width:
            raise ValueError(f"{at}: expected {width} fields, got {len(fields)}")
        if any(not re.fullmatch(r"[1-9][0-9]*", s) for s in fields[:-1]):
            raise ValueError(f"{at}: expected a canonical positive integer")
        if fields[-1] not in {"true", "false"}:
            raise ValueError(f"{at}: expected true or false, got {fields[-1]!r}")
        yield at, tuple(map(int, fields[:-1])), fields[-1] == "true"


def sieve(high):
    """The independent prime oracle uses the sieve of Eratosthenes."""
    primes = [False, False] + [True] * (high - 1)
    for p in range(2, isqrt(high) + 1):
        if primes[p]:
            for n in range(p * p, high + 1, p):
                primes[n] = False
    return primes


def audit(directory, high):
    if high < 1:
        raise ValueError("upper bound must be positive")
    root = Path(directory)
    if not (root / "divisibility.relation").exists() and (root / "data").is_dir():
        root /= "data"

    # Enumerate each d's multiples. No quotient, remainder or trial division.
    expected = [set() for _ in range(high + 1)]
    for d in range(1, high + 1):
        for n in range(d, high + 1, d):
            expected[n].add(d)
    seen = [bytearray(n + 1) for n in range(high + 1)]
    actual = [[] for _ in range(high + 1)]
    for at, (n, d), flag in rows(root / "divisibility.relation", DIV):
        if not 1 <= d <= n <= high:
            raise ValueError(f"{at}: outside domain n={n}, d={d}")
        if seen[n][d]:
            raise ValueError(f"{at}: duplicate divisibility key {(n, d)}")
        seen[n][d] = 1
        if flag != (d in expected[n]):
            raise ValueError(f"{at}: incorrect divisibility for n={n}, d={d}")
        if flag:
            actual[n].append(d)

    reference = sieve(high)
    prime = {}
    for at, (n,), flag in rows(root / "primality.relation", PRIME):
        if not 1 <= n <= high:
            raise ValueError(f"{at}: outside domain n={n}")
        if n in prime:
            raise ValueError(f"{at}: duplicate primality key {n}")
        if flag != reference[n]:
            raise ValueError(f"{at}: incorrect primality for n={n}")
        prime[n] = flag

    greatest = None
    upper = min(high, 100)
    for n in range(1, high + 1):
        if 0 in seen[n][1:]:
            raise ValueError(f"missing divisibility key {(n, seen[n].index(0, 1))}")
        if n not in prime:
            raise ValueError(f"missing primality key {n}")
        if prime[n] != (len(actual[n]) == 2):
            raise ValueError(f"the two relations disagree at n={n}")
        if prime[n] and n <= upper:
            greatest = n

    count = high * (high + 1) // 2
    positive = sum(map(len, actual))
    return {
        "upper_bound": high,
        "divisibility_rows": count,
        "divisibility_true": positive,
        "divisibility_false": count - positive,
        "primality_rows": len(prime),
        "primality_true": sum(prime.values()),
        "primality_false": len(prime) - sum(prime.values()),
        "divisors": {"n": high, "values": sorted(actual[high])},
        "greatest_prime": {"at_most": upper, "value": greatest},
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("upper_bound", type=int)
    args = parser.parse_args()
    try:
        print(json.dumps(audit(args.directory, args.upper_bound), indent=2))
    except (ValueError, OSError) as exc:
        parser.exit(1, f"audit failed: {exc}\n")
