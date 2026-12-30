"""Restart in fresh processes using only the eight relocated WD1 files.

Run from the project root with Python 3.10+ after building the release CLI.
"""
import json
from pathlib import Path
from random import Random
from shutil import copyfile, copytree
from subprocess import run
import sys
from tempfile import TemporaryDirectory


def unary(column, values):
    return ("{" + column + "}\n" + "".join(f"\n{v}\n" for v in values)).encode()


DIVISORS = [d for d in range(1, 361) if 360 % d == 0]
MAXIMUM = unary("integer:n", [97])
# Cuts are absolute transition counts, including some past completion.
CASES = [
    ("divisors", "n=360", unary("integer:d", DIVISORS), [0, 1, 37, 413, 1047, 100000]),
    ("largest-prime", "limit=100", MAXIMUM, [1, 311, 3057, 14471]),
    ("nearest-prime", "limit=100", MAXIMUM, [0, 1, 31, 99, 277]),
    ("nearest-by-count", "limit=100", MAXIMUM, [23, 273, 1103]),
    ("largest-by-absence", "limit=100", MAXIMUM, [67, 851, 3713]),
    ("count-after-maximum", "limit=100", unary("integer:total", [2]), [13, 2027, 10901]),
    ("divisors-of-largest", "limit=10", unary("integer:d", [1, 7]), [1, 37, 109]),
    ("largest-prime", "limit=1", unary("integer:n", []), [0, 1, 13, 1000]),
    ("prime-count", "limit=0", unary("integer:amount", [0]), [0, 1, 1000]),
    ("has-prime", "limit=1", unary("bool:present", ["false"]), [2, 11, 1000]),
    ("has-divisor", "n=1000000", unary("bool:found", ["true"]), [1, 4, 1000]),
]


SNAPSHOT_FILES = {
    "tasks.stack", "bindings.map", "registers.map", "returns.map", "results.list",
    "control.relation", "counts.relation", "sources.relation",
}


def snapshot(path):
    assert not path.is_symlink() and path.is_dir(), path
    files = {}
    for entry in path.iterdir():
        assert entry.is_file() and not entry.is_symlink(), entry
        assert entry.name in SNAPSHOT_FILES, entry
        data = entry.read_bytes()
        assert data.decode("utf8").strip(), entry
        files[entry.name] = data
    assert files.keys() == SNAPSHOT_FILES, path
    return files


def main(binary, tmp):
    # Resolve the same declarations from two physically separate deployments.
    for cwd in (tmp / "writer", tmp / "reader"):
        cwd.mkdir()
        for f in ("mounts.schemeta", "libraries.schemeta"):
            copyfile(f, cwd / f)
        for folder in ("packages", "examples/questions", "examples/queries"):
            copytree(folder, cwd / folder)

    def invoke(op, *args, reject=False):
        home = "reader" if op == "resume" else "writer"
        proc = run([binary, op, *map(str, args)], cwd=tmp / home,
                   capture_output=True, timeout=30)
        if reject:
            assert proc.returncode == 1 and not proc.stdout and proc.stderr, proc
            return
        assert proc.returncode == 0, (op, args, proc.stderr)
        if op in ("pause", "advance"):
            assert not proc.stdout, (op, proc.stdout)
            return
        log = json.loads(proc.stderr)
        return proc.stdout, {k: log[k] for k in ("work", "laws", "visits", "stops", "rows")}

    restarts = draws = advances = 0
    for name, arg, answer, cuts in CASES:
        reference = invoke("run", name, arg)
        assert reference[0] == answer, (name, arg, reference[0])
        previous = None
        last = 0
        for cut in cuts:
            with TemporaryDirectory(dir=tmp) as scratch:
                checkpoint = Path(scratch) / "new"
                if previous is None:
                    invoke("pause", checkpoint, cut, name, arg)
                else:
                    invoke("advance", previous, checkpoint, cut - last)
                    advances += 1
                files = snapshot(checkpoint)
            # The writer's snapshot no longer exists. Copy only filenames and
            # bytes, with no directory metadata or implicit ordering.
            target = tmp / f"restart-{restarts}"
            target.mkdir()
            for key in sorted(files, reverse=True):
                (target / key).write_bytes(files[key])
            assert invoke("resume", target) == reference, (name, arg, cut)
            if name == "divisors" and cut == 413:
                for seed in (0, 1, 2, 3, 42, 2**64 - 1):
                    expected = invoke("sample", name, seed, arg)
                    assert expected[0] == unary("integer:d", [Random(seed).choice(DIVISORS)])
                    assert invoke("resume", target, seed) == expected, (name, cut, seed)
                    draws += 1
            if not reference[1]["rows"] and cut == cuts[-1]:
                invoke("resume", target, 42, reject=True)
            assert snapshot(target) == files, ("snapshot mutated on resume", name, cut)
            if last == 0 and cut == 1 and previous is not None:
                assert files != snapshot(previous), ("no change after one transition", name)
            previous, last = target, cut
            restarts += 1
    print(f"{len(CASES)} queries, {restarts} relocated restarts, {advances} advances. "
          f"WD1 bytes and five counters match. {draws} seeded samples match, "
          "empty sampling rejected.")


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) > 2:
        raise SystemExit("usage: python3 -B checks/resume.py [BINARY]")
    cli = Path(sys.argv[1] if len(sys.argv) > 1 else "target/release/ontog-finite").resolve()
    with TemporaryDirectory() as directory:
        main(cli, Path(directory).resolve())
