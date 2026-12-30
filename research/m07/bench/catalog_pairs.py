"""Repeat the full verification on a single deployment. Alternate AB, BA."""
import argparse
import json
import os
from pathlib import Path
from statistics import median

from catalog import SET_SHA, measure, require, sha


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("set_mm", type=Path)
    p.add_argument("before", type=Path)
    p.add_argument("after", type=Path)
    p.add_argument("deployment", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--cpu", type=int, default=min(os.sched_getaffinity(0)))
    args = p.parse_args()
    require(sha(args.set_mm) == SET_SHA, "different set.mm")
    require(args.cpu in os.sched_getaffinity(0), "unavailable CPU")
    require(not args.out.exists(), "choose a new report path")
    arms = dict(before=args.before, after=args.after)
    pairs = []
    for i in range(6):
        order = list(arms)[::1 if i % 2 == 0 else -1]
        pair = dict(order=order)
        for key in order:
            row = measure((arms[key], args.deployment), args.set_mm, args.cpu)
            pair[key] = row
            print(i, key, row["wall_ns"] / 1e9, row["peak_rss_kib"], flush=True)
        pairs.append(pair)
    fields = ["wall_ns", "cpu_ns", "setup_ns", "verify_ns", "peak_rss_kib"]
    summary = {arm: {k: median(r[arm][k] for r in pairs) for k in fields} for arm in arms}
    ratios = [r["after"]["wall_ns"] / r["before"]["wall_ns"] for r in pairs]
    report = dict(cpu=args.cpu, set_mm_sha256=SET_SHA, median=summary,
                  wall_ratios=ratios, median_wall_ratio=median(ratios), pairs=pairs)
    print(summary, ratios, median(ratios))
    with args.out.open("x") as f:
        json.dump(report, f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    main()
