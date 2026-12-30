"""Compare two builds of the same examples/probe.rs using GNU size and nm.

Source counts are physical lines in src/**/*.rs excluding main.rs and bin/.
Code lines omit blanks and full-line // comments (including Rust docs).
These sources use line comments. The checkpoint exclusion is a file boundary.
File size includes metadata. probe_text_B is only the ELF .text section.
The nm subtotal is the union of .text ranges for t/T symbols whose demangled
path starts with ontog_finite:: or <ontog_finite::. This omits callers that
inline library code, callers in other crates and generic helpers under core.
A retained symbol may itself contain inlined dependencies. It is a proxy for
code size, not a measurement of the minimal kernel or resident memory.

Group by the first path component, so machine::<impl ...Session> belongs to
machine. Store includes the store module. The runtime subtotal includes the
five groups in RUNTIME, including structure in both versions. It excludes
plan, Program, checkpoint and free helpers. It may include loading and
validation code in the selected groups. Zero means no separate symbol.
"""
import csv
from pathlib import Path
import subprocess
import sys


RUNTIME = ("Session", "Store", "structure", "machine", "operations")
GROUPS = RUNTIME + ("plan", "Program", "checkpoint", "other")
PREFIX = "ontog_finite::"


def source_counts(root):
    lines = code = without = without_code = 0
    src = root / "src"
    for path in src.rglob("*.rs"):
        rel = path.relative_to(src)
        if rel == Path("main.rs") or rel.parts[0] == "bin":
            continue
        text = path.read_text(encoding="utf-8").splitlines()
        count = sum(bool(s.strip()) and not s.lstrip().startswith("//") for s in text)
        lines += len(text)
        code += count
        if rel != Path("checkpoint.rs") and rel.parts[0] != "checkpoint":
            without += len(text)
            without_code += count
    return [lines, code, without, without_code]


def text_section(binary):
    output = subprocess.check_output(["size", "-A", "-d", binary], text=True)
    for line in output.splitlines():
        parts = line.split()
        if parts and parts[0] == ".text":
            return int(parts[2]), int(parts[1])
    raise ValueError(f"{binary} has no .text section")


def symbols(binary):
    output = subprocess.check_output(["nm", "--defined-only", "-S", "-C", binary], text=True)
    for line in output.splitlines():
        fields = line.split(None, 3)
        if len(fields) != 4 or fields[2] not in ("t", "T"):
            continue
        name = fields[3]
        if not name.startswith((PREFIX, "<" + PREFIX)):
            continue
        head = name.removeprefix("<").removeprefix(PREFIX).split("::", 1)[0].split()[0]
        group = "Store" if head == "store" else head
        yield int(fields[0], 16), int(fields[1], 16), name, group if group in GROUPS else "other"


def measure(root, version):
    binary = root / "target/release/examples/probe"
    cli = root / "target/release/ontog-finite"
    start, size = text_section(binary)
    totals = dict.fromkeys(GROUPS, 0)
    details = []
    covered = start
    # Count shared addresses once. The earliest start gets the overlap.
    # For ties prefer the longest symbol, then lexicographic path.
    for addr, length, name, group in sorted(symbols(binary), key=lambda r: (r[0], -r[1], r[2])):
        lo, hi = max(addr, start), min(addr + length, start + size)
        if hi <= lo:
            continue
        unique = max(0, hi - max(lo, covered))
        covered = max(hi, covered)
        totals[group] += unique
        details.append([version, group, int(group in RUNTIME), hex(addr), length, unique, name])
    if not details:
        raise ValueError(f"{binary} has no retained ontog_finite text symbols. Check stripping.")
    runtime = sum(totals[k] for k in RUNTIME)
    row = [version, *source_counts(root), binary.stat().st_size, size, sum(totals.values()),
           runtime, *totals.values(), cli.stat().st_size if cli.is_file() else ""]
    return row, details


def main(output):
    old, new = Path("target/old"), Path(".")
    if (old / "examples/probe.rs").read_bytes() != (new / "examples/probe.rs").read_bytes():
        sys.exit("examples/probe.rs differs between the two builds")
    results = [measure(old, "old"), measure(new, "new")]
    output.mkdir(exist_ok=True, parents=True)
    with (output / "size.tsv").open("w", newline="") as out, \
            (output / "symbols.tsv").open("w", newline="") as log:
        summary = csv.writer(out, delimiter="\t", lineterminator="\n")
        detail = csv.writer(log, delimiter="\t", lineterminator="\n")
        summary.writerow(["version", "library_lines", "library_code_lines",
                          "without_checkpoint_file", "without_checkpoint_code_lines",
                          "probe_file_B", "probe_text_B", "probe_all_ontog_finite_B",
                          "probe_runtime_B", *(f"{k}_B" for k in GROUPS), "cli_file_B"])
        detail.writerow(["version", "group", "runtime", "address", "nm_B", "counted_B", "symbol"])
        for row, records in results:
            summary.writerow(row)
            detail.writerows(records)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 -B checks/size.py OUTPUT_DIR")
    main(Path(sys.argv[1]))
