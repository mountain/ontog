"""Paired six-scene probes. Run from research/w1 after staging and building release examples."""
import argparse
import csv
import io
import json
import math
import subprocess
from pathlib import Path
from statistics import median

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("out", type=Path)
parser.add_argument("--check", action="store_true")
parser.add_argument("--cold", type=int, default=21)
parser.add_argument("--warm", type=int, default=200)
parser.add_argument("--heap", type=int, default=20)
args = parser.parse_args()
if min(args.cold, args.warm, args.heap) < 1:
    parser.error("positive sample counts required")
if not args.check:
    args.out.mkdir(parents=True, exist_ok=True)


def sample(mode, count):
    def run(n):
        binary = root / "target/release/examples" / f"scope_{mode}"
        data = subprocess.check_output([binary, str(n)], cwd=root, text=True)
        rows = list(map(json.loads, data.splitlines()))
        assert len(rows) == (n + 2 if n else 1)
        return rows

    def raw(label):
        path = args.out / f"{label}-{mode}.jsonl"
        if args.check:
            return list(map(json.loads, path.read_text().splitlines()))
        records = [run(0)[0] for _ in range(args.cold)] if label == "cold" else run(count)
        path.write_text("".join(json.dumps(x) + "\n" for x in records))
        return records

    cold, warm = raw("cold"), raw("warm")
    assert len(cold) == args.cold
    assert [r["i"] for r in warm[1:]] == list(range(count + 1))
    # Warm runs start with a process-load record and one full untallied cycle.
    observations = warm[2:]
    data = {key: [r[key] for r in cold] for key in ("load", "first")}
    for key in ("fresh", "cached"):
        data[key] = [r[key] for r in observations]
    for event in ("put", "delete"):
        for op in ("edit", "total", "rebuild", "explain"):
            data[f"{event}.{op}"] = [r[event][op] for r in observations]
    rss = dict(load_kib=median(x["loaded"][0] for x in cold),
               first_kib=median(x["after"][0] for x in cold),
               end_kib=warm[-1]["after"][0], peak_kib=warm[-1]["after"][1])
    return data, rss


def profile(name, ns, heaps):
    # [initial live bytes, peak above initial, final live bytes, traffic, calls]
    assert all(len(h) == 5 and h[0] + h[1] >= h[2] for h in heaps)
    return dict(phase=name, timings=len(ns), heap_samples=len(heaps),
                median_us=median(ns)/1000,
                p95_us=sorted(ns)[math.ceil(len(ns)*.95)-1]/1000,
                median_peak_kib=round(median(h[1] for h in heaps)/1024, 3),
                max_peak_kib=round(max(h[1] for h in heaps)/1024, 3),
                median_live_delta_kib=round(median(h[2]-h[0] for h in heaps)/1024, 3),
                median_traffic_kib=round(median(h[3] for h in heaps)/1024, 3),
                median_calls=median(h[4] for h in heaps))


times, rss_kib = sample("time", args.warm)
allocations, _ = sample("heap", args.heap)
rows = [profile(k, t, allocations[k]) for k, t in times.items()]
paired = {}
for event in ("put", "delete"):
    pairs = list(zip(times[event+".total"], times[event+".rebuild"], strict=True))
    paired[event] = dict(faster=sum(a < b for a,b in pairs),
                         samples=len(pairs), median_saved_us=median(b-a for a,b in pairs)/1000)
summary = dict(timing_process_rss=rss_kib, paired=paired, profile=rows)
stream = io.StringIO(newline="")
writer = csv.DictWriter(stream, rows[0].keys(), delimiter="\t", lineterminator="\n")
writer.writeheader()
writer.writerows(rows)
for filename, data in [("profile.tsv", stream.getvalue()),
                       ("summary.json", json.dumps(summary, indent=2) + "\n")]:
    path = args.out / filename
    if args.check:
        if path.read_text() != data:
            raise ValueError(f"{filename} differs from the raw observations")
    else:
        path.write_text(data)
print(rss_kib)
print(paired)
print(stream.getvalue())
