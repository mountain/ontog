"""Change one operation rule at a time and observe one unmodified executable."""
from contextlib import contextmanager
import json
from pathlib import Path
from shutil import copyfile, copytree
from subprocess import run
import sys
from tempfile import TemporaryDirectory


def unary(role, rows):
    return "{integer:" + role + "}\n" + "".join(f"\n{v}\n" for v in rows)


@contextmanager
def edit(path, source, replacement):
    original = path.read_text(encoding="utf-8")
    assert source != replacement and original.count(source) == 1, (path, source)
    path.write_text(original.replace(source, replacement), encoding="utf-8")
    try:
        yield
    finally:
        path.write_text(original, encoding="utf-8")


def check(binary, root):
    copyfile("mounts.schemeta", root / "mounts.schemeta")
    for folder in ("packages", "examples/questions", "examples/queries"):
        copytree(folder, root / folder)
    structure = root / "packages/structure/data"
    ops = structure / "operations.relation"
    queries = root / "examples/queries/data"

    def invoke(*args, reject=False):
        p = run([binary, *args], cwd=root, capture_output=True, encoding="utf-8", timeout=30)
        if reject:
            assert p.returncode == 1 and not p.stdout and p.stderr.strip(), (args, p)
            if isinstance(reject, str):
                assert reject in p.stderr, p
            return
        assert p.returncode == 0, (args, p)
        if args[0] == "run":
            return p.stdout, json.loads(p.stderr)
        assert not p.stdout, (args, p)

    def ask(name, *bindings):
        return invoke("run", name, *bindings)

    # Confirm that the fixture itself contributes the same four occurrences.
    raw = [(queries / "structures" / f"items.{k}").read_bytes()
           for k in ["list", "set", "stack"]]
    assert raw[0] == raw[1] == raw[2]
    original = unary("n", [12, 7, 12, 9])
    assert ask("items.list", "batch=1")[0] == original
    assert ask("items.stack", "batch=1")[0] == unary("n", [9, 12, 7, 12])
    assert ask("items.set", "batch=1")[0] == unary("n", [12, 7, 9])
    assert ask("divisor-count", "n=360")[0] == unary("total", [24])
    divisors, baseline = ask("divisors", "n=360")
    assert divisors == unary("d", [d for d in range(1, 361) if 360 % d == 0])
    assert baseline["laws"]["math/positive/divides.law"] == 360

    # Run a query unrelated to the set, before even the first scheduling step.
    # The duplicate occurrence in items.set must already fail at load time.
    add = "\nadd\nrow\nkeep\nappend\n"
    with edit(ops, add, add.replace("keep", "reject")):
        dest = root / "failed-load"
        invoke("pause", dest, "0", "divisor-count", "n=360", reject=True)
        assert not dest.exists()
        invoke("run", "items.set", "batch=1", reject=True)
    with edit(ops, add, add.replace("keep", "append")):
        assert ask("items.set", "batch=1")[0] == ask("items.list", "batch=1")[0] == original

    # This query uses an interval and a law, never the example items.list.
    # Only the output list changes. The solver still visits all 360 trials.
    with edit(ops, "\nappend\nlast\nappend\nappend\n", "\nappend\nlast\nkeep\nappend\n"):
        rows, trace = ask("divisors", "n=360")
        assert rows == unary("d", [1]) and trace["rows"] == 1, (rows, trace)
        assert trace["laws"] == baseline["laws"] and trace["visits"] == baseline["visits"]
        assert trace["laws"]["math/positive/divides.law"] == 360

    # Changing put affects the second write, while initial loading still works.
    with edit(ops, "\nput\nkey\nreplace\nappend\n", "\nput\nkey\nreject\nappend\n"):
        paused = root / "before-update"
        invoke("pause", paused, "0", "divisor-count", "n=360")
        invoke("resume", paused, reject=True)
        invoke("run", "divisor-count", "n=360", reject=True)
        invoke("run", "divisors", "n=360", reject=True)

    # A cursor must advance. A map that keeps the first value cannot do that.
    with edit(ops, "\nput\nkey\nreplace\nappend\n", "\nput\nkey\nkeep\nappend\n"):
        invoke("run", "divisors", "n=2", reject="register update suppressed")

    # An operation alias in the example imports the exact policy table.
    columns = "{selector:select}｜{effect:hit}｜{effect:miss}"
    for name, row in [("put", "key\nreplace\nappend"), ("add", "row\nkeep\nappend"),
                      ("pop", "last\nremove\nnone"), ("first", "first\nyield\nnone")]:
        assert ask("operation", "name=" + name)[0] == columns + "\n\n" + row + "\n"
    assert ask("operation", "name=unlisted")[0] == columns + "\n"
    with edit(ops, add, add.replace("keep", "append")):
        assert ask("operation", "name=add")[0] == columns + "\n\nrow\nappend\nappend\n"
        assert ask("items.set", "batch=1")[0] == original

    # A new operation with the same executable. Only existing keys may change.
    mapping = structure / "map.relation"
    with edit(ops, add, add + "\nrevise\nkey\nreplace\nreject\n"):
        assert ask("operation", "name=revise")[0] == columns + "\n\nkey\nreplace\nreject\n"
        with edit(mapping, "\nput\n", "\nrevise\n"):
            invoke("run", "divisors", "n=2", reject="write rejected")
            # Lookup in an already loaded map is still independent of the write rule.
            assert ask("city", "province=jiangsu", "english=Suzhou")[0].endswith("\n苏州\n")

    # First value wins on input, using a new rule name, without changing live put.
    cities = queries / "structures/cities.map"
    with edit(ops, add, add + "\nremember\nkey\nkeep\nappend\n"):
        with edit(mapping, "\ninsert\n", "\nremember\n"):
            with edit(cities, "南京\n", "南京\n\njiangsu\nSuzhou\n苏州市\n"):
                assert ask("city", "province=jiangsu", "english=Suzhou")[0].endswith("\n苏州\n")
                assert ask("cities-named", "english=Suzhou")[0].count("\n\n") == 2
                assert ask("divisors","n=360") == (divisors, baseline)

    # A missing reference differs from a missing lookup in ordinary data.
    for path, source, replacement in [
        (structure / "set.relation", "\nadd\nfirst\n", "\nunlisted\nfirst\n"),
        (ops, add, add.replace("row", "unknown-selector")),
        (ops, add, add.replace("keep", "unknown-effect")),
        (ops, add, add + add),
        (structure / "list.relation", "\nappend\nfirst\n", "\nappend\ntop\n"),
        (structure / "stack.relation", "\npush\ntop\n", "\npush\nfirst\n"),
        (ops, "\npop\nlast\nremove\nnone\n", "\npop\nfirst\nremove\nnone\n"),
        (ops, "\nput\nkey\nreplace\nappend\n", "\nput\nkey\nappend\nappend\n"),
    ]:
        with edit(path, source, replacement):
            invoke("run", "items.set", "batch=1", reject=True)
    assert ask("divisors", "n=360") == (divisors, baseline)
    print("One executable verified add, append and put on input sets, live outputs and registers. "
          "Operation rows were queryable. Added revise and remember without recompilation. Eight invalid definitions and a non-advancing register failed with no stdout.")


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 2:
        raise SystemExit("usage: python3 -B checks/rules.py BINARY")
    with TemporaryDirectory() as work:
        check(Path(sys.argv[1]).resolve(), Path(work))
