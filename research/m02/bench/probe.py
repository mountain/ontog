"""From research/m02, after staging and building the release examples on Linux:
python3 -B bench/probe.py measure reports/probe
python3 -B bench/probe.py check reports/probe

Each cold sample loads in a fresh process (OS file cache left intact).
'first' is the first M0.2 mp check. RSS excludes the separate M0.1 machine.
Warm samples rotate case order after one discarded round. 'm01-mp' and
'm01-wi' use explicit maps to check substitutions for the same conclusions,
without extracting bindings or validating premises.
"""
import argparse
import csv
import io
import json
import math
import os
from pathlib import Path
from statistics import median
import subprocess

ROOT = Path(__file__).resolve().parents[1]
CASES = ("mp", "mp-wrong", "mp-first", "bad-type", "dv-ok", "dv-missing",
         "dv-overlap", "self", "short", "wi", "m01-mp", "m01-wi")
RSS = ("before_kib", "loaded_kib", "first_kib")
COLD = 21


def trace(out, measure, name, rounds):
    def run(n):
        exe = ROOT / "target/release/examples" / (name + "_m02")
        return subprocess.check_output([exe, str(n)], cwd=ROOT)

    def samples(kind, n):
        path = out / f"{kind}-{name}.jsonl"
        if measure:
            with path.open("xb") as f:
                for _ in range(1 if n else COLD):
                    f.write(run(n))
        return list(map(json.loads, path.read_text().splitlines()))

    cold = samples("cold", 0)
    setup, warmup, *warm = samples("warm", rounds)
    assert len(cold) == COLD and len(warm) == rounds
    for row in [*cold, setup]:
        assert row.keys() == {"load", "first", *RSS}
        assert all(row[k] > 0 for k in RSS)
    for i, row in enumerate([warmup, *warm]):
        assert row.keys() == {"i", *CASES} and row["i"] == i
    records = {k: [row[k] for row in cold] for k in ("load", "first")}
    records.update({k: [row[k] for row in warm] for k in CASES})
    return records, {k: median(row[k] for row in cold) for k in RSS}


def summarize(times, heaps):
    for case, ns in times.items():
        h = heaps[case]
        assert all(isinstance(t, int) and t > 0 for t in ns)
        assert all(len(r) == 5 and min(r) >= 0 and r[0] + r[1] >= r[2] for r in h)
        yield dict(operation=case, n=len(ns), heaps=len(h),
                   median_us=median(ns) / 1000, p95_us=sorted(ns)[math.ceil(.95 * len(ns)) - 1] / 1000,
                   extra_peak_bytes=median(r[1] for r in h), net_bytes=median(r[2] - r[0] for r in h),
                   allocated_bytes=median(r[3] for r in h), calls=median(r[4] for r in h))


def main():
    if not __debug__:
        raise SystemExit("Run without -O for validation.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("measure", "check"))
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    measure = args.mode == "measure"
    out = args.out
    if measure:
        core = max(os.sched_getaffinity(0))
        os.sched_setaffinity(0, {core})
        out.mkdir(parents=True, exist_ok=True)
        with (out / "cpu.txt").open("x") as f:
            print(core, file=f)
    cpu = int((out / "cpu.txt").read_text())
    times, rss = trace(out, measure, "time", 30 * len(CASES))
    heaps, _ = trace(out, measure, "heap", 4 * len(CASES))
    rows = list(summarize(times, heaps))
    buf = io.StringIO()
    writer = csv.DictWriter(buf, fieldnames=rows[0], delimiter="\t", lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    summary = dict(cpu=cpu, median_rss=rss, rows=rows)
    for name, text in (("profile.tsv", buf.getvalue()), ("summary.json", json.dumps(summary, indent=2) + "\n")):
        path = out / name
        if measure:
            with path.open("x") as f:
                f.write(text)
        else:
            assert path.read_bytes() == text.encode(), name
    print("CPU", cpu, "median RSS", rss)
    print(buf.getvalue(), end="")


if __name__ == "__main__":
    main()
