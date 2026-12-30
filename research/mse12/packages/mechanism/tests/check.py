"""Load the five transition relations in a fresh, single-package WD1 deployment."""
import os
from pathlib import Path
from shutil import copytree
from subprocess import check_output
import sys
from tempfile import TemporaryDirectory

if len(sys.argv) != 2 or not __debug__:
    sys.exit("usage: python3 -B packages/mechanism/tests/check.py WD1_BINARY")
wd1 = Path(sys.argv[1]).resolve()
source = Path(__file__).resolve().parents[1] / "data"
with TemporaryDirectory() as folder:
    root = Path(folder)
    copytree(source, root / "graphs")
    (root / "mounts.schemeta").write_text(
        "{namespace:space}｜{directory:root}\n\nmechanism\ngraphs\n", encoding="utf-8")
    for name, expected in [("walk", 4), ("compose", 3), ("fold", 8), ("accumulate", 3), ("take-one", 2)]:
        text = (source / f"{name}.relation").read_text(encoding="utf-8")
        header, body = text.strip().split("\n\n", 1)
        assert header == "{state:from}｜{relation:action}｜{state:yes}｜{state:no}"
        rows = [block.splitlines() for block in body.split("\n\n")]
        states = {row[0] for row in rows}
        assert len(states) == len(rows) == expected and "start" in states
        terminals = {"done", "cut", "fail"}
        assert not states.intersection(terminals)
        for state, action, yes, no in rows:
            assert action and {yes, no} <= states | terminals, state
        for seed in ["0", "42"]:
            actual = check_output([wd1, "run", "mechanism", name, seed], cwd=root,
                                  env=dict(os.environ, ONTOG_ROOT=folder), encoding="utf-8")
            assert actual.strip() == body, name
print("Standalone mechanism package verified. WD1 reads all 20 edges in order.")
