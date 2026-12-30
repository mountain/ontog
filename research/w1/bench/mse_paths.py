"""Control for canonical runtime path length in the MSE load heap.

From a W1 checkout on Linux, use the Trial 11 heap probe for both deployments.

python3 -B research/w1/bench/mse_paths.py /path/to/trial11 > /tmp/paths.json

Absolute heap also depends on the executable, scratch path and process ID.
Compare within-run deltas. A matching path must give the same result for
both arms. No private directory names are written to the report.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory


def main(base):
    roots = dict(main=base / "research/mse12", w1=Path(__file__).resolve().parents[2] / "mse12")
    env = {k: v for k, v in os.environ.items() if k not in ("ONTOG_PREFIX", "ONTOG_ROOT", "CARGO_TARGET_DIR")}
    subprocess.run(["cargo", "build", "--locked", "--release", "--example", "mse5_heap"],
                   env=env, cwd=roots["main"], check=True)
    binary = roots["main"] / "target/release/examples/mse5_heap"
    mounts = (roots["main"] / "mounts.schemeta").read_text().strip().split("\n\n")[1:]
    directories = [roots["main"] / record.splitlines()[1] for record in mounts]
    count = sum(p.is_file() for directory in directories for p in directory.rglob("*"))
    with TemporaryDirectory(dir="/tmp") as tmp:
        # WD1 also retains paths to temporary files with the PID in their name.
        # Repeat an entire grid if a process ID gains a digit during the test.
        for _ in range(4):
            widths = set()
            rows = []
            for n in range(55, 60):
                dest = Path(tmp) / ("x" * (n - len(os.fsencode(tmp)) - 1))
                row = {"path_bytes": n}
                for arm, src in roots.items():
                    shutil.copytree(src, dest, ignore=shutil.ignore_patterns("target", "__pycache__"))
                    with subprocess.Popen([binary, "1", "C2"], cwd=dest, env=env,
                                          stdout=subprocess.PIPE) as proc:
                        stdout, _ = proc.communicate()
                        if proc.returncode:
                            raise ValueError("heap probe failed")
                        widths.add(len(str(proc.pid)))
                    shutil.rmtree(dest)
                    row[arm] = json.loads(stdout)["load"]
                rows.append(row)
            if len(widths) == 1:
                break
        else:
            raise ValueError("could not hold process ID width stable")
    if any(r["main"] != r["w1"] for r in rows):
        raise ValueError("matched paths diverged")
    for i, row in enumerate(rows):
        for col in [1, 2]:
            if row["main"][col] - rows[0]["main"][col] != 2 * count * i:
                raise ValueError("heap no longer follows the measured path effect")
    return dict(files=count, live_bytes_per_path_byte=2*count,
                live_difference_bytes=rows[-1]["main"][2]-rows[0]["main"][2],
                fields=["base", "extra_peak", "end", "bytes", "calls"], loads=rows)


if __name__ == "__main__":
    print(json.dumps(main(Path(sys.argv[1]).resolve()), indent=2))
