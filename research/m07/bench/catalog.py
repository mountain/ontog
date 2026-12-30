"""Run in research/m07. Benchmark deployment and optimization separately on Linux."""
import argparse
import gzip
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import tempfile
import time

from reference import MUTATIONS, SET_SHA, mutate, require, sha

GOLD = Path("reports/setmm")
EXPECTED = {k: v for k, v in json.loads((GOLD / "trace.json").read_text()).items()
            if k not in ("cpu", "wall_ns", "setup_ns", "verify_ns", "peak_rss_kib", "sha256")}


def measure(arm, source, cpu, *flags, negative=False):
    binary, root = arm
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        start = time.perf_counter_ns()
        with subprocess.Popen([binary, root, source, *flags], stdout=out, stderr=err,
                              preexec_fn=lambda: os.sched_setaffinity(0, {cpu})) as p:
            _, status, usage = os.wait4(p.pid, 0)
            p.returncode = os.waitstatus_to_exitcode(status)
        wall = time.perf_counter_ns() - start
        out.seek(0)
        err.seek(0)
        reason = err.read().decode().strip()
        if negative:
            require(p.returncode == 1 and 'young2d:' in reason and not out.read(), reason)
            return reason
        require(p.returncode == 0, reason)
        data = json.load(out)
    for k, v in EXPECTED.items():
        require(data[k] == v, (k, data[k], v))
    return dict(wall_ns=wall, cpu_ns=round((usage.ru_utime + usage.ru_stime) * 1e9),
                peak_rss_kib=usage.ru_maxrss, **data)


def run():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("set_mm", type=Path)
    p.add_argument("before", type=Path, help="unmodified stream executable at 91b2e0c")
    p.add_argument("out", type=Path, help="new results file")
    p.add_argument("--after", type=Path, default=Path("target/release/examples/stream"))
    p.add_argument("--split", type=Path, default=Path("target/deployment"))
    p.add_argument("--catalog", type=Path, default=Path("target/v002-deployment"))
    p.add_argument("--cpu", type=int, default=min(os.sched_getaffinity(0)))
    p.add_argument("--rounds", type=int, default=3)
    p.add_argument("--reference-tsv", type=Path, help="optional new ProofScaffold trace")
    args = p.parse_args()
    require(args.rounds >= 1 and args.cpu in os.sched_getaffinity(0), "invalid CPU or rounds")
    require(sha(args.set_mm) == SET_SHA, "wrong set.mm")

    def files(root):
        return {str(f.relative_to(root)): sha(f) for f in root.rglob("*") if f.is_file()}

    contents = files(args.split)
    require(contents and contents == files(args.catalog), "different deployed files")
    arms = {
        "original": (args.before, args.split),
        "layout": (args.before, args.catalog),
        "compiled": (args.after, args.catalog),
    }
    raw = []
    for i in range(args.rounds):
        order = list(arms)
        j = i % len(order)
        for key in order[j:] + order[:j]:
            row = measure(arms[key], args.set_mm, args.cpu)
            print(i, key, *(round(row[k] / 1e9, 4) for k in ("wall_ns", "cpu_ns", "verify_ns")),
                  row["peak_rss_kib"], flush=True)
            raw.append(dict(round=i, arm=key, **row))
    fields = "wall_ns cpu_ns setup_ns verify_ns peak_rss_kib".split()
    summary = {k: {field: median(row[field] for row in raw if row["arm"] == k)
                   for field in fields} for k in arms}
    print(summary, flush=True)
    report = dict(set_mm_sha256=SET_SHA, cpu=args.cpu, deployed_files=len(contents),
                  median=summary, runs=raw)
    with tempfile.TemporaryDirectory(dir=args.out.parent) as d:
        with gzip.open(GOLD / "proofs.tsv.gz", "rb") as f:
            oracle = f.read()
        require(len(oracle.splitlines()) == EXPECTED["theorems"], "incomplete oracle")
        if args.reference_tsv:
            require(args.reference_tsv.read_bytes() == oracle, "new Python trace differs")
        for k in ("original", "compiled"):
            path = Path(d) / (k + ".tsv")
            measure(arms[k], args.set_mm, args.cpu, "trace", path)
            require(path.read_bytes() == oracle, "proof rows differ")
            report[k + "_trace_sha256"] = sha(path)
            print(k, "trace ok", flush=True)
        report["rejections"] = {}
        for key in MUTATIONS:
            path = Path(d) / (key + ".mm")
            mutate(args.set_mm, key, path)
            reason = measure(arms["compiled"], path, args.cpu, negative=True)
            path.unlink()
            require(("claim-mismatch" if key == "wrong-claim" else "bad proof character")
                    in reason, reason)
            report["rejections"][key] = reason
            print(key, "rejected", flush=True)
    with args.out.open("x") as f:
        json.dump(report, f, sort_keys=True, indent=2)
        f.write("\n")


if __name__ == "__main__":
    run()
