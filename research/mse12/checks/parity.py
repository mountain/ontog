"""Compare two deployments, WD1 bytes and semantic counters. Run with OLD_ROOT NEW_ROOT.

Each CLI sample is a fresh seeded draw. tests/sampling.rs separately exercises
a continuous stream and checks the complete generator state after every draw.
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


def duplicate_fixture(source, root):
    # Exercise the real occurrence reader with repeated output positions.
    root.mkdir()
    copyfile(source / "mounts.schemeta", root / "mounts.schemeta")
    for d in ("packages", "examples/questions", "examples/queries"):
        copytree(source / d, root / d)
    q = root / "examples/queries/data"
    (q / "observed.relation").write_text(
        "{integer:n}｜{integer:d}\n\n6\n3\n\n6\n10\n\n5\n7\n\n6\n10\n\n6\n2\n", encoding="utf8")
    (q / "selected.collect").write_text("{relation:part}\n\nobserved\n")
    with (q / "outputs.schemeta").open("a") as out:
        out.write("\nselected\n{positive:n}\n{integer:d}\n")
    return root


def main(old, new):
    roots = (Path(old).resolve(), Path(new).resolve())
    bins = tuple(d / "target/release/ontog-finite" for d in roots)
    cases = errors = draws = 0

    def compare(*args, expected, dirs=roots):
        nonlocal cases, errors, draws
        cases += 1
        results = []
        for binary, cwd in zip(bins, dirs):
            proc = run([binary, *args], cwd=cwd, capture_output=True, timeout=20)
            if expected is None:
                assert proc.returncode == 1 and proc.stdout == b"" and proc.stderr, (args, proc)
                continue
            assert proc.returncode == 0, (binary, args, proc.stderr)
            counters = json.loads(proc.stderr)
            trace = counters
            results.append((proc.stdout, trace))
        if expected is None:
            errors += 1
            return
        assert results[0] == results[1], (args, results)
        data, trace = results[0]
        assert data == expected, (args, data, expected)
        assert trace["rows"] == data.count(b"\n\n"), (args, trace)
        draws += int(args[0] == "sample")
        return data

    d360 = [d for d in range(1, 361) if 360 % d == 0]
    d = unary("integer:d", d360)
    for lang, text in [("zh", "360的所有约数"), ("en", "All divisors of 360")]:
        compare("ask", lang, text, expected=d)
    compare("run", "divisors", "n=360", expected=d)
    compare("run", "divisor-count", "n=360", expected=unary("integer:total", [24]))
    compare("run", "has-divisor", "n=360", expected=unary("bool:found", ["true"]))
    compare("run", "has-divisor", "n=1000000", expected=unary("bool:found", ["true"]))
    for n in [1, 2, 49, 97]:
        compare("run", "divisors", f"n={n}",
                expected=unary("integer:d", [i for i in range(1, n + 1) if n % i == 0]))
    maximum = unary("integer:n", [97])
    for lang, text in [("zh", "求100以内最大的质数"), ("en", "Find the largest prime at most 100")]:
        answer = compare("ask", lang, text, expected=maximum)
    for query in ["largest-prime", "nearest-prime", "nearest-by-count", "largest-by-absence"]:
        for limit, result in [(1, []), (2, [2]), (100, [97])]:
            compare("run", query, f"limit={limit}", expected=unary("integer:n", result))
    compare("run", "nearest-prime", "limit=-2", expected=unary("integer:n", []))
    compare("run", "prime-count", "limit=0", expected=unary("integer:amount", [0]))
    for name, result in [("has-statement", "true"), ("has-prime", "false")]:
        compare("run", name, "limit=1", expected=unary("bool:present", [result]))
    compare("run", "count-after-maximum", "limit=100", expected=unary("integer:total", [2]))
    compare("run", "divisors-of-largest", "limit=100", expected=unary("integer:d", [1, 97]))
    for n in ("0", "-1", "010", "1000001"):
        compare("run", "divisors", f"n={n}", expected=None)
    compare("sample", "largest-prime", "42", "limit=1", expected=None)
    compare("sample", "divisors", "42", "n=1", expected=unary("integer:d", [1]))

    with TemporaryDirectory() as directory:
        base = Path(directory)
        saved = base / "answer.relation"
        saved.write_bytes(answer)
        rows = compare("apply", "divisors", saved, expected=unary("integer:d", [1, 97]))
        saved.write_bytes(rows)
        compare("reduce", "divisor-count", saved, expected=unary("integer:total", [2]))
        saved.write_bytes(unary("integer:n", [6, 6]))
        compare("apply", "divisors", saved, expected=unary("integer:d", [1, 2, 3, 6] * 2))

        dirs = tuple(duplicate_fixture(root, base / str(i)) for i, root in enumerate(roots))
        bag = [3, 10, 10, 2]
        saved.write_bytes(compare("run", "selected", "n=6", dirs=dirs, expected=unary("integer:d", bag)))
        compare("reduce", "divisor-count", saved, expected=unary("integer:total", [4]))
        compare("reduce", "largest-divisor", saved, expected=unary("integer:value", [10]))
        seeds = [0, 1, 5, 42, 2**32 + 1, 2**64 - 1]
        assert {Random(s).randrange(4) for s in seeds} == set(range(4))
        for seed in seeds:
            for name, arg, values, homes in [("divisors", "n=360", d360, roots),
                                             ("selected", "n=6", bag, dirs)]:
                compare("sample", name, str(seed), arg, dirs=homes,
                        expected=unary("integer:d", [Random(seed).choice(values)]))
    print(f"{cases} CLI pairs matched, including {cases-errors} WD1 byte and counter comparisons, "
          f"{draws} seeded draws and {errors} rejections without output.")


if __name__ == "__main__":
    if len(sys.argv) != 3 or not __debug__:
        raise SystemExit("usage: python3 -B checks/parity.py OLD_ROOT NEW_ROOT")
    main(*sys.argv[1:])
