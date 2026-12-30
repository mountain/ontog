"""Six fresh processes per build, one balanced permutation per round."""
import itertools
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys

from compare_prefix import compare, index
from propagate_summary import BUILDS

def measure(data, roots):
    ref = index(data / "full", "cycles", 101)
    env = {k:v for k,v in os.environ.items() if k not in ("ONTOG_PREFIX", "ONTOG_ROOT")}
    with (data / "repeats.jsonl").open("w") as f:
        for trial, order in enumerate(itertools.permutations(BUILDS)):
            for name in order:
                output = subprocess.check_output(["target/release/mse5","bench","0","101","C2"],
                        cwd=roots[name],env=env,text=True)
                rows = list(map(json.loads,output.splitlines()))
                if [(r['id'],r['seed']) for r in rows] != [('C2',s) for s in range(101)]:
                    raise ValueError((trial,name))
                compare({('C2',r['seed']):r for r in rows},ref,name)
                for r in rows:
                    f.write(json.dumps([trial,name,r["seed"],r["ns"]["construct"],
                                        r["total_ns"],r["load_ns"]])+"\n")

def summarize(data):
    records = [json.loads(l) for l in (data/"repeats.jsonl").read_text().splitlines()]
    expected = [[i,b,s] for i,order in enumerate(itertools.permutations(BUILDS))
                for b in order for s in range(101)]
    if [r[:3] for r in records] != expected:
        raise ValueError("missing or reordered repeat")
    report = {}
    for build in BUILDS:
        samples = [r for r in records if r[1]==build]
        rounds = [[r for r in samples if r[0]==i and r[2]] for i in range(6)]
        warm = [r for r in samples if r[2]]
        cold = [r for r in samples if not r[2]]
        report[build] = dict(load_ms=median(r[5] for r in cold)/1e6,
            first_ms=median(r[4] for r in cold)/1e6, median_ms=median(r[4] for r in warm)/1e6,
            construct_us=median(r[3] for r in warm)/1e3,
            per_round_ms=[median(r[4] for r in rows)/1e6 for rows in rounds],
            per_round_construct_us=[median(r[3] for r in rows)/1e3 for rows in rounds])
    return report

if __name__=="__main__":
    data=Path(sys.argv[1]).resolve()
    if len(sys.argv)>2:
        dirs=[Path(p).resolve()/"research/mse12" for p in sys.argv[2:]]+[Path(__file__).resolve().parents[2]]
        measure(data,dict(zip(BUILDS,dirs,strict=True)))
    print(json.dumps(summarize(data),indent=2))
