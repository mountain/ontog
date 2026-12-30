"""Check a nested cut at the *second* occurrence of 12, across processes."""
import json
from pathlib import Path
from shutil import copyfile, copytree
from subprocess import run
import sys
from tempfile import TemporaryDirectory


def rows(directory, name):
    blocks = (directory / name).read_text().strip().split("\n\n")
    return [block.splitlines() for block in blocks[1:]]


def main(binary, root):
    # A disposable deployment adds only three definitions to the example.
    copyfile("mounts.schemeta", root / "mounts.schemeta")
    for d in ("packages", "examples/questions", "examples/queries"):
        copytree(d, root / d)
    q = root / "examples/queries/data"
    (q / "bag.relation").write_text(
        "{integer:batch}｜{integer:n}\n\n1\n12\n\n1\n7\n\n1\n12\n\n1\n9\n")
    (q / "survivors.collect").write_text("{relation:part}\n\nbag\n\ncomposite\n")
    (q / "tally.count").write_text(
        "{relation:source}｜{template:item}｜{template:result}\n\nsurvivors\n{integer:n}\n{integer:amount}\n")
    with (q / "outputs.schemeta").open("a") as f:
        f.write("\nsurvivors\n{integer:batch}\n{integer:n}\n\ntally\n{integer:batch}\n{integer:amount}\n")

    def invoke(op, *args):
        p = run([binary, op, *map(str, args)], cwd=root, capture_output=True, timeout=30)
        assert p.returncode == 0, (op, args, p.stderr)
        if op in ("run", "resume"):
            return p.stdout, json.loads(p.stderr)
        assert not p.stdout, (op, p.stdout)

    inner = "numbers/has-factor.exists"
    bag = "numbers/bag.relation"
    probe = "math/positive/nontrivial.law"
    assert invoke("run", "survivors", "batch=1")[0] == b"{integer:n}\n\n12\n\n12\n\n9\n"
    answer = invoke("run", "tally", "batch=1")
    data, counters = answer
    assert data == b"{integer:amount}\n\n3\n"
    assert counters["laws"][probe] == 2 + 7 + 2 + 3
    assert counters["visits"][bag] == 4 and counters["stops"] == {inner: 3}

    # Locate the exact cut dynamically rather than hardcoding an instruction count.
    def pause(n):
        dest = root / f"step-{n}"
        if not dest.exists():
            invoke("pause", dest, n, "tally", "batch=1")
        return dest

    def counter(d, kind, key):
        counts = {(k, name): int(v) for k, name, v in rows(d, "counts.relation")}
        return counts.get((kind, key), 0)

    lo, hi = 0, 1
    while counter(pause(hi), "stops", inner) < 2:
        lo, hi = hi, hi * 2
        assert hi <= 100000, "second cut missing"
    while hi - lo > 1:
        mid = (hi + lo) // 2
        if counter(pause(mid), "stops", inner) >= 2:
            hi = mid
        else:
            lo = mid
    before, after = pause(lo), root / "after"
    invoke("advance", before, after, 1)
    direct = pause(hi)
    assert {p.name: p.read_bytes() for p in direct.iterdir()} == {
        p.name: p.read_bytes() for p in after.iterdir()}
    for checkpoint, stops in [(before, 1), (after, 2)]:
        assert counter(checkpoint, "stops", inner) == stops
        assert counter(checkpoint, "laws", probe) == 2 + 7 + 2
        assert counter(checkpoint, "visits", bag) == 3
        assert ["0", "current", "1"] in rows(checkpoint, "registers.map")
        assert ["n", "12"] in [r[1:] for r in rows(checkpoint, "bindings.map")]
        assert invoke("resume", checkpoint) == answer
    old = rows(before, "tasks.stack")
    new = rows(after, "tasks.stack")
    assert old[-1][2:4] == [inner, "cut"]
    assert new[-1][2:4] == [inner, "finish"]
    assert len(new) < len(old)
    assert next(r for r in old if r[2] == bag) == next(r for r in new if r[2] == bag)
    print(f"Nested cut verified at steps {lo}/{hi}. Both resumes kept the outer count 1, "
          "then reached 3 with 14 probes and 3 local cuts. Duplicate 12 retained.")


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) > 2:
        raise SystemExit("usage: python3 -B checks/nested.py [BINARY]")
    cli = Path(sys.argv[1] if len(sys.argv) == 2 else "target/release/ontog-finite").resolve()
    with TemporaryDirectory() as folder:
        main(cli, Path(folder).resolve())
