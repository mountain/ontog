"""A stronger alignment test. P=A^n, (P B)^n equals P (B P)^(n-1) B."""
import argparse
import json
import os
from pathlib import Path
import subprocess

import growth

if not __debug__:
    raise SystemExit("Run without -O")


def measure(out):
    core = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {core})
    out.mkdir(exist_ok=True, parents=True)
    with (out / "runs.jsonl").open("x") as log:
        for method in ("time", "heap"):
            data = subprocess.check_output(
                [f"target/release/examples/{method}_growth", "--rotation"], text=True)
            for line in data.splitlines():
                print(json.dumps(dict(json.loads(line), method=method, cpu=core)), file=log)


def summarize(out):
    rows = list(map(json.loads, (out / "runs.jsonl").read_text().splitlines()))
    cpu, = {r["cpu"] for r in rows}
    assert len(rows) == 84
    result = []
    for k in (4, 8, 12, 14, 20, 30):
        sample = [r for r in rows if r["depth"] == k]
        times, heaps = ([r for r in sample if r["method"] == m] for m in ("time", "heap"))
        for group in (times, heaps):
            assert [r["round"] for r in group] == list(range(1, 8))
        counts, = {(r["nodes"], r["steps"], r["uses"], r["proofs"], r["hits"], r["width"])
                   for r in sample}
        nodes, steps, uses, proofs, hits, width = counts
        assert width == (2**k+1)*2**k and steps == 5*k+5 and nodes == 4*k+5
        assert uses == proofs+hits and hits > 0
        cost = growth.profile([r["cost"] for r in times], [r["cost"] for r in heaps])
        result.append(dict(depth=k, nodes=nodes, steps=steps, uses=uses, proofs=proofs,
                           hits=hits, width=width, **cost))
    return json.dumps(dict(cpu=cpu, rows=result), indent=2) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("measure", "check"))
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    path = args.out / "summary.json"
    if args.mode == "measure":
        measure(args.out)
        with path.open("x") as f:
            f.write(summarize(args.out))
    assert path.read_text() == summarize(args.out)
    print(path.read_text())
