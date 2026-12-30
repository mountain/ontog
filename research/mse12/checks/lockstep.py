"""Compare full state streams from two release builds, one relation at a time."""
from pathlib import Path
from struct import Struct
from subprocess import PIPE, Popen
import sys

CASES = [
    ("divisors", "n=360"),
    ("largest-prime", "limit=100"),
    ("nearest-prime", "limit=100"),
    ("has-divisor", "n=1000000"),
    ("divisor-count", "n=360"),
    ("items.set", "batch=1"),
    ("items.stack", "batch=1"),
    ("cities-named", "english=Suzhou"),
    ("city", "province=jiangsu", "english=Suzhou"),
    ("largest-prime", "limit=1"),
]
NAMES = ("tasks", "bindings", "registers", "returns", "results", "totals")
HEADER = Struct("<BQ")


def block(stream):
    header = stream.read(HEADER.size)
    if len(header) != HEADER.size:
        raise ValueError("missing or truncated block header")
    tag, size = HEADER.unpack(header)
    payload = stream.read(size)
    if len(payload) != size:
        raise ValueError("truncated payload")
    return tag, payload


def compare(case, roots):
    children = []
    step = index = 0
    try:
        for root in roots:
            children.append(Popen([root / "target/release/examples/lockstep", *case],
                                  cwd=root, stdout=PIPE, bufsize=65536))
        while True:
            (left, a), (right, b) = (block(p.stdout) for p in children)
            if left != right:
                raise ValueError(f"different block tags {left} and {right}")
            if left == 5 and index == 0 and step:
                index = 5
            if left != index:
                raise ValueError(f"unexpected block tag {left}")
            if a != b:
                i = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
                raise ValueError(f"first difference at payload byte {i}")
            if index == 5:
                if any(p.stdout.read(1) or p.wait() for p in children):
                    raise ValueError("extra output or nonzero exit")
                return step - 1  # State zero precedes the first transition.
            index = (index + 1) % 5
            step += int(index == 0)
    except Exception as error:
        raise SystemExit(f"{' '.join(case)} step {step - int(index == 5)} "
                         f"{NAMES[index]}: {error}") from error
    finally:
        for p in children:
            if p.poll() is None:
                p.kill()
            p.stdout.close()
            p.wait()


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: python3 -B checks/lockstep.py OLD_ROOT NEW_ROOT")
    roots = [Path(arg).resolve() for arg in sys.argv[1:]]
    if (roots[0] / "examples/lockstep.rs").read_bytes() != (roots[1] / "examples/lockstep.rs").read_bytes():
        sys.exit("lockstep probe sources differ")
    total = 0
    for case in CASES:
        steps = compare(case, roots)
        total += steps
        print(f"{' '.join(case)}: {steps} steps matched")
    print(f"{len(CASES)} cases, {total} transitions, {total + len(CASES)} states. "
          "All five tables and final counters match byte for byte.")
