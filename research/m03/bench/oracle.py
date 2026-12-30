"""Replay complete, uncompressed M0.3 databases with two independent verifiers.

From research/m03, after building and staging the release query example,
    python3 -B bench/oracle.py --proof-scaffold /path/to/mmverify.py > reports/oracle.json
    python3 -B bench/oracle.py --check --proof-scaffold /path/to/mmverify.py
    python3 -B bench/oracle.py --check
The last command replays Rust and the bundled verifier against saved results.
Each report row includes the entire database sent to all three implementations.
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
VERIFIER = ROOT.parent / "m01/vendor/mmverify/mmverify.py"
DIGEST = "a1586636b9f3b8378932e129a1a8299dab8ad39098eca22480583947d1f644b8"
PROOF_SCAFFOLD = dict(
    repository="epistemic-frontier/proof-scaffold",
    version="0.3.1",
    commit="ae2bae2f984caf35765040ba9801d632e18b5109",
    path="src/skfd/verifier/mmverify.py",
    sha256="65c0e68edf5d5c46043599c0794be44a48f7143dff9da82f05e4cabe6ede93e5",
)
REPORT = ROOT / "reports/oracle.json"


class Probe(NamedTuple):
    case: str
    source: str
    expected: str = "ok"
    # Proofs entered in order, including the one that failed, if any.
    entered: str = "test"
    legacy_reason: str | None = None
    rust_reason: str | None = None
    rust_entered: str | None = None


FACT = "$c |- T F $.\nfact $a |- T $.\n"
SIBLING = FACT + "${ old $e |- T $. $}\n${ fresh $e |- T $.\n"
LEMMA = FACT + "${ premise $e |- T $. lemma $p |- T $= premise $. $}\n"
# The variable x occurs only in the essential hypothesis. The assertion must
# retain both hypotheses after all three declarations have gone out of scope.
TRANSFER = FACT + """$c wff $.
${ $v x $. wx $f wff x $. hx $e |- x $. transfer $a |- F $. $}
wt $a wff T $. other $a |- F $.
"""
FLOAT = "$c wff $.\n$v x $.\n${ old $f wff x $. $}\n"
REOPEN = "$c wff $.\n${ $v x $. old $f wff x $. $}\n${ $v x $. fresh $f wff x $.\n"
PAIR = """$c wff |- $.
$v x y $. wx $f wff x $. wy $f wff y $.
"""
APART = PAIR + """${ $d x y $. pair $a |- x y $. lemma $p |- x y $= wx wy pair $. $}
"""
MIXED = FACT + """$c wff $.
${ premise $e |- T $. ${ $v x $. wx $f wff x $. rule $a |- x $. $} $}
wt $a wff T $.
"""

LITERAL = "$c {slot:v0} wff A $. $v x $. fx $f wff x $. ax $a {slot:v0} x $. a $a wff A $.\n"
PROBES = [
    Probe("literal-type", LITERAL + "test $p {slot:v0} A $= a ax $.\n"),
    Probe("false-type", LITERAL + "test $p A A $= a ax $.\n", "claim-mismatch"),
    # Equal expressions from distinct sources. A new scope at the same depth
    # cannot revive the previous block's label, even with an identical fact.
    Probe("outer-e", FACT + "${ h $e |- T $. ${ test $p |- T $= h $. $} $}\n"),
    Probe("fresh-e", SIBLING + "test $p |- T $= fresh $. $}\n"),
    Probe("expired-e", SIBLING + "test $p |- T $= old $. $}\n", "inactive-hypothesis"),
    Probe("axiom", SIBLING + "test $p |- T $= fact $. $}\n"),
    Probe("unknown", FACT + "$( absent $a |- T $. $)\ntest $p |- T $= absent $.\n",
          "unknown-label"),
    Probe("forward", FACT + "test $p |- T $= later $.\nlater $p |- T $= fact $.\n",
          "unknown-label", rust_reason="forward-reference"),
    Probe("self", FACT + "test $p |- T $= test $.\n",
          "unknown-label", rust_reason="self-reference"),
    Probe("duplicate", FACT + "${ h $e |- T $. $}\nh $a |- T $.\n",
          "duplicate-label", ""),
    # A theorem can be reused only after checking its own proof. A later
    # reference does not rescue a bad proof or discharge its captured frame.
    Probe("exported-p", LEMMA + "test $p |- T $= fact lemma $.\n", entered="lemma test"),
    Probe("missing-premise", LEMMA + "test $p |- T $= lemma $.\n",
          "stack-underflow", "lemma test"),
    Probe("failed-p", FACT + "lemma $p |- F $= fact $.\ntest $p |- F $= lemma $.\n",
          "claim-mismatch", "lemma"),
    Probe("exported-a", TRANSFER + "test $p |- F $= wt fact transfer $.\n"),
    Probe("wrong-premise", TRANSFER + "test $p |- F $= wt other transfer $.\n",
          "essential-mismatch"),
    Probe("extra-origin", FACT + "test $p |- T $= fact fact $.\n", "stack-size"),
    # Variable activity and floating hypothesis activity have separate lifetimes.
    Probe("outer-f", "$c wff $. $v x $. wx $f wff x $. ${ test $p wff x $= wx $. $}\n"),
    Probe("fresh-f", REOPEN + "test $p wff x $= fresh $. $}\n"),
    Probe("expired-f", REOPEN + "test $p wff x $= old $. $}\n", "inactive-hypothesis"),
    Probe("inactive-variable", "$c wff $. ${ $v x $. $} wx $f wff x $.\n",
          "inactive-variable", ""),
    Probe("untyped", FLOAT + "bad $a wff x $.\n", "untyped-variable", ""),
    Probe("double-type", "$c wff $. $v x $. wx $f wff x $. ${ again $f wff x $. $}\n",
          "duplicate-floating", ""),
    # The callee retains mandatory $d obligations. The caller must supply
    # active $d pairs. Reintroducing a pair in an inner scope is harmless.
    Probe("retained-d", APART + "$d x y $. test $p |- y x $= wy wx lemma $.\n",
          entered="lemma test"),
    Probe("expired-d", APART + "test $p |- y x $= wy wx lemma $.\n",
          "disjoint-failure", "lemma test"),
    Probe("overlapping-d", APART + "$d x y $. test $p |- x x $= wx wx pair $.\n",
          "disjoint-failure", "lemma test"),
    Probe("outer-d", APART + "$d x y $. ${ $d y x $. $} test $p |- y x $= wy wx pair $.\n",
          entered="lemma test"),
    Probe("later-d", PAIR + "pair $a |- x y $. $d x y $. test $p |- x x $= wx wx pair $.\n"),
    Probe("optional-d", PAIR + "${ $d x y $. one $a |- x $. $} test $p |- y $= wy one $.\n"),
    Probe("same-e-last", FACT + "first $e |- T $. last $e |- T $. test $p |- T $= last $.\n"),
]

# The older verifier indexes active $e labels by expression, losing the
# first equal label in one block. It also groups $f before $e across frames.
DIFFERENTIALS = [
    # `4.1.3 requires stable types even in disjoint blocks. Both Python
    # implementations allow this change. The linker rejects it before replay.
    Probe("retyped-variable",
          "$c A B $. ${ $v x $. a $f A x $. p $p A x $= a $. $}\n"
          "${ $v x $. b $f B x $. q $p B x $= b $. $}\n",
          entered="p q", rust_reason="inconsistent-type", rust_entered=""),
    Probe("same-e-first", FACT + "first $e |- T $. last $e |- T $. test $p |- T $= first $.\n",
          legacy_reason="inactive-hypothesis"),
    Probe("mixed", MIXED + "test $p |- T $= fact wt rule $.\n", legacy_reason="type-mismatch"),
    Probe("mixed-grouped", MIXED + "test $p |- T $= wt fact rule $.\n",
          "type-mismatch", legacy_reason="ok"),
]
ALL = PROBES + DIFFERENTIALS

OFFLINE = """
import runpy, sys
def offline(event, args):
    if event.startswith('socket.'):
        raise RuntimeError('no network access')
