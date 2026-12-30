"""Change only data in a disposable copy and test the order and seed hypotheses."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from oracle import expected, _primes
from run import relation, require, ROOT


def check(binary):
    env = dict(os.environ)
    env.pop("ONTOG_ROOT", None)

    def invoke(root, target, arg, wanted):
        p = subprocess.run([binary, "run", target, arg], cwd=root, encoding="utf-8",
                           capture_output=True, timeout=30, env=env)
        require(p.returncode == 0, p.stderr)
        require(p.stdout == wanted, (target, arg, p.stdout, wanted))
        return json.loads(p.stderr)

    for total in range(3, 33):
        for tag, name, schema in [("D1", "partition-profile", "all atleast atmost padded"),
                                  ("D2", "partition-large", "ways")]:
            rows = expected(tag, {"total": total})
            invoke(ROOT, name, f"total={total}", relation(schema.split(), rows))
    print("D1 and D2 matched the independent dynamic programs at every total from 3 through 32.")

    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        shutil.copyfile(ROOT / "mounts.schemeta", root / "mounts.schemeta")
        for folder in ("examples/queries", "examples/questions", "packages"):
            shutil.copytree(ROOT / folder, root / folder)
        folder = root / "examples/queries/data/mse-L"
        goals = folder / "lucas-factor-goals.stack"
        text = goals.read_text()
        pair = "lucas-witness\n\nlucas-eligible-index"
        require(text.count(pair) == 1, text)
        wanted = relation(["i", "n", "p"], expected("L3", {"limit": 9999}))
        before = invoke(root, "lucas-factor", "limit=9999", wanted)
        goals.write_text(text.replace(pair, "lucas-eligible-index\n\nlucas-witness"))
        after = invoke(root, "lucas-factor", "limit=9999", wanted)
        kind = "numbers/lucas-candidates.interval"
        require(before["visits"][kind] < after["visits"][kind], "unexpected candidate counts")
        for name, stats in [("index then witness", before), ("witness then index", after)]:
            print(f"L3 {name} | {stats['rows']} identical rows | {stats['visits'][kind]} "
                  f"candidates | {stats['work']} work")
        goals.write_text(text)
        shutil.copyfile(folder.parent / "fibonacci/initial-pair.relation", folder / "lucas-seed.relation")
        a, b, i = 1, 1, 1
        primes = set(_primes(9999))
        rows = []
        while a <= 9999:
            if a - 1 in primes:
                rows.append((i, a, a - 1))
            i, a, b = i + 1, b, a + b
        invoke(root, "lucas-shift", "limit=9999", relation(["i", "n", "p"], rows))
        print(f"L2 with only the seed changed to (1,1) | (index,Fibonacci,prime) {rows}")


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve())
