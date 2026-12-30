"""Compare alignment and reuse policies on the same ordered DAG."""
from pathlib import Path
from tempfile import TemporaryDirectory
import argparse
import json
import os
import shutil
import subprocess

import growth

if not __debug__:
    raise SystemExit("Run without -O")


def measure(out):
    out.mkdir(parents=True, exist_ok=True)
    cpu = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    with TemporaryDirectory() as d, (out / "runs.jsonl").open("x") as log:
        args = ["--policies"]
        for old, new in [("from-left", "from-right"), ("prior-equality", "prove-again")]:
            path = shutil.copytree("target/deployment", Path(d) / new)
            cfg = path / "data/interval.schemeta"
            cfg.write_text(cfg.read_text().replace(old, new))
            args.append(path)
        for method in ("time", "heap"):
            result = subprocess.check_output(
                [f"target/release/examples/{method}_growth", *args], text=True)
            for r in map(json.loads, result.splitlines()):
                print(json.dumps(dict(r, cpu=cpu, method=method)), file=log)


def summarize(out):
    raw = list(map(json.loads, (out / "runs.jsonl").read_text().splitlines()))
    assert len(raw) == 126
    cpu, = {r["cpu"] for r in raw}
    results = []
    for k in (4, 8, 10):
        for policy in ("left", "right", "fresh"):
            rows = [r for r in raw if r["depth"] == k and r["profile"] == policy]
            t, h = ([r for r in rows if r["method"] == kind] for kind in ("time", "heap"))
            for group in (t, h):
                assert [r["round"] for r in group] == list(range(7))
            cost = growth.profile([r["cost"] for r in t], [r["cost"] for r in h])
            counts, = {(r["uses"], r["proofs"], r["hits"], r["nodes"]) for r in rows}
            uses, proofs, hits, nodes = counts
            assert nodes == 3*k+6 and proofs+hits == uses
            if policy == "fresh":
                assert hits == 0 and uses == 4 << k
            elif policy == "left":
                assert (uses, proofs, hits) == (2*k+6, k+5, k+1)
            else:
                assert hits > 0
            results.append(dict(depth=k, profile=policy, uses=uses, proofs=proofs,
                                hits=hits, nodes=nodes, **cost))
    return json.dumps(dict(cpu=cpu, results=results), indent=2) + "\n"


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
