"""Independent ProofScaffold CLI timing, replay and differential checks for M0.7.

Run from research/m07 with Python 3.11+ on Linux. These commands never
fetch code. Both inputs are external and must match the pinned digests.

    for action in measure trace negative; do
        python3 -B bench/reference.py "$action" --set-mm "$SET_MM" \
            --proof-scaffold "$PROOF_SCAFFOLD_MMVERIFY"
    done
    python3 -B bench/reference.py check --out target/reference
    python3 -B bench/reference.py compare --rust PATH_TO_RUST_TSV

To check only the archived reports, run 'check' without --out. The trace
contains one headerless row per accepted $p, in declaration order. The five
tab-separated fields are its label, steps (including recalls but excluding Z),
saves, recalls and direct $a/$p dependencies in first-use order, separated by
spaces. A comparison without a live TSV still checks the pinned byte digest.
"""

import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import time
from itertools import zip_longest


SET_SHA = "64629d385b79eec75efba7e7b7461e2c35b9dfdbd545cc3d0d85affc78961bbc"
VERIFY_SHA = "65c0e68edf5d5c46043599c0794be44a48f7143dff9da82f05e4cabe6ede93e5"
SET_REV = "6241819f34d2089c104734185c45139c45956fa9"
VERIFY_REV = "ae2bae2f984caf35765040ba9801d632e18b5109"
COUNT = 48_699
REPORTS = Path(__file__).resolve().parents[1] / "reports/reference"


def require(condition, why):
    if not condition:
        raise ValueError(why)


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def record(path, result):
    path.parent.mkdir(parents=True, exist_ok=True)
    report = json.dumps(result, indent=2, sort_keys=True) + "\n"
    path.write_text(report)
    print(report, end="")


def timed(source, verifier, cpu, expected_error=None):
    # A private log avoids charging the Python driver for the CLI's stderr output.
    # Measure the child's own high-water RSS via Linux wait4.
    require(sys.platform == "linux", "timings require Linux")
    with tempfile.TemporaryFile() as log:
        start = time.perf_counter_ns()
        with subprocess.Popen(
            [sys.executable, "-B", str(verifier), str(source)],
            stdout=subprocess.DEVNULL, stderr=log,
            preexec_fn=lambda: os.sched_setaffinity(0, {cpu}),
        ) as child:
            _, status, usage = os.wait4(child.pid, 0)
            child.returncode = os.waitstatus_to_exitcode(status)
        wall = time.perf_counter_ns() - start
        log.seek(0)
        lines = log.read().decode().splitlines()
    names = [line.split()[1] for line in lines if line.startswith("verifying ")]
    if expected_error is None:
        require(child.returncode == 0 and len(lines) == COUNT, lines[-6:])
    else:
        require(child.returncode == 1 and expected_error in lines[-1], lines[-6:])
    require(len(names) == len(set(names)) == COUNT, "unexpected theorem count")
    require(names[-1] == "young2d", "unexpected final proof")
    return {
        "sha256": sha(source), "returncode": child.returncode,
        "labels_entered": len(names), "first": names[0], "last": names[-1],
        "label_sha256": hashlib.sha256("".join(n + "\n" for n in names).encode()).hexdigest(),
        "last_message": lines[-1], "wall_ns": wall, "peak_rss_kib": usage.ru_maxrss,
        "cpu": cpu, "python": platform.python_version(), "platform": platform.machine(),
        "proof_scaffold_commit": VERIFY_REV, "mmverify_sha256": sha(verifier),
        "set_mm_base_commit": SET_REV,
    }


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("action", choices=["measure", "trace", "negative", "compare", "check"])
    p.add_argument("--set-mm", type=Path)
    p.add_argument("--proof-scaffold", type=Path)
    p.add_argument("--out", type=Path)
    p.add_argument("--cpu", type=int)
    p.add_argument("--rust", type=Path)
    a = p.parse_args()
    if a.out is None:
        a.out = REPORTS if a.action == "check" else Path("target/reference")
    if a.action in ("measure", "trace", "negative"):
        if a.cpu is None:
            a.cpu = min(os.sched_getaffinity(0))
        require(a.set_mm and sha(a.set_mm) == SET_SHA, "expected pinned set.mm")
        require(a.proof_scaffold and sha(a.proof_scaffold) == VERIFY_SHA,
                "expected pinned ProofScaffold mmverify.py")
    if a.action == "measure":
        record(a.out / "cli.json", timed(a.set_mm, a.proof_scaffold, a.cpu))
    elif a.action == "trace":
        trace(a)
    elif a.action == "negative":
        negative(a)
    elif a.action == "compare":
        compare(a)
    else:
        check(a)


