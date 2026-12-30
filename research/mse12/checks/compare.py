"""Paired Linux release probes. Run after building the examples in both roots."""
import csv
import json
import math
import os
import platform
import statistics
import subprocess
import sys
from pathlib import Path

CASES = [
    ("divisors", "n", "360"),
    ("divisor-count", "n", "360"),
    ("has-divisor", "n", "360"),
    ("largest-prime", "limit", "100"),
    ("nearest-by-count", "limit", "100"),
    ("largest-by-absence", "limit", "100"),
    ("nearest-prime", "limit", "100"),
    ("count-after-maximum", "limit", "100"),
]
if len(sys.argv) != 4:
    sys.exit("python3 -B checks/compare.py OLD_ROOT NEW_ROOT OUTPUT_DIR")
old, new, out = (Path(x).resolve() for x in sys.argv[1:])
out.mkdir(parents=True, exist_ok=True)
roots = {"old": old, "new": new}
for filename in ("probe.rs", "probe_heap.rs"):
    if (old / "examples" / filename).read_bytes() != (new / "examples" / filename).read_bytes():
        sys.exit(f"probe sources differ: {filename}")

reference = {}
records = []


def run(mode, rounds):
    binary = "probe" if mode == "time" else "probe_heap"
    for i in range(rounds):
        for j, (name, key, value) in enumerate(CASES):
            labels = list(roots)
            if (i + j) % 2:
                labels.reverse()
            for order, label in enumerate(labels):
                root = roots[label]
                result = json.loads(subprocess.check_output(
                    [root / "target/release/examples" / binary, name, key, value], cwd=root
                ))
                table = [result["keys"], result["rows"]]
                if table != reference.setdefault(name, table):
                    raise ValueError(f"unequal result for {name} in {label}, round {i}")
                records.append(dict(case=name, binding=f"{key}={value}", version=label,
                                    mode=mode, round=i, order=order, **result))


def times(values, phase):
    # Nanoseconds to microseconds. p95 is the nearest-rank observation.
    s = sorted(values)
    return {phase + "_n": len(s),
            phase + "_median_us": round(statistics.median(s) / 1000, 3),
            phase + "_p95_us": round(s[math.ceil(len(s) * 0.95) - 1] / 1000, 3)}


def summarize(label, name=None):
    group = [r for r in records if r["version"] == label and (not name or r["case"] == name)]
    t = [r for r in group if r["mode"] == "time"]
    h = [r for r in group if r["mode"] == "heap"]
    row = {"version": label}
    if name:
        row.update(case=name, binding=t[0]["binding"], rows=len(t[0]["rows"]))
        row.update(times((r["first_ns"] for r in t), "first"))
        row.update(times((v for r in t for v in r["warm_ns"]), "warm"))
        stages = ("first", "warm")
        reads = {"after_first_RSS_KiB": (2, 0), "after_warm_RSS_KiB": (3, 0),
                 "end_HWM_KiB": (3, 1)}
    else:
        row.update(times((r["load_ns"] for r in t), "load"))
        stages = ("load",)
        reads = {"initial_RSS_KiB": (0, 0), "loaded_RSS_KiB": (1, 0), "loaded_HWM_KiB": (1, 1)}
    for stage in stages:
        row[stage + "_peak_extra_B"] = max(r[stage][1] for r in h)
        row[stage + "_end_extra_B"] = statistics.median(r[stage][2] - r[stage][0] for r in h)
        row[stage + "_requested_B"] = statistics.median(r[stage][3] for r in h)
        row[stage + "_requests"] = statistics.median(r[stage][4] for r in h)
    for column, (i, j) in reads.items():
        row[column] = statistics.median(r["rss_hwm_KiB"][i][j] for r in t)
    return row


def save(file, rows):
    with (out / file).open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(rows[0]), delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


run("time", 12)
run("heap", 2)
cpu = next((line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
            if line.startswith("model name")), "")
raw = dict(platform=platform.platform(), cpu=cpu, python=platform.python_version(), affinity=sorted(os.sched_getaffinity(0)), records=records)
(out / "raw.json").write_text(json.dumps(raw, ensure_ascii=False, indent=2) + "\n")
save("load.tsv", [summarize(v) for v in roots])
save("queries.tsv", [summarize(v, name) for name, _, _ in CASES for v in roots])
print(f"Verified matching tables in {len(records)} processes. Results in {out}")
