"""MSE-12 × 5, math alone and with a resident M0.2 verifier after seven warm queries.

From research/m02, build the release examples and stage their inputs.
    python3 -B bench/mse_m02.py controls target/fresh
    python3 -B bench/mse_m02.py measure target/fresh
    python3 -B bench/mse_m02.py check reports/mse
The controls command builds and probes the frozen math crate independently.
Measure also runs controls if the output directory does not yet exist.
"""

import argparse
import json
import os
from pathlib import Path
from resource import getrusage, RUSAGE_CHILDREN
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
MSE = ROOT.parent / "mse12"
REF = MSE / "reports/domain/relations"
EXAMPLES = ROOT / "target/release/examples"
sys.path.insert(0, str(MSE / "bench/mse5"))
from compare_prefix import compare, times, index, heap, read, FIELDS, IDS, PHASES

FIELDS.extend(["entered", "prefix_cuts", "skipped_slots"])
ARMS = ("math", "resident")
CASES = [["mp", True], ["mp-wrong", False], ["mp-first", False], ["bad-type", False],
         ["dv-ok", True], ["dv-missing", False], ["dv-overlap", False]]
PAIRS = [(i, a) for i in range(10) for a in (ARMS if i % 2 == 0 else ARMS[::-1])]
ENV = {k: v for k, v in os.environ.items()
       if k not in ("ONTOG_PREFIX", "ONTOG_ROOT", "CARGO_TARGET_DIR")}


def cpu():
    r = getrusage(RUSAGE_CHILDREN)
    return r.ru_utime + r.ru_stime


def controls(out):
    out.mkdir(exist_ok=False, parents=True)
    with TemporaryDirectory() as tmp:
        env = dict(ENV, CARGO_TARGET_DIR=tmp)
        subprocess.run(["cargo", "build", "--locked", "--release", "--example", "mse5_heap"],
                       cwd=MSE, env=env, check=True)
        log = subprocess.check_output(["cargo", "test", "--locked", "--release", "--bin",
                                       "mse5", "--", "--nocapture"], cwd=MSE, env=env, text=True)
        rng, = [ln[ln.index("Compared "):] for ln in log.splitlines() if "complete RNG states" in ln]
        (out / "rng.txt").write_text(rng + "\n")
        data = subprocess.check_output([Path(tmp) / "release/examples/mse5_heap", "21"],
                                       cwd=MSE, env=env)
        (out / "allocations.jsonl").write_bytes(data)


def measure(out):
    if not out.exists():
        controls(out)
    assert (out / "allocations.jsonl").is_file() and (out / "rng.txt").is_file()
    core = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {core})
    with (out / "runs.jsonl").open("x") as f:
        for i, arm in PAIRS:
            start = cpu()
            raw = subprocess.check_output([EXAMPLES / "mse_m02", arm, str(10*i), "11"],
                                          cwd=MSE, env=ENV)
            elapsed = cpu() - start
            info, *rows = map(json.loads, raw.splitlines())
            print(json.dumps(dict(arm=arm, block=i, core=core, cpu_s=elapsed,
                                  load=info, rows=rows), ensure_ascii=False), file=f, flush=True)
            print(i, arm, round(elapsed, 3), flush=True)
    with (out / "resident_heap.jsonl").open("xb") as f:
        subprocess.run([EXAMPLES / "mse_m02_heap"], cwd=MSE, env=ENV, stdout=f, check=True)


