"""Check the Trial 11 experiment and regenerate its tables from raw samples.

The shared harness retains the original field names. Here full is Trial 8,
rust is Trial 10 (propagation), and relations is Trial 11 (domain relations).
"""
import argparse
import json
from pathlib import Path
from random import Random

from compare_prefix import IDS, PHASES, index
from propagate_summary import BUILDS, counters, save, summarize
import prefix_oracle
import repeat_c2
import triple_summary
from check_sampling import check


def replay(root):
    """All nine fields are already paired by summarize(). Check the draws independently."""
    cycles = {b: index(root / b, "cycles", 101) for b in BUILDS}
    valid, linear, _ = prefix_oracle.support()
    prefixes = {n for n, _ in linear}
    questions = prefix_oracle.check_grammar()
    attempts = 0
    for key, row in cycles["relations"].items():
        check(row)
        attempts += row["attempts"]
        if key[0] != "C2":
            continue
        # Verify counters on each path, including seed 0, before taking totals.
        rng = Random(key[1])
        positive = first = second = hits = 0
        for _ in range(row["attempts"]):
            rng.choice(questions)
            n, p = int(prefix_oracle.number(rng)), int(prefix_oracle.number(rng))
            positive += int(n > 0 and p > 0)
            first += int(n not in prefixes)
            second += int(n in prefixes and (n, p) not in linear)
            hits += int((n, p) in valid)
        if hits != 1:
            raise ValueError((key, "first hit count", hits))
        for build in BUILDS:
            want = ((positive, 0, 0) if build == "full" else
                    (row["attempts"] - first - second, first + second, first))
            got = counters(cycles[build][key], build)
            if want != got:
                raise ValueError((key, build, "oracle counters", want, got))
    return attempts


def memory(row):
    phases = row["phases"]
    if len(phases) != len(PHASES) or any(len(p) != 5 for p in phases):
        raise ValueError((row["id"], row["seed"], "missing heap phase"))
    peak = max(p[0] + p[1] for p in phases) - phases[0][0]
    if peak != row["extra_peak"] or phases[-1][2] != row["end"]:
        raise ValueError((row["id"], row["seed"], "inconsistent heap sample"))
    return sum(p[3] for p in phases), peak, sum(p[4] for p in phases)


def paired_heap(root):
    samples = {b: index(root / b, "allocations", 21) for b in BUILDS}
    result = {}
    for build, rows in samples.items():
        for row in rows.values():
            memory(row)
        result[build] = dict(after_warmup_bytes=rows[IDS[0], 1]["phases"][0][0])
    # Record every paired difference, including the cold seed with plan creation.
    # Heap costs may change without changing any sampling or solution semantics.
    paired = {}
    changed_warm = 0
    for case in IDS:
        paired[case] = {}
        for seed in range(21):
            key = case, seed
            old = memory(samples["rust"][key])
            new = memory(samples["relations"][key])
            delta = [b - a for a, b in zip(old, new, strict=True)]
            paired[case][seed] = delta
            if seed and any(delta):
                changed_warm += 1
    return dict(warm_pairs=20 * len(IDS), changed_warm_pairs=changed_warm,
                columns=["traffic_bytes", "extra_peak_bytes", "calls"],
                trial11_minus_trial10=paired, **result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    result = summarize(args.root)
    result["trial_by_build"] = dict(full=8, rust=10, relations=11)
    result["oracle"]["attempts_with_warmup"] = replay(args.root)
    result["paired_heap"] = paired_heap(args.root)
    paired = triple_summary.summary(args.root)
    repeats = repeat_c2.summarize(args.root)
    save(result, args.out)
    for filename, report in (("interleaved.json", paired), ("repeated.json", repeats)):
        (args.out / filename).write_text(json.dumps(report, indent=2, allow_nan=False) + "\n")
    print(f"Matched {result['matched_cycles']} cycles across Trials 8, 10, and 11.")
    print(f"Replayed {result['oracle']['attempts_with_warmup']} draws and verified all C2 counters.")
    heap = result["paired_heap"]
    print(f"Paired {heap['warm_pairs']} warm heap samples. {heap['changed_warm_pairs']} changed.")
