"""Validate the six execution orders, counters and warm times for all builds."""
import json
import math
import sys
from collections import Counter
from pathlib import Path
from statistics import median

from compare_prefix import IDS, PHASES, index
from propagate_summary import BUILDS, COUNTERS

def single(samples):
    ns = sorted(s["total_ns"] for s in samples)
    return dict(n=len(ns), median_ms=median(ns)/1e6, p95_ms=ns[math.ceil(.95*len(ns))-1]/1e6,
                sum_s=sum(ns)/1e9,
                phase_us={p:median(s["ns"][i] for s in samples)/1e3 for i,p in enumerate(PHASES)})

def compare(pairs, a, b):
    def ratio(fields):
        values=[math.log(x/y) for x,y in fields]
        return round(math.exp(median(values)),6)
    return dict(faster=sum(r[b]["total_ns"]<r[a]["total_ns"] for r in pairs),
                median_cycle_ratio=ratio((r[b]["total_ns"],r[a]["total_ns"]) for r in pairs),
                median_construct_ratio=ratio((r[b]["ns"][0],r[a]["ns"][0]) for r in pairs))

def summary(root):
    rows=index(root,"triples",101)
    for version in BUILDS:
        for k,x in index(root/version,"cycles",101).items():
            r=rows[k]
            if sorted(r["order"])!=sorted(BUILDS) or r["attempts"]!=x["attempts"] or any(
                    r[version][key]!=x.get(key,0) for key in COUNTERS):
                raise ValueError((k, version, "standalone mismatch"))
    report={}
    for case in IDS+["ALL"]:
        warm=[r for (i,s),r in rows.items() if s and case in (i,"ALL")]
        counts=Counter(tuple(r["order"]) for r in warm)
        if len(counts)!=6 or max(counts.values())-min(counts.values())>1:
            raise ValueError((case, "unbalanced"))
        report[case]={v:single([r[v] for r in warm]) for v in BUILDS}
        report[case]["relations_vs_rust"]=compare(warm,"rust","relations")
        report[case]["relations_vs_full"]=compare(warm,"full","relations")
    return report

if __name__=="__main__":
    print(json.dumps(summary(Path(sys.argv[1])),indent=2))
