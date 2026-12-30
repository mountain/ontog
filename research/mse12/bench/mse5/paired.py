"""Validate paired replays against standalone measurements and summarize drift."""
import json
import sys
from pathlib import Path
from statistics import median
from math import ceil
from compare_prefix import IDS, PHASES, index, read

root = Path(sys.argv[1])
raw = read(root, "pairs")
records = {(r["id"], r["seed"]): r for r in raw}
if len(raw) != len(records) or set(records) != {(i, s) for i in IDS for s in range(101)}:
    raise ValueError("missing or duplicate pairs")
for side in ("old", "new"):
    for key, r in index(root / side, "cycles", 101).items():
        pair = records[key]
        if pair["attempts"] != r["attempts"] or any(
                pair[side][k] != r.get(k, 0) for k in ("entered", "prefix_cuts", "skipped_slots")):
            raise ValueError((key, side, "standalone disagreement"))

def summary(rows):
    ns = sorted(x["total_ns"] for x in rows)
    return dict(median_ms=median(ns) / 1e6, sum_ms=sum(ns) / 1e6,
                p95_ms=ns[ceil(.95 * len(ns)) - 1] / 1e6,
                phase_us={p: median(x["ns"][j] for x in rows) / 1e3 for j,p in enumerate(PHASES)})

report = {}
for case in IDS + ["ALL"]:
    pairs = [r for r in raw if r["seed"] and case in (r["id"], "ALL")]
    if sum(x["old_first"] for x in pairs) * 2 != len(pairs):
        raise ValueError("unbalanced order")
    d = {side: summary([p[side] for p in pairs]) for side in ("old", "new")}
    savings = [p["old"]["total_ns"]-p["new"]["total_ns"] for p in pairs]
    d.update(n=len(pairs), faster=sum(x > 0 for x in savings), median_saved_us=median(savings)/1e3)
    report[case] = d
print(json.dumps(report, indent=2))
