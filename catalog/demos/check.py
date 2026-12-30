#!/usr/bin/env python3
"""Materialize the demo sources and compare them to the repository programs."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def run(*args, project=None):
    env = None if project is None else dict(os.environ, ONTOG_ROOT=str(project))
    return subprocess.check_output(args, env=env, text=True, encoding="utf-8")


def digests(root, pattern="*"):
    return {
        file.relative_to(root).as_posix(): hashlib.sha256(file.read_bytes()).hexdigest()
        for file in root.rglob(pattern) if file.is_file()
    }


def same_files(expected, actual, label):
    differences = sorted(k for k in expected.keys() | actual.keys()
                         if expected.get(k) != actual.get(k))
    if differences:
        raise SystemExit(f"{label} mismatch in {len(differences)} files, including {differences[:5]}")


def check_manifest(expanded):
    expected = {}
    sources = set()
    with (HERE / "sources.tsv").open(encoding="utf-8") as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            if row["file"] in expected:
                raise SystemExit(f"Duplicate manifest row for {row['file']}")
            sources.add(row["source"])
            expected[row["file"]] = row["sha256"]
    if sources != set(digests(HERE / "data")):
        raise SystemExit("Source set differs from sources.tsv")
    same_files(expected, digests(expanded), "WD1 materialization")
    print(f"Checked {len(expected)} materialized files including deployment manifests", flush=True)


def check_bank(bin_dir, out):
    """Check every artifact, then solve each case independently via WD1 laws."""
    assets = ROOT / "geometry"
    expected = digests(assets / "dictionary", "*.txt")
    projected = out / "pairs" / "geometry"
    same_files(expected, digests(projected / "dictionary"), "Geometry dictionary")
    same_files(digests(assets / "templates", "*.txt"), digests(projected / "templates"),
               "Geometry templates")
    if (assets / "paper.txt").read_bytes() != (projected / "paper.txt").read_bytes():
        raise SystemExit("Geometry paper differs")
    baseline = out / "reference" / "bank"
    run(bin_dir / "ontog-geo", "--assets", assets, "--out", baseline, "bank")
    bank = out / "bank"
    same_files(digests(baseline), digests(bank), "Workbook")
    cases = json.loads((bank / "bank.json").read_text(encoding="utf-8"))
    for case in cases:
        args = [f"{k}={v}" for k, v in zip("abc", case["inputs"])]
        values = run(bin_dir / "ontog-wd1", "run", "geometry/" + case["kind"],
                     "conditions", "42", *args, project=out / "wd1" / "geometry")
        solved = {k: int(v) for k, v in (line.split(" = ") for line in values.splitlines())}
        if case["kind"] == "chords":
            angle = case["bindings"]["angle"]
            extra = run(bin_dir / "ontog-wd1", "run", "geometry/chords", "orientation",
                        "42", f"angle={angle}", project=out / "wd1" / "geometry")
            solved.update((k, int(v)) for k, v in (line.split(" = ") for line in extra.splitlines()))
        if solved != case["bindings"]:
            raise SystemExit(f"WD1 binding mismatch for {case['id']}: {solved}")
    print(f"Matched {len(cases)} sets of WD1 bindings and {len(digests(bank, '*.svg'))} SVGs")


def check_queues(bin_dir, out):
    same_files(digests(ROOT / "examples" / "next", "*.txt"), digests(out / "pairs" / "next"),
               "Digit successor")
    for program in ("arithmetic", "turing"):
        baseline = out / "reference" / program
        run(bin_dir / "compile_rules", ROOT / "programs" / program, baseline)
        same_files(digests(baseline), digests(out / program), program)
    cases = [
        (out / "pairs" / "next", "求本位后继", "991#", "002", 4),
        (out / "arithmetic", "求后继", "-1000#", "-999", 151),
        (out / "arithmetic", "求和", "123,456#", "579", 107),
        (out / "arithmetic", "求差", "123,456#", "-333", 111),
        (out / "arithmetic", "求积", "123,456#", "56088", 299),
        (out / "turing", "寻找个位", "/123#", "21/4#", 27),
        (out / "turing", "寻找个位", "/199#", "/200#", 47),
        (out / "turing", "寻找个位", "/999#", "/1000#", 58),
        (out / "turing", "判断是否读完", "99#1/", "/200#", 41),
    ]
    for program, label, queue, result, steps in cases:
        actual = json.loads(run(bin_dir / "ontog-service", "run", program, label, queue))
        if actual != ["ok", "结果", result, str(steps)]:
            raise SystemExit(f"{label} {queue} failed: {actual}")
    print(f"Matched both compiled programs and {len(cases)} queue runs")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--layout", type=Path, default=ROOT / "target/catalog/layout")
    parser.add_argument("--bin", type=Path, default=ROOT / "target/release")
    parser.add_argument("--out", required=True, type=Path, help="new directory")
    parser.add_argument("--prepare-only", action="store_true",
                        help="build without comparing to the archived inputs and outputs")
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    expanded = out / "wd1"
    subprocess.run([args.layout, "expand", HERE / "data", expanded], check=True)
    if not args.prepare_only:
        check_manifest(expanded)
    bins = args.bin.resolve()
    bridge = out / "bridge"
    subprocess.run(["rustc", "--edition=2021", "-O", HERE / "bridge.rs",
                    "--extern", f"ontog={bins / 'libontog.rlib'}",
                    "--extern", f"ontog_wd1={bins / 'libontog_wd1.rlib'}",
                    "-L", f"dependency={bins / 'deps'}", "-o", bridge], check=True)
    subprocess.run([bridge, expanded, out / "pairs", *([] if args.prepare_only else [ROOT])],
                   check=True)
    for program in ("arithmetic", "turing"):
        subprocess.run([bins / "compile_rules", out / "pairs" / program, out / program],
                       check=True)
    subprocess.run([bins / "ontog-geo", "--assets", out / "pairs/geometry",
                    "--out", out / "bank", "bank"], check=True)
    if not args.prepare_only:
        (out / "reference").mkdir()
        check_queues(bins, out)
        check_bank(bins, out)


if __name__ == "__main__":
    main()
