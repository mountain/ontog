"""Change only the deployed relations. Record the effects in the same binary."""
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import shutil
import subprocess

if not __debug__:
    raise SystemExit("Run without -O")


def query(*args):
    cmd = ["target/release/examples/query", root, "examples", *args]
    return json.loads(subprocess.check_output(cmd, timeout=10))


def graph():
    return query("graph", "examples/double.mm", "again")


with TemporaryDirectory() as d:
    root = shutil.copytree("target/deployment", Path(d) / "deployment")
    cfg = root / "data/expression.schemeta"
    profile = cfg.read_text()
    normal = graph()
    assert normal["valid"] and normal["unique_sequences"] == 5
    values = normal["values"]
    assert len(values["instances"]["rows"]) == 6
    assert len(values["sites"]["rows"]) == 7
    assert len(values["placements"]["rows"]) == 13
    assert len(values["structure"]["rows"]) == 10
    assert sum(row[-1] == "reuse" for row in values["expansions"]["rows"]) == 4
    assert query("graph", "examples/double.mm", "test")["unique_sequences"] == 5

    cfg.write_text(profile.replace("\nreusable\n", "\nrebuild\n"))
    fresh = graph()
    for k in normal.keys() - {"values"}:
        assert fresh[k] == normal[k]
    for k in ("symbols", "formulas", "sequences", "bindings"):
        assert fresh["values"][k] == values[k]
    assert len(fresh["values"]["instances"]["rows"]) == 10
    assert len(fresh["values"]["sites"]["rows"]) == 13
    assert all(row[-1] == "build" for row in fresh["values"]["expansions"]["rows"])

    # Instance ID and build/reuse path can change. Positions, spans,
    # values and current producers must be identical on all thirteen uses.
    def occurrences(tables):
        return [r[:2] + [r[3]] + r[5:] for r in tables["placements"]["rows"]]

    assert occurrences(fresh["values"]) == occurrences(values)
    cfg.write_text(profile.replace("origins-of-slots", "brief-origins")
                   .replace("result-structure", "result-lengths"))
    brief = graph()
    for k in normal.keys() - {"values"}:
        assert brief[k] == normal[k]
    assert brief["values"]["placements"]["rows"] == [
        [r[i] for i in (0, 1, 5, 10)] for r in values["placements"]["rows"]]
    assert brief["values"]["structure"]["rows"] == [
        [r[i] for i in (0, 1, 3, 8)] for r in values["structure"]["rows"]]
    cfg.write_text(profile.replace("\npieces\n", "\nordered\n"))
    malformed = graph()
    assert not malformed["valid"] and malformed["reason"] == "unexpected expression plan schema"
    cfg.write_text(profile)
    assert normal == graph()

    paths = {}
    for goal, node in (("test", "5"), ("again", "8")):
        for pos in ("1", "8"):
            path = query("trace", "examples/double.mm", goal, node, pos)["trace"]["rows"]
            assert path[-1][0] == ("1" if goal == "test" else "5")
            assert [row[4] for row in path if row[3] == "argument"] == [
                "1" if pos == "1" else "2"] * 3
            paths[f"{goal}-{pos}"] = path
    print(json.dumps(dict(normal=normal, rebuild=fresh, projected=brief,
                          incompatible=malformed, paths=paths), indent=2))
