"""Replay MSE-12 whole-question sampling and check each JSONL record independently."""
import argparse
from functools import cache
import json
from pathlib import Path
import random
import re

from oracle import expected

HERE = Path(__file__).resolve().parent
QUESTIONS = HERE.parent / "examples/questions/data"
INTEGERS = HERE.parent / "packages/math/integer/data"
CASES = {c["id"]: c for c in json.loads((HERE / "cases.json").read_text(encoding="utf-8"))}
ROLE = re.compile(r"\{integer:(\w+)\}")
CHILD = re.compile(r"\{(\w+)\}")


@cache
def table(path):
    """Read the two-column bilingual records used by the benchmark."""
    header, *blocks = path.read_text(encoding="utf-8").rstrip("\n").split("\n\n")
    rows = [block.splitlines() for block in blocks]
    if header not in ("{template:zh}｜{template:en}", "{word:zh}｜{word:en}") or not rows:
        raise ValueError(f"unexpected bilingual table {path}")
    if any(len(row) != 2 for row in rows):
        raise ValueError(f"expected two lines per record in {path}")
    return rows


VOCAB = {name: table(INTEGERS / f"{name}.vocabulary")
         for name in ("integer", "zero", "magnitude", "leading", "digit")}


def number(rng, name="integer"):
    # A one-row vocabulary still consumes a draw. Anonymous digits draw separately.
    zh, en = rng.choice(VOCAB[name])
    if zh != en:
        raise ValueError(f"integer forms differ in {name}")
    return CHILD.sub(lambda m: number(rng, m[1]), zh)


def render(pair, values):
    return [ROLE.sub(lambda m: str(values[m[1]]), text) for text in pair]


def in_domain(case, params):
    if case["id"] == "C2":
        points, partner = params["points"], params["partner"]
        # The oracle also rejects odd regions and products exceeding 9999.
        return points % 2 == 0 and 2 <= partner - 2 <= 18 and 2 <= points - partner <= 18
    bounds = re.fullmatch(r"(\d+) <= (\w+) <= (\d+)(?:, applied to .+)?", case["domain"])
    if not bounds:
        raise ValueError(f"unsupported domain {case['domain']!r}")
    return int(bounds[1]) <= params[bounds[2]] <= int(bounds[3])


def replay(tag, seed, attempts):
    case = CASES[tag]
    questions = table(QUESTIONS / f"mse-{tag.lower()}.article")
    rng = random.Random(seed)
    for attempt in range(1, attempts + 1):
        question = rng.choice(questions)
        # Expand every distinct role before testing any condition, including for C2.
        roles = dict.fromkeys(ROLE.findall(question[0]))
        params = {role: int(number(rng)) for role in roles}
        if not in_domain(case, params):
            continue
        rows = expected(tag, params)
        if not rows:
            continue
        reply, = table(QUESTIONS / f"replies/reply-{tag.lower()}.article")
        lines = [render(reply, params | dict(zip(case["schema"], row, strict=True))) for row in rows]
        return {
            "attempts": attempt,
            "params": params,
            "rows": [list(row) for row in rows],
            "question": render(question, params),
            "answer": ["\n".join(lane) for lane in zip(*lines)],
        }
    raise ValueError(f"{tag} seed {seed} has no accepted question by attempt {attempts}")


def check(record):
    if not isinstance(record, dict):
        raise ValueError("expected a JSON object")
    tag, seed, attempts = record["id"], record["seed"], record["attempts"]
    if not isinstance(tag, str) or tag not in CASES:
        raise ValueError(f"unknown case {tag!r}")
    if type(seed) is not int or not 0 <= seed < 2**64:
        raise ValueError("expected an unsigned 64-bit seed")
    if type(attempts) is not int or attempts < 1:
        raise ValueError("attempts must be a positive integer")
    for key, value in replay(tag, seed, attempts).items():
        # JSON comparison distinguishes 1 from true and 1.0, ignoring object key order.
        if json.dumps(record[key], sort_keys=True) != json.dumps(value, sort_keys=True):
            raise ValueError(f"{tag} seed {seed} expected {key}={value!r}, got {record[key]!r}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jsonl", type=argparse.FileType("r", encoding="utf-8"))
    args = parser.parse_args()
    count = total = 0
    with args.jsonl as lines:
        for count, line in enumerate(lines, 1):
            try:
                record = json.loads(line)
                check(record)
                total += record["attempts"]
            except (KeyError, ValueError) as exc:
                raise SystemExit(f"{lines.name} line {count}, {exc}") from exc
    if not count:
        raise SystemExit("no sample records")
    print(f"Verified {count} sampled questions from {total} complete draws.")


if __name__ == "__main__":
    main()
