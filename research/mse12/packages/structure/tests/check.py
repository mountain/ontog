"""Exercise four structure kinds and an additional data-defined kind."""
from pathlib import Path
from random import Random
from shutil import copyfile, copytree
from subprocess import run
import sys
from tempfile import TemporaryDirectory


def wd1(header, rows):
    return header + "\n" + "".join("\n" + "\n".join(row) + "\n" for row in rows)


def check(binary, root):
    copyfile("mounts.schemeta", root / "mounts.schemeta")
    for folder in ("packages", "examples/questions", "examples/queries"):
        copytree(folder, root / folder)
    q = root / "examples/queries/data"

    def append(name, header, *rows):
        path = q / (name + ".schemeta")
        if not path.exists():
            path.write_text(header + "\n", encoding="utf-8")
        with path.open("a", encoding="utf-8") as stream:
            stream.write(wd1("", rows)[1:])

    def cli(*args, reject=False):
        p = run([binary, *map(str, args)], cwd=root, capture_output=True,
                encoding="utf-8", timeout=15)
        if reject:
            assert p.returncode == 1 and "duplicate map key" in p.stderr and not p.stdout, (args, p)
        else:
            assert p.returncode == 0, (args, p.stderr)
        return p.stdout, p.stderr

    append("keys", "{relation:name}｜{role:key}",
           ("trial-map.map", "region"), ("trial-map.map", "city"))
    outputs = "{relation:name}｜{template:inputs}｜{template:columns}"
    item = "{integer:item}"
    # Deduplicate complete rows before projection. Two distinct rows still project to 7.
    rows = [("1", "7", "a"), ("1", "2", "b"), ("1", "7", "a"),
            ("1", "7", "b"), ("1", "10", "b")]
    orders = {"list": rows, "set": list(dict.fromkeys(rows)), "stack": rows[::-1]}
    for kind in orders:
        name = "trial-" + kind
        (q / f"{name}.{kind}").write_text(
            wd1("{integer:batch}｜{integer:item}｜{text:mark}", rows), encoding="utf-8")
        append("outputs", outputs, (name, "{integer:batch}", item))

    # Each column alone is non-unique. A value may be shared by several keys.
    mapping = q / "trial-map.map"
    header = "{text:region}｜{text:city}｜{text:zone}"
    pairs = [("JS", "Suzhou", "east"), ("AH", "Suzhou", "north"), ("JS", "Wuxi", "east")]
    mapping.write_text(wd1(header, pairs), encoding="utf-8")
    for name, inputs, columns in [
        ("trial-lookup", "{text:region}｜{text:city}", "{text:zone}"),
        ("trial-partial", "{text:city}", "{text:region}｜{text:zone}"),
        ("trial-inverse", "{text:zone}", "{text:region}｜{text:city}"),
    ]:
        (q / f"{name}.collect").write_text("{relation:part}\n\ntrial-map.map\n", encoding="utf-8")
        append("outputs", outputs, (name, inputs, columns))

    for kind, ordered in orders.items():
        name = "trial-" + kind
        values = [(v,) for _, v, _ in ordered]
        direct = cli("run", name, "batch=1")
        assert direct[0] == wd1(item, values), (kind, direct)
        assert cli("run", name, "batch=2")[0] == wd1(item, [])
        seeds = range(12)
        assert {Random(seed).randrange(len(values)) for seed in seeds} == set(range(len(values)))
        for seed in seeds:
            sample = cli("sample", name, seed, "batch=1")[0]
            assert sample == wd1(item, [Random(seed).choice(values)]), (kind, seed, sample)
        if kind in ("stack", "set"):
            a, b = root / (name + "-a"), root / (name + "-b")
            cli("pause", a, 1, name, "batch=1")
            assert (a / "results.list").read_text(encoding="utf-8") == wd1(item, values[:1])
            cli("advance", a, b, 1)
            assert (b / "results.list").read_text(encoding="utf-8") == wd1(item, values[:2])
            assert cli("resume", a) == cli("resume", b) == direct

    # A different file kind can use the same imported reading without a new opcode.
    finite = root / "packages/logic/finite/data"
    for table, reading in [("parts", "facts"), ("readings", "from-top")]:
        with (finite / f"{table}.schemeta").open("a", encoding="utf-8") as stream:
            stream.write(f"\npile\n{reading}\n")
    (q / "trial-stack.stack").rename(q / "trial-stack.pile")
    assert cli("run", "trial-stack", "batch=1")[0] == wd1(item, [(v,) for _, v, _ in rows[::-1]])

    for region, expected in [("JS", [("east",)]), ("AH", [("north",)]), ("X", [])]:
        assert cli("run", "trial-lookup", "region=" + region, "city=Suzhou")[0] == wd1(
            "{text:zone}", expected)
    assert cli("run", "trial-partial", "city=Suzhou")[0] == wd1(
        "{text:region}｜{text:zone}", [("JS", "east"), ("AH", "north")])
    assert cli("run", "trial-inverse", "zone=east")[0] == wd1(
        "{text:region}｜{text:city}", [("JS", "Suzhou"), ("JS", "Wuxi")])
    for duplicate in [pairs[0], ("JS", "Suzhou", "other")]:
        mapping.write_text(wd1(header, pairs + [duplicate]), encoding="utf-8")
        # The conflicting map must block loading even for an unrelated query.
        cli("run", "trial-list", "batch=1", reject=True)
    print("Four structure kinds and a data-defined pile verified. 36 seeded draws, four restarts, "
          "composite keys, partial and inverse lookup, two duplicate-key rejections.")


if __name__ == "__main__":
    if len(sys.argv) != 2 or not __debug__:
        raise SystemExit("usage: python3 -B packages/structure/tests/check.py BINARY")
    with TemporaryDirectory() as tmp:
        check(Path(sys.argv[1]).resolve(), Path(tmp))
