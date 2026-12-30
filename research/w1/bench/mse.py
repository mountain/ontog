"""MSE-12 × 5 paired Linux regression. Run from either checkout.

python3 -B research/w1/bench/mse.py measure /path/to/trial11 /new/output
python3 -B research/w1/bench/mse.py check research/w1/reports/mse

Use existing CLIs and allocator probes. 10 alternating blocks contain seeds
0..10, 10..20, ..., 90..100. Discard each repeated warm-up after checking it.
Load, fresh solver cross-check and output are outside the timed five phases.
Child CPU includes all three, the warm-up and the repeated fresh solve.
"""
from hashlib import sha256
from math import ceil
import json
import os
from pathlib import Path
import resource
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parents[1]
MSE = HERE.parent / "mse12"
sys.path.insert(0, str(MSE / "bench/mse5"))
from compare_prefix import IDS, FIELDS, PHASES, compare, index, profile, read

ARMS = ["main", "w1"]
ENV = {k: v for k, v in os.environ.items() if k not in ("ONTOG_PREFIX", "ONTOG_ROOT", "CARGO_TARGET_DIR")}
FIELDS.extend(["entered", "prefix_cuts", "skipped_slots"])


def ordered(i):
    return ARMS if i % 2 == 0 else ARMS[::-1]


def cpu():
    t = resource.getrusage(resource.RUSAGE_CHILDREN)
    return t.ru_utime + t.ru_stime


def measure(base, dest, tmp):
    dest.mkdir(parents=True, exist_ok=False)
    roots = dict(main=base / "research/mse12", w1=MSE)

    def run(arm, file, *args, heap=False):
        binary = tmp / arm / "release" / ("examples/mse5_heap" if heap else "mse5")
        start = cpu()
        data = subprocess.check_output([binary, *args], cwd=roots[arm], env=ENV)
        elapsed = round((cpu() - start) * 1e6)
        with (dest / arm / (file + ".jsonl")).open("ab") as out:
            out.write(data)
        return elapsed

    for arm in ARMS:
        (dest / arm).mkdir()
        # Rust may embed absolute panic paths. Build both from the same
        # temporary location and a fresh target before accepting an A/A pair.
        repo = tmp / "checkout"
        repo.mkdir()
        project = repo / "research/mse12"
        for name in ("Cargo.toml", "Cargo.lock"):
            shutil.copyfile(roots[arm].parents[1] / name, repo / name)
        for name in ("src", "core", "geometry", "wd1", "research/mse12"):
            shutil.copytree(roots[arm].parents[1] / name, repo / name,
                            ignore=shutil.ignore_patterns("target", "__pycache__"))
        env = dict(ENV, CARGO_TARGET_DIR=str(repo / "target"))
        for args in (["build", "--example", "mse5_heap"], ["test", "--", "--nocapture"]):
            cmd = ["cargo", args[0], "--locked", "--release", "--bin", "mse5", *args[1:]]
            log = subprocess.check_output(cmd, cwd=project, env=env, text=True)
            if args[0] == "test":
                line, = [v for v in log.splitlines() if "complete RNG states" in v]
                (dest / arm / "rng.txt").write_text(line[line.index("Compared "):] + "\n")
        (repo / "target").rename(tmp / arm)
        shutil.rmtree(repo)
        binaries = ("mse5", "examples/mse5_heap")
        hashes = {name: sha256((tmp / arm / "release" / name).read_bytes()).hexdigest() for name in binaries}
        (dest / arm / "binaries.json").write_text(json.dumps(hashes, indent=2) + "\n")
    if (dest / "main/binaries.json").read_bytes() != (dest / "w1/binaries.json").read_bytes():
        raise ValueError("A/A control requires identical binary hashes")
    # Pin both single-threaded probes to the same available logical CPU.
    core = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {core})
    for i in range(21):
        for arm in ordered(i):
            run(arm, "startup", "load")
    for i, tag in enumerate(IDS):
        for arm in ordered(i):
            run(arm, "first", "bench", "0", "1", tag)
    with (dest / "order.jsonl").open("w") as f:
        for i in range(10):
            for arm in ordered(i):
                micros = run(arm, "blocks", "bench", str(i * 10), "11")
                print(json.dumps([i, arm, micros, core]), file=f, flush=True)
                print(i, arm, micros, flush=True)
    for arm in ARMS:
        run(arm, "allocations", "21", heap=True)
        lines = (dest / arm / "blocks.jsonl").read_bytes().splitlines(keepends=True)
        with (dest / arm / "cycles.jsonl").open("wb") as f:
            for i in range(10):
                f.writelines(lines[132*i + (12 if i else 0):132*(i+1)])
        # Retain only the extra warm-ups outside cycles.jsonl.
        with (dest / arm / "warmups.jsonl").open("wb") as f:
            for i in range(1, 10):
                f.writelines(lines[132*i:132*i+12])
        (dest / arm / "blocks.jsonl").unlink()