def trace(a):
    # A separate pass over the complete database. Observe the instructions
    # actually consumed by MM.verify. Write a row only after it succeeds.
    spec = importlib.util.spec_from_file_location("mmverify", a.proof_scaffold)
    require(spec is not None and spec.loader is not None, "expected a .py file")
    mm = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mm)
    mm.verbosity = 0
    output = a.out / "proofs.tsv"
    output.parent.mkdir(parents=True, exist_ok=True)

    class Observed(mm.MM):
        def compressed_steps(self, stat, proof):
            for value in super().compressed_steps(stat, proof):
                if value is None:
                    self.saves += 1
                else:
                    self.steps += 1
                    if isinstance(value, int):
                        self.reads += 1
                    elif self.labels[value][0] in ("$a", "$p"):
                        self.deps[value] = None
                yield value

        def verify(self, label, stat, proof):
            require(proof[0] == "(", "expected all proofs compressed")
            self.deps = {}
            self.steps = self.saves = self.reads = 0
            super().verify(label, stat, proof)
            print(label, self.steps, self.saves, self.reads, " ".join(self.deps),
                  sep="\t", file=rows)

    os.sched_setaffinity(0, {a.cpu})
    with a.set_mm.open() as source, output.open("w") as rows:
        Observed().read(mm.toks(source))
    record(a.out / "trace.json", summary(output))


def summary(tsv):
    counts = dict(theorems=0, steps=0, saves=0, reads=0, direct_edges=0)
    seen = set()
    labels = hashlib.sha256()
    with tsv.open() as f:
        for row in f:
            label, steps, saves, reads, deps = row.rstrip("\n").split("\t")
            require(label not in seen and label and not label.isspace(), "duplicate label")
            seen.add(label)
            labels.update((label + "\n").encode())
            require(len(deps.split()) == len(set(deps.split())), "duplicate dependency")
            counts["theorems"] += 1
            counts["steps"] += int(steps)
            counts["saves"] += int(saves)
            counts["reads"] += int(reads)
            counts["direct_edges"] += len(deps.split())
    require(len(seen) == COUNT, "incomplete trace")
    return {**counts, "sha256": sha(tsv), "label_sha256": labels.hexdigest(),
            "set_mm_sha256": SET_SHA, "mmverify_sha256": VERIFY_SHA}


def compare(a):
    ref = a.out / "proofs.tsv"
    require(a.rust is not None, "supply --rust PATH")
    expected = json.loads((REPORTS / "trace.json").read_text())
    if ref.is_file():
        require(summary(ref) == expected, "unexpected reference trace")
        with ref.open("rb") as f, a.rust.open("rb") as g:
            for n, (lhs, rhs) in enumerate(zip_longest(f, g), 1):
                if lhs != rhs:
                    raise ValueError(f"row {n}: expected {lhs!r}, got {rhs!r}")
        print(f"{COUNT} proof rows match byte for byte")
    require(summary(a.rust) == expected, "TSV differs from the pinned reference")
    print(f"{COUNT} proofs match the recorded digest {expected['sha256']}")


# Each mutation preserves all preceding bytes through the penultimate theorem.
MUTATIONS = {
    "wrong-claim": (b"A x. B", b"A x. A", "assertion proved doesn't match"),
    "unfinished": (b"UIUKUL $.", b"UIUKU? $.",
                   "invalid compressed proof character or placement: ?"),
}


def mutate(source, name, destination):
    old, new, _ = MUTATIONS[name]
    text = source.read_bytes()
    start = text.rindex(b"young2d $p")
    require(text.count(old, start) == 1 and len(old) == len(new), "unexpected final proof")
    at = text.index(old, start)
    destination.write_bytes(text[:at] + new + text[at + len(old):])


def negative(a):
    a.out.mkdir(parents=True, exist_ok=True)
    cases = {}
    with tempfile.TemporaryDirectory() as directory:
        for name, (_, _, message) in MUTATIONS.items():
            damaged = Path(directory) / (name + ".mm")
            mutate(a.set_mm, name, damaged)
            result = timed(damaged, a.proof_scaffold, a.cpu, message)
            cases[name] = {k: result[k] for k in (
                "sha256", "returncode", "labels_entered", "last",
                "last_message", "label_sha256",
            )}
    record(a.out / "negative.json", cases)


def check(a):
    def read(file):
        return json.loads((a.out / (file + ".json")).read_text())

    cli, trace_report, cases = read("cli"), read("trace"), read("negative")
    require(cli["sha256"] == trace_report["set_mm_sha256"] == SET_SHA, "input")
    require(cli["mmverify_sha256"] == trace_report["mmverify_sha256"] == VERIFY_SHA,
            "reference verifier")
    require(cli["proof_scaffold_commit"] == VERIFY_REV and cli["set_mm_base_commit"] == SET_REV,
            "revision")
    require(cli["labels_entered"] == trace_report["theorems"] == COUNT, "proof count")
    require(cli["label_sha256"] == trace_report["label_sha256"], "label sequence")
    require(cli["returncode"] == 0 and cli["last"] == "young2d" and
            cli["peak_rss_kib"] > 0 and cli["wall_ns"] > 0, "CLI run")
    require(set(cases) == set(MUTATIONS), "negative cases")
    for name, c in cases.items():
        require(c["labels_entered"] == COUNT and c["label_sha256"] == cli["label_sha256"]
                and c["last"] == "young2d" and c["returncode"] == 1
                and MUTATIONS[name][-1] in c["last_message"], name)
    require(len({c["sha256"] for c in cases.values()} | {SET_SHA}) == 3, "same input")
    require(trace_report == json.loads((REPORTS / "trace.json").read_text()), "trace summary")
    require(cases == json.loads((REPORTS / "negative.json").read_text()), "negative summary")
    print(f"ProofScaffold reference: {COUNT} verified, {len(cases)} corruptions rejected")


if __name__ == "__main__":
    main()
