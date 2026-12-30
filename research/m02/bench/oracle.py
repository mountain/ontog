"""Compare one M0.2 step to complete uncompressed Metamath proofs (Python 3.11+).

From research/m02, after building the release examples and staging data,
    python3 -B bench/oracle.py --proof-scaffold /path/to/mmverify.py > reports/oracle.json
    python3 -B bench/oracle.py --check --proof-scaffold /path/to/mmverify.py
    python3 -B bench/oracle.py --check
The last command replays only the bundled verifier and Rust. See vendor/README.md.
Concatenate a probe's prelude (defaulting to the report's) and proof for its database.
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

# P occurs only in the premises. The nested scope makes $d P Q mandatory
# on mpd alone. The active $d statements belong to each proof separately.
PRELUDE = """$c wff setvar |- ( -> ) T $.
$v P Q R u v w x $.
wp $f wff P $.
wq $f wff Q $.
wr $f wff R $.
wu $f wff u $.
wv $f wff v $.
ww $f wff w $.
sx $f setvar x $.
wi $a wff ( P -> Q ) $.
tt $a wff T $.
empty $a wff $.
${
  premise $e |- P $.
  implication $e |- ( P -> Q ) $.
  mp $a |- Q $.
  ${
    $d P Q $.
    mpd $a |- Q $.
  $}
$}
"""

INTERLEAVED = """$c wff |- ( -> ) $.
$v P Q u w $.
${
  wp $f wff P $.
  premise $e |- P $.
  wq $f wff Q $.
  implication $e |- ( P -> Q ) $.
  mp $a |- Q $.
$}
wu $f wff u $.
ww $f wff w $.
"""


class Probe(NamedTuple):
    case: str
    proof_steps: str
    claim: str
    expected: str = "ok"
    premises: tuple[str, str] | None = None
    context: str = ""
    prelude: str = PRELUDE
    legacy_reason: str | None = None

    def proof(self):
        lines = [self.context] if self.context else []
        if self.premises:
            for label, expr in zip(("first", "second"), self.premises):
                lines.append(f"{label} $e {expr} $.")
        lines.append(f"test $p {self.claim} $= {self.proof_steps} $.")
        return "\n".join(lines) + "\n"


# Each uncompressed proof builds the stack from floating hypotheses, syntax
# rules and local essential hypotheses. Only the final step is under test.
BASE = ("|- u", "|- ( u -> w )")
APART = ("|- ( u -> v )", "|- ( ( u -> v ) -> w )")
PROBES = [
    Probe("mp", "wu ww first second mp", "|- w", premises=BASE),
    Probe("mp", "wu ww first second mp", "|- v", "claim-mismatch", BASE),
    Probe("mp-wrong", "wu ww first second mp", "|- w", "essential-mismatch",
          ("|- u", "|- ( v -> w )")),
    Probe("mp-first", "wu ww first second mp", "|- w", "essential-mismatch",
          ("|- v", "|- ( u -> w )")),
    Probe("mp-swap", "wu ww second first mp", "|- w", "essential-mismatch", BASE),
    Probe("bad-type", "sx ww first second mp", "|- w", "type-mismatch", BASE),
    Probe("short", "ww first second mp", "|- w", "stack-underflow", BASE),
    Probe("self", "wq wp wi wr first second mp", "|- R",
          premises=("|- ( Q -> P )", "|- ( ( Q -> P ) -> R )")),
    Probe("empty", "empty ww first second mp", "|- w", premises=("|-", "|- ( -> w )")),
    Probe("dv-ok", "wu wv wi ww first second mpd", "|- w", "ok",
          APART, "$d u w $. $d v w $."),
    Probe("dv-missing", "wu wv wi ww first second mpd", "|- w", "disjoint-failure",
          APART, "$d u w $."),
    Probe("dv-overlap", "wu wv wi wv first second mpd", "|- v", "disjoint-failure",
          ("|- ( u -> v )", "|- ( ( u -> v ) -> v )"), "$d u v w $."),
    Probe("dv-constant", "tt tt first second mpd", "|- T",
          premises=("|- T", "|- ( T -> T )")),
    Probe("unit", "unit", "|- T", context="unit $a |- T $."),
    Probe("wi", "wu wv wi", "wff ( u -> v )"),
]

# These explicit differences stay outside the 15 common checks. A changed
# hypothesis order can flip acceptance. A changed check order can select a
# different first error while both verifiers still reject the application.
DIFFERENTIALS = [
    Probe("mixed", "wu first ww second mp", "|- w", premises=BASE,
          prelude=INTERLEAVED, legacy_reason="type-mismatch"),
    Probe("mixed-grouped", "wu ww first second mp", "|- w", "type-mismatch", BASE,
          prelude=INTERLEAVED, legacy_reason="ok"),
    Probe("both", "wu ww first second mpd", "|- w", "disjoint-failure",
          ("|- u", "|- ( v -> w )"), legacy_reason="essential-mismatch"),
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

SCAFFOLD_ERRORS = {
    "assertion proved doesn't match": "claim-mismatch",
    "doesn't match hypothesis": "essential-mismatch",
    "doesn't match mandatory var hyp": "type-mismatch",
    "stack underflow": "stack-underflow",
    "disjoint violation:": "disjoint-failure",
}
LEGACY_ERRORS = {
    "does not match proved": "claim-mismatch",
    "does not match essential hypothesis": "essential-mismatch",
    "does not match floating hypothesis": "type-mismatch",
    "Stack underflow:": "stack-underflow",
    "Disjoint variable violation:": "disjoint-failure",
}


def reference(tmp, database, scaffold):
    (tmp / "case.mm").write_text(database, encoding="ascii")
    cmd = [sys.executable, "-I", "-B", "-S", "-c", OFFLINE, "case.mm"]
    if not scaffold:
        cmd.extend(["-v", "3"])
    proc = subprocess.run(
        cmd, stdin=subprocess.DEVNULL, text=True, capture_output=True,
        cwd=tmp, env={"LC_ALL": "C"}, timeout=10,
    )
    # A malformed database or a verifier crash must never count as rejection.
    log = proc.stderr.splitlines()
    start = "verifying test" if scaffold else "Verify: test"
    success = log == [start] if scaffold else log.count("Correct proof!") == 1
    errors = SCAFFOLD_ERRORS if scaffold else LEGACY_ERRORS
    if log.count(start) == 1:
        if proc.returncode == 0 and success:
            return "ok"
        if proc.returncode == 1 and log[-1].startswith("MMError:"):
            for text, reason in errors.items():
                if text in log[-1]:
                    return reason
    raise RuntimeError(database + proc.stderr)


def run_verifier(path, *, scaffold):
    source = path.read_bytes()
    digest = PROOF_SCAFFOLD["sha256"] if scaffold else DIGEST
    if hashlib.sha256(source).hexdigest() != digest:
        raise ValueError(f"{path} differs from the reviewed version")
    with TemporaryDirectory() as tmp:
        (Path(tmp) / "mmverify.py").write_bytes(source)
        return [reference(Path(tmp), p.prelude + p.proof(), scaffold) for p in ALL]


def compare(scaffold_path):
    if scaffold_path:
        modern = run_verifier(scaffold_path, scaffold=True)
    else:
        print("ProofScaffold skipped. Checking its saved verdicts against the expected "
              "cases and replaying M0.2 and the bundled verifier.", file=sys.stderr)
        saved = json.loads(REPORT.read_text())
        modern = [r["proof_scaffold"] for r in saved["probes"] + saved["differentials"]]
    legacy = run_verifier(VERIFIER, scaffold=False)
    rows = []
    with TemporaryDirectory() as tmp:
        for p, current, older in zip(ALL, modern, legacy, strict=True):
            if current != p.expected or older != (p.legacy_reason or p.expected):
                raise ValueError(f"{p.case}: ProofScaffold {current}, legacy {older}")
            answer = json.loads(subprocess.check_output(
                [QUERY, DEPLOYMENT, "examples", "verify", p.case, p.claim],
                cwd=tmp, env={"LC_ALL": "C"}, timeout=10,
            ))
            valid = answer["valid"]
            if (valid is not (p.expected == "ok") or answer["reason"] != p.expected
                    or (valid and answer["output"] != p.claim)):
                raise ValueError(f"{p.case}: expected {p.expected}, M0.2 returned {answer}")
            rows.append(dict(case=p.case, claim=p.claim, proof=p.proof(),
                             proof_scaffold=current, mmverify=older,
                             m02_valid=valid, reason=answer["reason"],
                             output=answer["output"], witness=answer["witness"]))
            if p.prelude != PRELUDE:
                rows[-1]["prelude"] = p.prelude
    common = rows[:len(PROBES)]
    return dict(proof_scaffold=PROOF_SCAFFOLD, mmverify_sha256=DIGEST,
                prelude=PRELUDE, comparisons=len(common),
                accepted=sum(r["m02_valid"] for r in common),
                probes=common, differentials=rows[len(common):])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="also compare with reports/oracle.json")
    parser.add_argument("--proof-scaffold", type=Path, help="pinned external mmverify.py")
    args = parser.parse_args()
    if not args.check and not args.proof_scaffold:
        parser.error("generating a report requires --proof-scaffold")
    report = json.dumps(compare(args.proof_scaffold), indent=2) + "\n"
    if args.check:
        if REPORT.read_text() != report:
            sys.exit("M0.2 comparison differs from reports/oracle.json")
        print(f"{len(PROBES)} common cases and {len(DIFFERENTIALS)} differential cases "
              "match the saved report")
    else:
        sys.stdout.write(report)
