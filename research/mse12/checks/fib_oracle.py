"""Check WD1 output at each change of the positive four-digit Fibonacci prefix."""
from math import comb, isqrt
from pathlib import Path
from subprocess import run
import sys


MAX_VALUE = 9_999


def fibonacci(index):
    # Tile a strip of length index - 1 with k dominoes and the remaining units.
    return sum(comb(index - 1 - k, k) for k in range((index - 1) // 2 + 1))


def smallest_factor(bound):
    # An Eratosthenes sieve. For n >= 2, a prime retains itself as its factor.
    factor = list(range(bound + 1))
    for p in range(2, isqrt(bound) + 1):
        if factor[p] == p:
            for multiple in range(p * p, bound + 1, p):
                if factor[multiple] == multiple:
                    factor[multiple] = p
    return factor


def expected(limit, terms, factor):
    def prime(n):
        return n >= 2 and factor[n] == n

    prefix = [(i, n) for i, n in terms if n <= limit]
    primes = [(i, n) for i, n in prefix if prime(n)]
    composite = [(i, n, factor[n], n // factor[n]) for i, n in prefix
                 if prime(i) and n > 1 and factor[n] < n]
    return {
        "fibonacci": ("in", prefix),
        "prime-terms": ("in", primes),
        "sixth-prime": ("in", primes[5:6]),
        "composite-at-prime": ("indq", composite),
    }


def wd1(roles, rows):
    head = "｜".join("{integer:" + role + "}" for role in roles)
    blocks = ["\n".join(map(str, row)) for row in rows]
    return ("\n\n".join([head, *blocks]) + "\n").encode("utf-8")


def main(binary):
    factor = smallest_factor(MAX_VALUE)
    terms = []
    i = 1
    while (n := fibonacci(i)) <= MAX_VALUE:
        terms.append((i, n))
        i += 1

    # Test both sides of every inclusion boundary and the top of the domain.
    limits = {MAX_VALUE} | {v for _, n in terms for v in (n - 1, n) if v > 0}
    assert {1, 2, 4, 232, 233, 4180, 4181, 9999} <= limits
    assert terms[:2] == [(1, 1), (2, 1)]
    cases = 0
    for limit in sorted(limits):
        for query, (roles, rows) in expected(limit, terms, factor).items():
            args = [str(binary), "run", query, f"limit={limit}"]
            p = run(args, capture_output=True, timeout=60)
            assert p.returncode == 0, (args, p.returncode, p.stderr)
            target = wd1(roles, rows)
            assert p.stdout == target, (args, "expected", target, "got", p.stdout)
            cases += 1

    print(f"Independent binomial sums and sieve verified {cases} exact WD1 tables "
          f"at {len(limits)} inclusive upper bounds. {len(terms)} positive terms, "
          f"first excluded F({i}) = {n}.")
    for name, (_, rows) in expected(MAX_VALUE, terms, factor).items():
        print(name, rows)


if __name__ == "__main__":
    if len(sys.argv) != 2 or not __debug__:
        raise SystemExit("usage: python3 -B checks/fib_oracle.py target/release/ontog-finite")
    main(Path(sys.argv[1]).resolve())
