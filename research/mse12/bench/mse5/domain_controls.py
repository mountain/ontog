"""Check exported WD1 domains in fresh CLI processes.

Usage: python3 -B bench/mse5/domain_controls.py PATH_TO_MSE5 PATH_TO_ONTOG_WD1
Enumeration is confined to this small, independent test oracle.
"""
import json
from math import lcm
import os
from pathlib import Path
from shutil import copyfile, copytree
from subprocess import run
import sys
from tempfile import TemporaryDirectory

from compare_prefix import compare, index
from prefix_oracle import support

ROOT = Path(__file__).resolve().parents[2]
INTERVAL = "{integer:lower}｜{integer:upper}"
PROGRESSION = INTERVAL + "｜{integer:step}"
BOOL = "{bool:compatible}"


def encode(header, *rows):
    return header + "\n" + "".join("\n" + "\n".join(map(str, row)) + "\n" for row in rows)


def require(ok, case):
    if not ok:
        raise ValueError(case)


def progression(raw, case):
    if raw == encode(PROGRESSION):
        return set()
    lo, hi, step = map(int, raw.splitlines()[2:])
    require(raw == encode(PROGRESSION, (lo, hi, step)), (case, "noncanonical", raw))
    require(step > 0 and lo <= hi and (hi - lo) % step == 0, (case, "bounds", raw))
    require(hi - lo <= 1000, (case, "unexpectedly large output", raw))
    return set(range(lo, hi + 1, step))


