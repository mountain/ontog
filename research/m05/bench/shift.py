"""An odd period moves the B across power-of-two block boundaries."""
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

if not __debug__:
    raise SystemExit("Run without -O")


def probe(db, k, shifted):
    tail = "C" if shifted else ""
    branch = "A" + "B"*k + tail + "B"*k
    prefix = """$c wff A B $. $v x $. fx $f wff x $.
a $a wff A $. dup $a wff x x $. tail $a wff x B $.
${ required $e wff x $. drop $a wff A $. $}
test $p wff A $= ( a dup tail drop ) """
    db.write_text(prefix + branch + "ZED $.")
    cmd = ["target/release/examples/query", "target/deployment", "examples", "mm", db]
    r = subprocess.run(cmd, capture_output=True, timeout=10)
    width = (2**k + shifted) * 2**k
    result = dict(k=k, shifted=shifted, width=width, proof_steps=len(branch)+2)
    if r.returncode:
        assert not r.stdout and b"sequence normalization budget exceeded" in r.stderr
        assert shifted
        return dict(result, status="budget")
    answer = json.loads(r.stdout)
    assert answer["valid"] and len(answer["nodes"]["rows"]) == result["proof_steps"]
    count = answer["unique_sequences"]
    if not shifted:
        assert count == 2*k+2
    else:
        assert count >= 2**k
    if answer["representation"] == "text":
        body = (" A"*2**k + (" B" if shifted else "")) * 2**k
        assert answer["nodes"]["rows"][-2][-1] == "wff" + body
    else:
        # Trace a known final symbol without printing the whole sequence.
        out = subprocess.check_output(
            cmd[:3] + ["trace", db, "test", str(len(branch)+1), str(width)], timeout=10)
        last = json.loads(out)["trace"]["rows"][-1]
        assert last[2] == ("tail" if shifted else "a")
        assert last[4] == ("2" if shifted else "1")
    return dict(result, status="ok", sequences=count)


with TemporaryDirectory() as directory:
    rows = [probe(Path(directory)/"shift.mm", k, shifted)
            for k in (4, 6, 8, 10, 12, 14, 20, 30) for shifted in (False, True)]
assert rows[-1]["status"] == "budget"
print(json.dumps(rows, indent=2))
