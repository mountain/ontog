"""Change only WD1 records. Use a fresh, private copy of the deployment."""
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import shutil
import subprocess

if not __debug__:
    raise SystemExit("Run without -O")


def check(name, reason="ok", error=None):
    proc = subprocess.run(["target/release/examples/query", str(root), "examples", "check", name],
                          capture_output=True, text=True, timeout=10)
    if error:
        assert proc.returncode and error in proc.stderr, proc
        return error
    assert proc.returncode == 0, proc.stderr
    r = json.loads(proc.stdout)
    assert r["valid"] == (reason == "ok") and r["reason"] == reason, r
    return r


def append(name, content):
    path = root / name
    path.write_text(path.read_text().rstrip() + "\n\n" + content + "\n")


results = {}
with TemporaryDirectory() as tmp:
    root = shutil.copytree("target/deployment", Path(tmp) / "test")
    path = root / "data/active.relation"
    old = path.read_text()
    before = check("dv-missing", "disjoint-failure")
    append("data/active.relation", "uw\nw v")
    granted = check("dv-missing")
    assert granted["output"] == check("dv-ok")["output"]
    check("dv-overlap", "disjoint-failure")
    path.write_text(old)
    assert before == check("dv-missing", "disjoint-failure")
    results["add-reverse-declaration-and-delete"] = [before, granted, before]

    # A new type and a mixed-type assertion. There is no "wff" in this example.
    for name, rows in {
        "types": "term",
        "declarations": "s\nterm",
        "patterns": "reflexive\nslots\n|- {term:s} = {term:s}",
        "images": "object\nterm x",
        "bindings": "single\ns\nobject",
        "applications": "equal\nreflexive\nsingle\nnone",
    }.items():
        append(f"data/{name}.relation", rows)
    results["new-type"] = check("equal")
    assert results["new-type"]["output"] == "|- x = x"

    # Add an application-specific *stronger* policy, leaving MM data intact.
    (root / "data/forbidden.relation").write_text("{symbol:symbol}\n\nx\n")
    append("rules/validation.schemeta", "blocked\njoin\ntokens\nforbidden")
    append("rules/checks.schemeta", "sequence\nblocked\nlocal-policy")
    results["additional-check"] = check("equal", "local-policy")
    original = check("nested")
    n = 4096
    append("data/images.relation", "\n\n".join(f"id{i}\nwff missing{i}" for i in range(n)))
    append("data/bindings.relation", "\n\n".join(f"map{i}\nP\nid{i}\n\nmap{i}\nQ\nwff-r" for i in range(n)))
    append("data/applications.relation", "\n\n".join(f"app{i}\narrow\nmap{i}\nnone" for i in range(n)))
    assert check("nested") == original
    check("app4095", "unknown-symbol")
    results["unused-cases"] = dict(count=n, unchanged=original)
    append("data/active.relation", "none\nu u")
    results["malformed-group"] = check("nested", error="invalid distinct group")
print(json.dumps(results, indent=2, sort_keys=True))