def profile(name, runs, ref):
    rs = [r for r in runs if r["arm"] == name]
    blocks, all_rows, emitted = [], [], []
    highs = []
    for r in rs:
        assert r["load"]["with_m02"] is (name == "resident")
        assert r["load"]["m02_checks"] == (CASES if name == "resident" else None)
        rows = [x for x in r["rows"] if "seed" in x]
        assert len(rows) == 132 and len(r["rows"]) == 143
        start = 10 * r["block"]
        observed = {(x["id"], x["seed"]): x for x in rows}
        assert set(observed) == {k for k in ref if start <= k[1] <= start + 10}
        assert all(set(x["ns"]) == set(PHASES) and 0 <= sum(x["ns"].values()) <= x["total_ns"]
                   for x in rows)
        compare(observed, ref, name)
        # Adjacent blocks repeat one seed. Exclude each fresh process's
        # first 12 cycles from timings, but check every occurrence above.
        warm = [x for x in rows if x["seed"] > start]
        emitted.extend(warm if r["block"] else rows)
        blocks.append(sum(x["total_ns"] for x in warm) / 1e6)
        all_rows.extend(warm)
        highs.append(max(x["rss"][1] for x in r["rows"] if "rss" in x))
    assert len(all_rows) == 1200 and len(emitted) == 1212
    with TemporaryDirectory() as tmp:
        records = Path(tmp) / "cycles.jsonl"
        records.write_text("".join(json.dumps(r) + "\n" for r in emitted))
        subprocess.run([sys.executable, "-B", "bench/check_sampling.py", records],
                       cwd=MSE, env=ENV, check=True)
    return dict(
        warm=times(all_rows), blocks_ms=blocks, cpu_s=sum(r["cpu_s"] for r in rs),
        checks=rs[0]["load"]["m02_checks"],
        by_id={i: times([r for r in all_rows if r["id"] == i]) for i in IDS},
        rss_before_kib=median(r["load"]["before"][0] for r in rs),
        rss_after_kib=median(r["load"]["after"][0] for r in rs),
        rss_delta_kib=median(r["load"]["after"][0] - r["load"]["before"][0] for r in rs),
        math_load_ms=median(r["load"]["math_ns"] for r in rs) / 1e6,
        setup_ms=median(r["load"]["setup_ns"] for r in rs) / 1e6,
        median_hwm_kib=median(highs), max_hwm_kib=max(highs),
    )


def allocation_checks(out, ref):
    standalone = index(out, "allocations", 21)
    resident = index(out, "resident_heap", 21)
    old = index(REF, "allocations", 21)

    def probes(row):
        # Compare incremental peaks, net retained bytes, traffic and calls.
        # Absolute allocation baselines include the live M0.2 state.
        return [(p, e-b, t, c) for b, p, e, t, c in row["phases"] + [row["fresh"]]]

    summary = {}
    for name, samples in zip(ARMS, (standalone, resident)):
        for k, r in samples.items():
            assert (r["attempts"], r["rows"]) == (ref[k]["attempts"], len(ref[k]["rows"]))
            if k[1]:
                assert probes(r) == probes(old[k]), (name, k)
                assert r["extra_peak"] == old[k]["extra_peak"], (name, k)
        summary[name] = heap([r for (_, s), r in samples.items() if s])
        # Path and process ID lengths can affect first touches.
        summary[name]["cold_peak_deltas_bytes"] = sorted(
            {r["extra_peak"] - old[k]["extra_peak"] for k, r in samples.items() if not k[1]})
    setup, = set(tuple(r["setup"]) for r in resident.values())
    b, p, e, t, c = setup
    assert e > b and e <= b + p
    summary["m02_setup"] = dict(peak_kib=p/1024, retained_kib=(e-b)/1024,
                               traffic_kib=t/1024, calls=c)
    return summary


def check(out):
    ref = index(REF, "cycles", 101)
    runs = read(out, "runs")
    assert [(r["block"], r["arm"]) for r in runs] == PAIRS
    assert len({r["core"] for r in runs}) == 1
    summary = {name: profile(name, runs, ref) for name in ARMS}
    a, b = [summary[n] for n in ARMS]
    deltas = [(y/x - 1)*100 for x, y in zip(a["blocks_ms"], b["blocks_ms"])]
    # Sensitivity only. The reported total includes every warm observation.
    leave_one_out = [((b["warm"]["sum_ms"] - y) / (a["warm"]["sum_ms"] - x) - 1) * 100
                     for x, y in zip(a["blocks_ms"], b["blocks_ms"])]
    summary["paired"] = dict(
        block_median_pct=median(deltas), slower_blocks=sum(x > 0 for x in deltas),
        resident_second_pct=median(deltas[::2]), resident_first_pct=median(deltas[1::2]),
        leave_one_out_pct_range=[min(leave_one_out), max(leave_one_out)],
        total_pct=(b["warm"]["sum_ms"]/a["warm"]["sum_ms"] - 1)*100,
        child_cpu_pct=(b["cpu_s"]/a["cpu_s"] - 1)*100,
    )
    summary["heap"] = allocation_checks(out, ref)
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
    subprocess.run(["sha256sum", "--quiet", "-c", "bench/mse5/frozen.sha256"], cwd=MSE, check=True)
    out = args.out.resolve()
    path = out / "summary.json"
    if args.mode == "controls":
        controls(out)
    else:
        if args.mode == "measure":
            measure(out)
            path.write_text(check(out))
        else:
            assert path.read_text() == check(out)
        print(path.read_text())
