"""Change only relations in a disposable deployment. Compare C2 against whole draws.

Usage: python3 -B bench/mse5/propagate_controls.py PATH_TO_MSE5 PATH_TO_ONTOG_WD1
"""
import json
import os
from pathlib import Path
from random import Random
from shutil import copyfile, copytree
from subprocess import check_output, run
import sys
from tempfile import TemporaryDirectory

from compare_prefix import compare, index
from prefix_oracle import check_grammar, number

ROOT = Path(__file__).resolve().parents[2]
COUNTERS = ("attempts", "entered", "prefix_cuts", "skipped_slots")


def counts(reference):
    """Compute expected counters from the unfiltered decimal grammar."""
    forms = check_grammar()
    for seed in range(1, 101):
        rng = Random(seed)
        attempts = reference["C2", seed]["attempts"]
        first, even, narrow, independent, overlap = 0, 0, 0, 0, 0
        for _ in range(attempts):
            rng.choice(forms)
            n, p = int(number(rng)), int(number(rng))
            if 6 <= n <= 38:
                first += 1
                even += n % 2 == 0
                if 4 <= p <= 20:
                    parity = n % 2 == p % 2 == 0
                    independent += parity
                    if 2 <= n - p <= 18:
                        overlap += 1
                        narrow += parity
        yield {"default": (narrow, attempts-even),
               "independent": (independent, attempts-even),
               "overlap": (overlap, attempts-first)}


def controls(exe, wd1, root):
    env = {k: v for k, v in os.environ.items() if k not in ("ONTOG_ROOT", "ONTOG_PREFIX")}
    copyfile(ROOT/"mounts.schemeta", root/"mounts.schemeta")
    for d in ("packages", "examples/questions", "examples/queries"):
        copytree(ROOT/d, root/d)
    policy = root/"packages/propagation/data"
    readings, basis = policy/"readings.schemeta", policy/"plane.relation"
    pruning = policy/"supported.relation"
    split = root/"examples/queries/data/mse-C/catalan-split.law"
    ref = index(ROOT/"reports/prefix/old", "cycles", 101)
    oracle = list(counts(ref))
    results = {}

    def check(label, file=None, old=None, new=None):
        if file:
            original = file.read_text(encoding="utf-8")
            if original.count(old) != 1:
                raise ValueError((file, old))
            file.write_text(original.replace(old, new), encoding="utf-8")
        if label == "unpinned":
            (root/"libraries.schemeta").unlink()
        else:
            run([sys.executable, "-B", ROOT/"checks/pin.py", wd1], cwd=root, env=env, check=True)
        start, size = (1, 100) if label in oracle[0] else (0, 1)
        raw = check_output([exe, "bench", str(start), str(size), "C2"],
                           cwd=root, env=env, text=True, timeout=60)
        rows = list(map(json.loads, raw.splitlines()))
        keys = [("C2", seed) for seed in range(start, start + size)]
        if [(r["id"], r["seed"]) for r in rows] != keys:
            raise ValueError((label, "wrong seed sequence"))
        compare(dict(zip(keys, rows)), ref, label)
        for key, row in zip(keys, rows):
            if start:
                calls, skipped = oracle[row["seed"]-1][label]
                expected = calls, row["attempts"]-calls, skipped
            else:
                expected = ref[key]["entered"], 0, 0
            if tuple(row[k] for k in COUNTERS[1:]) != expected:
                raise ValueError((label, key, "wrong pruning counters", row, expected))
        results[label] = dict(samples=size, **{k: sum(r[k] for r in rows) for k in COUNTERS})
        if file:
            file.write_text(original, encoding="utf-8")

    check("default")
    check("independent", readings, "\nrelative\n", "\nindependent\n")
    check("overlap", readings, "\nrelative\nsupported", "\nrelative\noverlap")
    check("duplicate_axis", basis, "\nlower\nnext\n", "\nnext\nlower\n")
    check("cycle", pruning, "\nkeep\ncut", "\nstart\ncut")
    check("reversed_cut", pruning, "\nkeep\ncut", "\ncut\nkeep")
    # A redundant nonlinear equation leaves the answers unchanged but invalidates affine lifting.
    line = "2 × {n:right} = {n:rightPoints}\n" * 2
    check("nonlinear", split, line, line + "\n" + "{n:left} × {n:right} = {n:area}\n" * 2)
    check("unpinned")
    return results


if __name__ == "__main__":
    exe, wd1 = (Path(name).resolve(strict=True) for name in sys.argv[1:])
    with TemporaryDirectory() as tmp:
        print(json.dumps(controls(exe, wd1, Path(tmp)), indent=2))
