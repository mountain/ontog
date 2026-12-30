"""Check the same local Metamath databases in M0.4 and ProofScaffold 0.3.1.

From research/m04, after staging and building the release query example,
    python3 -B bench/oracle.py --proof-scaffold /path/to/mmverify.py > reports/oracle.json
    python3 -B bench/oracle.py --proof-scaffold /path/to/mmverify.py --check
    python3 -B bench/oracle.py --check
The last command replays Rust against saved Python results. Use --python-only
with --proof-scaffold to inspect the reference without invoking Rust.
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
REPORT = ROOT / "reports/oracle.json"
PROOF_SCAFFOLD = dict(
    repository="epistemic-frontier/proof-scaffold",
    version="0.3.1",
    commit="ae2bae2f984caf35765040ba9801d632e18b5109",
    path="src/skfd/verifier/mmverify.py",
    sha256="65c0e68edf5d5c46043599c0794be44a48f7143dff9da82f05e4cabe6ede93e5",
)


class Probe(NamedTuple):
    name: str
    database: str
    expected: str
    entered: str
    expanded: str | None


# Each formula has a visible typecode. join consumes two T proofs. change
# replaces T by U. arrange distinguishes the order of U and T on the stack.
BASE = """$c |- T U $.
t $a |- T $. u $a |- U $.
${ h1 $e |- T $. h2 $e |- T $. join $a |- T $. $}
"""
EXTRA = BASE + """${ h3 $e |- T $. change $a |- U $. same $a |- T $. $}
${ h4 $e |- U $. h5 $e |- T $. arrange $a |- U $. $}
${ h6 $e |- U $. h7 $e |- U $. ujoin $a |- U $. $}
${ h8 $e |- T $. h9 $e |- U $. reverse $a |- U $. $}
"""
LOCAL = BASE + "${ old $e |- T $. $}\n${ fresh $e |- T $.\n"
EXPORTED = BASE + "${ old $e |- T $. lemma $p |- T $= ( ) AZ $. $}\n"
OPTIONAL = """$c wff |- T $. $v x $. fx $f wff x $.
${ h $e wff x $. drop $a |- T $. $}
"""
MIXED = """$c |- T wff $.
${ p $e |- T $. ${ $v x $. fx $f wff x $. rule $a |- x $. $} $}
$v y $. q $e |- T $. fy $f wff y $.
"""
DISTINCT = """$c wff |- $. $v x y $. fx $f wff x $. fy $f wff y $.
${ $d x y $. pair $a |- x y $. $}
${ xy $e |- x y $. project $a wff x $. $}
"""


def case(name, proof, expected="ok", *, pre=BASE, goal="|- T", post="",
         entered="test", plain=None):
    def db(steps):
        return pre + f"test $p {goal} $= {steps} $.\n" + post
    # The plain control replaces only this theorem's proof.
    return Probe(name, db(proof), expected, entered, db(plain) if plain else None)


def wide(name, size, body, expected="ok", plain=None):
    # The unused declarations yield U, so a decoding error cannot silently
    # pick another declaration with the same formula as t.
    pad = [f"pad{i}" for i in range(3, size + 1)]
    pre = BASE + "".join(f"{p} $a |- U $.\n" for p in pad)
    return case(name, "( t join " + " ".join(pad) + " ) " + body,
                expected, pre=pre, plain=plain)


PROBES = [
    case("save-leaf", "( t join ) AZCB", plain="t t join"),
    case("save-composite", "( t join ) AABZCB", plain="t t join t t join join"),
    case("save-at-end", "( t ) AZ", plain="t"),
    case("save-recall", "( t join ) AZCZBDB", plain="t t join t join"),
    case("three-uses", "( t join ) AZCBCBCB", plain="t t join t join t join"),
    case("two-saves", "( t change arrange ujoin ) AZBZECFD", pre=EXTRA, goal="|- U",
         plain="t change t arrange t change ujoin"),
    case("wrong-slot", "( t change arrange ujoin ) AZBZFCED", "essential-mismatch",
         pre=EXTRA, goal="|- U", plain="t change t change arrange t ujoin"),
    case("equal-slots", "( t t join ) AZBZCDECC", plain="t t join t t join join"),
    case("diamond", "( t change same arrange ) AZBECD", pre=EXTRA, goal="|- U",
         plain="t change t same arrange"),
    case("wrong-claim", "( t join ) AZCB", "claim-mismatch", goal="|- U",
         plain="t t join"),
    case("leftover", "( t ) AZB", "stack-size", plain="t t"),
    case("save-does-not-push", "( t join ) AZB", "stack-underflow", plain="t join"),
    case("save-does-not-pop", "( t join ) AZAB", plain="t t join"),
    # Slots are private to one proof, even within a single lexical block.
    case("lemma-private", "( lemma join ) ACB", "unknown-index",
         pre=BASE + "lemma $p |- T $= ( t ) AZ $.\n", entered="lemma test"),
    case("repeat-local-number", "( lemma join ) AZCB",
         pre=BASE + "lemma $p |- T $= ( t ) AZ $.\n", entered="lemma test",
         plain="lemma lemma join"),
    case("caller-resumes", "( t lemma arrange reverse ) AZBECD", goal="|- U",
         pre=EXTRA + "lemma $p |- U $= ( u ) AZ $.\n", entered="lemma test",
         plain="t lemma t arrange reverse"),
    case("invalid-lemma", "( lemma join ) AZCB", "claim-mismatch",
         pre=BASE + "lemma $p |- T $= ( u ) AZ $.\n", entered="lemma"),
    case("plain-lemma", "( lemma join ) AZCB",
         pre=BASE + "lemma $p |- T $= t $.\n", entered="lemma test",
         plain="lemma lemma join"),
    case("exported-frame", "( lemma join ) AZBDBC",
         pre=EXPORTED + "${ fresh $e |- T $.\n", post="$}\n",
         entered="lemma test", plain="fresh lemma fresh lemma join"),
    case("missing-caller-premise", "( lemma ) A", "stack-underflow",
         pre=EXPORTED, entered="lemma test", plain="lemma"),
    # Every dictionary entry must be visible, even if its index never occurs.
    case("implicit-e", "( join ) AZCB", pre=LOCAL, post="$}\n",
         plain="fresh fresh join"),
    case("expired-e", "( old ) B", "inactive-hypothesis", pre=LOCAL, post="$}\n"),
    case("unused-expired-e", "( old ) A", "inactive-hypothesis", pre=LOCAL, post="$}\n"),
    case("unused-mandatory-e", "( fresh ) A", "mandatory-label", pre=LOCAL, post="$}\n"),
    case("expired-f", "( old ) B", "inactive-hypothesis", goal="wff x",
         pre="$c wff $. $v x $. ${ old $f wff x $. $} fresh $f wff x $.\n"),
    case("mandatory-f", "( fx ) A", "mandatory-label", pre=OPTIONAL, goal="wff x"),
    case("optional-f", "( fx drop ) AZCB", pre=OPTIONAL, plain="fx fx drop"),
    case("unused-live", "( t u ) AZ", plain="t"),
    case("unused-absent", "( t absent ) A", "unknown-label"),
    case("unused-self", "( t test ) A", "unknown-label"),
    case("unused-forward", "( t later ) A", "unknown-label", post="later $a |- T $.\n"),
    case("mixed-frame", "( rule ) AZBC", pre=MIXED, goal="|- y", plain="q fy rule"),
    case("mixed-reordered", "( rule ) BZAC", "type-mismatch", pre=MIXED,
         goal="|- y", plain="fy q rule"),
    case("disjoint-saved", "( pair project ) AZBZEF CDFC", pre=DISTINCT + "$d x y $.\n",
         goal="|- x y", plain="fx fy fx fy pair project fy pair"),
    case("disjoint-expired", "( pair project ) AZBZEF CDFC", "disjoint-failure",
         pre=DISTINCT, goal="|- x y", plain="fx fy fx fy pair project fy pair"),
    case("disjoint-overlap", "( pair ) AZCB", "disjoint-failure",
         pre=DISTINCT + "$d x y $.\n", goal="|- x x", plain="fx fx pair"),
    # Slot numbers are one-based. A Z appends after all table entries.
    wide("slot-20", 19, "AZTB", plain="t t join"),
    wide("slot-21", 20, "AZUAB", plain="t t join"),
    wide("slot-40", 39, "AZUTB", plain="t t join"),
    wide("slot-41", 40, "AZVAB", plain="t t join"),
    wide("slot-120", 119, "AZYTB", plain="t t join"),
    wide("slot-121", 120, "AZUUAB", plain="t t join"),
    wide("split-digits", 120, "A Z U $( padding $) U\nA B", plain="t t join"),
    wide("slot-before-save", 20, "AUAB", "unknown-index"),
    wide("dangling-prefix", 21, "AU", "unfinished-index"),
    wide("z-inside-index", 21, "AUZA", "bad-character"),
    case("z-first", "( t ) ZA", "bad-character"),
    case("double-z", "( t ) AZZ", "bad-character"),
    case("unknown-save", "( t join ) AZDB", "unknown-index"),
    case("future-save", "( t join ) ACZB", "unknown-index"),
    case("large-prefix", "( t ) " + "Y" * 128 + "A", "unknown-index"),
    case("lowercase", "( t ) a", "bad-character"),
    case("digit", "( t ) A2", "bad-character"),
    case("unterminated-table", "( t A", "unterminated-table"),
    case("no-body", "( t )", "stack-size"),
    case("early-underflow", "( join ) A" + "Y" * 128, "stack-underflow"),
]

OFFLINE = """
import runpy, sys
def offline(event, args):
    if event.startswith('socket.'):
        raise RuntimeError('no network access')
