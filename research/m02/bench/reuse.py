"""Control for constructing a deep prefix immediately before a measurement."""
from pathlib import Path
import argparse
import json
import os
from statistics import median
import subprocess
from tempfile import TemporaryDirectory
from shutil import copytree

if not __debug__:
    raise SystemExit("Run without -O")
parser = argparse.ArgumentParser()
parser.add_argument("mode", choices=["measure","check"])
parser.add_argument("directory", type=Path)
args = parser.parse_args()
raw = args.directory / "runs.jsonl"
summary = args.directory / "summary.json"
if args.mode == "measure":
    cpu = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    args.directory.mkdir(exist_ok=False, parents=True)
    with TemporaryDirectory() as tmp:
        root = copytree("target/deployment", Path(tmp) / "test")
        with (root / "data/assertions.relation").open("a") as f:
            print("\nmany\nrequirements\nconsequent", file=f)
        text = (root / "data/syntax.relation").read_text()
        for i in range(2):
            text += f"\n$e\nneed{i}\nantecedent\n"
        (root / "data/requirements.relation").write_text(text)
        output = subprocess.check_output(["target/release/examples/reuse", root], text=True)
        with raw.open("x") as f:
            for row in map(json.loads,output.splitlines()):
                print(json.dumps(dict(row,cpu=cpu)),file=f)
rows = list(map(json.loads, raw.read_text().splitlines()))
assert len(rows) == 1024 and len({r["cpu"] for r in rows}) == 1
assert len({r["visits"] for r in rows}) == 1
report = []
for base in [0, 16384]:
    for success in [True, False]:
        group = [r for r in rows if r["base"] == base and r["pass"] is success]
        assert [r["index"] for r in group] == list(range(1,257))
        report.append(dict(base=base, success=success, visits=group[0]["visits"],
                           median_us=median(r["ns"] for r in group)/1000))
text = json.dumps(report,indent=2) + "\n"
if args.mode == "measure":
    with summary.open("x") as f:
        f.write(text)
assert summary.read_text() == text
print(text)
