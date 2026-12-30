"""An independent, small direct-slice check of the axregszf export.
Only this example is flattened. This is not a Metamath database verifier.
"""
from pathlib import Path
import gzip
import hashlib
import json
from reference import require

ROOT = Path("reports/setmm")


def inspect(tables):
    rows = {k: v["rows"] for k, v in tables.items()}
    require(rows["origin"] == [["axregszf", "34046", "34050362", "34050570"]], "source range")
    seq = []
    for index, width, kind, symbol, left, right in rows["sequences"]:
        require(int(index) == len(seq) and int(width) <= 4096, "invalid sequence")
        if kind == "empty":
            value = ()
        elif kind == "atom":
            value = (symbol,)
        else:
            require(kind == "pair", kind)
            value = seq[int(left)] + seq[int(right)]
        require(len(value) == int(width), "sequence width")
        seq.append(value)

    def spans(row):
        a, i, b, j, n = map(int, row)
        x, y = seq[a][i:i+n], seq[b][j:j+n]
        require(len(x) == n and x == y, "different token slices")
        return x

    uses = rows["interval-uses"]
    proofs = {}
    for r in rows["interval-equalities"]:
        value = spans(r[:5])
        proof, rule, cut, left, right, origin = r[5:]
        require(int(proof) == len(proofs)+1, "proof order")
        event = uses[int(origin)-1]
        require(event[1:6] == r[:5] and event[6:8] == [rule, proof], "proof origin")
        if rule == "split":
            n = int(cut)
            require(0 < n < len(value), "invalid cut")
            require(proofs[left] == value[:n] and proofs[right] == value[n:], "bad split")
        else:
            require(rule == "same" and r[:2] == r[2:4], "bad identity")
        proofs[proof] = value
    for event in uses:
        require(proofs[event[7]] == spans(event[1:6]), "incorrect use")
    steps = {r[0]: (r[4], seq[int(r[5])]) for r in rows["steps"]}
    saved = {slot: source for slot, _, source in rows["saves"]}
    for use, slot, producer in rows["reads"]:
        require(saved[slot] == producer and steps[use] == steps[producer], "bad saved source")
    for request, _, _, producer, ty, expected, received, root in rows["demands"]:
        require((ty, seq[int(received)]) == steps[producer], "wrong producer")
        require(seq[int(expected)] == seq[int(received)] == proofs[root], "bad request")
    goal = next(r[3] for r in rows["declarations"] if r[0] == "axregszf")
    require(steps["64"] == ("|-", tuple(goal.split()[1:])), "wrong conclusion")
    require(len(proofs) == 119 and len(uses) == 196 and len(steps) == 64, "incomplete graph")


def main():
    tables = json.loads((ROOT/"axregszf.json").read_text())
    inspect(tables)
    # Recreate the exact compact export and compare with the three live policies.
    with gzip.open(ROOT/"proofs.tsv.gz", "rt") as source:
        row = next(line for line in source if line.startswith("axregszf\t"))
    deps = [["axregszf", "34046", x] for x in row.split("\t")[-1].split()]
    raw = json.dumps([deps, {k: [v["keys"], v["rows"]] for k, v in sorted(tables.items())}],
                     separators=(",", ":")).encode()
    for mode in ("default", "landmarks", "release-edges"):
        data = json.loads((ROOT/(mode+".json")).read_text())
        record = next(r for r in data["samples"] if r["label"] == "axregszf")
        require(hashlib.sha256(raw).hexdigest() == record["sha256"], mode)
    print("axregszf: 64 steps, 196 interval uses and 119 equalities checked against direct slices.")


if __name__ == "__main__":
    main()
