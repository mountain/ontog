"""Run the same complete databases in M0.5 and ProofScaffold 0.3.1.

From research/m05 after staging and building the release query:
    python3 -B bench/oracle.py --proof-scaffold /path/to/mmverify.py > reports/oracle.json
    python3 -B bench/oracle.py --check --proof-scaffold /path/to/mmverify.py
    python3 -B bench/oracle.py --check

The last command reruns Rust against saved Python outcomes. --python-only
with --proof-scaffold checks the reference without invoking Rust.
"""

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
QUERY = ROOT / "target/release/examples/query"
DEPLOYMENT = ROOT / "target/deployment"
REPORT = ROOT / "reports/oracle.json"
spec = importlib.util.spec_from_file_location("m04_oracle", ROOT.parent / "m04/bench/oracle.py")
prior = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prior)

# Each assertion is a token template. Its frame and any $d obligations are
# determined by the database alone. drop checks its second argument exactly
# before returning the fixed small formula wff A.
TERMS = """$c wff cls A B C AB BC {slot:v0} $.
$v x y z $. fx $f wff x $. fy $f wff y $. fz $f wff z $.
a $a wff A $. alt $a wff A $. b $a wff B $. c $a wff C $.
ab $a wff AB $. bc $a wff BC $.
empty $a wff $. emptycls $a cls $.
cat $a wff x y $. dup $a wff x x $. literal $a {slot:v0} x $.
${ hx $e wff x $. drop $a wff A $. $}
${ $d x y $. apart $a wff x y $. $}
"""


def pair(name, packed, plain, expected="ok", goal="wff A", extra="", entered="test"):
    return prior.case(name, packed, expected, pre=TERMS + extra, goal=goal, entered=entered,
                      plain=plain)


def doubled(depth):
    left = "a " + "dup " * depth
    return pair(f"double-{depth}", "( a dup drop ) A" + "B" * depth + "ZDC",
                left + left + "drop")


# The following two proofs have distinct frames, variable names and locations.
# The two applications to A nevertheless have exactly equal substitutions
# after renaming and equal conclusions.
TWO = """first $p wff x x $= ( dup ) AB $.
second $p wff y y $= ( dup ) AB $.
"""
LOCAL_D = "${ $d x y $. lem $p wff x y $= ( apart ) ABC $. $}\n"
ACTIVE = "$d x y $.\n"
LONG_TAIL = "tail $a wff " + "A " * 127 + "B $.\n"

EXTRA = [
    *(doubled(n) for n in (0, 4, 8, 12)),
    pair("last-token-changed", "( a dup tail drop ) ABBBBBBBCD",
         "a dup dup dup dup dup dup dup tail drop", "essential-mismatch", extra=LONG_TAIL),
    # Compare (A B) C to A (B C) without relying on a tree identity.
    pair("regroup", "( a b c cat drop ) AZBZDCDFGCDDE",
         "a b cat c cat a b c cat cat drop"),
    pair("equal-tokens-distinct-producers", "( a alt b cat drop ) ACZDBFDE",
         "a b cat alt b cat drop"),
    pair("repeat-binding", "( a b cat drop ) AZBZCEFCD", "a b cat a b cat drop"),
    pair("reverse-binding", "( a b cat drop ) AZBZCFECD", "a b cat b a cat drop",
         "essential-mismatch"),
    pair("empty-left-or-right", "( a empty cat drop ) AZBZCFECD",
         "a empty cat empty a cat drop"),
    pair("same-result-different-inputs", "( a b drop ) AZDCBZECC", "a a drop b b drop drop"),
    pair("same-input-new-premise", "( a b drop ) AZDCDBCC", "a a drop a b drop drop",
         "essential-mismatch"),
    pair("two-frames-one-value", "( a first second drop ) AZBECD",
         "a first a second drop", extra=TWO, entered="first second test"),
    pair("equal-local-premises", "( drop ) ABC", "first second drop",
         extra="first $e wff A $. second $e wff A $.\n"),
    # Both sides spell ABC after deleting boundaries, with equal token counts.
    pair("boundary-in-premise", "( ab c a bc cat drop ) ABECDEF",
         "ab c cat a bc cat drop", "essential-mismatch"),
    pair("boundary-in-claim", "( ab c cat ) ABC", "ab c cat", "claim-mismatch", "wff A BC"),
    pair("empty-image", "( empty dup drop ) ABZDC", "empty dup empty dup drop"),
    pair("empty-image-wrong-type", "( emptycls dup ) AB", "emptycls dup", "type-mismatch", "wff"),
    pair("empty-premise-wrong-type", "( empty emptycls drop ) ABC", "empty emptycls drop",
         "essential-mismatch"),
    pair("simultaneous-swap", "( cat ) BAC", "fy fx cat", goal="wff y x"),
    pair("simultaneous-swap-wrong", "( cat ) BAC", "fy fx cat", "claim-mismatch", "wff x y"),
    pair("image-contains-self", "( a cat dup ) ABCD", "fx a cat dup", goal="wff x A x A"),
    pair("cross-references", "( a cat ) BACDD", "fy fx a cat cat", goal="wff y x A"),
    pair("literal-type", "( a literal ) AB", "a literal", goal="{slot:v0} A"),
    pair("literal-type-collision", "( a literal ) AB", "a literal", "claim-mismatch", "A A"),
    # $d checks inspect all variables in both shared images in the caller's scope.
    pair("nested-disjoint", "( dup apart ) ACCBCD", "fx dup dup fy dup apart",
         goal="wff x x x x y y", extra=ACTIVE),
    pair("nested-disjoint-missing", "( dup apart ) ACCBCD", "fx dup dup fy dup apart",
         "disjoint-failure", "wff x x x x y y"),
    pair("nested-overlap", "( dup apart ) ABZDC", "fx dup fx dup apart",
         "disjoint-failure", "wff x x x x", extra=ACTIVE),
    pair("same-ground-image", "( a dup apart ) ABZDC", "a dup a dup apart",
         goal="wff A A A A"),
    pair("empty-disjoint", "( empty apart ) AZCB", "empty empty apart", goal="wff"),
    pair("all-subtree-pairs", "( cat apart ) ABDCE", "fx fy cat fz apart",
         goal="wff x y z", extra="$d x z $. $d y z $.\n"),
    pair("missing-subtree-pair", "( cat apart ) ABDCE", "fx fy cat fz apart",
         "disjoint-failure", "wff x y z", extra="$d x z $.\n"),
    pair("reuse-theorem-fresh-context", "( a lem cat ) CZFDABDE", "a a lem fx fy lem cat",
         goal="wff A A x y", extra=LOCAL_D + ACTIVE, entered="lem test"),
    pair("reuse-theorem-expired-context", "( a lem cat ) CZFDABDE", "a a lem fx fy lem cat",
         "disjoint-failure", "wff A A x y", extra=LOCAL_D, entered="lem test"),
]


