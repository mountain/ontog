"""Compare M0.1 with real, uncompressed Metamath proofs (Python 3.10+).

From research/m01, after building the release examples and staging data,
    python3 -B bench/oracle.py > reports/oracle.json
    python3 -B bench/oracle.py --check
Each report entry's database is the shared prelude followed by its proof.
"""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from typing import NamedTuple

ROOT = Path(__file__).resolve().parents[1]
QUERY = ROOT / "target/release/examples/query"
DEPLOYMENT = ROOT / "target/deployment"
VERIFIER = ROOT / "vendor/mmverify/mmverify.py"
DIGEST = "a1586636b9f3b8378932e129a1a8299dab8ad39098eca22480583947d1f644b8"
REPORT = ROOT / "reports/oracle.json"

# Build the actual typed arguments on the stack. Only the general schema
# asserts a |- statement. Its mandatory $d conditions go out of scope
# before any active $d statements for the theorem are introduced.
PRELUDE = """$c wff setvar |- ( -> ) T $.
$v P Q R X Y Z u v w x $.
wp $f wff P $.
wq $f wff Q $.
wr $f wff R $.
wx $f wff X $.
wy $f wff Y $.
wz $f wff Z $.
wu $f wff u $.
wv $f wff v $.
ww $f wff w $.
sx $f setvar x $.
wi $a wff ( P -> Q ) $.
tt $a wff T $.
empty $a wff $.
"""
NESTED = "rule $a |- ( ( P -> Q ) -> P ) $."
PAIR = "rule $a |- ( P -> Q ) $."
DV = "${ $d X Y $. rule $a |- ( X -> Y ) $. $}"
GROUP = "${ $d X Y Z $. rule $a |- ( ( X -> Y ) -> Z ) $. $}"


class Probe(NamedTuple):
    case: str
    schema: str
    arguments: str
    claim: str
    expected: str = "valid"
    active: str = ""

    def proof(self):
        theorem = f"test $p {self.claim} $= {self.arguments} rule $."
        return "\n".join(filter(None, [self.schema, self.active, theorem])) + "\n"


# Handwritten claims and RPN arguments, independent of the OntoG data and
# the Rust evaluator. The second claim in each pair would result from
# rewriting the inserted Q in P's replacement during a later pass.
PROBES = [
    Probe("nested", NESTED, "wq wr wi wr wp wi",
          "|- ( ( ( Q -> R ) -> ( R -> P ) ) -> ( Q -> R ) )"),
    Probe("nested", NESTED, "wq wr wi wr wp wi",
          "|- ( ( ( ( R -> P ) -> R ) -> ( R -> P ) ) -> ( ( R -> P ) -> R ) )", "claim"),
    Probe("self", PAIR, "wq wp wi wr", "|- ( ( Q -> P ) -> R )"),
    Probe("self", PAIR, "wq wp wi wr", "|- ( ( R -> P ) -> R )", "claim"),
    Probe("swap", PAIR, "wq wp", "|- ( Q -> P )"),
    Probe("swap", PAIR, "wq wp", "|- ( P -> P )", "claim"),
    Probe("empty", PAIR, "empty wr", "|- ( -> R )"),
    Probe("bad-type", PAIR, "sx wr", "|- ( x -> R )", "type"),
    Probe("dv-ok", DV, "wu wv wi ww", "|- ( ( u -> v ) -> w )",
          "valid", "$d u w $. $d v w $."),
    Probe("dv-missing", DV, "wu wv wi ww", "|- ( ( u -> v ) -> w )",
          "dv", "$d u w $."),
    Probe("dv-overlap", DV, "wu wv wi wv", "|- ( ( u -> v ) -> v )",
          "dv", "$d u v w $."),
    Probe("dv-constant", DV, "tt tt", "|- ( T -> T )"),
    Probe("dv-group", GROUP, "wu wv ww", "|- ( ( u -> v ) -> w )",
          "valid", "$d u v w $."),
    Probe("dv-group-missing", GROUP, "wu wv ww", "|- ( ( u -> v ) -> w )",
          "dv", "$d u v $. $d u w $."),
]

OFFLINE = """
import runpy, sys
def offline(event, args):
    if event.startswith('socket.'):
        raise RuntimeError('no network access')
sys.addaudithook(offline)
runpy.run_path('mmverify.py', run_name='__main__')
"""


def reference(tmp, proof):
    proc = subprocess.run(
        [sys.executable, "-I", "-B", "-S", "-c", OFFLINE, "-v", "3"],
        input=PRELUDE + proof, text=True, capture_output=True,
        cwd=tmp, env={"LC_ALL": "C"}, timeout=10,
    )
    # An unrelated failure (e.g. a malformed database) must fail the run.
    log = proc.stderr.splitlines()
    if log.count("Verify: test") == 1:
        if proc.returncode == 0 and log.count("Correct proof!") == 1:
            return "valid"
        if proc.returncode == 1 and log[-1].startswith("MMError:"):
            if "does not match proved" in log[-1]:
                return "claim"
            if "does not match floating hypothesis" in log[-1]:
                return "type"
            if "Disjoint variable violation" in log[-1]:
                return "dv"
    raise RuntimeError(proof + proc.stderr)


def compare():
    source = VERIFIER.read_bytes()
    if hashlib.sha256(source).hexdigest() != DIGEST:
        raise ValueError("mmverify.py differs from the reviewed version")
    rows = []
    with TemporaryDirectory() as tmp:
        (Path(tmp) / "mmverify.py").write_bytes(source)
        for p in PROBES:
            verdict = reference(tmp, p.proof())
            answer = json.loads(subprocess.check_output(
                [QUERY, DEPLOYMENT, "examples", "verify", p.case, p.claim],
                cwd=tmp, env={"LC_ALL": "C"}, timeout=10,
            ))
            valid = answer["valid"]
            reason = {"valid": "ok", "claim": "claim-mismatch", "type": "type-mismatch",
                      "dv": "disjoint-failure"}[p.expected]
            if (verdict != p.expected or valid is not (verdict == "valid")
                    or answer["reason"] != reason):
                raise ValueError(f"{p}: mmverify.py returned {verdict}, M0.1 returned {answer}")
            rows.append(dict(case=p.case, claim=p.claim, proof=p.proof(),
                             mmverify=verdict, m01_valid=valid, reason=answer['reason'],
                             witness=answer['witness']))
    return dict(mmverify_sha256=DIGEST, prelude=PRELUDE, comparisons=len(rows),
                accepted=sum(r["m01_valid"] for r in rows), probes=rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="also compare with reports/oracle.json")
    args = parser.parse_args()
    report = json.dumps(compare(), indent=2) + "\n"
    if args.check:
        if REPORT.read_text() != report:
            sys.exit("M0.1 comparison differs from reports/oracle.json")
        print(f"{len(PROBES)} M0.1 comparisons agree with mmverify.py and the saved report")
    else:
        sys.stdout.write(report)
