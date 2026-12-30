"""Change only deployed records. Reuse the same Rust executable throughout."""
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

if not __debug__:
    raise SystemExit("Run without -O")


def ask(case, reason="ok", error=None, claim=None):
    op = ["check", case] if claim is None else ["verify", case, claim]
    p = subprocess.run(["target/release/examples/query", str(root), "examples", *op],
                       text=True, capture_output=True, timeout=15)
    if error:
        assert p.returncode and error in p.stderr, p
        return error
    assert p.returncode == 0, p.stderr
    row = json.loads(p.stdout)
    assert row["reason"] == reason and row["valid"] == (reason == "ok"), row
    return row


def append(path, body):
    file = root / path
    file.write_text(file.read_text().rstrip() + "\n\n" + body + "\n")


record = {}
with TemporaryDirectory() as d:
    root = shutil.copytree("target/deployment", Path(d) / "snapshot")
    steps = root / "application/steps.schemeta"
    policy = steps.read_text()
    order = "distinct\nmandatory-pairs\n\nmatch\nmismatch"
    assert policy.count(order) == 1
    first = ask("both", "disjoint-failure")
    steps.write_text(policy.replace(order, "match\nmismatch\n\ndistinct\nmandatory-pairs"))
    second = ask("both", "essential-mismatch")
    assert first["premises"] == second["obligations"] == 0
    assert first["conclusions"] == second["conclusions"] == 0
    assert ask("dv-ok")["output"] == "|- w"
    record["check-order"] = [first, second]
    steps.write_text(policy.replace(order, "match\nmismatch"))
    record["missing-stage"] = ask("mp", error="expected one binding")
    steps.write_text(policy)

    # A new assertion. Repeated essential expressions must still occupy two
    # positions. R is active but unused. P occurs only in essential hypotheses.
    (root / "data/repeated.relation").write_text(
        "{marker:kind}｜{label:label}｜{expression:body}\n\n"
        "$f\nwp\nwff P\n\n$f\nwr\nwff R\n\n$e\none\nantecedent\n\n"
        "$f\nwq\nwff Q\n\n$e\ntwo\nantecedent\n")
    append("data/assertions.relation", "repeat\nrepeated\nconsequent")
    append("data/distinctness.relation", "repeat\nP R Q")
    append("data/proofs.relation", "twice\nrepeat\nuw\nextra")
    (root / "proof/extra.stack").write_text(
        "{sequence:expression}\n\nwff u\n\n|- u\n\nwff w\n\n|- u\n")
    row = ask("twice")
    assert row["bindings"] == [["P", "wff u"], ["Q", "wff w"]]
    assert row["output"] == "|- w" and row["premises"] == 2 and row["obligations"] == 1
    record["repeated"] = row
    append("proof/extra.stack", "|- u")
    ask("twice", "type-mismatch")
    (root / "proof/extra.stack").write_text(
        "{sequence:expression}\n\nwff T\n\nwff u\n\n|- u\n\nwff w\n\n|- u\n")
    assert ask("twice")["after"] == 2
    record["prefix"] = ask("twice", "residual-stack", claim="|- w")

    # Re-label the input category and give it its reading in the policy.
    path = root / "data/repeated.relation"
    path.write_text(path.read_text().replace("$e\n", "assume\n"))
    append("application/markers.schemeta", "assume\nmatch")
    assert ask("twice")["output"] == "|- w"
    path.write_text(path.read_text().replace("wff R", "wff P"))
    record["duplicate"] = ask("mp", error="duplicate or mistyped floating variable")

with TemporaryDirectory() as d:
    root = shutil.copytree("target/deployment", Path(d) / "snapshot")
    path = root / "data/active.relation"
    old = path.read_text()
    before = ask("dv-missing", "disjoint-failure")
    append("data/active.relation", "uw\nw v")
    good = ask("dv-missing")
    assert good["output"] == "|- w" and good["premises"] == 2
    path.write_text(old)
    assert before == ask("dv-missing", "disjoint-failure")
    record["scope"] = [before, good, before]
    path = root / "structure/stack.relation"
    path.write_text(path.read_text().replace("\npop\n", "\ntake\n"))
    record["shared-fifo"] = ask("mp", error="invalid primitive tasks")
    # Replace only the proof namespace's stack reading, leaving tasks intact.
    (root / "proof/wrong.relation").write_text(path.read_text())
    path.write_text(path.read_text().replace("\ntake\n", "\npop\n"))
    (root / "proof/imports.schemeta").write_text(
        "{name:local}｜{name:source}\n\nparts\nstructure/parts.schemeta\n\n"
        "operations\nstructure/operations.relation\n\nas-map\nstructure/map.relation\n")
    (root / "proof/readings.schemeta").write_text(
        "{kind:kind}｜{relation:reading}\n\nmap\nas-map\n\nstack\nwrong\n")
    record["local-fifo"] = ask("mp", error="LIFO")
print(json.dumps(record, indent=2, sort_keys=True))
