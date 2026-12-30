"""Enumerate small transition graphs, with a bounded, independent oracle (POSIX)."""
from collections import Counter
from itertools import product
from pathlib import Path
import resource
from shutil import copyfile
from subprocess import run
import sys
from tempfile import TemporaryDirectory, TemporaryFile
from xml.etree.ElementTree import fromstring

EXAMPLES = Path(__file__).resolve().parents[1] / "examples"
HEADER = "transitions.relation {\n\n{state:from}｜{action:apply}｜{event:on}｜{state:to}\n\n"
DATA = b"\xff"  # A single byte removes dependence on the OS chunk size.


def program(stem, n, rows):
    text = (EXAMPLES / (stem + ".ontog")).read_text(encoding="utf-8")
    port = "[geometry:svg]" if stem == "diagram" else "[_get:stdin]"
    sink = port + "\n    [_put:stdout]"
    if text.count(sink) != 1:
        raise ValueError(f"expected exactly one sink in {stem}")
    text = text.replace(sink, "\n\n    ".join([sink] * n))
    return text + "\n" + HEADER + "\n\n".join("\n".join(row) for row in rows) + "\n}\n"


def diagram_oracle(n, edges, svg):
    # Exactly n writes can be made from the first projection. Re-entering
    # present with an empty queue recreates the complete initial state.
    state, output = "publish", b""
    for remaining in range(n, 0, -1):
        if state not in ("publish", "again"):
            return "undrained", b""
        output += svg + (b"\n" if state == "again" else b"")
        state = edges[state, "done" if remaining == 1 else "more"]
    if state == "present":
        return "cycle", b""
    if state != "stop":
        return "underflow", b""
    return "ok", output


def cases(svg):
    for n in (1, 2, 3):
        for targets in product(("publish", "again", "present", "stop"), repeat=4):
            edges = dict(zip(product(("publish", "again"), ("more", "done")), targets))
            rows = [("present", "resolve", "ready", "publish")]
            for (state, event), dest in edges.items():
                writer = "verbatim" if state == "publish" else "end-with-lf"
                rows.append((state, writer, event, dest))
            yield "diagram", n, targets, rows, diagram_oracle(n, edges, svg)

    for n in (1, 2):
        for targets in product(("receive", "project", "send", "stop"), repeat=4):
            piece, eof, more, done = targets
            rows = [("receive", "available", "piece", piece),
                    ("receive", "available", "eof", eof),
                    ("project", "resolve", "ready", "send"),
                    ("send", "verbatim", "more", more),
                    ("send", "verbatim", "done", done)]
            # A byte must be projected, empty EOF must stop even if this run
            # never sees it, and an unfinished pair requires a second write.
            valid = (piece == "project" and eof == "stop" and
                     (n == 1 or more == "send") and done in ("receive", "stop"))
            yield "echo", n, targets, rows, ("ok", DATA * n) if valid else ("unsafe", b"")


def cap_files():
    # Guard against a broken verifier running a nonterminating producer.
    bound = 64 * 1024
    resource.setrlimit(resource.RLIMIT_FSIZE, (bound, bound))


def observe(binary, directory, name):
    with TemporaryFile() as src, TemporaryFile() as out, TemporaryFile() as err:
        src.write(DATA)
        src.seek(0)
        result = run([binary, "flow", directory, name, "42"], stdin=src, stdout=out,
                     stderr=err, timeout=3, preexec_fn=cap_files)
        consumed = src.tell()
        out.seek(0)
        err.seek(0)
        return (result.returncode, consumed, out.read()), err.read(500)


def main(binaries):
    counts = Counter()
    size = 0
    baseline, detail = observe(binaries[0], EXAMPLES, "diagram.ontog")
    code, consumed, svg = baseline
    if code or consumed or fromstring(svg).tag != "{http://www.w3.org/2000/svg}svg":
        raise AssertionError(f"bad reference SVG: {detail!r}")
    with TemporaryDirectory() as temp:
        root = Path(temp)
        for name in ("prelude.ontog", "geometry.ontog"):
            copyfile(EXAMPLES / name, root / name)
        path = root / "probe.ontog"
        for stem, n, targets, rows, (status, expected) in cases(svg):
            path.write_text(program(stem, n, rows), encoding="utf-8")
            wanted = (int(status != "ok"), int(stem == "echo" and status == "ok"), expected)
            for binary in binaries:
                got, detail = observe(binary, root, path.name)
                if got != wanted:
                    raise AssertionError(
                        f"{binary} {stem=} {n=} {targets=} {status=} "
                        f"exit/input/result = {got[:2]} {got[2][:80]!r}, "
                        f"wanted {wanted[:2]} {expected[:80]!r}, stderr {detail!r}")
            counts[stem, n, status] += 1
            size += len(expected)
    print("program\tsinks\tverdict\tcases")
    for key, total in sorted(counts.items()):
        print(*key, total, sep="\t")
    accepted = sum(total for (_, _, status), total in counts.items() if status == "ok")
    print(f"{sum(counts.values())} graphs, {accepted} accepted, {size} stdout bytes per binary")


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        raise SystemExit("usage: python3 tests/contract_diff.py BASELINE [CANDIDATE]")
    main([Path(arg).resolve(strict=True) for arg in sys.argv[1:]])