sys.addaudithook(offline)
runpy.run_path('mmverify.py', run_name='__main__')
"""

# Require a recognized MMError from the intended stage of verification.
# Parser failures, crashes, skipped proofs and truncation fail the harness.
ERRORS = {
    # reason                 ProofScaffold diagnostic        bundled diagnostic
    "inactive-hypothesis": ("inactive hypothesis:", "is the label of a nonactive hypothesis"),
    "unknown-label": ("unknown proof label:", "No statement information found for label"),
    "duplicate-label": ("duplicate label:", "multiply defined."),
    "stack-underflow": ("stack underflow", "Stack underflow:"),
    "claim-mismatch": ("assertion proved doesn't match", "does not match proved"),
    "essential-mismatch": ("doesn't match hypothesis", "does not match essential hypothesis"),
    "stack-size": ("stack has >1 entry at end", "Stack has more than one entry"),
    "inactive-variable": ("var in $f not defined:", "var in $f not declared:"),
    "untyped-variable": ("no active $f for variable", "is not typed by an active $f-statement"),
    "duplicate-floating": ("var in $f already defined in scope:", "already typed by an active"),
    "disjoint-failure": ("disjoint violation:", "Disjoint variable violation:"),
    "type-mismatch": ("doesn't match mandatory var hyp", "does not match floating hypothesis"),
}


def reference(tmp, probe, scaffold):
    (tmp / "case.mm").write_text(probe.source, encoding="ascii")
    cmd = [sys.executable, "-I", "-B", "-S", "-c", OFFLINE, "case.mm"]
    if not scaffold:
        cmd.extend(["-v", "3"])
    proc = subprocess.run(
        cmd, stdin=subprocess.DEVNULL, text=True, capture_output=True,
        cwd=tmp, env={"LC_ALL": "C"}, timeout=10,
    )
    log = proc.stderr.splitlines()
    start = "verifying " if scaffold else "Verify: "
    labels = [line.removeprefix(start) for line in log if line.startswith(start)]
    failure = RuntimeError(f"{probe.case}\n{probe.source}{proc.stderr}")
    if labels != probe.entered.split():
        raise failure
    if not scaffold:
        completed = max(0, len(labels) - int(proc.returncode != 0))
        if log.count("Correct proof!") != completed:
            raise failure
    if proc.returncode == 0:
        if scaffold and log == [start + s for s in labels]:
            return "ok"
        if not scaffold and log[-1:] == ["No errors were found."]:
            return "ok"
    if proc.returncode == 1 and log and log[-1].startswith("MMError:"):
        for reason, diagnostics in ERRORS.items():
            if diagnostics[0 if scaffold else 1] in log[-1]:
                return reason
    raise failure


def run_verifier(path, *, scaffold):
    source = path.read_bytes()
    digest = PROOF_SCAFFOLD["sha256"] if scaffold else DIGEST
    if hashlib.sha256(source).hexdigest() != digest:
        raise ValueError(f"{path} differs from the reviewed version")
    with TemporaryDirectory() as tmp:
        (Path(tmp) / "mmverify.py").write_bytes(source)
        return [reference(Path(tmp), p, scaffold) for p in ALL]


def compare(scaffold_path):
    if scaffold_path:
        modern = run_verifier(scaffold_path, scaffold=True)
    else:
        print("ProofScaffold skipped. Replaying M0.3 and the bundled verifier "
              "against the saved ProofScaffold results.", file=sys.stderr)
        saved = json.loads(REPORT.read_text())
        modern = [r["proof_scaffold"] for r in saved["probes"] + saved["differentials"]]
    legacy = run_verifier(VERIFIER, scaffold=False)
    rows = []
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "case.mm"
        for p, current, older in zip(ALL, modern, legacy, strict=True):
            if current != p.expected or older != (p.legacy_reason or p.expected):
                raise ValueError(f"{p.case}: ProofScaffold {current}, legacy {older}")
            path.write_text(p.source, encoding="ascii")
            answer = json.loads(subprocess.check_output(
                [QUERY, DEPLOYMENT, "examples", "mm", path],
                cwd=tmp, env={"LC_ALL": "C"}, timeout=10,
            ))
            valid, reason = answer["valid"], answer["reason"]
            expected = p.rust_reason or current
            entered = (p.rust_entered if p.rust_entered is not None else p.entered).split()
            if (valid is not (expected == "ok") or reason != expected
                    or answer["entered"] != entered):
                raise ValueError(f"{p.case}: expected {expected} after entering "
                                 f"{entered}, M0.3 returned {answer}")
            rows.append(dict(case=p.case, database=p.source, entered=answer["entered"],
                             python_entered=p.entered.split(), proof_scaffold=current,
                             mmverify=older, m03_valid=valid,
                             reason=reason))
    return dict(proof_scaffold=PROOF_SCAFFOLD, mmverify_sha256=DIGEST,
                comparisons=len(rows), accepted=sum(r["m03_valid"] for r in rows),
                probes=rows[:len(PROBES)], differentials=rows[len(PROBES):])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="also compare with reports/oracle.json")
    parser.add_argument("--proof-scaffold", type=Path, help="pinned external mmverify.py")
    args = parser.parse_args()
    if not args.check and not args.proof_scaffold:
        parser.error("generating a report requires --proof-scaffold")
    report = json.dumps(compare(args.proof_scaffold), indent=2) + "\n"
    if args.check:
        if REPORT.read_text() != report:
            sys.exit("M0.3 comparison differs from reports/oracle.json")
        print(f"{len(PROBES)} common cases and {len(DIFFERENTIALS)} differential cases "
              "match the saved report")
    else:
        sys.stdout.write(report)
