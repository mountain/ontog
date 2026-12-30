"""Bound variable support. Timings exclude construction of the inputs and deployment."""
import argparse
import json
import os
from pathlib import Path
import shutil
from statistics import median
import subprocess
from tempfile import TemporaryDirectory

if not __debug__:
    raise SystemExit("Run without -O")
parser = argparse.ArgumentParser()
parser.add_argument("action", choices=["measure", "check"])
parser.add_argument("out", type=Path)
args = parser.parse_args()
raw = args.out / "raw.jsonl"
summary = args.out / "summary.json"
sizes = [1, 4, 16, 32, 64]


def deployment(d, n):
    root = shutil.copytree("target/deployment", Path(d) / "test")
    symbols = [f"{c}{i}" for c in "ab" for i in range(n)]
    for name, content in [
        ("contexts", "big"),
        ("declarations", "\n\n".join(s + "\nwff" for s in symbols)),
        ("active", "big\n" + " ".join(symbols)),
    ]:
        with (root / "data" / f"{name}.relation").open("a") as f:
            print("\n" + content, file=f)
    return root


if args.action == "measure":
    core = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {core})
    args.out.mkdir(parents=True, exist_ok=True)
    with raw.open("x") as f:
        for n in sizes:
            with TemporaryDirectory() as tmp:
                root = deployment(tmp, n)
                for probe in ["time", "heap"]:
                    lines = subprocess.check_output([f"target/release/examples/{probe}_growth",
                                                     root, str(n)], text=True)
                    for row in map(json.loads, lines.splitlines()):
                        print(json.dumps(dict(row, probe=probe, cpu=core)), file=f)
data = list(map(json.loads, raw.read_text().splitlines()))
assert len(data) == len(sizes)*84 and len({r["cpu"] for r in data}) == 1
out = []
for n in sizes:
    for mode in ["first-missing", "all-licensed"]:
        rows = [r for r in data if r["mode"] == mode and r["size"] == n]
        visits, = {r["visits"] for r in rows}
        ns = [r["cost"] for r in rows if r["probe"] == "time"]
        heap = [r["cost"][1] for r in rows if r["probe"] == "heap"]
        assert len(ns) == len(heap) == 21 and min(ns) > 0 and min(heap) > 0
        out.append(dict(n=n, mode=mode, visits=visits, median_us=median(ns)/1000,
                        peak_bytes=median(heap)))
text = json.dumps(out, indent=2) + "\n"
if args.action == "measure":
    with summary.open("x") as f:
        f.write(text)
assert summary.read_text() == text
for row in out:
    print(*row.values())
