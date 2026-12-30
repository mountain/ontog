"""Vary only stack depth, the number of essential hypotheses and failure position."""
import argparse
import json
import os
from pathlib import Path
from shutil import copytree
from statistics import median
import subprocess
from tempfile import TemporaryDirectory

if not __debug__:
    raise SystemExit("Run without -O")
parser = argparse.ArgumentParser()
parser.add_argument("mode", choices=["measure", "check"])
parser.add_argument("directory", type=Path)
args = parser.parse_args()
raw = args.directory / "runs.jsonl"
summary = args.directory / "summary.json"
sizes = [2, 16, 256]


def deployment(tmp, n):
    root = copytree("target/deployment", Path(tmp) / "test")
    data = root / "data"
    with (data / "assertions.relation").open("a") as f:
        print("\nmany\nrequirements\nconsequent", file=f)
    text = (data / "syntax.relation").read_text()
    for i in range(n):
        text += f"\n$e\nneed{i}\nantecedent\n"
    (data / "requirements.relation").write_text(text)
    return root


if args.mode == "measure":
    cpu = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    args.directory.mkdir(exist_ok=False, parents=True)
    with raw.open("x") as f:
        for n in sizes:
            with TemporaryDirectory() as tmp:
                root = deployment(tmp, n)
                for method in ["time", "heap"]:
                    run = subprocess.check_output(
                        [f"target/release/examples/{method}_demand", root, str(n)], text=True)
                    for item in map(json.loads, run.splitlines()):
                        print(json.dumps(dict(item, method=method, cpu=cpu)), file=f)
rows = list(map(json.loads, raw.read_text().splitlines()))
assert len(rows) == 4 * 3 * 2 * 31 and len({r["cpu"] for r in rows}) == 1
report = []
for n, prefix in [(2, 0), (2, 16384), (16, 0), (256, 0)]:
    for mode in ["pass", "early", "late"]:
        group = [r for r in rows if (r["count"], r["prefix"], r["mode"]) == (n, prefix, mode)]
        inspected, = {r["inspected"] for r in group}
        visits, = {r["visits"] for r in group}
        ns = [r["cost"] for r in group if r["method"] == "time"]
        peak = [r["cost"][1] for r in group if r["method"] == "heap"]
        assert len(ns) == len(peak) == 31 and min(ns) > 0 and min(peak) > 0
        assert inspected == (1 if mode == "early" else n)
        report.append(dict(count=n, prefix=prefix, mode=mode, checked=inspected,
                           visits=visits, median_us=median(ns)/1000, peak_bytes=median(peak)))
for mode in ["pass", "early", "late"]:
    assert len({r["visits"] for r in report if r["mode"] == mode and r["count"] == 2}) == 1
assert len({r["visits"] for r in report if r["mode"] == "early"}) == 1
text = json.dumps(report, indent=2) + "\n"
if args.mode == "measure":
    with summary.open("x") as f:
        f.write(text)
assert summary.read_text() == text
for r in report:
    print(*r.values())
