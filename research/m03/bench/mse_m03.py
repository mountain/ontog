"""MSE-12 × 5, math alone and with a resident M0.3 machine after four checks.

From research/m03, stage the deployment and build the release examples.
    python3 -B bench/mse_m03.py controls target/fresh
    python3 -B bench/mse_m03.py measure target/fresh
    python3 -B bench/mse_m03.py check target/fresh
The independent controls are also run by measure for a new output directory.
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

# Reuse M0.2's frozen controls, pair order, sampling and heap checks.
baseline.CASES = [["test", True], ["old lemma", False], ["fresh lemma", True], ["fact lemma", True]]


def measure(out):
    if not out.exists():
        baseline.controls(out)
    assert (out / "allocations.jsonl").is_file() and (out / "rng.txt").is_file()
    core = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {core})
    with (out / "runs.jsonl").open("x") as f:
        for i, arm in baseline.PAIRS:
            start = baseline.cpu()
            raw = subprocess.check_output([EXAMPLES / "mse_m03", arm, str(10*i), "11"],
                                          cwd=baseline.MSE, env=baseline.ENV)
            elapsed = baseline.cpu() - start
            info, *rows = map(json.loads, raw.splitlines())
            print(json.dumps(dict(arm=arm, block=i, core=core, cpu_s=elapsed,
                                  load=info, rows=rows), ensure_ascii=False), file=f, flush=True)
            print(i, arm, round(elapsed, 3), flush=True)
    with (out / "resident_heap.jsonl").open("xb") as f:
        subprocess.run([EXAMPLES / "mse_m03_heap"], cwd=baseline.MSE, env=baseline.ENV,
                       stdout=f, check=True)


def check(out):
    ref = baseline.index(baseline.REF, "cycles", 101)
    runs = baseline.read(out, "runs")
    assert [(r["block"], r["arm"]) for r in runs] == baseline.PAIRS
    assert len({r["core"] for r in runs}) == 1
    # Translate only the in-memory verifier metadata for M0.2's profile().
    for r in runs:
        info = r["load"]
        info["with_m02"] = info.pop("with_m03")
        info["m02_checks"] = info.pop("m03_checks")
    summary = {name: baseline.profile(name, runs, ref) for name in baseline.ARMS}
    a, b = [summary[n] for n in baseline.ARMS]
    pairs = list(zip(a["blocks_ms"], b["blocks_ms"]))
    deltas = [(y/x - 1)*100 for x, y in pairs]
    leave_one_out = [((b["warm"]["sum_ms"] - y) / (a["warm"]["sum_ms"] - x) - 1) * 100
                     for x, y in pairs]
    summary["paired"] = dict(
        block_median_pct=median(deltas), slower_blocks=sum(x > 0 for x in deltas),
        resident_second_pct=median(deltas[::2]), resident_first_pct=median(deltas[1::2]),
        leave_one_out_pct_range=[min(leave_one_out), max(leave_one_out)],
        total_pct=(b["warm"]["sum_ms"]/a["warm"]["sum_ms"] - 1)*100,
        child_cpu_pct=(b["cpu_s"]/a["cpu_s"] - 1)*100,
    )
    heap = baseline.allocation_checks(out, ref)
    heap["m03_setup"] = heap.pop("m02_setup")
    summary["heap"] = heap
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
