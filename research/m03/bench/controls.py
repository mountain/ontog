"""Change deployment records, retaining the same binary and source label strings."""
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

if not __debug__:
    raise SystemExit("Run without -O")


def run(*args, expected="ok"):
    raw = subprocess.check_output(
        ["target/release/examples/query", root, "examples", *args], timeout=15
    )
    r = json.loads(raw)
    assert r["valid"] == (expected == "ok") and r["reason"] == expected, r
    return r


with TemporaryDirectory() as d:
    root = shutil.copytree("target/deployment", Path(d) / "snapshot")
    data = {}
    query = ("script", "test", "old", "lemma")
    data["siblings"] = run(*query, expected="inactive-hypothesis")
    source = root / "data/source.relation"
    text = source.read_text()
    end = "\n$}\n-\n-\n"
    assert text.count(end) == 2
    source.write_text(text.replace(end, "", 1) + end)
    data["ancestor"] = run(*query)
    source.write_text(text)
    assert run(*query, expected="inactive-hypothesis") == data["siblings"]

    policy = root / "visibility/policy.relation"
    original = policy.read_text()
    data["normal"] = run("explain", "test")
    assert len(data["normal"]["support"]["rows"]) == 2
    policy.write_text(original.replace("$p\ndatabase", "$p\nblock"))
    data["local-only"] = run("prove", "test", expected="hidden-assertion")
    policy.write_text(original.replace("$p\ndatabase\nverify", "$p\ndatabase\napply"))
    data["unchecked"] = run("prove", "test", expected="unsafe or ambiguous visibility rule")
    policy.write_text(original.replace("$e\nblock", "$e\ndatabase"))
    data["escaped"] = run(*query, expected="unsafe or ambiguous visibility rule")
    policy.write_text(original)
    assert run("explain", "test") == data["normal"]

    # Pick an earlier plan output for the explanation. This does not rerun
    # or alter any step of proof verification.
    cfg = root / "data/visibility.schemeta"
    cfg.write_text(cfg.read_text().replace("\nsupport\n", "\norigins\n"))
    data["origins"] = run("explain", "test")
    assert len(data["origins"]["support"]["rows"]) == 3
    for key in data["normal"].keys() - {"support"}:
        assert data["origins"][key] == data["normal"][key]

print(json.dumps(data, indent=2))
