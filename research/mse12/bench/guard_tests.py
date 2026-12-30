"""Check the eight MSE eligibility relations from the deployment root."""
import argparse
from itertools import product, zip_longest
from pathlib import Path
import subprocess


# Expected domains are independent of the candidate laws and exercise catalog.
RANGES = {
    "allow-three-digits": ("limit", 100, 999),
    "allow-small-upper": ("limit", 1, 99),
    "allow-two-digits": ("limit", 10, 99),
    "allow-keys": ("keys", 1, 9),
    "allow-four-digits": ("limit", 1, 9999),
    "allow-partition": ("total", 3, 32),
    "allow-five-primes": ("total", 27, 53),
}


def header(kind, roles):
    return "｜".join(f"{{{kind}:{role}}}" for role in roles)


def check(binary, name, roles, rows, expected):
    """A guard must preserve every accepted row in order and emit nothing else."""
    table = header("positive", roles) + "\n"
    table += "".join("\n" + "\n".join(map(str, row)) + "\n" for row in rows)
    proc = subprocess.run([binary, "apply", name, "/dev/stdin"], input=table,
                          capture_output=True, encoding="utf-8")
    if proc.returncode:
        raise RuntimeError(f"{name}: {proc.stderr.strip()}")
    columns, *records = proc.stdout.rstrip("\n").split("\n\n")
    if columns != header("integer", roles):
        raise AssertionError(f"{name}: unexpected output columns {columns!r}")
    actual = (tuple(map(int, block.splitlines())) for block in records)
    for index, (got, want) in enumerate(zip_longest(actual, expected), 1):
        if got != want:
            raise AssertionError(f"{name} row {index}: expected {want}, got {got}")

    # Nonpositive values violate the input type and must fail before the law runs.
    for role, value in product(roles, (0, -1)):
        args = [f"{key}={value if key == role else 4}" for key in roles]
        proc = subprocess.run([binary, "run", name, *args], capture_output=True,
                              encoding="utf-8")
        if proc.returncode == 0 or "positive" not in proc.stderr:
            raise AssertionError(f"{name} {args}: expected a positive input error")
    print(f"{name}: {len(records)} accepted from {len(rows)} positive inputs")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, nargs="?", default=Path("target/release/ontog-finite"))
    binary = parser.parse_args().binary.resolve()
    values = [(n,) for n in range(1, 10001)]  # Include the first five-digit integer.
    for name, (role, low, high) in RANGES.items():
        check(binary, name, (role,), values, [(n,) for n in range(low, high + 1)])

    # Each side of (1, partner) contains 1..9 pairs. Even 18 + 18 interior
    # points pass this structural test. The solver checks the final product.
    coordinates = [*range(1, 43), 9999, 10000]
    rows = list(product(coordinates, repeat=2))
    expected = sorted((2 + 2 * (left + right), 2 + 2 * left)
                      for left, right in product(range(1, 10), repeat=2))
    check(binary, "allow-chord", ("points", "partner"), rows, expected)
    positives = len(RANGES) * len(values) + len(rows)
    nonpositives = 2 * (len(RANGES) + 2)
    print(f"Passed {positives:,} positive inputs and {nonpositives} nonpositive type checks.")


if __name__ == "__main__":
    main()
