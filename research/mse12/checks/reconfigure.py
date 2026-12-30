"""Change data only in an isolated deployment. Always use the same binary."""
from pathlib import Path
from shutil import copytree, copyfile
from subprocess import run
from tempfile import TemporaryDirectory
import json
import sys

binary = Path(sys.argv[1]).resolve()
with TemporaryDirectory() as tmp:
    root = Path(tmp)
    # The source lock pins the reference deployment, not these disposable variants.
    copyfile("mounts.schemeta", root / "mounts.schemeta")
    for d in ["packages", "examples/questions", "examples/queries"]:
        copytree(d, root / d)
    queries = root / "examples/queries/data"
    finite = root / "packages/logic/finite/data"
    mechanism = root / "packages/mechanism/data"

    def call(*args, error=None):
        r = run([binary, "run", *args], cwd=root, capture_output=True, text=True)
        if error is not None:
            assert r.returncode != 0 and not r.stdout and error in r.stderr, r
            return
        assert r.returncode == 0, r.stderr
        return r.stdout, json.loads(r.stderr)

    def append(file, block):
        with file.open("a") as stream:
            stream.write("\n" + block + "\n")

    def check_bad_change(file, before, after, error):
        text = file.read_text()
        assert before in text
        file.write_text(text.replace(before, after, 1))
        call("largest-prime", "limit=100", error=error)
        file.write_text(text)

    answer, stats = call("largest-prime", "limit=100")
    assert answer == "{integer:n}\n\n97\n"
    # A saved result becomes an ordinary fact. A later stage can join against it.
    (queries / "saved.relation").write_text(answer)
    (queries / "from-saved.collect").write_text("{relation:part}\n\nnumbers\n\nsaved\n\ndivisors\n")
    append(queries / "outputs.schemeta", "from-saved\n{integer:limit}\n{integer:d}")
    assert call("from-saved", "limit=96")[0] == "{integer:d}\n"
    assert call("from-saved", "limit=100")[0] == "{integer:d}\n\n1\n\n97\n"

    # Ask for a transition as ordinary data, using the exact same object
    # as the execution plan. The imported alias has no native opcode.
    append(queries / "imports.schemeta", "decision\nmechanism/fold.relation")
    append(queries / "outputs.schemeta", "decision\n{state:from}\n{relation:action}｜{state:yes}｜{state:no}")
    route = "{relation:action}｜{state:yes}｜{state:no}\n\nfirst\nenough\nfail\n"
    assert call("decision", "from=initialize")[0] == route

    # A genuinely new kind, without a Rust opcode. Reverse the C7 comparison.
    append(finite / "parts.schemeta", "least\nfacts")
    append(finite / "readings.schemeta", "least\nfold")
    append(finite / "folds.schemeta", "least\nabsent\nidentity\nlesser\nfalse")
    (finite / "lesser.law").write_text("""{template:zh}｜{template:math}

{n:item} 的取值范围为 {n:item} 至 {n:state}。
{n:item} ≤ {n:item} ≤ {n:state}

{n:item} 与 1 的积为 {n:next}。
{n:item} × 1 = {n:next}
""")
    copyfile(queries / "largest-prime.maximum", queries / "least-prime.least")
    append(queries / "outputs.schemeta", "least-prime\n{integer:limit}\n{integer:n}")
    assert call("least-prime", "limit=100")[0] == "{integer:n}\n\n2\n"
    assert call("least-prime", "limit=1")[0] == "{integer:n}\n"

    # A sparse, unsorted finite relation with duplicate occurrences.
    (queries / "observed.relation").write_text("{integer:limit}｜{integer:n}\n\n9\n7\n\n9\n2\n\n9\n8\n\n9\n8\n\n6\n5\n")
    for source, target, value in [
        ("least-prime.least", "low.least", "2"),
        ("largest-prime.maximum", "high.maximum", "8"),
        ("prime-count.count", "length.count", "4"),
    ]:
        desc = (queries / source).read_text().replace("\nprimes\n", "\nobserved\n")
        (queries / target).write_text(desc)
        header = desc.strip().splitlines()[-1]
        name = target.split(".")[0]
        append(queries / "outputs.schemeta", name + "\n{integer:limit}\n" + header)
        assert call(name, "limit=9")[0] == f"{header}\n\n{value}\n"

    # Change *only* the reader's stopping rule. First prime in ascending order is 2.
    folds = finite / "folds.schemeta"
    original = folds.read_text()
    folds.write_text(original.replace("larger\nfalse", "larger\ntrue"))
    answer, log = call("largest-prime", "limit=100")
    assert answer == "{integer:n}\n\n2\n" and log["visits"]["numbers/numbers.interval"] == 2
    folds.write_text(original)

    # Only the edges in fold.relation change. No changes to the
    # descriptor, actions, questions, opcodes or Rust executable.
    fold_graph = mechanism / "fold.relation"
    standard = fold_graph.read_text()
    fold_graph.write_text(Path("examples/variations/running.relation").read_text())
    assert call("decision", "from=initialize")[0] == route.replace("enough", "publish")
    data, trace = call("divisor-count", "n=360")
    assert data == "{integer:total}\n" + "".join(f"\n{n}\n" for n in range(1, 25))
    assert trace["laws"]["math/positive/divides.law"] == 360
    assert call("high", "limit=9")[0] == "{integer:n}\n\n7\n\n7\n\n8\n\n8\n"
    assert call("high", "limit=1")[0] == "{integer:n}\n"
    fold_graph.write_text(standard)

    # A change confined to the interval graph drops its first member.
    path = mechanism / "walk.relation"
    original = path.read_text()
    path.write_text(original.replace("bounds\npublish", "bounds\nboundary"))
    assert call("divisors", "n=6")[0] == "{integer:d}\n\n2\n\n3\n\n6\n"
    assert call("divisors", "n=1")[0] == "{integer:d}\n"
    path.write_text(original)

    # Change one edge of the composition graph. Emit each trial before
    # descending to the second part. No divisibility laws should run.
    path = mechanism / "compose.relation"
    original = path.read_text()
    path.write_text(original.replace("read\nstart", "read\npublish"))
    data, trace = call("divisors", "n=6")
    assert data == "{integer:d}\n\n1\n\n2\n\n3\n\n4\n\n5\n\n6\n"
    assert "math/positive/divides.law" not in trace["laws"]
    path.write_text(original)

    check_bad_change(fold_graph, "\nobserve\nfinish\n", "\nmissing\nfinish\n", "unknown state")
    check_bad_change(fold_graph, "\ninitialize\nfirst\n", "\nobserve\nfirst\n", "expected one")
    check_bad_change(fold_graph, "\nbound\nupdate\n", "\nnonexistent\nupdate\n", "unknown role")
    check_bad_change(fold_graph, "\nobserve\nfinish\n", "\nobserve\ncut\n", "transition failed")
    # A syntactically valid loop that consumes no rows must still terminate
    # as a budget error. It must not emit an empty answer or false.
    check_bad_change(fold_graph, "\nread\nobserve\nfinish\n", "\nbound\nobserve\nstart\n", "budget exhausted")
    print("Only state edges changed. Prefix counts 1..24, running maxima 7/7/8/8, left-open interval and a bypassed join all verified.")

    # Reject bad deployments / incomplete evidence with no partial relation on stdout.
    check_bad_change(queries / "primes.collect", "\nprime\n", "\nlargest-prime\n", "cycle")
    check_bad_change(queries / "divisors.collect", "\ntrials\n\n", "\n", "underdetermined")
    append(queries / "imports.schemeta", "choose\nlogic/finite/occurrence.vocabulary")
    check_bad_change(queries / "divisors.collect", "\ntrials\n", "\nchoose\n", "deterministic")
    check_bad_change(queries / "numbers.interval", "\n1\n", "\n01\n", "canonical")
    check_bad_change(queries / "numbers.interval", "\nsuccessor\n", "\nbackward\n", "incomplete interval")
    check_bad_change(finite / "parts.schemeta", "\ncollect\nfacts\n", "\ncollect\nalternatives\n", "WD1 facts")
    check_bad_change(finite / "readings.schemeta", "\ncompose\n", "\nmissing\n", "unknown reading")
    previous = "divisors"
    for i in range(50):
        name = f"deep-{i:02}"
        (queries / f"{name}.collect").write_text("{relation:part}\n\n" + previous + "\n")
        append(queries / "outputs.schemeta", name + "\n{positive:n}\n{integer:d}")
        previous = name
    call("deep-49", "n=7", error="excessive")
    print("One binary verified saved facts, a new least reading, sparse inputs, changed stopping and 13 rejection cases.")
