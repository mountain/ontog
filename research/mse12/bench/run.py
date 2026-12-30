"""Run MSE-12 against an OntoG CLI. Only the verifier imports the oracle."""
import argparse
import csv
import json
import math
import os
from pathlib import Path
import platform
from statistics import median
import subprocess
import time

import oracle

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent


def require(cond, detail):
    if not cond:
        raise ValueError(detail)


def write_json(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
                    encoding="utf-8")


def render(pattern, params):
    text = pattern
    for key, value in params.items():
        text = text.replace("{integer:" + key + "}", str(value))
    require("{" not in text, pattern)
    return text


def relation(schema, rows):
    header = "｜".join("{integer:" + key + "}" for key in schema)
    return header + "\n" + "".join("\n" + "\n".join(map(str, row)) + "\n" for row in rows)


def extra_cases():
    # Directly check streams and witnesses independently of the 12 headline answers.
    ps = oracle._primes(90)
    pairs = [(p, 90 - p) for p in ps if p <= 45 and 90 - p in ps]
    yield "pri-ordinals", {"n": 90}, "ways p q", [
        (j, p, q) for j, (p, q) in enumerate(pairs, 1)]
    yield "catalan-numbers", {"limit": 9999}, "i n", [
        (j, math.comb(2 * j, j) // (j + 1)) for j in range(1, 11)
        if math.comb(2 * j, j) // (j + 1) <= 9999]
    yield "lucas-numbers", {"limit": 9999}, "i n", [
        (j, oracle._lucas(j)) for j in range(1, 21) if oracle._lucas(j) <= 9999]
    require(oracle.partition(32) <= 9999 < oracle.partition(33), "partition boundary")
    yield "partition-numbers", {"total": 33}, "i ways", [
        (j, oracle.partition(j)) for j in range(1, 34) if oracle.partition(j) <= 9999]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT, help="candidate deployment")
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/ontog-finite")
    parser.add_argument("--out", type=Path, default=ROOT / "target/mse")
    parser.add_argument("--repeats", type=int, default=5, help="fresh direct CLI runs per main case")
    args = parser.parse_args()
    require(args.repeats > 0, "use at least one sample")
    binary = args.binary.resolve()
    out = args.out.resolve()
    data = out / "relations"
    data.mkdir(exist_ok=True, parents=True)
    env = dict(os.environ)
    env.pop("ONTOG_ROOT", None)
    cases = json.loads((HERE / "cases.json").read_text(encoding="utf-8"))
    require(sorted(c["id"] for c in cases) == [f"{g}{i}" for g in "CDLP" for i in range(1, 4)],
            "case inventory")
    require(len({c["source"] for c in cases}) == 12, "source inventory")
    records, samples, counters, probes = [], {}, {}, {}
    asks = 0

    def execute(argv, want):
        start = time.perf_counter_ns()
        proc = subprocess.run([binary, *argv], cwd=args.root, env=env, capture_output=True,
                              encoding="utf-8", timeout=30)
        ms = (time.perf_counter_ns() - start) / 1_000_000
        require(proc.returncode == 0, (argv, proc.stderr[:600]))
        require(proc.stdout == want, (argv, "expected", want, "got", proc.stdout[:1400]))
        stats = json.loads(proc.stderr)
        require(stats["rows"] == want.count("\n\n"), (argv, stats))
        return proc.stdout, stats, ms

    def direct(target, params, schema, rows):
        argv = ["run", target, *(f"{k}={v}" for k, v in params.items())]
        return execute(argv, relation(schema, rows))

    for case in cases:
        tag = case["id"]
        inputs = [case["params"], *case["variants"]]
        require(len(inputs) == len({tuple(sorted(p.items())) for p in inputs}) == 4, tag)
        for j, params in enumerate(inputs):
            key = f"{tag}-{j}" if j else tag
            answers = oracle.expected(tag, params)
            for t in range(1 if j else args.repeats):
                actual, stats, ms = direct(case["target"], params, case["schema"], answers)
                if t == 0:
                    first = stats
                require(stats == first, (key, "unstable counters"))
                if not j:
                    samples.setdefault(tag, []).append(ms)
            for lang in ("en", "zh"):
                question = render(case[lang], params)
                _, reverse, _ = execute(["ask", lang, question], actual)
                require(reverse == first, (key, lang, "different evaluation"))
                asks += 1
            if not j:
                (data / (tag + ".relation")).write_text(actual, encoding="utf-8")
                counters[tag] = first
            records.append(dict(id=key, params=params, schema=case["schema"], rows=answers,
                                work=first["work"]))
        print(f"{tag}  1+3 exact   {len(counters[tag]['visits'])} visited relations"
              f"   {counters[tag]['work']:>7} work   {median(samples[tag]):8.3f} ms", flush=True)

    for name, params, columns, expected in extra_cases():
        actual, stats, _ = direct(name, params, columns.split(), expected)
        (data / (name + ".relation")).write_text(actual, encoding="utf-8")
        probes[name] = dict(params=params, rows=stats["rows"], work=stats["work"])

    require((len(records), asks, len(probes)) == (48, 96, 4), "incomplete run")
    write_json(out / "verified.json", dict(cases=records, counters=counters, probes=probes))
    write_json(out / "timings.json", dict(samples_ms=samples, repetitions=args.repeats,
                                         architecture=platform.machine(), system=platform.system(),
                                         python=platform.python_version()))
    with (out / "summary.tsv").open("w", encoding="utf-8", newline="") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(["id", "target", "rows", "work", "relation_names_visited", "median_cli_ms"])
        for c in cases:
            tag = c["id"]
            stats = counters[tag]
            w.writerow([tag, c["target"], stats["rows"], stats["work"], len(stats["visits"]),
                        f"{median(samples[tag]):.3f}"])
    print("PASS  12 primary, 36 parameter changes, 96 bilingual checks, 4 stream/witness checks")


if __name__ == "__main__":
    main()