def summarize(dest):
    order = read(dest, "order")
    if [row[:2] for row in order] != [[i, a] for i in range(10) for a in ordered(i)]:
        raise ValueError("unexpected block order")
    if len({r[3] for r in order}) != 1 or any(r[2] <= 0 for r in order):
        raise ValueError("invalid CPU samples")
    result = dict(compared=FIELDS, blocks=10, arms={})
    times, heaps = [], []
    historical = index(MSE / "reports/domain/relations", "cycles", 101)
    for arm in ARMS:
        root = dest / arm
        subprocess.run([sys.executable, "-B", "bench/check_sampling.py", root / "cycles.jsonl"],
                       cwd=MSE, env=ENV, check=True)
        summary, cycles = profile(root)
        compare(cycles, historical, arm)
        warmups = {(r["id"], r["seed"]): r for r in read(root, "warmups")}
        if len(read(root, "warmups")) != 108 or set(warmups) != {
                (tag, seed) for tag in IDS for seed in range(10, 100, 10)}:
            raise ValueError("missing repeat")
        compare(warmups, cycles, "repeated warm-up")
        rng = (root / "rng.txt").read_text().strip()
        attempts = sum(r["attempts"] for r in cycles.values())
        if not rng.startswith(f"Compared {attempts} complete RNG states, "):
            raise ValueError("failed draw coverage")
        for name, detail in summary["warm"].items():
            warm = [r for (tag, seed), r in cycles.items() if seed and name in (tag, "ALL")]
            detail["fresh_solve_median_ms"] = median(r["fresh_ns"] for r in warm) / 1e6
            detail["phase_p95_us"] = {
                p: sorted(r["ns"][p] for r in warm)[ceil(0.95 * len(warm)) - 1] / 1000 for p in PHASES}
        summary["binaries"] = json.loads((root / "binaries.json").read_text())
        summary.update(rng=rng, cpu_ms=sum(r[2] for r in order if r[1] == arm) / 1000)
        summary["blocks_ms"] = [sum(r["total_ns"] for (_, s), r in cycles.items()
                                    if 10*i < s <= 10*i+10) / 1e6 for i in range(10)]
        result["arms"][arm] = summary
        times.append(cycles)
        heaps.append(index(root, "allocations", 21))
    compare(*times, "paired")
    result["matched_cycles"] = len(times[0])
    keys = [k for k in heaps[0] if k[1] > 0]
    result["heap_pairs"] = len(keys)
    result["changed_peaks"] = sum(heaps[0][k]["extra_peak"] != heaps[1][k]["extra_peak"] for k in keys)
    # Physical path lengths influence the starting live heap. Distinguish
    # absolute baselines from changes due to running the operation.
    def incremental(r):
        return [(peak, end - base, traffic, calls)
                for base, peak, end, traffic, calls in r["phases"] + [r["fresh"]]]

    result["changed_incremental_probes"] = sum(
        incremental(heaps[0][k]) != incremental(heaps[1][k]) for k in keys)
    result["baseline_deltas_bytes"] = sorted({
        b[0] - a[0] for k in keys for a, b in zip(heaps[0][k]["phases"], heaps[1][k]["phases"])})
    a, b = [result["arms"][arm] for arm in ARMS]
    if a["binaries"] != b["binaries"]:
        raise ValueError("binary mismatch")
    result["block_median_pct"] = median((y/x - 1)*100 for x, y in zip(a["blocks_ms"], b["blocks_ms"]))
    return json.dumps(result, ensure_ascii=False, indent=2, sort_keys=True) + "\n"


if __name__ == "__main__":
    dest = Path(sys.argv[-1]).resolve()
    if len(sys.argv) == 4 and sys.argv[1] == "measure":
        with TemporaryDirectory() as d:
            measure(Path(sys.argv[2]).resolve(), dest, Path(d))
        (dest / "summary.json").write_text(summarize(dest))
    elif len(sys.argv) == 3 and sys.argv[1] == "check":
        if summarize(dest) != (dest / "summary.json").read_text():
            raise ValueError("summary does not match raw data")
    else:
        raise SystemExit(__doc__)
    print("Verified 1,212 paired cycles, repeated warm-ups and both independent replays.")
