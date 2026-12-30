"""One binary, alternate WD1 readings. Test the witness path as well as truth."""
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import shutil
import subprocess

if not __debug__:
    raise SystemExit("Run without -O")


def query(name="tiny"):
    cmd = ["target/release/examples/query", root, "examples",
           "graph", "examples/regroup.mm", name]
    return json.loads(subprocess.check_output(cmd, timeout=15))


def rows(ans, key):
    return ans["values"][key]["rows"]


def check_same_execution(a, b):
    assert b["valid"]
    for key in a.keys() - {"values"}:
        assert a[key] == b[key]
    for key in ("bindings", "expansions", "instances", "placements", "formulas", "sequences"):
        assert a["values"][key] == b["values"][key]
    assert [r[:9] for r in rows(a, "checks")] == [r[:9] for r in rows(b, "checks")]


with TemporaryDirectory() as d:
    root = shutil.copytree("target/deployment", Path(d) / "deployment")
    cfg = root / "data/interval.schemeta"
    profile = cfg.read_text()
    rules = root / "intervals/policy-for-intervals.relation"
    original = rules.read_text()

    left = query()
    assert left["valid"]
    first = rows(left, "checks")[0]
    assert first[6] != first[7] and first[8] == "equal"
    assert rows(left, "equalities")[int(first[9])-1][7] == "3"
    assert [r[6] for r in rows(left, "comparisons")].count("reuse") == 2

    cfg.write_text(profile.replace("from-left", "from-right"))
    right = query()
    check_same_execution(left, right)
    root_id = int(rows(right, "checks")[0][9])
    assert rows(right, "equalities")[root_id-1][7] == "5"
    assert rows(right, "comparisons") != rows(left, "comparisons")

    cfg.write_text(profile.replace("prior-equality", "prove-again"))
    fresh = query()
    check_same_execution(left, fresh)
    assert len(rows(fresh, "equalities")) == 8
    assert not any(r[6] == "reuse" for r in rows(fresh, "comparisons"))

    cfg.write_text(profile.replace("justifications", "brief-justifications"))
    brief = query()
    check_same_execution(left, brief)
    assert rows(brief, "justifications") == [
        [r[i] for i in (8, 0, 6, 7, 20)] for r in rows(left, "justifications")]

    cfg.write_text(profile)
    # A profile may never invent equality, even if this particular pair
    # happens to be extensionally equal.
    rejected = []
    for replacement, reason in [
            ("pair\nsame", "unsound interval action"),
            ("pair\nsplit\n\npair\nsplit", "missing or ambiguous comparison action"),
            ("unexpected\nsplit", "missing or ambiguous comparison action")]:
        rules.write_text(original.replace("pair\nsplit", replacement))
        r = query()
        assert not r["valid"] and r["reason"] == reason
        rejected.append(reason)
    rules.write_text(original)
    cfg.write_text(profile.replace("from-left", "comparison"))
    r = query()
    assert not r["valid"] and r["reason"] == "unexpected interval plan schema"
    rejected.append(r["reason"])
    cfg.write_text(profile)
    assert query() == left
    print(json.dumps(dict(left=left, right=right, fresh=fresh,
                          brief=rows(brief, "justifications"), rejected=rejected), indent=2))
