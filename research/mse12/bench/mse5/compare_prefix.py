"""Compare two measure.sh directories, including every old/new seed pair.

Usage: python3 -B bench/mse5/compare_prefix.py reports/prefix
"""
import json
from math import ceil
from pathlib import Path
from statistics import median
import sys

IDS = [f"{family}{i}" for family in "PCLD" for i in (1, 2, 3)]
FIELDS = "id seed attempts params question rows answer work verified".split()
PHASES = "construct parse solve_remaining answer verify".split()


def read(root, name):
    with (root / (name + ".jsonl")).open(encoding="utf-8") as f:
        return [json.loads(line) for line in f]


def index(root, name, seeds):
    rows = read(root, name)
    by = {(r["id"], r["seed"]): r for r in rows}
    if len(rows) != len(by) or by.keys() != {(i, s) for i in IDS for s in range(seeds)}:
        raise ValueError(f"{root}/{name} missing, duplicate or unexpected samples")
    return by


def compare(a, b, label):
    for key, row in a.items():
        for field in FIELDS:
            if json.dumps(row[field], sort_keys=True) != json.dumps(b[key][field], sort_keys=True):
                raise ValueError(f"{label} {key} changed {field}")
        if row["verified"] is not True:
            raise ValueError(f"{label} {key} did not verify")


def times(rows):
    # Wall time excludes the separate fresh-solve cross-check. P95 uses nearest rank.
    wall = sorted(r["total_ns"] for r in rows)
    return dict(
        samples=len(rows), rows=sum(len(r["rows"]) for r in rows),
        different_questions=len({tuple(r["question"]) for r in rows}),
        attempts=sum(r["attempts"] for r in rows), entered=sum(r["entered"] for r in rows),
        median_attempts=median(r["attempts"] for r in rows), max_attempts=max(r["attempts"] for r in rows),
        prefix_cuts=sum(r.get("prefix_cuts", 0) for r in rows),
        skipped_slots=sum(r.get("skipped_slots", 0) for r in rows),
        median_ms=median(wall) / 1e6, p95_ms=wall[ceil(.95 * len(wall)) - 1] / 1e6,
        sum_ms=sum(wall) / 1e6,
        phase_us={p: median(r["ns"][p] for r in rows) / 1e3 for p in PHASES},
        phase_sum_ms={p: sum(r["ns"][p] for r in rows) / 1e6 for p in PHASES},
    )


def heap(rows):
    # extra_peak is measured above the cycle baseline. Phase peaks have separate baselines.
    traffic = [sum(s[3] for s in r["phases"]) for r in rows]
    calls = [sum(s[4] for s in r["phases"]) for r in rows]
    return dict(
        heap_samples=len(rows),
        median_peak_kib=median(r["extra_peak"] for r in rows) / 1024,
        max_peak_kib=max(r["extra_peak"] for r in rows) / 1024,
        heap_traffic_kib=median(traffic) / 1024, heap_traffic_sum_kib=sum(traffic) / 1024,
        heap_calls=median(calls), heap_calls_sum=sum(calls),
        phase_peak_kib={p: median(r["phases"][j][1] for r in rows) / 1024
                        for j, p in enumerate(PHASES)},
        phase_traffic_kib={p: median(r["phases"][j][3] for r in rows) / 1024
                           for j, p in enumerate(PHASES)},
    )


def profile(root):
    loads = read(root, "startup")
    first = index(root, "first", 1)
    cycles = index(root, "cycles", 101)
    alloc = index(root, "allocations", 21)
    if len(loads) != 21:
        raise ValueError(f"{root} expected 21 load samples")
    compare(first, cycles, f"{root} fresh vs seed 0")
    for key, row in alloc.items():
        if row["attempts"] != cycles[key]["attempts"] or row["rows"] != len(cycles[key]["rows"]):
            raise ValueError(f"{root} {key} allocator mismatch")
    load = next(iter(alloc.values()))["load"]
    # RSS is process-wide. The timed run emits it only at the end of each seed.
    rss = [r["kib"] for r in cycles.values() if "kib" in r]
    startup = sorted(r["load_ns"] for r in loads)
    summary = dict(
        startup=dict(samples=len(loads), median_ms=median(startup) / 1e6,
                     p95_ms=startup[ceil(.95 * len(loads)) - 1] / 1e6,
                     heap_peak_kib=load[1] / 1024, heap_live_kib=load[2] / 1024),
        rss=dict(after_load_kib=median(r["kib"]["VmRSS"] for r in loads),
                 hwm_kib=max(m["VmHWM"] for m in rss), end_kib=rss[-1]["VmRSS"]),
        first={}, warm={},
    )
    for tag in IDS + ["ALL"]:
        ids = IDS if tag == "ALL" else [tag]
        cold = [first[i, 0] for i in ids]
        summary["first"][tag] = dict(times(cold), rss_kib=median(r["kib"]["VmRSS"] for r in cold))
        warm = times([r for (i, s), r in cycles.items() if i in ids and s > 0])
        warm.update(heap([r for (i, s), r in alloc.items() if i in ids and s > 0]))
        summary["warm"][tag] = warm
    return summary, cycles


if __name__ == "__main__":
    root = Path(sys.argv[1])
    old, before = profile(root / "old")
    new, after = profile(root / "new")
    compare(before, after, "old vs new")
    print(json.dumps(dict(matched_cycles=len(before), matched_fields=FIELDS, old=old, new=new), indent=2))