def inputs():
    yield from prior.inputs()
    for p in EXTRA:
        yield p, "compressed", p.database
        yield p, "expanded", p.expanded


def external(path):
    source = path.read_bytes()
    if hashlib.sha256(source).hexdigest() != prior.PROOF_SCAFFOLD["sha256"]:
        raise ValueError(f"{path} differs from the pinned version")
    with TemporaryDirectory() as d:
        tmp = Path(d)
        (tmp / "mmverify.py").write_bytes(source)
        return [prior.reference(tmp, p, db) for p, _, db in inputs()]


def check_trace(p, direct):
    # Bind each control to its literal labels and declared target, even if
    # both Rust encodings happened to return the same incorrect trace.
    statement = p.expanded.rsplit("test $p ", 1)[1].split("$.", 1)[0]
    goal, labels = statement.split(" $= ")
    if [label for label, _ in direct] != labels.split() or direct[-1][1] != goal:
        raise ValueError(f"{p.name}: trace differs from written-out proof")
    if p.name.startswith("double-"):
        depth = int(p.name.split("-")[1])
        branch = ["wff" + " A" * (1 << i) for i in range(depth + 1)]
        if [text for _, text in direct] != branch + branch + ["wff A"]:
            raise ValueError(f"{p.name}: incorrect intermediate formula")


def compare(ref):
    rows, traces = [], {}
    reasons = {"unused-self": "self-reference", "unused-forward": "forward-reference",
               "dangling-prefix": "incomplete-index", "unterminated-table": "missing-close"}
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "case.mm"
        for (p, form, db), outcome in zip(inputs(), ref, strict=True):
            if outcome != p.expected:
                raise ValueError(f"{p.name}: incorrect reference result")
            path.write_text(db, encoding="ascii")
            answer = json.loads(subprocess.check_output(
                [QUERY, DEPLOYMENT, "examples", "mm", path],
                cwd=tmp, env={"LC_ALL": "C"}, timeout=15
            ))
            valid = answer["valid"]
            reason = answer["reason"]
            if (valid is not (outcome == "ok") or reason != reasons.get(p.name, outcome)
                    or answer["entered"] != p.entered.split()):
                raise ValueError(f"{p.name}/{form}: expected {outcome}, got "
                                 f"{reason}, {answer.get('failure')}, {answer['entered']}")
            if valid and p.expanded:
                if form == "compressed":
                    traces[p.name] = prior.reconstruct(answer)
                else:
                    direct = [r[3:] for r in answer["nodes"]["rows"] if r[1] == "test"]
                    check_trace(p, direct)
                    if traces[p.name] != direct:
                        raise ValueError(f"{p.name}: inconsistent expanded origins")
            rows.append(dict(case=p.name, form=form, database=db, proof_scaffold=outcome,
                             python_entered=p.entered.split(), m05_valid=valid,
                             reason=reason, entered=answer["entered"]))
    return dict(proof_scaffold=prior.PROOF_SCAFFOLD, inherited=len(list(prior.inputs())),
                added_pairs=len(EXTRA), comparisons=len(rows),
                compressed=sum(row["form"] == "compressed" for row in rows),
                expanded=sum(row["form"] == "expanded" for row in rows),
                matched_traces=len(traces), expanded_traces=traces,
                accepted=sum(row["m05_valid"] for row in rows), runs=rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    actions = parser.add_mutually_exclusive_group()
    actions.add_argument("--check", action="store_true")
    actions.add_argument("--python-only", action="store_true")
    parser.add_argument("--proof-scaffold", type=Path)
    args = parser.parse_args()
    if args.proof_scaffold:
        ref = external(args.proof_scaffold)
    elif args.check:
        print("ProofScaffold skipped. Checking Rust against saved Python outcomes.", file=sys.stderr)
        ref = [r["proof_scaffold"] for r in json.loads(REPORT.read_text())["runs"]]
    else:
        parser.error("fresh results require --proof-scaffold")
    if args.python_only:
        for (probe, form, _), outcome in zip(inputs(), ref, strict=True):
            print(probe.name, form, outcome)
        print(len(ref), "databases,", ref.count("ok"), "accepted,",
              len(EXTRA), "new pairs,", sum(p.expected == "ok" for p in EXTRA), "new valid pairs")
        sys.exit(0)
    text = json.dumps(compare(ref), indent=2) + "\n"
    if args.check:
        if text != REPORT.read_text():
            sys.exit("M0.5 comparison differs from reports/oracle.json")
        print(f"{len(ref)} comparisons match the saved report.")
    else:
        sys.stdout.write(text)
