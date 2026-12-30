"""Run the same Linux probe binaries against two Fibonacci deployments."""
import csv
import json
from math import ceil
import os
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys


CASES = ("sixth-prime", "composite-at-prime")
ROUNDS = 8


def times(phase, samples):
    values = sorted(samples)
    # Raw times are ns. Nearest-rank p95 for eight first calls is the maximum.
    return {phase + "_n": len(values),
            phase + "_p50_us": round(median(values) / 1000, 3),
            phase + "_p95_us": round(values[ceil(0.95 * len(values)) - 1] / 1000, 3)}


def summary(records, case, version):
    group = [r for r in records if r["case"] == case and r["version"] == version]
    timed = [r for r in group if r["mode"] == "time"]
    heap = [r for r in group if r["mode"] == "heap"]
    return dict(case=case, version=version, binding="limit=9999", rows=len(timed[0]["rows"]),
                **times("first", (r["first_ns"] for r in timed)),
                **times("warm", (ns for r in timed for ns in r["warm_ns"])),
                heap_n=len(heap), warm_peak_extra_B=max(r["warm"][1] for r in heap),
                warm_RSS_KiB=median(r["rss_hwm_KiB"][3][0] for r in timed))


def main(linear, out):
    current = Path.cwd().resolve()
    if linear == current:
        raise ValueError("Provide a distinct linear deployment")
    roots = {"linear": linear, "current": current}
    env = os.environ.copy()
    env.pop("ONTOG_ROOT", None)
    records, expected = [], {}
    for mode, executable in [("time", "probe"), ("heap", "probe_heap")]:
        binary = current / "target/release/examples" / executable
        for i in range(ROUNDS):
            for j, case in enumerate(CASES):
                labels = list(roots)
                if (i + j) % 2:
                    labels.reverse()
                for order, label in enumerate(labels):
                    result = json.loads(subprocess.check_output(
                        [binary, case, "limit", "9999"], cwd=roots[label], env=env))
                    table = [result["keys"], result["rows"]]
                    if expected.setdefault(case, table) != table:
                        raise ValueError(f"Different table in {case}, {label}, {mode}, round {i}")
                    if mode == "time" and len(result["warm_ns"]) != 9:
                        raise ValueError("Expected nine timed warm calls per process")
                    records.append(dict(case=case, version=label, binding="limit=9999",
                                        mode=mode, round=i, order=order, **result))

    cpu = next((line.split(":", 1)[1].strip()
                for line in Path("/proc/cpuinfo").read_text().splitlines()
                if line.startswith("model name")), "")
    raw = dict(platform=platform.platform(), cpu=cpu, python=platform.python_version(),
               affinity=sorted(os.sched_getaffinity(0)), records=records)
    rows = [summary(records, case, label) for case in CASES for label in roots]
    out.mkdir(exist_ok=True, parents=True)
    (out / "raw.json").write_text(json.dumps(raw, ensure_ascii=False, indent=2) + "\n",
                                  encoding="utf-8")
    with (out / "summary.tsv").open("w", newline="", encoding="utf-8") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(rows[0]), delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    print(f"Verified complete result tables in {len(records)} processes. Results in {out}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: python3 -B checks/fib_meter.py target/linear reports/meter")
    main(Path(sys.argv[1]).resolve(), Path(sys.argv[2]))
