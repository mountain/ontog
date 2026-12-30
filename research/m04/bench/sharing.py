"""Measure three encodings of the same binary proof in release mode on Linux.

python3 -B bench/sharing.py measure reports/sharing
python3 -B bench/sharing.py check reports/sharing

The source string is already resident when loading starts. Each sample builds
a fresh machine and measures its first and fifth requests for the same target.
Heap peaks include the returned report and exclude pre-existing allocations.
Timing and allocation instrumentation use separate binaries pinned to one CPU.
"""
import argparse
import json
import os
from pathlib import Path
from statistics import median
import subprocess

ROUNDS = 11
CASES = [(shape, d, 0) for d in (0, 4, 8, 10) for shape in ("plain", "coded", "shared")]
CASES += [("shared", d, 0) for d in (32, 128, 1024)] + [("shared", 4, 1024)]
PRELUDE = ("$c |- T $.\nfact $a |- T $.\n"
           "${ left $e |- T $. right $e |- T $. merge $a |- T $. $}\n")


def proof_bytes(shape, depth):
    if shape == "plain":
        # L occurrences of 'fact', L-1 occurrences of 'merge' and 2L-2 spaces.
        return 11 * (1 << depth) - 7
    table = len("( fact merge ) ")
    if shape == "coded":
        return table + (1 << (depth + 1)) - 1
    # Start with A and one Z, read, B per level. The last saved slot is
    # 2 + depth. Slots past 20, 120, 620, ... each add one more prefix digit.
    size = table + 1 + 3 * depth
    boundary = 20
    while boundary < 2 + depth:
        size += 2 + depth - boundary
        boundary = 5 * boundary + 20
    return size


def measure(out):
    cpu = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    out.mkdir(exist_ok=True, parents=True)
    with (out / "runs.jsonl").open("x") as f:
        for method in ("time", "heap"):
            binary = f"target/release/examples/{method}_sharing"
            data = subprocess.check_output([binary], text=True)
            for item in map(json.loads, data.splitlines()):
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
    for shape, depth, unused in CASES:
        group = [r for r in rows if (r["shape"], r["depth"], r["unused"]) == (shape, depth, unused)]
        expanded = (1 << (depth + 1)) - 1
        nodes, saves, reads = (2 * depth + 1, depth, depth) if shape == "shared" else (expanded, 0, 0)
        size = proof_bytes(shape, depth)
        full = len(PRELUDE + "target $p |- T $=  $.\n") + size
        if unused:
            full += len("other $p |- T $=  $.\n") + proof_bytes("shared", unused)
        assert {(r["nodes"], r["saves"], r["reads"]) for r in group} == {(nodes, saves, reads)}
        assert {(r["input_bytes"], r["proof_bytes"]) for r in group} == {(full, size)}
        times, heaps = ([r for r in group if r["method"] == m] for m in ("time", "heap"))
        for samples in (times, heaps):
            assert [r["round"] for r in samples] == list(range(1, ROUNDS + 1))
        # This theoretical count exceeds machine integer widths at high depth.
        item = dict(shape=shape, depth=depth, unused=unused, input_bytes=full,
                    proof_bytes=size, expanded_nodes=str(expanded), nodes=nodes, saves=saves,
                    reads=reads, label_steps=nodes - reads, instructions=nodes + saves)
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
    path = args.out / "summary.json"
    if args.mode == "measure":
        with path.open("x") as f:
            f.write(text)
    assert path.read_bytes() == text.encode()
    print("shape depth unused proof_B nodes saves reads load_us load_peak_B "
          "verify_us verify_peak_B warm_us warm_peak_B")
    for r in report["rows"]:
        print(r["shape"], r["depth"], r["unused"], r["proof_bytes"],
              r["nodes"], r["saves"], r["reads"],
              r["load"]["median_us"], r["load"]["extra_peak_bytes"],
              r["verify"]["median_us"], r["verify"]["extra_peak_bytes"],
              r["warm"]["median_us"], r["warm"]["extra_peak_bytes"])


if __name__ == "__main__":
    main()
