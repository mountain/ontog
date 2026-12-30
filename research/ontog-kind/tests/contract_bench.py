"""Paired Linux CLI benchmark. Requires Python 3.10+ and a C compiler.

One unreported warm-up pair, alternating order thereafter, seed 42. A small
launcher measures fork through exit and gets the child's whole-process peak
RSS via wait4. This avoids polling and a Python parent's high pre-exec RSS.
The launcher's small pre-exec footprint can still set a floor. Regular-file
I/O and loading are timed. Compilation and output comparisons are excluded.
"""
import argparse
import os
from pathlib import Path
import shlex
from statistics import median
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]

PROBE = r"""
#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

int main(int argc, char **argv) {
    struct timespec begin, end;
    struct rusage usage;
    int status;
    if (argc < 2 || clock_gettime(CLOCK_MONOTONIC, &begin)) return 1;
    pid_t child = fork();
    if (child < 0) { perror("fork"); return 1; }
    if (child == 0) {
        execv(argv[1], argv + 1);
        perror("execv");
        _exit(127);
    }
    while (wait4(child, &status, 0, &usage) < 0) {
        if (errno != EINTR) { perror("wait4"); return 1; }
    }
    if (clock_gettime(CLOCK_MONOTONIC, &end)) return 1;
    if (!WIFEXITED(status) || WEXITSTATUS(status)) {
        fprintf(stderr, "child failed, wait status %d\n", status);
        return 1;
    }
    long long elapsed = (end.tv_sec - begin.tv_sec) * 1000000000LL
                      + end.tv_nsec - begin.tv_nsec;
    long long cpu_us = (usage.ru_utime.tv_sec + usage.ru_stime.tv_sec) * 1000000LL
                     + usage.ru_utime.tv_usec + usage.ru_stime.tv_usec;
    fprintf(stderr, "%lld %ld %lld\n", elapsed, usage.ru_maxrss, cpu_us);
    return 0;
}
"""


def measure(probe, binaries, name, payload, pairs):
    expected = None
    samples = [[], []]
    with tempfile.TemporaryFile() as src, tempfile.TemporaryFile() as dst:
        src.write(payload)
        for pair in range(pairs + 1):
            for idx in ((0, 1) if pair % 2 else (1, 0)):
                src.seek(0)
                dst.seek(0)
                dst.truncate()
                cmd = [probe, binaries[idx], "flow", "examples", name + ".ontog", "42"]
                run = subprocess.run(cmd, cwd=ROOT, stdin=src, stdout=dst, stderr=subprocess.PIPE)
                if run.returncode:
                    raise RuntimeError(f"{cmd}: {run.stderr[:512]!r}")
                ns, peak, cpu_us = map(int, run.stderr.split())
                dst.seek(0)
                output = dst.read()
                if expected is None:
                    expected = payload if name == "echo" else output
                if not output or output != expected:
                    raise AssertionError(f"{name} stdout differs at pair {pair}, binary {idx}")
                if pair:
                    samples[idx].append((ns / 1e6, peak, cpu_us / 1e3))
    for label, series in zip(("baseline", "contracts"), samples):
        times, peaks, cpu = zip(*series)
        print(name, len(payload), len(expected), label, len(series), f"{median(times):.3f}",
              f"{median(peaks):g}", f"{median(cpu):.3f}", ",".join(f"{t:.3f}" for t in times),
              ",".join(map(str, peaks)), ",".join(f"{t:.3f}" for t in cpu), sep="\t", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", metavar="BINARY", nargs=2, type=Path, help="old then new")
    parser.add_argument("--smoke", action="store_true", help="one pair, smaller input sizes")
    parser.add_argument("--pairs", type=int, help="override 21 pairs per single invocation and 11 per stream")
    args = parser.parse_args()
    if not sys.platform.startswith("linux"):
        parser.error("Linux wait4 RSS units required")
    if args.pairs is not None and (args.pairs < 1 or args.smoke):
        parser.error("use a positive --pairs or --smoke, separately")
    binaries = [p.resolve(strict=True) for p in args.binaries]
    with tempfile.TemporaryDirectory() as tmp:
        probe = Path(tmp) / "measure"
        cc = shlex.split(os.environ.get("CC", "cc"))
        subprocess.run([*cc, "-O2", "-x", "c", "-", "-o", probe], input=PROBE.encode(), check=True)
        print("program", "input_bytes", "output_bytes", "driver", "pairs", "median_ms",
              "median_peak_KiB", "median_cpu_ms", "samples_ms", "peaks_KiB", "cpu_ms", sep="\t")
        records = 40 if args.smoke else 10_000
        for name, data in [
            ("diagram", b""),
            ("multimodal", b""),
            ("echo", bytes(range(256)) * (64 if args.smoke else 65536)),
            ("lines", b"3\n6\n5\n8\n" * (records // 4)),
            ("broadcast", b"hangzhou\nnanjing\n" * (records // 2)),
        ]:
            pairs = 1 if args.smoke else args.pairs or (21 if name in ("diagram", "multimodal") else 11)
            measure(probe, binaries, name, data, pairs)


if __name__ == "__main__":
    main()