def controls(exe, wd1, tmp):
    env = {k: v for k, v in os.environ.items() if k not in ("ONTOG_ROOT", "ONTOG_PREFIX")}

    def invoke(*args, fail=False, cwd=ROOT, binary=exe):
        p = run([binary, *args], cwd=cwd, env=env, capture_output=True,
                encoding="utf-8", timeout=30)
        if fail:
            require(p.returncode == 1 and not p.stdout and p.stderr,
                    (args, "expected clean rejection", p))
        else:
            require(p.returncode == 0, (args, p.stderr))
        return p.stdout

    def save(name, text):
        path = tmp / name
        path.write_text(text, encoding="utf-8")
        return path

    def operand(name, row):
        if len(row) == 2:
            return save(name + ".interval", encode(INTERVAL, row))
        return save(name + ".progression", encode(PROGRESSION, row))

    def members(row):
        return set(range(row[0], row[1] + 1, row[2] if len(row) == 3 else 1))

    def check(a, b, expected):
        result = invoke("intersect", a, b)
        require(progression(result, (a, b)) == expected, (a, b, expected, result))
        flag = invoke("compatible", a, b)
        require(flag == encode(BOOL, (str(bool(expected)).lower(),)), (a, b, flag))
        return result

    # Each invocation starts without the originating Rust plan or its bindings.
    source = invoke("domain", "C2")
    require(source == (ROOT / "reports/propagate/windows.relation").read_text(encoding="utf-8"),
            ("C2 windows", source))
    domain = save("chord.domain", source)
    valid, linear, _ = support()
    first = invoke("project", domain, "points")
    points = progression(first, "points")
    require(points == {n for n, _ in linear}, ("point projection", points))
    pairs = set()
    for n in sorted(points | {1, 4, 5, 7, 19, 21, 39, 40}):
        row = invoke("project", domain, "partner", f"points={n}")
        partners = progression(row, ("partner", n))
        require(partners == {p for x, p in linear if x == n}, (n, partners))
        pairs.update((n, p) for p in partners)
        if n == 20:
            partner = save("partner.progression", row)
    require(pairs == linear and len(pairs) == 81 and len(pairs & valid.keys()) == 53, "C2 support")

    for p in range(4, 21, 2):
        row = invoke("project", domain, "points", f"partner={p}")
        require(progression(row, ("reverse", p)) == {n for n, y in linear if y == p},
                ("reverse projection", p))
    for args in [("typo", "points=7"), ("partner", "typo=20"),
                 ("partner", "points=20", "points=14"), ("partner", "partner=6")]:
        invoke("project", domain, *args, fail=True)

    # Domain -> projection -> intersection -> another intersection and compatibility.
    clipped = check(partner, operand("clip", (5, 9)), {6, 8})
    middle = save("middle.progression", clipped)
    check(middle, operand("stride", (2, 14, 3)), {8})
    empty = check(middle, operand("odd", (7, 7)), set())
    check(save("empty.progression", empty), partner, set())
    check(partner, operand("twenties", (20, 29)), set())

    # Test both orders against plain set intersection, including non-coprime steps.
    # The first two sets overlap in bounds and agree modulo gcd, but the first
    # common value of their infinite extensions is 9, outside the common bounds.
    cases = [
        ((1, 5, 4), (3, 9, 6)),
        ((1, 9, 4), (3, 9, 6)),
        ((-19, 21, 4), (-17, 19, 6)),
        ((-19, 21, 4), (-16, 20, 6)),
        ((-22, -2, 5), (-18, -2, 4)),
        ((-18, -2, 2), (-13, -3)),
        ((-8, 8, 4), (0, 0)),
        ((-8, 8, 4), (1, 3)),
        ((-8, -1), (0, 8)),
        ((-6, 7), (-2, 6)),
        ((-3, 3, 1), (-6, 6, 2)),
    ]
    for a, b in cases:
        x = operand("left", a)
        y = operand("right", b)
        expected = members(a) & members(b)
        for q, r in [(x, y), (y, x)]:
            result = check(q, r, expected)
            if len(expected) > 1:
                want = lcm(*(t[2] if len(t) == 3 else 1 for t in (a, b)))
                require(int(result.splitlines()[-1]) == want, (a, b, "stride", want))

    # Errors must remain distinguishable from a successful empty result.
    invalid = {
        "zero_stride": encode(PROGRESSION, (1, 3, 0)),
        "negative_stride": encode(PROGRESSION, (1, 3, -1)),
        "off_stride": encode(PROGRESSION, (1, 4, 2)),
        "backwards": encode(PROGRESSION, (5, 1, 2)),
        "missing_stride": encode(INTERVAL, (1, 5)),
        "multiple": encode(PROGRESSION, (1, 5, 2), (7, 9, 2)),
    }
    for name, text in invalid.items():
        bad = save(name + ".progression", text)
        for op in ["intersect", "compatible"]:
            invoke(op, partner, bad, fail=True)

    # Copy only the deployment. The program and the decimal lexicon stay fixed.
    home = tmp / "changed"
    for directory in ["packages", "examples/questions", "examples/queries"]:
        copytree(ROOT / directory, home / directory)
    copyfile(ROOT / "mounts.schemeta", home / "mounts.schemeta")
    data = home / "packages/domains/data"

    def pin():
        invoke("-B", ROOT / "checks/pin.py", wd1, binary=sys.executable, cwd=home)

    # Read each emitted kind as physical facts with the unmodified WD1 reader.
    interval = operand("singleton", (6, 6))
    for sample in [domain, partner, interval]:
        copyfile(sample, data / sample.name)
    pin()
    for sample in [domain, partner, interval]:
        facts = invoke("run", "domains", sample.name, binary=wd1, cwd=home)
        require(facts == sample.read_text(encoding="utf-8").split("\n\n", 1)[1] + "\n",
                ("WD1 round trip", sample.name, facts))

    # The same header becomes a new kind through one more reading.
    alias = save("singleton.span", interval.read_text(encoding="utf-8"))
    invoke("intersect", partner, alias, fail=True, cwd=home)
    kinds = data / "kinds.schemeta"
    original = kinds.read_text(encoding="utf-8")
    row = "interval\nzero\nunit\ntranslate\nclip\nnonempty"
    require(original.count(row) == 1, "missing interval reading")
    kinds.write_text(original.rstrip() + "\n\n" + row.replace("interval", "span") + "\n",
                     encoding="utf-8")
    pin()
    result = invoke("intersect", partner, alias, cwd=home)
    require(progression(result, "new kind") == {6}, result)
    require(invoke("compatible", partner, alias, cwd=home) == encode(BOOL, ("true",)),
            "singleton span")

    schema = data / "empty.domain"
    proper = schema.read_text(encoding="utf-8")
    narrow = proper.split("｜{integer:step}")[0] + "\n"
    schema.write_text(narrow, encoding="utf-8")
    malformed = save("wrong.domain", narrow + "\npoints\nzero\n6\n38\n")
    pin()
    invoke("project", malformed, "points", fail=True, cwd=home)
    schema.write_text(proper, encoding="utf-8")

    # A stricter user-specified predicate is observable on an explicit query.
    # It must not be trusted to discard draws in the generator.
    kinds.write_text(original, encoding="utf-8")
    for sample in [domain, partner, interval]:
        (data / sample.name).unlink()
    predicate = data / "nonempty.relation"
    rule = predicate.read_text(encoding="utf-8")
    require(rule.count("\nat-most\n") == 1, "missing predicate")
    predicate.write_text(rule.replace("\nat-most\n", "\nless\n"), encoding="utf-8")
    pin()
    require(invoke("compatible", partner, interval, cwd=home) == encode(BOOL, ("false",)),
            "strict singleton check")
    sample = json.loads(invoke("bench", "0", "1", "C2", cwd=home))
    compare({("C2", 0): sample}, index(ROOT / "reports/propagate/full", "cycles", 101),
            "changed predicate")
    require((sample["entered"], sample["prefix_cuts"], sample["skipped_slots"]) == (359, 0, 0),
            "changed arithmetic did not fall back")

    return dict(c2=dict(points=len(points), linear_pairs=len(pairs), valid_pairs=len(valid),
                        excluded_point_bindings=8, reverse_projections=9, partner_at_20=sorted(progression(partner.read_text(), 20)),
                        clipped_at_5_to_9=sorted(progression(clipped, "clip"))),
                ordered_intersections=2 * len(cases), chained_intersections=5,
                wd1_round_trips=3, new_kind="span", strict_singleton=False,
                untrusted_arithmetic=dict(entered=sample["entered"], attempts=sample["attempts"]),
                invalid_inputs=sorted(invalid))


if __name__ == "__main__":
    exe, wd1 = (Path(arg).resolve(strict=True) for arg in sys.argv[1:])
    with TemporaryDirectory() as temp:
        print(json.dumps(controls(exe, wd1, Path(temp)), indent=2, sort_keys=True))
