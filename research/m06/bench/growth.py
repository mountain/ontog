"""Compare token growth in M0.5 and M0.6 on 64-bit Linux.

After staging both engines and building the M0.6 release examples, run
    python3 -B bench/growth.py measure reports/growth
    python3 -B bench/growth.py check reports/growth

One source in memory per paired case. First and warm are calls 1 and 5 on
the same machine with fresh proof state each time. A batch of 128 last-token
reads, one proof-origin trace and a bounded render follow the warm query.
Lookup time is per read, heap figures cover the batch. Structural metrics
count the rows of the warm report. M0.5 is probed separately for exhaustion
at k=14 and above, with no timings attached to skipped cases.
"""
import argparse
import json
import os
from pathlib import Path
from statistics import median
import subprocess

ROUNDS = 7
LOOKUPS = 128
ALIGNED = (0, 4, 8, 12, 14, 20, 40, 60)
SHIFTED = (4, 6, 8, 10, 12, 14, 20, 30)
CASES = [(engine, family, depth)
         for family in ("doubling", "shifted", "regroup")
         for depth in (ALIGNED if family == "doubling" else SHIFTED)
         for engine in ("m05", "m06")
         if engine == "m06" or family == "doubling" or depth <= 12]


def dimensions(family, d):
    """Independently derive the lengths and step counts from each database."""
    n = 1 << d
    letters = "B" * d
    if family == "doubling":
        prelude = ("$c wff A $. $v x $. fx $f wff x $. a $a wff A $. dup $a wff x x $. "
                   "${ hx $e wff x $. drop $a wff A $. $} test $p wff A $= ( a dup drop ) ")
        script = "A" + letters + "ZDC"
        nodes, width = d + 3, n
    elif family == "shifted":
        prelude = ("$c wff A B $. $v x $. fx $f wff x $. a $a wff A $. dup $a wff x x $. "
                   "tail $a wff x B $. ${ hx $e wff x $. drop $a wff A $. $} "
                   "test $p wff A $= ( a dup tail drop ) ")
        script = "A" + letters + "C" + letters + "ZED"
        nodes, width = 2 * d + 4, n * (n + 1)
    else:
        prelude = ("$c wff A B $. $v x $. fx $f wff x $. a $a wff A $. dup $a wff x x $. "
                   "tail $a wff x B $. middle $a wff x B x $. ${ hx $e wff x $. drop $a wff A $. $} "
                   "test $p wff A $= ( a dup tail middle drop ) ")
        script = "A" + letters + "ZC" + letters + "FDC" + letters[1:] + "E"
        nodes, width = 3 * d + 5, n * (n + 1)
    assert script.count("Z") == 1 and len(script) == nodes + 1
    return prelude + script + " $.", nodes, width


def measure(out):
    cpu = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    out.mkdir(exist_ok=True, parents=True)
    with (out / "runs.jsonl").open("x") as f:
        for method in ("time", "heap"):
            data = subprocess.check_output(
                [f"target/release/examples/{method}_growth"], text=True,
            )
            for record in map(json.loads, data.splitlines()):
                print(json.dumps(dict(record, method=method, cpu=cpu)), file=f)

    data = subprocess.check_output(
        ["target/release/examples/time_growth", "--budgets"], text=True,
    )
    with (out / "budgets.json").open("x") as f:
        print(json.dumps(list(map(json.loads, data.splitlines())), indent=2), file=f)


def check_limits(out):
    expected = []
    for k in SHIFTED:
        if k <= 12:
            continue
        for family in ("shifted", "regroup"):
            source, steps, width = dimensions(family, k)
            expected.append(dict(engine="m05", family=family, depth=k,
                                 input_bytes=len(source), nodes=steps, tokens=width+1,
                                 reason="sequence normalization budget exceeded"))
    assert json.loads((out / "budgets.json").read_text()) == expected


def profile(times, heaps, batch=1):
    assert all(type(t) is int and t > 0 for t in times)
    for base, peak, end, total, calls in heaps:
        assert min(base, end) >= 0 and 0 <= peak <= total and end <= base + peak
        assert (calls == 0) == (total == 0)
        if batch == 1:
            assert peak > 0
        else:
            assert (peak, end - base, total, calls) == (0, 0, 0, 0)
    return dict(median_us=median(times) / (1000 * batch),
                extra_peak_bytes=median(h[1] for h in heaps),
                net_bytes=median(h[2] - h[0] for h in heaps),
                allocated_bytes=median(h[3] for h in heaps),
                calls=median(h[4] for h in heaps))


