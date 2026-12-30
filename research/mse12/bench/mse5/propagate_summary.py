"""Compare full draws, Rust pruning and relational pruning on the same MSE-12 seeds.

Usage: python3 -B bench/mse5/propagate_summary.py reports/propagate OUTPUT
The input directory holds full/, rust/ and relations/ from measure.sh.
All deltas use the original units. Time and allocation samples run separately.
"""
import argparse
import csv
import json
from pathlib import Path

from compare_prefix import FIELDS, IDS, PHASES, compare, index, profile
import prefix_oracle


BUILDS = ("full", "rust", "relations")
COUNTERS = ("entered", "prefix_cuts", "skipped_slots")


def counters(row, build):
    key = (build, row["id"], row["seed"])
    if build != "full" and any(k not in row for k in COUNTERS):
        raise ValueError(f"{key} missing pruning counters")
    entered, cuts, skipped = (row.get(k, 0) for k in COUNTERS)
    if (any(type(x) is not int for x in (entered, cuts, skipped))
            or not 1 <= entered <= row["attempts"] or not 0 <= skipped <= cuts):
        raise ValueError(f"{key} invalid counters")
    if build == "full":
        if cuts or skipped:
            raise ValueError(f"{key} unexpected pruning")
    elif entered + cuts != row["attempts"]:
        raise ValueError(f"{key} unaccounted proposals")
    return entered, cuts, skipped


def difference(new, old):
    if isinstance(new, dict):
        return {k: difference(new[k], old[k]) for k in new}
    return round(new - old, 9)


def summarize(root):
    builds, cycles = {}, {}
    for name in BUILDS:
        builds[name], cycles[name] = profile(root / name)
        for key, row in index(root / name, "first", 1).items():
            if counters(row, name) != counters(cycles[name][key], name):
                raise ValueError(f"{name} {key} cold counters differ from seed 0")
    for name in BUILDS[1:]:
        compare(cycles["full"], cycles[name], f"full vs {name}")
    for key, row in cycles["rust"].items():
        full = counters(cycles["full"][key], "full")
        rust = counters(row, "rust")
        rel = counters(cycles["relations"][key], "relations")
        if rust != rel or rust[0] > full[0]:
            raise ValueError(f"{key} solver/cut counters differ: {full}, {rust}, {rel}")

    # All builds agree on the attempts and answers for each seed. Replay once.
    valid, linear, oracle = prefix_oracle.support()
    warm = prefix_oracle.replay(root / "relations/cycles.jsonl",
                               prefix_oracle.check_grammar(), valid, linear)
    oracle["warm_replay"] = warm
    for name in BUILDS:
        c2 = builds[name]["warm"]["C2"]
        expected = ((warm["positive_pairs"], 0, 0) if name == "full" else
                    (warm["accepted"] + warm["overflow"],
                     warm["first_cut"] + warm["second_cut"], warm["first_cut"]))
        if tuple(c2[k] for k in COUNTERS) != expected or c2["samples"] != warm["accepted"]:
            raise ValueError(f"{name} C2 disagrees with independent prefix replay")

    deltas = {f"{new}_minus_{old}": difference(builds[new], builds[old])
              for i, new in enumerate(BUILDS) for old in BUILDS[:i]}
    return dict(matched_cycles=len(cycles["full"]), matched_fields=FIELDS,
                matched_pruning_counters=COUNTERS, oracle=oracle, **builds, deltas=deltas)


def save(summary, out):
    out.mkdir(parents=True, exist_ok=True)
    with (out / "summary.tsv").open("w", encoding="utf-8", newline="") as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        writer.writerow(["id", "build", "attempts", *COUNTERS,
                         *(p + "_us" for p in PHASES), "median_ms", "p95_ms", "sum_ms",
                         "median_peak_kib", "heap_traffic_kib", "heap_calls",
                         *(p + "_peak_kib" for p in PHASES)])
        for tag in [*IDS, "ALL"]:
            for name in BUILDS:
                r = summary[name]["warm"][tag]
                writer.writerow([tag, name, r["attempts"], *(r[k] for k in COUNTERS),
                                 *(round(r["phase_us"][p], 3) for p in PHASES),
                                 *(round(r[k], 4) for k in ("median_ms", "p95_ms", "sum_ms")),
                                 round(r["median_peak_kib"], 3), round(r["heap_traffic_kib"], 3),
                                 r["heap_calls"], *(round(r["phase_peak_kib"][p], 3) for p in PHASES)])
    (out / "summary.json").write_text(json.dumps(summary, indent=2, allow_nan=False) + "\n",
                                      encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    result = summarize(args.root)
    save(result, args.out)
    print(f"Matched {result['matched_cycles']} cycles across all three builds.")
    print(f"Verified C2 replay and pruning counters. Results in {args.out}")
