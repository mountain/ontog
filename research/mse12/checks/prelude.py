"""Five Prelude-inspired readings of one ordered stream, all using mechanism/fold.

Here .head and .last are query kinds in a disposable deployment. They return
zero rows for an empty input, as does .minimum. The name "last" in the action
column of walk.relation is separately a boundary test. No query uses it here.
The minimum comparison is restricted to the existing C7 positive domain.
"""
import json
from pathlib import Path
from shutil import copyfile, copytree
from subprocess import run
import sys
from tempfile import TemporaryDirectory


READINGS = [
    ("length", "{integer:count}"),
    ("null", "{bool:empty}"),
    ("head", "{integer:value}"),
    ("last", "{integer:value}"),
    ("minimum", "{integer:value}"),
]


def check(binary, root):
    # Keep every change outside the source deployment and its library lock.
    copyfile("mounts.schemeta", root / "mounts.schemeta")
    for d in ["packages", "examples/questions", "examples/queries"]:
        copytree(d, root / d)
    queries = root / "examples/queries/data/structures"
    # Hold the graph and its fold actions fixed. Only change the source kind.
    for operation, source, answer, visits in [
        ("head", "stack", "9", 1),
        ("last", "stack", "12", 4),
        ("length", "set", "3", 3),
        ("head", "set", "12", 1),
    ]:
        descriptor = queries / ("items." + operation)
        original = descriptor.read_text()
        descriptor.write_text(original.replace("items.list", "items." + source))
        proc = run([binary, "run", "items." + operation, "batch=1"], cwd=root,
                   capture_output=True, text=True, timeout=15)
        assert proc.returncode == 0 and proc.stdout.strip().splitlines()[-1] == answer, proc
        assert json.loads(proc.stderr)["visits"]["numbers/items." + source] == visits
        descriptor.write_text(original)
    print("Same folds over different source kinds verified. Stack head 9, stack last 12, set length 3, set head 12.")
    short_work = {}
    for values in [[], [7], [7, 2, 7, 10], [7, 7, 7], [7, 10, 10, 5]]:
        (queries / "items.list").write_text(
            "{integer:batch}｜{integer:n}\n" + "".join(f"\n1\n{v}\n" for v in values),
            encoding="utf-8")
        expected = {
            "length": [len(values)], "null": [str(not values).lower()],
            "head": values[:1], "last": values[-1:],
            "minimum": [min(values)] if values else [],
        }
        for kind, header in READINGS:
            name = f"items.{kind}"
            p = run([binary, "run", name, "batch=1"], cwd=root, capture_output=True,
                    encoding="utf-8", timeout=15)
            assert p.returncode == 0, (name, values, p.stderr)
            wanted = header + "\n" + "".join(f"\n{v}\n" for v in expected[kind])
            assert p.stdout == wanted, (name, values, p.stdout, wanted)
            stats = json.loads(p.stderr)
            short = kind in ("head", "null") and bool(values)
            visits = stats["visits"].get("numbers/items.list", 0)
            assert visits == (1 if short else len(values)), (name, values, stats)
            assert stats["stops"] == ({f"numbers/{name}": 1} if short else {})
            if short:
                assert short_work.setdefault(kind, stats["work"]) == stats["work"]
    print("25 fold checks passed for length, null, head, last and minimum. "
          "Head and null stopped on the first occurrence. Empty selectors emitted no rows.")


if __name__ == "__main__":
    if len(sys.argv) != 2 or not __debug__:
        raise SystemExit("usage: python3 -B checks/prelude.py BINARY")
    with TemporaryDirectory() as tmp:
        check(Path(sys.argv[1]).resolve(), Path(tmp))