def summarize(rows):
    assert len(rows) == len(CASES) * ROUNDS * 2
    cpu, = {r["cpu"] for r in rows}
    summary = []
    for engine, family, depth in CASES:
        group = [r for r in rows if r["engine"] == engine
                 and r["depth"] == depth and r["family"] == family]
        source, nodes, width = dimensions(family, depth)
        trace_steps = depth + (0 if family == "regroup" else 2)
        counts, = {(r["unique_nodes"], r["equalities"], r["comparisons"], r["reuse_hits"])
                   for r in group}
        unique, equal, comparisons, hits = counts
        assert unique > 0
        if engine == "m05":
            assert (equal, comparisons, hits) == (None, None, None)
            if family == "doubling":
                assert unique == depth + 2
            else:
                assert unique >= 2**depth
        else:
            # Count construction nodes directly, including the empty sequence.
            # The alternative branch adds B P, P (B P), (P (B P)) B and d-1 duplicates.
            expected = {"doubling": depth + 2, "shifted": 2*depth + 4,
                        "regroup": 3*depth + 6}
            assert unique == expected[family], (family, depth, unique)
            assert 0 < equal <= comparisons and 0 <= hits <= comparisons
            if family == "regroup":
                assert hits > 0
        assert all((r["input_bytes"], r["nodes"], r["formula_bytes"], r["tokens"],
                    r["lookup_batch"], r["trace_steps"]) ==
                   (len(source), nodes, 3 + 2*width, width + 1, LOOKUPS, trace_steps)
                   for r in group)
        times, heaps = ([r for r in group if r["method"] == m] for m in ("time", "heap"))
        for samples in (times, heaps):
            assert [r["round"] for r in samples] == list(range(1, ROUNDS+1))
        result = dict(engine=engine, family=family, depth=depth,
                      input_bytes=len(source), tokens=width+1, formula_bytes=3+2*width,
                      nodes=nodes, unique_nodes=unique, equalities=equal,
                      comparisons=comparisons, reuse_hits=hits,
                      lookup_batch=LOOKUPS, trace_steps=trace_steps)
        for phase in ("load", "verify", "warm", "lookup", "trace", "render"):
            if phase == "render" and width > 2**20:
                assert all(r[phase] is None for r in group)
                result[phase] = None
                continue
            result[phase] = profile([r[phase] for r in times],
                                    [r[phase] for r in heaps],
                                    LOOKUPS if phase == "lookup" else 1)
        if result["render"]:
            assert result["render"]["net_bytes"] >= 3 + 2*width
        summary.append(result)
    return dict(cpu=cpu, rounds=ROUNDS, rows=summary)


def main():
    if not __debug__:
        raise SystemExit("Run without -O for validation.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["measure", "check"])
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    if args.mode == "measure":
        measure(args.out)
    check_limits(args.out)
    report = summarize(list(map(json.loads, (args.out / "runs.jsonl").read_text().splitlines())))
    text = json.dumps(report, indent=2) + "\n"
    path = args.out / "summary.json"
    if args.mode == "measure":
        with path.open("x") as f:
            f.write(text)
    assert path.read_bytes() == text.encode()
    print("engine family depth formula_B nodes unique equalities comparisons hits "
          "load_us first_us warm_us warm_peak_B token_us token_batch_peak_B "
          "trace_us trace_peak_B render_us render_peak_B")
    for r in report["rows"]:
        print(r["engine"], r["family"], r["depth"], r["formula_bytes"],
              r["nodes"], r["unique_nodes"], r["equalities"], r["comparisons"],
              r["reuse_hits"], r["load"]["median_us"],
              r["verify"]["median_us"], r["warm"]["median_us"],
              r["warm"]["extra_peak_bytes"],
              *(v for phase in ("lookup", "trace", "render") for v in
                ((r[phase]["median_us"], r[phase]["extra_peak_bytes"])
                 if r[phase] else ("-", "-"))))


if __name__ == "__main__":
    main()
