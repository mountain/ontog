"""Measure commit policy decisions over the archived set.mm theorem labels."""
import argparse
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import tempfile

from reference import require


def run():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cpu", type=int, default=min(os.sched_getaffinity(0)))
    args = p.parse_args()
    require(args.cpu in os.sched_getaffinity(0), "invalid CPU")
    oracle = json.loads(Path("reports/reference/trace.json").read_text())
    with gzip.open("reports/setmm/proofs.tsv.gz", "rb") as f:
        rows = f.read()
    require(sha256(rows).hexdigest() == oracle["sha256"], "different proof rows")
    labels = [r.split(b"\t", 1)[0] for r in rows.splitlines()]
    require(len(labels) == oracle["theorems"], "different number of labels")
    expected = b"".join(label + b"\t1\t0\n" for label in labels)
    with tempfile.TemporaryDirectory() as root:
        tsv = Path(root) / "proofs.tsv"
        tsv.write_bytes(rows)
        result = subprocess.run(
            ["cargo", "test", "--release", "--locked", "--lib", "lifecycle::tests::policy_cost",
             "--", "--ignored", "--nocapture"], env=dict(os.environ, M07_LABELS=str(tsv),
                                                          M07_OUTPUT=root),
            preexec_fn=lambda: os.sched_setaffinity(0, {args.cpu}),
            text=True, stdout=subprocess.PIPE)
        require(result.returncode == 0, result.stdout)
        runs = json.loads(result.stdout.split("M07 policy ")[1].splitlines()[0])
        require(len(runs) == 6, "missing trials")
        for run in runs:
            name = f"{run['round']}-{str(run['compiled']).lower()}.tsv"
            require((Path(root) / name).read_bytes() == expected, name)
    medians = {key: median(row["total_ns"] for row in runs if row["compiled"] == enabled)
               for key, enabled in [("interpreted", False), ("compiled", True)]}
    print(json.dumps(dict(cpu=args.cpu, proof_rows_sha256=oracle["sha256"],
                          decisions_sha256=sha256(expected).hexdigest(),
                          median_ns=medians, runs=runs), indent=2))


if __name__ == "__main__":
    run()
