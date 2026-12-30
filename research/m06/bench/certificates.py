"""Replay positive M0.6 interval evidence using only exported rows and fixtures.

The source replay here only supports the small ground vocabulary below. It
supplies each root obligation independently. The interval checker never needs
to spell out a long expression, guess a split strategy or compare fingerprints.
"""
from copy import deepcopy
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import oracle

if not __debug__:
    raise SystemExit("Run without -O so all certificate checks are active.")


def fixtures():
    yield oracle.m05.doubled(60)
    yield oracle.shifted(30)
    yield oracle.pair("empty-body", "( empty drop ) AZCB", "empty empty drop")
    yield next(p for p in oracle.EXTRA if p.name == "twice-equal")
    # The literal goal parses as A (B C), the derivation builds (A B) C.
    yield oracle.pair("left-associated-claim", "( a b c cat ) ABDCD",
                      "a b cat c cat", goal="wff A B C")
    # Save (A B) C and A (B C), check them in both directions, then compare
    # the two short conclusions. The second check has its own producer.
    yield oracle.pair("reverse", "( a b c cat drop ) ABDCDZABCDDZEGFEE",
                      "a b cat c cat a b c cat cat drop a b c cat cat a b cat c cat drop drop")


def obligations(probe, nodes, body, parts):
    """Read the actual instructions, independently replay this small RPN stack."""
    goal, script = probe.database.split("test $p ")[1].split(" $= ( ")
    header, code = script.split(" ) ")
    names = header.split()
    stack, saved, checks = [], [], []
    step = 0
    for ch in "".join(code.split("$.")[0].split()):
        if ch == "Z":
            saved.append(stack[-1])
            continue
        step += 1
        n, theorem, index, label, value = nodes[step-1]
        assert n == index == str(step) and theorem == "test"
        i = ord(ch) - ord("A")
        assert 0 <= i < len(names) + len(saved)
        if i >= len(names):
            j = i - len(names)
            assert label == f"@{j+1}" and value == saved[j][1]
        else:
            assert label == names[i]
            shape = parts[body[value]]
            if label in ("a", "b", "c", "empty"):
                assert shape == (None if label == "empty" else label.upper())
            elif label in ("cat", "dup"):
                right = stack.pop()[1]
                left = right if label == "dup" else stack.pop()[1]
                assert shape == (body[left], body[right])
            else:
                assert label in ("drop", "twice") and shape == "A"
                hyps = ["hx"] if label == "drop" else ["first", "second"]
                first = len(stack) - 1 - len(hyps)
                assert first >= 0
                expected = stack[first][1]
                for slot, hyp in enumerate(hyps, 2):
                    producer, actual = stack[first+slot-1]
                    checks.append(["premise", hyp, n, str(slot), producer, expected, actual])
                del stack[first:]
        stack.append((n, value))
    assert step == len(nodes) and len(stack) == 1
    producer, derived = stack[0]
    checks.append(["claim", "test", "-", "-", producer, None, derived])
    return goal.split()[1:], checks


