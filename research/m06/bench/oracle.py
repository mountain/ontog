"""Run the same complete databases in M0.6 and ProofScaffold 0.3.1.

From research/m06 after staging and building the release query:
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
spec = importlib.util.spec_from_file_location("m05_oracle", ROOT.parent / "m05/bench/oracle.py")
m05 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m05)
prior = m05.prior
pair = m05.pair

# Each compressed proof and the corresponding ordinary RPN proof are written
# separately. Both must be accepted or rejected by the pinned Python verifier.
SHIFT_DEPTHS = (1, 3, 5, 7)


def shifted(k):
    # P = A^(2^k). Compare (P B)^(2^k) with [P (B (P B))]^(2^(k-1)).
    # F and G read P and B. They refer to different positions on each read.
    p = "a " + "dup " * k
    packed = "( a b cat dup drop ) A" + "D"*k + "ZBZC" + "D"*k + "FGFGCCC" + "D"*(k-1) + "E"
    plain = (p + "b cat " + "dup "*k +
             p + "b " + p + "b cat cat cat " + "dup "*(k-1) + "drop")
    return pair(f"shifted-{k}", packed, plain)


def shifted_error(k):
    # A final half-block is moved to the right of B. Both phrases have the
    # same length, symbol counts and initial half-block.
    half = "a " + "dup " * (k-1)
    packed = "( a b cat dup drop ) A" + "D"*(k-1) + "ZDBZC" + "D"*k + "FGFCC" + "D"*k + "E"
    plain = (half + "dup b cat " + "dup "*k +
             half + "b " + half + "cat cat " + "dup "*k + "drop")
    return pair(f"offset-error-{k}", packed, plain, "essential-mismatch")


def rotated(k, wrong):
    # P = A^(2^k). Form the right side P (BP)^(2^k-1) B by maintaining
    # R = (BP)^(2^i-1) and advancing R -> R R BP.
    p = "a " + "dup "*k
    extra = "tail $a wff x B $. head $a wff B x $. wrong $a wff x C $.\n"
    packed = ("( a dup tail head cat drop wrong ) A" + "B"*k + "ZC" + "B"*k +
              "HHDZ" + "BIE"*(k-1) + ("EGF" if wrong else "ECF"))
    plain = (p + "tail " + "dup "*k + p + p + "head " +
             ("dup " + p + "head cat ")*(k-1) + "cat " +
             ("wrong" if wrong else "tail") + " drop")
    return pair(f"rotation-{'error' if wrong else 'equal'}-{k}", packed, plain,
                "essential-mismatch" if wrong else "ok", extra=extra)


def middle(n, swap):
    # Compare ((P B) C) P with P ((B C) P). A swap affects only the centre.
    p = "a " + "dup "*n
    packed = ("( a b c cat dup drop ) A" + "E"*n + "ZBZD CZD GD G" +
              ("IH" if swap else "HI") + "DGDD F")
    plain = (p + "b cat c cat " + p + "cat " + p +
             ("c b " if swap else "b c ") + "cat " + p + "cat cat drop")
    return pair(f"middle-{'swap' if swap else 'equal'}-{n}", packed, plain,
                "essential-mismatch" if swap else "ok")


TWO = "${ first $e wff x $. second $e wff x $. twice $a wff A $. $}\n"
GUARD = "${ $d x y $. required $e wff x $. guard $a wff x y $. $}\n"
EXTRA = [
    *(shifted(k) for k in SHIFT_DEPTHS),
    *(rotated(k, bad) for k in (1, 3, 5, 6) for bad in (False, True)),
    *(shifted_error(k) for k in SHIFT_DEPTHS),
    *(middle(n, swap) for n in (0, 9) for swap in (False, True)),
    # The two current $e slots are checked independently. I reuses the
    # completed right-associated expression, including its origin.
    pair("twice-equal", "( a b c cat twice ) AZBZDCZDFGHDDZIE",
         "a b cat c cat a b c cat cat a b c cat cat twice", extra=TWO),
    pair("wrong-second", "( a b c cat twice ) AZBZDCZDFGHDDFHGDDE",
         "a b cat c cat a b c cat cat a c b cat cat twice",
         "essential-mismatch", extra=TWO),
    # x receives ((x A) A), the essential supplies (x (A A)), and y is
    # still subject to the calling frame's own disjointness declaration.
    pair("guard-active", "( a cat guard ) AZCZDCDBFGGDDE",
         "fx a cat a cat fy fx a a cat cat guard",
         goal="wff x A A y", extra=GUARD + m05.ACTIVE),
    pair("guard-expired", "( a cat guard ) AZCZDCDBFGGDDE",
         "fx a cat a cat fy fx a a cat cat guard",
         "disjoint-failure", "wff x A A y", extra=GUARD),
    pair("guard-wrong-premise", "( a cat guard ) AZCZDCDBGFGDDE",
         "fx a cat a cat fy a fx a cat cat guard",
         "essential-mismatch", "wff x A A y", extra=GUARD + m05.ACTIVE),
    pair("regroup-final-goal", "( a b c cat ) ABCDD", "a b c cat cat",
         goal="wff A B C"),
    pair("regroup-wrong-goal", "( a b c cat ) ABCDD", "a b c cat cat",
         "claim-mismatch", "wff A C B"),
    # Both A AB and AB A have the same concatenated spelling and counts.
    pair("offset-boundaries", "( a ab cat drop ) AZBZCFECD", "a ab cat ab a cat drop",
         "essential-mismatch"),
    pair("tail-short", "( a b cat drop ) AZBCED", "a b cat a drop",
         "essential-mismatch"),
    pair("tail-long", "( a b cat drop ) AZEBCD", "a a b cat drop",
         "essential-mismatch"),
    pair("empty-regroup", "( empty a cat drop ) AZBZCECEFECCD",
         "empty a cat empty cat empty a empty cat cat drop"),
]

# Index 0 denotes the typecode. The Python verifier establishes the verdict.
# First differing token pairs follow independently from the explicit inputs.
WITNESSES = {
    **{f"rotation-error-{k}": ((2**k+1)*2**k, "B", "C") for k in (1, 3, 5, 6)},
    **{f"offset-error-{k}": (2**(k-1)+1, "A", "B") for k in SHIFT_DEPTHS},
    **{f"middle-swap-{n}": (2**n+1, "B", "C") for n in (0, 9)},
    "wrong-second": (2, "B", "C"),
    "guard-wrong-premise": (1, "x", "A"),
    "offset-boundaries": (1, "A", "AB"),
    "tail-short": (2, "B", None),
    "tail-long": (2, None, "B"),
}


def inputs():
    yield from m05.inputs()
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
    m05.check_trace(p, direct)
    if p.name.startswith(("shifted-", "rotation-equal-")):
        k = int(p.name.split("-")[-1])
        expected = "wff" + (" A"*(2**k) + " B") * (2**k)
        # The final drop consumes two fully derived equal expressions.
        if sum(text == expected for _, text in direct) != 2:
            raise ValueError(f"{p.name}: incorrect shifted expression")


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
            witness = {}
            if p.name in WITNESSES:
                failure = answer["failure"]
                actual = (int(failure["position"]), failure.get("expected-token"),
                          failure.get("received-token"))
                if actual != WITNESSES[p.name]:
                    raise ValueError(f"{p.name}/{form}: wrong failure position or tokens {actual}")
                witness["first_difference"] = list(actual)
            rows.append(dict(case=p.name, form=form, database=db, proof_scaffold=outcome,
                             python_entered=p.entered.split(), m06_valid=valid,
                             reason=reason, entered=answer["entered"], **witness))
    return dict(proof_scaffold=prior.PROOF_SCAFFOLD, inherited=len(list(m05.inputs())),
                added_pairs=len(EXTRA), comparisons=len(rows),
                checked_differences=sum("first_difference" in r for r in rows),
                compressed=sum(row["form"] == "compressed" for row in rows),
                expanded=sum(row["form"] == "expanded" for row in rows),
                matched_traces=len(traces), expanded_traces=traces,
                accepted=sum(row["m06_valid"] for row in rows), runs=rows)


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
            sys.exit("M0.6 comparison differs from reports/oracle.json")
        print(f"{len(ref)} comparisons match the saved report.")
    else:
        sys.stdout.write(text)
