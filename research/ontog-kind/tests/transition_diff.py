"""Compare the streaming CLI of two local binaries against the same sources."""
from collections import Counter
from pathlib import Path
from subprocess import run
import sys

ROOT = Path(__file__).resolve().parents[1]


def cases():
    # Module stem, seed, bytes on stdin, expected success, known stdout if any.
    for seed in (0, 1, 2, 3, 5, 8, 21, 42, 2**64 - 1):
        yield "diagram", seed, b"ignored\n\xff", True, None
    for stem in ("echo", "relay"):
        for n, data in enumerate((b"", b"\0\xff\r\n\xe5\x80", bytes(range(256)) * 1024 + b"!", b"a" * 16384)):
            yield stem, n, data, True, data
    for n, (data, expected) in enumerate((
        (b"", b""), (b"3\n6\n5\n8\n", b"25\n100\n169\n289\n"),
        (b"3\r\n6\n5\r\n8", b"25\n100\n169\n289\n"), (b"5", b"169\n"),
    )):
        yield "lines", n, data, True, expected
    # A rejected record must leave the previous result intact and skip the tail.
    for n, bad in enumerate((b"", b"\xff", b"0", b"5\0", b" 6", b"8\r\r", b"7" * 2**20)):
        yield "lines", n, b"5\n" + bad + b"\n3\n", False, b"169\n"
    yield "lines", 42, b"3\r", False, b""
    for seed in (*range(24), 42, 2**32, 2**64 - 1):
        yield "broadcast", seed, b"hangzhou\r\nnanjing\nhangzhou\n" * 8 + b"hangzhou", True, None
    yield "broadcast", 42, b"hangzhou\nunknown\nnanjing\n", False, None


def observed(binary, stem, seed, data, success, expected):
    cmd = [binary, "flow", "examples", stem + ".ontog", str(seed)]
    result = run(cmd, cwd=ROOT, input=data, capture_output=True, timeout=15)
    if result.returncode < 0 or (result.returncode == 0) != success:
        raise AssertionError(f"{cmd} exited {result.returncode}: {result.stderr[:240]!r}")
    if expected is not None and result.stdout != expected:
        raise AssertionError(f"{cmd} unexpected stdout {result.stdout[:120]!r}")
    if expected is None and not result.stdout:
        raise AssertionError(f"{cmd} produced no output")
    return result.stdout


def main(old, new):
    counts = Counter()
    rejects = size = 0
    for case in cases():
        left, right = (observed(binary, *case) for binary in (old, new))
        if left != right:
            index = next((i for i, (a, b) in enumerate(zip(left, right)) if a != b),
                         min(len(left), len(right)))
            raise AssertionError(f"{case[:2]} first difference at byte {index}, sizes {len(left)}, {len(right)}")
        counts[case[0]] += 1
        rejects += int(not case[3])
        size += len(left)
    print(" ".join(f"{name}={n}" for name, n in counts.items()))
    print(f"{sum(counts.values())} cases, {rejects} expected rejections, {size} stdout bytes identical")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: python3 tests/transition_diff.py OLD_BINARY NEW_BINARY")
    main(*(Path(arg).resolve(strict=True) for arg in sys.argv[1:]))
