"""Measure or replay the formula growth study on 64-bit Linux.

Run after staging M0.4 and M0.5 and building the M0.5 release examples.
    python3 -B bench/growth.py measure reports/growth
    python3 -B bench/growth.py check reports/growth

The source is resident before loading. Verification includes the resulting
report. On M0.5, a batch of 128 last-token reads precedes a separate explicit
render up to depth 20. Lookup time is per read. Its heap figures cover the
batch. Missing measurements are null. M0.4 never runs above depth 14.
"""
import argparse
import json
import os
from pathlib import Path
from statistics import median
import subprocess

ROUNDS = 7
LOOKUPS = 128
CASES = [(engine, depth, saved)
         for depth in (0, 4, 8, 12, 14, 20, 40, 60)
         for saved in (False, True)
         for engine in ("m04", "m05") if engine == "m05" or depth <= 14]
PRELUDE = ("$c wff A $. $v x $. fx $f wff x $. a $a wff A $. dup $a wff x x $. "
           "${ hx $e wff x $. drop $a wff A $. $} test $p wff A $= ( a dup drop ) ")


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


def profile(times, heaps, batch=1):
    assert all(type(t) is int and t > 0 for t in times)
    for base, peak, end, total, calls in heaps:
        assert min(base, end) >= 0 and 0 <= peak <= total and end <= base + peak
        assert (calls == 0) == (total == 0)
        if batch == 1:
            assert peak > 0
    return dict(median_us=median(times) / (1000 * batch),
                extra_peak_bytes=median(h[1] for h in heaps),
                net_bytes=median(h[2] - h[0] for h in heaps),
                allocated_bytes=median(h[3] for h in heaps),
                calls=median(h[4] for h in heaps))


def summarize(rows):
    assert len(rows) == len(CASES) * ROUNDS * 2
    cpu, = {r["cpu"] for r in rows}
    summary = []
    for engine, depth, saved in CASES:
        group = [r for r in rows if r["engine"] == engine
                 and r["depth"] == depth and r["saved"] is saved]
        shared = engine == "m05"
        nodes = (depth if saved else 2 * depth) + 3
        letters = nodes + int(saved)
        size = len(PRELUDE) + letters + len(" $.")
        width = 3 + (2 << depth)
        tokens = 1 + (1 << depth)
        batch = LOOKUPS if shared else 0
        unique, = {r["unique_nodes"] for r in group}
        if shared:
            assert type(unique) is int and unique == depth + 2
        else:
            assert unique is None
        assert all((r["input_bytes"], r["nodes"], r["formula_bytes"], r["tokens"],
                    r["lookup_batch"]) == (size, nodes, width, tokens, batch) for r in group)
        times, heaps = ([r for r in group if r["method"] == m] for m in ("time", "heap"))
        for samples in (times, heaps):
            assert [r["round"] for r in samples] == list(range(1, ROUNDS+1))
        result = dict(engine=engine, depth=depth, saved=saved, input_bytes=size,
                      tokens=tokens, formula_bytes=width, nodes=nodes,
                      unique_nodes=unique, lookup_batch=batch)
        for phase in ("load", "verify", "warm", "lookup", "trace", "render"):
            skip = ((phase in ("lookup", "trace") and not shared) or
                    (phase == "render" and (not shared or depth > 20)))
            if skip:
                assert all(r[phase] is None for r in group)
                result[phase] = None
                continue
            result[phase] = profile([r[phase] for r in times],
                                    [r[phase] for r in heaps],
                                    batch if phase == "lookup" else 1)
        if result["render"]:
            assert result["render"]["net_bytes"] >= width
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
    report = summarize(list(map(json.loads, (args.out / "runs.jsonl").read_text().splitlines())))
    text = json.dumps(report, indent=2) + "\n"
    path = args.out / "summary.json"
    if args.mode == "measure":
        with path.open("x") as f:
            f.write(text)
    assert path.read_bytes() == text.encode()
    print("engine depth saved formula_B nodes unique load_us first_us warm_us "
          "warm_peak_B token_us token_batch_peak_B trace_us trace_peak_B render_us render_peak_B")
    for r in report["rows"]:
        print(r["engine"], r["depth"], int(r["saved"]), r["formula_bytes"],
              r["nodes"], r["unique_nodes"], r["load"]["median_us"],
              r["verify"]["median_us"], r["warm"]["median_us"],
              r["warm"]["extra_peak_bytes"],
              *(v for phase in ("lookup", "trace", "render") for v in
                ((r[phase]["median_us"], r[phase]["extra_peak_bytes"])
                 if r[phase] else ("-", "-"))))


if __name__ == "__main__":
    main()
