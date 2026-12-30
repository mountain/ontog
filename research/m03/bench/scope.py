"""Run from research/m03 after staging and building release examples on Linux.

python3 -B bench/scope.py measure reports/scope
python3 -B bench/scope.py check reports/scope

Each round builds a new machine with the input string already in memory, then
measures requests one and five for target. OS file caches stay warm. Time and requested heap bytes
come from separate binaries. Heap peaks are relative to each phase's baseline.
"""
import argparse
import json
import os
from pathlib import Path
from statistics import median
import subprocess

ROUNDS = 15
CASES = {
    **{("unrelated", n): (1, 1, 0) for n in (0, 64, 1024)},
    **{("chain", n): (n + 1, n + 1, 0) for n in (0, 16, 128, 512)},
    ("diamond", 3): (4, 6, 1),
    **{("depth", n): (1, 1, 0) for n in (0, 1024)},
}


def measure(out):
    cpu = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    out.mkdir(exist_ok=True, parents=True)
    with (out / "runs.jsonl").open("x") as f:
        for method in ("time", "heap"):
            run = subprocess.check_output([f"target/release/examples/{method}_scope"], text=True)
            for item in map(json.loads, run.splitlines()):
                print(json.dumps(dict(item, method=method, cpu=cpu)), file=f)


def profile(times, heaps):
    assert all(type(t) is int and t > 0 for t in times)
    for base, peak, end, total, calls in heaps:
        assert min(base, end) >= 0 and 0 < peak <= total and end <= base + peak and calls > 0
    return dict(median_us=median(times) / 1000,
                extra_peak_bytes=median(h[1] for h in heaps),
                net_bytes=median(h[2] - h[0] for h in heaps),
                allocated_bytes=median(h[3] for h in heaps),
                calls=median(h[4] for h in heaps))


def summarize(rows):
    assert len(rows) == len(CASES) * ROUNDS * 2
    cpu, = {r["cpu"] for r in rows}
    summary = []
    for (shape, n), work in CASES.items():
        group = [r for r in rows if (r["shape"], r["n"]) == (shape, n)]
        size, = {r["input_bytes"] for r in group}
        assert size > 0
        assert {(r["proofs"], r["steps"], r["hits"]) for r in group} == {work}
        times, heaps = ([r for r in group if r["method"] == m] for m in ("time", "heap"))
        for samples in (times, heaps):
            assert [r["round"] for r in samples] == list(range(1, ROUNDS + 1))
        item = dict(shape=shape, n=n, input_bytes=size, proofs=work[0], steps=work[1], hits=work[2])
        for phase in ("load", "verify", "warm"):
            item[phase] = profile([r[phase] for r in times], [r[phase] for r in heaps])
        summary.append(item)
    return dict(cpu=cpu, rounds=ROUNDS, rows=summary)


def main():
    if not __debug__:
        raise SystemExit("Run without -O for validation.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["measure", "check"])
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    if args.mode == "measure":
        measure(args.out)
    report = summarize(list(map(json.loads, (args.out / "runs.jsonl").read_text().splitlines())))
    text = json.dumps(report, indent=2) + "\n"
    summary = args.out / "summary.json"
    if args.mode == "measure":
        with summary.open("x") as f:
            f.write(text)
    assert summary.read_bytes() == text.encode()
    print("shape n proofs steps hits load_us load_peak_B verify_us verify_peak_B warm_us warm_peak_B")
    for r in report["rows"]:
        print(r["shape"], r["n"], r["proofs"], r["steps"], r["hits"],
              r["load"]["median_us"], r["load"]["extra_peak_bytes"],
              r["verify"]["median_us"], r["verify"]["extra_peak_bytes"],
              r["warm"]["median_us"], r["warm"]["extra_peak_bytes"])


if __name__ == "__main__":
    main()