sys.addaudithook(offline)
runpy.run_path('mmverify.py', run_name='__main__')
"""

ERRORS = {
    "inactive-hypothesis": "inactive hypothesis:",
    "unknown-label": "unknown proof label:",
    "stack-underflow": "stack underflow",
    "claim-mismatch": "assertion proved doesn't match",
    "essential-mismatch": "doesn't match hypothesis",
    "stack-size": "stack has >1 entry at end",
    "disjoint-failure": "disjoint violation:",
    "type-mismatch": "doesn't match mandatory var hyp",
    "unknown-index": "unknown compressed proof reference",
    "unfinished-index": "incomplete compressed proof index",
    "bad-character": "invalid compressed proof character or placement:",
    "unterminated-table": "unterminated compressed label table",
    "mandatory-label": "invalid compressed label:",
}


def reference(tmp, p, database):
    (tmp / "case.mm").write_text(database, encoding="ascii")
    proc = subprocess.run(
        [sys.executable, "-I", "-B", "-S", "-c", OFFLINE, "case.mm"],
        stdin=subprocess.DEVNULL, text=True, capture_output=True, cwd=tmp,
        env={"LC_ALL": "C"}, timeout=10,
    )
    log = proc.stderr.splitlines()
    entered = [line.removeprefix("verifying ") for line in log if line.startswith("verifying ")]
    if entered == p.entered.split():
        if p.expected == "ok":
            if proc.returncode == 0 and log == ["verifying " + s for s in entered]:
                return "ok"
        elif (proc.returncode == 1 and log[-1].startswith("MMError:")
              and ERRORS[p.expected] in log[-1]):
            return p.expected
    # A Python exception, skipped proof or different class of error fails the run.
    raise RuntimeError(f"{p.name} expected {p.expected}\n{database}{proc.stderr}")


def inputs():
    for p in PROBES:
        yield p, "compressed", p.database
        if p.expanded:
            yield p, "expanded", p.expanded


def run_verifier(path):
    source = path.read_bytes()
    if hashlib.sha256(source).hexdigest() != PROOF_SCAFFOLD["sha256"]:
        raise ValueError(f"{path} differs from the pinned version")
    with TemporaryDirectory() as tmp:
        (Path(tmp) / "mmverify.py").write_bytes(source)
        return [reference(Path(tmp), p, text) for p, _, text in inputs()]


def reconstruct(answer):
    """Only expand successful tiny test controls. Ignore the body of called lemmas."""
    edges = {}
    for consumer, role, formal, parent in answer["dependencies"]["rows"]:
        if int(parent) >= int(consumer):
            raise ValueError("dependency is not earlier than the consumer")
        if role != "proof":
            edges.setdefault(consumer, []).append((role, parent))
    chains = {}
    for node, goal, step, label, expression in answer["nodes"]["rows"]:
        if goal != "test":
            continue
        inputs = edges.get(node, [])
        if label.startswith("@"):
            if len(inputs) != 1 or inputs[0][0] != "reuse":
                raise ValueError("missing source")
            chain = chains[inputs[0][1]]
            if chain[-1][1] != expression:
                raise ValueError("saved expression changed")
        else:
            if not all(role == "argument" for role, _ in inputs):
                raise ValueError("unexpected edge")
            chain = [e for _, src in inputs for e in chains[src]] + [[label, expression]]
        chains[node] = chain
    return chains[dict(answer["completed"]["rows"])["test"]]


def compare(ref):
    results, traces = [], {}
    equal = 0
    reasons = {"unused-self": "self-reference", "unused-forward": "forward-reference",
               "dangling-prefix": "incomplete-index", "unterminated-table": "missing-close"}
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "case.mm"
        for (p, form, text), verdict in zip(inputs(), ref, strict=True):
            if verdict != p.expected:
                raise ValueError(f"{p.name}/{form}: reference disagrees with expectation")
            path.write_text(text, encoding="ascii")
            answer = json.loads(subprocess.check_output(
                [QUERY, DEPLOYMENT, "examples", "mm", path],
                cwd=tmp, env={"LC_ALL": "C"}, timeout=10,
            ))
            valid, reason = answer["valid"], answer["reason"]
            if (valid is not (verdict == "ok") or reason != reasons.get(p.name, verdict)
                    or answer["entered"] != p.entered.split()):
                raise ValueError(f"{p.name}/{form}: expected {verdict}, Rust returned {answer}")
            if valid and p.expanded:
                if form == "compressed":
                    traces[p.name] = reconstruct(answer)
                else:
                    direct = [r[3:] for r in answer["nodes"]["rows"] if r[1] == "test"]
                    if traces[p.name] != direct:
                        raise ValueError(f"{p.name}: expanded origins do not match")
                    equal += 1
            results.append(dict(case=p.name, form=form, database=text, proof_scaffold=verdict,
                                python_entered=p.entered.split(), m04_valid=valid,
                                reason=reason, entered=answer["entered"]))
    return dict(proof_scaffold=PROOF_SCAFFOLD, compressed=len(PROBES),
                expanded=len(results) - len(PROBES), comparisons=len(results),
                expanded_traces=traces, matched_traces=equal,
                accepted=sum(r["m04_valid"] for r in results), runs=results)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    actions = parser.add_mutually_exclusive_group()
    actions.add_argument("--check", action="store_true", help="compare with reports/oracle.json")
    actions.add_argument("--python-only", action="store_true", help="run only the external verifier")
    parser.add_argument("--proof-scaffold", type=Path, help="pinned external mmverify.py")
    args = parser.parse_args()
    if args.proof_scaffold:
        ref = run_verifier(args.proof_scaffold)
    elif args.check:
        print("ProofScaffold skipped. Checking Rust against saved Python outcomes.", file=sys.stderr)
        ref = [r["proof_scaffold"] for r in json.loads(REPORT.read_text())["runs"]]
    else:
        parser.error("a fresh run requires --proof-scaffold")
    if args.python_only:
        for (probe, form, _), result in zip(inputs(), ref, strict=True):
            print(probe.name, form, result)
        print(len(ref), "databases,", ref.count("ok"), "accepted,", len(PROBES), "compressed")
        sys.exit(0)
    report = json.dumps(compare(ref), indent=2) + "\n"
    if args.check:
        if REPORT.read_text() != report:
            sys.exit("M0.4 comparison differs from reports/oracle.json")
        print(f"{len(ref)} comparisons, including {len(ref) - len(PROBES)} expanded controls, "
              "match the saved report")
    else:
        sys.stdout.write(report)
