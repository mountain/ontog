"""Hold the output wff A constant and double the intermediate formula."""
import argparse
import json
import os
from pathlib import Path
import subprocess
from sharing import profile

if not __debug__:
    raise SystemExit("Run without -O")
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("mode", choices=["measure", "check"])
parser.add_argument("out", type=Path)
args = parser.parse_args()
out = args.out
if args.mode == "measure":
    out.mkdir(exist_ok=True, parents=True)
    cpu = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    with (out/"runs.jsonl").open("x") as f:
        for method in ("time", "heap"):
            run = subprocess.check_output([f"target/release/examples/{method}_formula"], text=True)
            for record in map(json.loads, run.splitlines()):
                print(json.dumps(dict(record, method=method, cpu=cpu)), file=f)
rows = list(map(json.loads, (out/"runs.jsonl").read_text().splitlines()))
assert len(rows) == 112 and len({r["cpu"] for r in rows}) == 1
summary = []
for depth in (0, 4, 8, 12):
    for shared in (False, True):
        group = [r for r in rows if r["depth"] == depth and r["shared"] is shared]
        width = 3 + (2 << depth)
        nodes = (depth if shared else 2 * depth) + 3
        assert all((r["width"], r["output"], r["nodes"], r["letters"]) ==
                   (width, 5, nodes, nodes + int(shared)) for r in group)
        samples = []
        for method in ("time", "heap"):
            arm = [r for r in group if r["method"] == method]
            assert [r["round"] for r in arm] == list(range(1, 8))
            samples.append([r["sample"] for r in arm])
        summary.append(dict(depth=depth, shared=shared, width=width, nodes=nodes, **profile(*samples)))
text = json.dumps(summary, indent=2) + "\n"
if args.mode == "measure":
    with (out/"summary.json").open("x") as file:
        file.write(text)
assert text == (out/"summary.json").read_text()
for item in summary:
    print(*(item[k] for k in ("depth", "shared", "width", "nodes", "median_us", "extra_peak_bytes")))
