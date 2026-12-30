"""Offline proof by exhaustion for the shipped C2 grammar and four-digit world.

Optionally replay the warm C2 seeds in a benchmark cycles.jsonl using Python's
whole-question draws. No data from this script is used by the Rust sampler.
"""
import argparse
from collections import Counter
from fractions import Fraction
import json
from math import comb
from pathlib import Path
import random
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from check_sampling import QUESTIONS, ROLE, VOCAB, number, table
from oracle import expected


def require(condition, context):
    if not condition:
        raise AssertionError(context)


def check_grammar():
    forms = {
        "integer": ["{zero}", "{magnitude}", "-{magnitude}"],
        "zero": ["0"],
        "magnitude": ["{leading}" + "{digit}" * n for n in range(4)],
        "leading": list(map(str, range(1, 10))),
        "digit": list(map(str, range(10))),
    }
    for name, values in forms.items():
        require(VOCAB[name] == [[v, v] for v in values], name)
    questions = table(QUESTIONS / "mse-c2.article")
    require(len(questions) == 1 and all(ROLE.findall(q) == ["points", "partner"]
                                       for q in questions[0]), questions)
    return questions


def mass(n):
    """Positive integers draw a sign, a width, a leading digit and a suffix."""
    return Fraction(1, 3 * 4 * 9 * 10 ** (len(str(n)) - 1))


def catalan(n):
    return comb(2 * n, n) // (n + 1)


def support():
    # Every solution is determined by two side sizes in 1..9. This inverse
    # parametrization implies the enclosing rectangle, even before parity.
    sides = {
        (2 + 2 * (left + right), 2 + 2 * left): (left, right, catalan(left), catalan(right))
        for left in range(1, 10) for right in range(1, 10)
    }
    points = range(6, 39, 2)
    linear = {(n, p) for n in points
              for p in range(max(4, n - 18), min(20, n - 2) + 1, 2)}
    require(linear == sides.keys(), "linear projection")
    valid = {}
    for n in range(1, 39):
        for p in range(1, 21):
            if (n, p) in sides:
                left, right, x, y = sides[n, p]
                if x * y <= 9999:
                    valid[n, p] = (left, right, x, y, x * y)
            rows = expected("C2", {"points": n, "partner": p})
            require(rows == ([valid[n, p]] if (n, p) in valid else []), (n, p))
    weights = {pair: mass(pair[0]) * mass(pair[1]) for pair in linear}
    success = sum(weights[k] for k in valid)
    return valid, linear, {
        "linear_first_prefixes": len(points),
        "linear_first_mass": str(sum(map(mass, points))),
        "linear_pairs": len(linear),
        "linear_mass": str(sum(weights.values())),
        "overflow_pairs": len(linear) - len(valid),
        "valid_pairs": len(valid),
        "valid_mass": str(success),
        "expected_attempts": str(1 / success),
        "pair_counts_by_conditional_probability": Counter(str(weights[k] / success) for k in valid),
    }


def replay(path, questions, valid, linear):
    counts = Counter()
    prefixes = {n for n, _ in linear}
    for line in path.read_text(encoding="utf-8").splitlines():
        row = json.loads(line)
        if row["id"] != "C2" or row["seed"] == 0:
            continue
        rng = random.Random(row["seed"])
        for step in range(1, row["attempts"] + 1):
            rng.choice(questions)
            n, p = int(number(rng)), int(number(rng))
            counts["attempts"] += 1
            counts["positive_pairs"] += int(n > 0 and p > 0)
            if n not in prefixes:
                counts["first_cut"] += 1
            elif (n, p) not in linear:
                counts["second_cut"] += 1
            elif (n, p) not in valid:
                counts["overflow"] += 1
            else:
                require(step == row["attempts"] and row["params"] == {"points": n, "partner": p}
                        and row["rows"] == [list(valid[n, p])], (row["seed"], step, n, p))
                counts["accepted"] += 1
                break
        else:
            raise AssertionError(("no hit", row["seed"]))
    require(counts["accepted"], "no warm C2 samples")
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cycles", nargs="?", type=Path)
    args = parser.parse_args()
    questions = check_grammar()
    valid, linear, report = support()
    if args.cycles:
        report["warm_replay"] = replay(args.cycles, questions, valid, linear)
    print(json.dumps(report, indent=2, sort_keys=True))
