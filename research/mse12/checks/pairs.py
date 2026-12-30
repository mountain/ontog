"""Describe matched processes. One vote per pair regardless of warm repetitions."""
from pathlib import Path
import csv
import json
from statistics import median
import sys

groups = {}
for path in sys.argv[1:]:
    records = json.loads((Path(path) / "raw.json").read_text(encoding="utf-8"))["records"]
    timed = [r for r in records if r["mode"]=="time"]
    assert timed and len(timed) % 2 == 0
    for a,b in zip(timed[::2], timed[1::2]):
        assert (a["case"], a["binding"], a["round"]) == (b["case"], b["binding"], b["round"])
        assert a["order"] == 0 and b["order"] == 1
        old,new = sorted((a,b),key=lambda r: r["version"],reverse=True)
        assert (old["version"],new["version"]) == ("old","new")
        for phase,measure in [("load",lambda r:r["load_ns"]), ("first",lambda r:r["first_ns"]),
                              ("warm",lambda r:median(r["warm_ns"]))]:
            case = "all" if phase == "load" else a["case"]
            groups.setdefault((phase,case),[]).append(measure(new)/measure(old))

out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
out.writerow(["phase","case","pairs","slower","median_ratio"])
for (phase,case), ratios in groups.items():
    out.writerow([phase,case,len(ratios),sum(r>1 for r in ratios),round(median(ratios),5)])
