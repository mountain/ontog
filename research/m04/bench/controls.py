"""Policy and explanation changes on a temporary deployment, one binary."""
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

if not __debug__:
    raise SystemExit("Run without -O")


def query(*args, reason="ok"):
    r = json.loads(subprocess.check_output(
        ["target/release/examples/query", root, "examples", *args], timeout=10
    ))
    assert r["valid"] == (reason == "ok") and r["reason"] == reason, r
    return r


with TemporaryDirectory() as d:
    root = shutil.copytree("target/deployment", Path(d) / "copy")
    profile = root / "data/sharing.schemeta"
    config = profile.read_text()
    effects = root / "sharing/effects.relation"
    saved = effects.read_text()
    data = {}
    data["normal"] = query("explain", "test")
    assert len(data["normal"]["history"]["rows"]) == 3

    # In this proof a read is itself saved. A second read of that alias can
    # identify its immediate producer or the original source of the expression.
    script = ("script", "test", "(", "merge", ")", "AZCZBDB")
    data["direct"] = query(*script)
    effects.write_text(saved.replace("read\npush\nsource", "read\npush\nroot"))
    data["root"] = query(*script)
    a, b = data["direct"], data["root"]
    assert a["nodes"] == b["nodes"] and a["saves"] == b["saves"]
    assert a["reads"] == b["reads"] and a["completed"] == b["completed"]
    for report, target in ((a, "2"), (b, "1")):
        edges = [row for row in report["dependencies"]["rows"] if row[1] == "reuse"]
        assert edges[-1] == ["4", "reuse", "@2", target]
    # Neither a fabricated operation nor a missing/multiple policy can
    # turn a failed step into an accepted proof.
    for name, replacement, error in [
        ("pop", "read\npop\nsource", "unsafe read effect"),
        ("ambiguous", "read\npush\nsource\n\nread\npush\nroot", "ambiguous sharing rule"),
        ("absent", "skip\npush\nsource", "sharing rule has no result"),
    ]:
        effects.write_text(saved.replace("read\npush\nsource", replacement))
        data[name] = query(*script, reason=error)
    effects.write_text(saved.replace("save\nkeep", "save\npush"))
    data["push-on-save"] = query(*script, reason="unsafe save effect")
    effects.write_text(saved)
    assert query(*script) == a

    profile.write_text(config.replace("\nhistory\n", "\nsources\n"))
    data["projected"] = query("explain", "test")
    assert data["projected"]["history"]["rows"] == [
        ["lemma", "2", "3", "2", "2"], ["test", "3", "6", "1", "1"],
        ["test", "5", "8", "1", "1"]
    ]
    for k in data["normal"].keys() - {"history"}:
        assert data["projected"][k] == data["normal"][k]
    profile.write_text(config)
    assert query("explain", "test") == data["normal"]

print(json.dumps(data, indent=2))
