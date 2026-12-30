"""Pool the individual samples of compatible runs, not their medians."""
import csv
import json
import sys
from pathlib import Path
from statistics import median
from math import ceil

records = []
answers = {}
for directory in sys.argv[1:]:
    data = json.loads((Path(directory) / "raw.json").read_text())
    for r in data["records"]:
        evidence = [r["keys"], r["rows"]]
        assert answers.setdefault(r["case"], evidence) == evidence
        records.append(r)
assert records
out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
out.writerow("phase case version samples p50_us p95_us peak_extra_B end_extra_B RSS_KiB".split())
for phase in ("load", "first", "warm"):
    idx = {"load": 1, "first": 2, "warm": 3}[phase]
    for case in (["all"] if phase == "load" else answers):
        for version in ("old", "new"):
            chosen = [r for r in records if r["version"] == version and (case == "all" or r["case"] == case)]
            timed = [r for r in chosen if r["mode"] == "time"]
            allocated = [r[phase] for r in chosen if r["mode"] == "heap"]
            times = sorted(ns for r in timed for ns in (r["warm_ns"] if phase == "warm" else [r[phase+"_ns"]]))
            out.writerow([phase, case, version, len(times), round(median(times)/1000,3),
                          round(times[ceil(0.95*len(times))-1]/1000,3), max(a[1] for a in allocated),
                          median(a[2]-a[0] for a in allocated), median(r["rss_hwm_KiB"][idx][0] for r in timed)])
