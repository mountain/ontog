"""MSE-12 × 5 with math alone, M0.6 or M0.7 resident.

Both residents warm the same small test proof. Their reports are dropped
before timing. These probes capture coexistence and sampling stability.
Full database verification is a separate workload.

Stage ../m06 and this crate. Build release examples, then run from research/m07
    python3 -B bench/mse_m07.py controls target/fresh
    python3 -B bench/mse_m07.py measure target/fresh
    python3 -B bench/mse_m07.py check target/fresh
Controls use a separate build of the frozen math crate. Measure creates them
automatically when the output directory does not already exist.
"""
import argparse
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "target/release/examples"
sys.path.insert(0, str(ROOT.parent / "m02/bench"))
import mse_m02 as baseline

ARMS = ("math", "m06", "m07")
# Rotate the three arms, reversing the order in each adjacent block. Each
# arm runs before each other arm in exactly five of the ten matched blocks.
ORDERS = []
for j in (0, 1, 2, 0, 1):
    order = ARMS[j:] + ARMS[:j]
    ORDERS.extend([order, order[::-1]])
TRIALS = [(i, arm) for i, order in enumerate(ORDERS) for arm in order]
baseline.CASES = [["test", True]]


def measure(out):
    # Use identical statements and compressed proofs in the two deployments.
    for name in ("source.relation", "proof-lines.relation"):
        data = Path("target/deployment/data") / name
        assert (ROOT.parent / "m06" / data).read_bytes() == (ROOT / data).read_bytes(), name
    if not out.exists():
        baseline.controls(out)
    assert (out / "allocations.jsonl").is_file() and (out / "rng.txt").is_file()
    core = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {core})
    with (out / "runs.jsonl").open("x") as f:
        for i, arm in TRIALS:
            start = baseline.cpu()
            raw = subprocess.check_output([EXAMPLES / "mse_m07", arm, str(10*i), "11"],
                                          cwd=baseline.MSE, env=baseline.ENV)
            elapsed = baseline.cpu() - start
            info, *rows = map(json.loads, raw.splitlines())
            assert info["arm"] == arm
            print(json.dumps(dict(arm=arm, block=i, core=core, cpu_s=elapsed,
                                  load=info, rows=rows), ensure_ascii=False), file=f, flush=True)
            print(i, arm, round(elapsed, 3), flush=True)
    for arm in ARMS:
        with (out / f"{arm}_heap.jsonl").open("xb") as f:
            subprocess.run([EXAMPLES / "mse_m07_heap", arm], cwd=baseline.MSE,
                           env=baseline.ENV, stdout=f, check=True)


def profile(arm, runs, ref):
    # Adapt metadata only. M0.2 checks every result against the frozen
    # domain run and invokes the independent sampler on all distinct seeds.
    tag = "math" if arm == "math" else "resident"
    view = []
    for run in runs:
        if run["arm"] == arm:
            info = run["load"]
            assert info["arm"] == arm
            load = dict(info, with_m02=arm != "math", m02_checks=info["checks"])
            view.append(dict(run, arm=tag, load=load))
    return baseline.profile(tag, view, ref)


def compare(a, b, first, second):
    pairs = list(zip(a["blocks_ms"], b["blocks_ms"], strict=True))
    deltas = [(y / x - 1) * 100 for x, y in pairs]
    order = [o.index(first) < o.index(second) for o in ORDERS]
    assert sum(order) == len(pairs) // 2 == 5
    sx, sy = a["warm"]["sum_ms"], b["warm"]["sum_ms"]
    leave_one_out = [((sy - y) / (sx - x) - 1) * 100 for x, y in pairs]
    # Keep every block and show variability and run-order sensitivity
    # separately. Warm block totals exclude setup and the first seed.
    # Child CPU covers the complete process, including verifier warm-up.
    center = median(deltas)
    return dict(
        block_changes_pct=deltas,
        block_mad_pct_points=median(abs(d - center) for d in deltas),
        block_median_pct=center, slower_blocks=sum(x > 0 for x in deltas),
        later_pct=median(d for d, later in zip(deltas, order) if later),
        earlier_pct=median(d for d, later in zip(deltas, order) if not later),
        leave_one_out_pct_range=[min(leave_one_out), max(leave_one_out)],
        total_pct=(sy / sx - 1) * 100,
        child_cpu_pct=(b["cpu_s"] / a["cpu_s"] - 1) * 100,
    )


def allocations(out, ref):
    old = baseline.index(baseline.REF, "allocations", 21)
    summary = {}

    def probes(row):
        # Compare incremental peaks, retained bytes, traffic and calls. An
        # absolute baseline includes all live state of the idle verifier.
        assert len(row["phases"]) == 5
        return [(p, e - b, t, c) for b, p, e, t, c in row["phases"] + [row["fresh"]]]

    for arm in ("control", *ARMS):
        name = "allocations" if arm == "control" else f"{arm}_heap"
        samples = baseline.index(out, name, 21)
        for k, row in samples.items():
            assert (row["attempts"], row["rows"]) == (ref[k]["attempts"], len(ref[k]["rows"]))
            if arm != "control":
                assert row["arm"] == arm
            if k[1]:
                assert probes(row) == probes(old[k]), (arm, k)
                assert row["extra_peak"] == old[k]["extra_peak"], (arm, k)
        summary[arm] = baseline.heap([r for (_, seed), r in samples.items() if seed])
        summary[arm]["cold_peak_deltas_bytes"] = sorted(
            {r["extra_peak"] - old[k]["extra_peak"] for k, r in samples.items() if not k[1]})
        if arm != "control":
            setup, = {tuple(r["setup"]) for r in samples.values()}
            b, p, e, t, c = setup
            if arm == "math":
                assert (p, e - b, t, c) == (0, 0, 0, 0)
            else:
                assert b < e <= b + p <= b + t and c > 0
            summary[f"{arm}_setup"] = dict(peak_kib=p/1024, retained_kib=(e-b)/1024,
                                           traffic_kib=t/1024, calls=c)
    return summary


def check(out):
    ref = baseline.index(baseline.REF, "cycles", 101)
    runs = baseline.read(out, "runs")
    assert [(r["block"], r["arm"]) for r in runs] == TRIALS
    assert len({r["core"] for r in runs}) == 1
    summary = {arm: profile(arm, runs, ref) for arm in ARMS}
    summary["paired"] = {
        f"{b}_vs_{a}": compare(summary[a], summary[b], a, b)
        for a, b in (("math", "m06"), ("math", "m07"), ("m06", "m07"))
    }
    summary["heap"] = allocations(out, ref)
    summary["rng"] = (out / "rng.txt").read_text().strip()
    attempts = sum(r["attempts"] for r in ref.values())
    cuts = sum(r["prefix_cuts"] for r in ref.values())
    assert summary["rng"] == (f"Compared {attempts} complete RNG states, "
                              f"{cuts} cuts and {len(ref)} first hits.")
    return json.dumps(summary, indent=2, sort_keys=True) + "\n"


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O so all checks are active.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("controls", "measure", "check"))
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    subprocess.run(["sha256sum", "--quiet", "-c", "bench/mse5/frozen.sha256"],
                   cwd=baseline.MSE, check=True)
    out = args.out.resolve()
    path = out / "summary.json"
    if args.mode == "controls":
        baseline.controls(out)
    else:
        if args.mode == "measure":
            measure(out)
            path.write_text(check(out))
        else:
            assert path.read_text() == check(out)
        print(path.read_text())
