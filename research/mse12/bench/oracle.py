"""Independent, standard-library reference answers for the twelve MSE tasks."""

from collections import Counter
from functools import cache
from itertools import combinations, combinations_with_replacement
from math import comb, gcd, isqrt


def _primes(bound: int) -> list[int]:
    """Sieve the inclusive interval once per call."""
    if bound < 2:
        return []
    keep = [True] * (bound + 1)
    for p in range(2, isqrt(bound) + 1):
        if keep[p]:
            for k in range(p * p, bound + 1, p):
                keep[k] = False
    return [p for p in range(2, bound + 1) if keep[p]]


@cache
def _trees(keys: int) -> int:
    """Choose a root by rank, then choose the two subtrees independently."""
    if keys == 0:
        return 1
    return sum(_trees(k) * _trees(keys - 1 - k) for k in range(keys))


@cache
def _seats(i: int) -> tuple[int, int]:
    """Count legal subsets of a labelled cycle, including the empty subset."""
    occupied = vacant = 0
    last = 1 << (i - 1)
    for mask in range(1 << i):
        if mask & (mask << 1) or (mask & 1 and mask & last):
            continue
        if mask & 1:
            occupied += 1
        else:
            vacant += 1
    return occupied, vacant


def _lucas(i: int) -> int:
    """Sum the circular arrangements with k selected positions."""
    return sum(i * comb(i - k, k) // (i - k) for k in range(i // 2 + 1))


def _partitions(n: int, minimum: int) -> int:
    counts = [1] + [0] * n
    for part in range(minimum, n + 1):
        for total in range(part, n + 1):
            counts[total] += counts[total - part]
    return counts[n]


def partition(n: int) -> int:
    """Unrestricted p(n), with the empty partition counted once."""
    return _partitions(n, 1)


def _by_length(n: int) -> tuple[int, int, int, int]:
    counts = [[0] * (n + 1) for _ in range(n + 1)]
    counts[0][0] = 1
    for part in range(1, n + 1):
        for total in range(part, n + 1):
            for k in range(1, total + 1):
                counts[total][k] += counts[total - part][k - 1]
    # Count nonnegative triples a <= b <= n-a-b independently of the DP.
    padded = sum(1 for a in range(n // 3 + 1) for b in range(a, (n - a) // 2 + 1))
    row = counts[n]
    return sum(row), sum(row[3:]), sum(row[:4]), padded


def expected(id: str, args: dict[str, int]) -> list[tuple[int, ...]]:
    """Return the ordered result rows for the task's finite input domain."""
    if id == "P1":
        for n in reversed(_primes(min(999, args["limit"]))):
            if n >= 100 and set(str(n)) <= set("2357"):
                return [(n,)]
        return []
    if id == "P2":
        primes = _primes(min(99, args["limit"]))
        sums = {p * p + q * q for p, q in combinations_with_replacement(primes, 2)}
        return [(n,) for n in reversed(primes) if n in sums][:1]
    if id == "P3":
        limit = args["limit"]
        pairs = combinations_with_replacement(_primes(limit), 2)
        counts = Counter(p + q for p, q in pairs if 10 <= p + q <= limit)
        best = max(counts.values(), default=0)
        return [(n, best) for n in sorted(counts) if counts[n] == best]
    if id == "C1":
        k = args["keys"]
        return [(_trees(k),)] if 1 <= k <= 9 else []
    if id == "C2":
        a, b = args["partner"] - 2, args["points"] - args["partner"]
        if a % 2 or b % 2 or not (2 <= a <= 18 and 2 <= b <= 18):
            return []
        left, right = a // 2, b // 2
        x, y = _trees(left), _trees(right)
        return [(left, right, x, y, x * y)] if x * y <= 9999 else []
    if id == "C3":
        return [(i, n) for i in range(1, 10) if (n := _trees(i)) <= args["limit"]
                and gcd(n + 1, n - 1) > 1]
    if id == "L1":
        rows = []
        for i in range(3, 20):
            occupied, vacant = _seats(i)
            n = occupied + vacant
            if n <= args["limit"]:
                rows.append((i, n, occupied, vacant))
        return rows
    if id in ("L2", "L3"):
        primes = _primes(min(9999, args["limit"]))
        rows = []
        for i in range(1, 20):
            n = _lucas(i)
            if n > args["limit"]:
                break
            if id == "L2" and n - 1 in primes:
                rows.append((i, n, n - 1))
            if id == "L3" and i % 2 == 0 and i % 3:
                p = next(p for p in primes if p % 4 == 3 and n % p == 0)
                rows.append((i, n, p))
        return rows
    if id == "D1":
        return [_by_length(args["total"])]
    if id == "D2":
        return [(_partitions(args["total"], 3),)]
    if id == "D3":
        n = args["total"]
        return [parts for parts in combinations(_primes(n), 5) if sum(parts) == n]
    raise ValueError(f"Unknown benchmark case {id!r}")