def replay(probe, answer):
    assert answer["valid"] and answer["representation"] == "value"
    tables = {k: v["rows"] for k, v in answer["values"].items()
              if k in ("symbols", "sequences", "formulas", "checks", "equalities", "comparisons")}
    symbols = dict(tables["symbols"])
    assert len(symbols) == len(tables["symbols"])
    parts, lengths, body = {}, {}, {}
    for n, shape, width, a, b in tables["sequences"]:
        assert n not in parts
        if shape == "empty":
            assert n == "0" and a == b == "-"
            part, size = None, 0
        elif shape == "symbol":
            assert b == "-"
            part, size = symbols[a], 1
        else:
            assert shape == "concat" and lengths[a] and lengths[b]
            part, size = (a, b), lengths[a] + lengths[b]
        assert size == int(width)
        parts[n], lengths[n] = part, size
    for v, ty, n in tables["formulas"]:
        assert symbols[ty] == "wff" and n in parts and v not in body
        body[v] = n

    def normalize(n, start, size):
        assert 0 <= start <= start+size <= lengths[n]
        if size == 0:
            return "0", 0
        while isinstance(parts[n], tuple):
            a, b = parts[n]
            if start >= lengths[a]:
                n, start = b, start-lengths[a]
            elif start + size <= lengths[a]:
                n = a
            else:
                break
        return n, start

    def interval(a, i, b, j, width):
        i, j, w = int(i), int(j), int(width)
        assert normalize(a, i, w) == (a, i) and normalize(b, j, w) == (b, j)
        return (a, i), (b, j), w

    def sub(span, start, size):
        a, b, w = span
        assert 0 <= start <= start+size <= w
        return (*(normalize(n, i+start, size) for n, i in (a, b)), size)

    # The proof graph is postordered. Each inference joins two complete,
    # earlier, adjacent proofs. Either subproof may be read backwards.
    proofs, origins = {}, {}
    for number, row in enumerate(tables["equalities"], 1):
        pid, rule, cut, prefix, suffix, origin = row[5:]
        assert pid == str(number)
        span = interval(*row[:5])
        a, b, w = span
        children = []
        if rule == "split":
            assert 0 < int(cut) < w
            assert int(cut) in {lengths[parts[n][0]] - i for n, i in (a, b)}
            for child, off, count in [(prefix, 0, int(cut)), (suffix, int(cut), w-int(cut))]:
                assert child in proofs and sub(span, off, count) in proofs[child]
                children.append((child, off))
        else:
            assert cut == prefix == suffix == "-"
            assert (rule == "same" and w > 0 and a == b) or (rule == "empty" and w == 0)
        proofs[pid] = (span, (b, a, w))
        origins[pid] = (origin, rule, children)

    # Check every use in preorder. Bind it to the current request and actual
    # arguments. Completed evidence can be reused without visiting its children.
    events = iter(enumerate(tables["comparisons"], 1))
    completed, roots = {}, []
    reads = reversed_reads = 0

    def visit(request, parent, offset, root, pid):
        nonlocal reads, reversed_reads
        number, row = next(events)
        event, *rest = row
        path, p, req, up, at = rest[5:]
        assert (event, p, req, up, int(at)) == (str(number), pid, request, parent, offset)
        span = interval(*rest[:5])
        assert span in proofs[pid] and span == sub(root, offset, span[2])
        origin, rule, children = origins[pid]
        if path == "reuse":
            assert pid in completed and int(origin) < number
            reads += 1
            reversed_reads += int(completed[pid] != span)
        else:
            assert (event, path) == (origin, rule) and pid not in completed
            assert span == proofs[pid][0]
            for child, off in children:
                visit(request, event, offset + off, root, child)
            completed[pid] = span

    goal, expected = obligations(probe, answer["nodes"]["rows"], body, parts)
    for number, (row, site) in enumerate(zip(tables["checks"], expected, strict=True), 1):
        req, role, label, consumer, slot, producer, lhs, rhs, outcome, pid, pos = row
        assert req == str(number) and outcome == "equal" and pos == "-"
        if role == "claim":
            def literal(n):
                if isinstance(parts[n], tuple):
                    return literal(parts[n][0]) + literal(parts[n][1])
                return [parts[n]] if parts[n] else []
            assert lengths[body[lhs]] == len(goal) and literal(body[lhs]) == goal
            site[5] = lhs
        assert row[1:8] == site
        a, b = body[lhs], body[rhs]
        size = lengths[a]
        assert size == lengths[b]
        root = interval(a, 0, b, 0, size)
        assert root in proofs[pid]
        visit(req, "-", 0, root, pid)
        roots.append(size)
    assert next(events, None) is None and completed.keys() == proofs.keys()
    if probe.name == "shifted-30":
        assert roots[0] == (2**30 + 1) * 2**30 and reads > 0
    if probe.name == "left-associated-claim":
        assert any(rule == "split" for _, rule, _ in origins.values())
    if probe.name == "reverse":
        assert reversed_reads > 0
    return dict(case=probe.name, bodies=len(parts), widths=roots, proofs=len(proofs),
                events=len(tables["comparisons"]), reused=reads, reversed=reversed_reads)


def tamper(probe, answer):
    """Corrupt one field at a time, keeping the reported verdict positive."""
    tests = [
        ("self-reference", "equalities", 6, "split", 8, lambda row: row[5]),
        ("false-leaf", "equalities", 6, "split", 6, lambda _: "same"),
        ("broken-cut", "equalities", 6, "split", 7, lambda _: "0"),
        ("wrong-origin", "equalities", 6, "split", 10, lambda r: str(int(r[10])+1)),
        ("wrong-position", "comparisons", 6, "reuse", 10, lambda _: "1"),
        ("wrong-proof", "comparisons", 6, "reuse", 7, lambda _: "1"),
        ("wrong-request", "comparisons", 6, "reuse", 8, lambda _: "1"),
        ("wrong-producer", "checks", 1, "premise", 5, lambda _: "5"),
        ("wrong-width", "sequences", 1, "concat", 2, lambda _: "0"),
    ]
    for name, table, column, kind, index, change in tests:
        copy = deepcopy(answer)
        row = next(r for r in copy["values"][table]["rows"] if r[column] == kind)
        row[index] = change(row)
        try:
            replay(probe, copy)
        except (AssertionError, KeyError, ValueError, StopIteration):
            continue
        raise ValueError(f"accepted tampered evidence: {name}")
    return [test[0] for test in tests]


if __name__ == "__main__":
    rows = []
    with TemporaryDirectory() as d:
        path = Path(d) / "probe.mm"
        for probe in fixtures():
            path.write_text(probe.database, encoding="ascii")
            result = json.loads(subprocess.check_output(
                [oracle.QUERY, oracle.DEPLOYMENT, "examples", "graph", path, "test"], timeout=20))
            rows.append(replay(probe, result))
            if probe.name == "reverse":
                rejected = tamper(probe, result)
    print(json.dumps(dict(checked=rows, rejected_tampering=rejected), indent=2))
