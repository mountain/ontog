"""Paired CLI measurements. Regular files keep pipe scheduling out of wall time."""
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]


def bench(old, new, stem, data, repetitions):
    timings = [[], []]
    expected = None
    with tempfile.TemporaryFile() as src, tempfile.TemporaryFile() as dst:
        src.write(data)
        for pair in range(repetitions + 1):
            for index in ((0, 1) if pair % 2 else (1, 0)):
                src.seek(0)
                dst.seek(0)
                dst.truncate()
                command = [(old, new)[index], "flow", "examples", stem + ".ontog", "42"]
                start = time.perf_counter_ns()
                subprocess.run(command, stdin=src, stdout=dst, cwd=ROOT,
                               check=True, timeout=None)
                elapsed = (time.perf_counter_ns() - start) / 1e6
                dst.seek(0)
                actual = dst.read()
                if expected is None:
                    expected = actual
                if not expected or expected != actual:
                    raise AssertionError(f"{stem} changed output for {index} at pair {pair}")
                if pair:
                    timings[index].append(elapsed)
    for label, times in zip(("baseline", "relations"), timings):
        print(stem, len(data), len(expected), label, f"{statistics.median(times):.3f}",
              ",".join(f"{t:.3f}" for t in times), sep="\t", flush=True)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: python3 tests/transition_bench.py OLD_BINARY NEW_BINARY")
    binaries = [Path(arg).resolve(strict=True) for arg in sys.argv[1:]]
    print("program", "input_bytes", "output_bytes", "driver", "median_ms", "samples_ms", sep="\t")
    for name, payload, n in [
        ("diagram", b"", 21),
        ("echo", bytes(range(256)) * 65536, 11),
        ("lines", b"3\n6\n5\n8\n" * 2500, 11),
        ("broadcast", b"hangzhou\nnanjing\n" * 5000, 11),
    ]:
        bench(*binaries, name, payload, n)
